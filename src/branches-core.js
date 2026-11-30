'use strict';

// Branches: lists branches on GitHub across the repositories you work in, works out which are
// merged, and groups them by repository or by name. Branches with the same name in several
// repositories usually belong to one feature. The pure functions are tested with Node; load()
// reads GitHub through the app's read-only github_graphql command.

(function (root) {
  const DAY = 24 * 60 * 60 * 1000;
  const STALE_DAYS = 30;
  /** Repositories looked at, most recently pushed first. */
  const MAX_REPOS = 40;
  /** Pages of 100 branches read per repository. */
  const MAX_PAGES = 5;
  /** Branches compared with the default branch per request, across repositories. */
  const COMPARE_CHUNK = 50;
  /** Repositories whose first page of branches comes in one request. */
  const REPOS_PER_QUERY = 6;
  /** Requests at once. */
  const POOL = 6;
  const WRITE = new Set(['WRITE', 'MAINTAIN', 'ADMIN']);

  const REPOS_QUERY = `
query {
  viewer {
    login name
    contributed: repositoriesContributedTo(first: 100, includeUserRepositories: true, contributionTypes: [COMMIT, PULL_REQUEST, REPOSITORY], orderBy: {field: PUSHED_AT, direction: DESC}) { nodes { ...Repo } }
    member: repositories(first: 100, ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], orderBy: {field: PUSHED_AT, direction: DESC}) { nodes { ...Repo } }
  }
}
fragment Repo on Repository { nameWithOwner url pushedAt isArchived viewerPermission defaultBranchRef { name } }`;

  const REFS = `
      totalCount
      pageInfo { hasNextPage endCursor }
      nodes {
        name
        branchProtectionRule { allowsDeletions }
        target { ... on Commit { oid committedDate messageHeadline author { name user { login } } } }
        associatedPullRequests(first: 3, orderBy: {field: UPDATED_AT, direction: DESC}) {
          nodes { number title url state isDraft headRefOid author { login } }
        }
      }`;
  const REFS_ARGS = 'refPrefix: "refs/heads/", first: 100, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}';

  /** Later pages of one repository's branches. */
  const BRANCHES_QUERY = `
query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    refs(${REFS_ARGS}, after: $after) {${REFS}
    }
  }
}`;

  /** The first page of branches for several repositories, with two variables per repository. */
  function branchesQuery(count) {
    const vars = Array.from({ length: count }, (_, i) => `$o${i}: String!, $n${i}: String!`).join(', ');
    const fields = Array.from({ length: count }, (_, i) => `r${i}: repository(owner: $o${i}, name: $n${i}) {
    refs(${REFS_ARGS}) {${REFS}
    }
  }`).join('\n  ');
    return `
query(${vars}) {
  ${fields}
}`;
  }

  const COMMIT = 'oid abbreviatedOid messageHeadline committedDate url author { name user { login } }';

  const COMMITS_QUERY = `
query($owner: String!, $name: String!, $head: String!, $qualified: String!) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef {
      name
      compare(headRef: $head) { aheadBy behindBy commits(last: 50) { totalCount nodes { ${COMMIT} } } }
    }
    ref(qualifiedName: $qualified) { target { ... on Commit { history(first: 8) { nodes { ${COMMIT} } } } } }
  }
}`;

  /**
   * The query that compares branches with their repository's default branch. counts has the
   * number of branches for each repository. Each repository has two variables, and each branch one.
   */
  function compareQuery(counts) {
    const vars = [];
    const repos = counts.map((count, r) => {
      vars.push(`$o${r}: String!`, `$n${r}: String!`);
      const fields = Array.from({ length: count }, (_, i) => {
        vars.push(`$h${r}_${i}: String!`);
        return `b${i}: compare(headRef: $h${r}_${i}) { aheadBy behindBy }`;
      });
      return `c${r}: repository(owner: $o${r}, name: $n${r}) {
    defaultBranchRef {
      ${fields.join('\n      ')}
    }
  }`;
    });
    return `
query(${vars.join(', ')}) {
  ${repos.join('\n  ')}
}`;
  }

  // ---------- Pure functions ----------

  // Repository and branch names never contain a colon.
  const keyOf = (b) => `${b.repo}:${b.name}`;
  const lower = (s) => String(s || '').toLowerCase();

  /** Repositories to look at: no archives, most recently pushed first, each once. */
  function pickRepos(lists, max = MAX_REPOS) {
    const seen = new Map();
    for (const r of lists.flat()) {
      if (!r?.nameWithOwner || r.isArchived || seen.has(r.nameWithOwner)) continue;
      seen.set(r.nameWithOwner, r);
    }
    const all = [...seen.values()].sort((a, b) => String(b.pushedAt || '').localeCompare(String(a.pushedAt || '')));
    return { repos: all.slice(0, max), skipped: Math.max(0, all.length - max) };
  }

  /** A branch from the GraphQL ref node. */
  function toBranch(node, repo) {
    const t = node.target || {};
    const prs = (node.associatedPullRequests?.nodes || []).filter(Boolean).map((p) => ({
      number: p.number, title: p.title, url: p.url, state: p.state, isDraft: !!p.isDraft,
      headRefOid: p.headRefOid || null, author: p.author?.login || null
    }));
    return {
      repo: repo.nameWithOwner,
      name: node.name,
      oid: t.oid || '',
      date: t.committedDate || null,
      headline: t.messageHeadline || '',
      author: { name: t.author?.name || '', login: t.author?.user?.login || null },
      prs,
      isDefault: node.name === repo.defaultBranch,
      protectedBranch: !!node.branchProtectionRule && !node.branchProtectionRule.allowsDeletions,
      ahead: null,
      behind: null
    };
  }

  /** Whether a branch is yours: you authored its pull request or its latest commit. */
  function isMine(b, viewer, viewerName) {
    const v = lower(viewer);
    if (!v) return false;
    if (lower(b.author?.login) === v) return true;
    if (b.prs.some((p) => lower(p.author) === v)) return true;
    // A commit made with an email GitHub doesn't know has no login, only a name.
    return !b.author?.login && !!viewerName && lower(b.author?.name) === lower(viewerName);
  }

  /**
   * Where a branch stands:
   * - default: the repository's default branch.
   * - open: has an open pull request.
   * - merged: every commit is in the default branch, or its pull request merged with the
   *   branch's latest commit (a squash or rebase merge leaves the commits behind).
   * - closed: its pull request closed without merging, and it has commits not in the default branch.
   * - unmerged: no pull request, and commits not in the default branch.
   * - unknown: not compared yet.
   */
  function statusOf(b) {
    if (b.isDefault) return 'default';
    if (b.prs.some((p) => p.state === 'OPEN')) return 'open';
    if (b.ahead === 0) return 'merged';
    if (b.prs.some((p) => p.state === 'MERGED' && (!p.headRefOid || p.headRefOid === b.oid))) return 'merged';
    if (b.ahead == null) return 'unknown';
    return b.prs.some((p) => p.state === 'CLOSED') ? 'closed' : 'unmerged';
  }

  const isStale = (b, now = Date.now()) => !!b.date && now - new Date(b.date).getTime() > STALE_DAYS * DAY;

  /** Why a branch can't be pruned, or null when it can. */
  function blockedReason(b, repo) {
    if (b.isDefault) return 'The default branch can\'t be pruned.';
    if (repo && !WRITE.has(repo.viewerPermission)) return 'You don\'t have write access to this repository.';
    if (b.protectedBranch) return 'A branch protection rule keeps this branch from being deleted.';
    return null;
  }

  /** The pull request worth showing: open first, then merged, then the newest. */
  function mainPr(b) {
    return b.prs.find((p) => p.state === 'OPEN') || b.prs.find((p) => p.state === 'MERGED') || b.prs[0] || null;
  }

  const FILTERS = {
    all: () => true,
    merged: (b) => statusOf(b) === 'merged',
    unmerged: (b) => ['unmerged', 'closed'].includes(statusOf(b)),
    open: (b) => statusOf(b) === 'open',
    stale: (b, now) => isStale(b, now) && !b.isDefault
  };

  /** Whether a branch matches the search: name, repository, pull request, or latest commit. */
  function matches(b, q) {
    if (!q) return true;
    const words = lower(q).split(/\s+/).filter(Boolean);
    const text = lower([b.name, b.repo, b.headline, b.author?.name, b.author?.login, ...b.prs.map((p) => `#${p.number} ${p.title}`)].join(' '));
    return words.every((w) => text.includes(w));
  }

  /**
   * Groups branches by name. A feature is a name in two or more repositories; the rest stay
   * alone. Features come first, newest activity first.
   */
  function groupByName(branches) {
    const map = new Map();
    for (const b of branches) {
      if (!map.has(b.name)) map.set(b.name, []);
      map.get(b.name).push(b);
    }
    const latest = (list) => list.reduce((m, b) => (b.date && b.date > m ? b.date : m), '');
    const groups = [...map.entries()].map(([name, list]) => ({
      name,
      branches: list.sort((a, b) => a.repo.localeCompare(b.repo)),
      latest: latest(list)
    }));
    const byLatest = (a, b) => b.latest.localeCompare(a.latest) || a.name.localeCompare(b.name);
    return {
      features: groups.filter((g) => g.branches.length > 1).sort(byLatest),
      singles: groups.filter((g) => g.branches.length === 1).map((g) => g.branches[0]).sort((a, b) => String(b.date || '').localeCompare(String(a.date || '')))
    };
  }

  /** For each branch name, how many repositories have it. */
  function nameCounts(branches) {
    const counts = new Map();
    for (const b of branches) counts.set(b.name, (counts.get(b.name) || 0) + 1);
    return counts;
  }

  /** Counts by status, for a list or a group's summary. */
  function tally(branches, now = Date.now()) {
    const out = { total: branches.length, merged: 0, unmerged: 0, open: 0, stale: 0, unknown: 0 };
    for (const b of branches) {
      const s = statusOf(b);
      if (s === 'merged') out.merged += 1;
      else if (s === 'unmerged' || s === 'closed') out.unmerged += 1;
      else if (s === 'open') out.open += 1;
      else if (s === 'unknown') out.unknown += 1;
      if (FILTERS.stale(b, now)) out.stale += 1;
    }
    return out;
  }

  /** Splits a selection into what's risky to prune, for the confirmation. */
  function risks(branches) {
    return {
      open: branches.filter((b) => statusOf(b) === 'open'),
      unmerged: branches.filter((b) => ['unmerged', 'closed', 'unknown'].includes(statusOf(b)))
    };
  }

  /** The branches between two keys in the visible order, for Shift-click. */
  function range(order, fromKey, toKey) {
    const a = order.indexOf(fromKey);
    const b = order.indexOf(toKey);
    if (a < 0 || b < 0) return [toKey];
    return order.slice(Math.min(a, b), Math.max(a, b) + 1);
  }

  // ---------- Loading ----------

  const graphql = (query, variables = {}) => root.__TAURI__.core.invoke('github_graphql', { query, variables, purpose: 'branches' });
  const split = (repo) => { const [owner, name] = repo.split('/'); return { owner, name }; };

  /** Runs jobs, at most POOL at a time. */
  async function pool(items, job) {
    let next = 0;
    const worker = async () => {
      while (next < items.length) {
        const i = next++;
        await job(items[i], i);
      }
    };
    await Promise.all(Array.from({ length: Math.min(POOL, items.length) }, worker));
  }

  async function loadRepos() {
    const data = await graphql(REPOS_QUERY);
    const v = data.viewer;
    const { repos, skipped } = pickRepos([v.contributed?.nodes || [], v.member?.nodes || []]);
    return {
      viewer: v.login,
      viewerName: v.name || '',
      skipped,
      repos: repos.map((r) => ({
        repo: r.nameWithOwner, url: r.url, pushedAt: r.pushedAt, viewerPermission: r.viewerPermission,
        defaultBranch: r.defaultBranchRef?.name || null, branches: [], total: 0, truncated: false, error: null
      }))
    };
  }

  /** Splits a list into pieces of at most size items. */
  function chunks(list, size) {
    const out = [];
    for (let i = 0; i < list.length; i += size) out.push(list.slice(i, i + size));
    return out;
  }

  /**
   * Reads the branches of several repositories, up to 500 each. The first page of every
   * repository comes in one request; only repositories with more than 100 branches need more.
   * Returns one result per repository, in order: { branches, total, truncated } or { error }.
   */
  async function loadBranchesMany(repos) {
    const vars = {};
    repos.forEach((r, i) => { const { owner, name } = split(r.repo); vars[`o${i}`] = owner; vars[`n${i}`] = name; });
    const data = await graphql(branchesQuery(repos.length), vars);
    return Promise.all(repos.map(async (repo, i) => {
      let refs = data[`r${i}`]?.refs;
      if (!refs) return { error: 'Could not read this repository.' };
      const meta = { nameWithOwner: repo.repo, defaultBranch: repo.defaultBranch };
      const out = [];
      for (let page = 1; ; page += 1) {
        out.push(...refs.nodes.filter(Boolean).map((n) => toBranch(n, meta)));
        if (!refs.pageInfo.hasNextPage || page >= MAX_PAGES) break;
        const next = await graphql(BRANCHES_QUERY, { ...split(repo.repo), after: refs.pageInfo.endCursor });
        if (!next.repository?.refs) break;
        refs = next.repository.refs;
      }
      return { branches: out, total: refs.totalCount, truncated: refs.pageInfo.hasNextPage };
    }));
  }

  /**
   * Fills in ahead and behind for branches across repositories. jobs is a list of
   * { repo, branches }. Sends one request per 50 branches, whatever their repositories, a few at a time.
   */
  async function compareMany(jobs) {
    const items = jobs.flatMap(({ repo, branches }) => branches.filter((b) => b.ahead == null && !b.isDefault).map((b) => ({ repo, b })));
    await pool(chunks(items, COMPARE_CHUNK), async (chunk) => {
      const groups = [];
      for (const item of chunk) {
        const g = groups.find((x) => x.repo === item.repo);
        if (g) g.branches.push(item.b);
        else groups.push({ repo: item.repo, branches: [item.b] });
      }
      const vars = {};
      groups.forEach((g, r) => {
        const { owner, name } = split(g.repo.repo);
        vars[`o${r}`] = owner;
        vars[`n${r}`] = name;
        g.branches.forEach((b, i) => { vars[`h${r}_${i}`] = b.name; });
      });
      const data = await graphql(compareQuery(groups.map((g) => g.branches.length)), vars);
      groups.forEach((g, r) => {
        const d = data[`c${r}`]?.defaultBranchRef || {};
        g.branches.forEach((b, i) => {
          const c = d[`b${i}`];
          if (c) { b.ahead = c.aheadBy; b.behind = c.behindBy; }
        });
      });
    });
  }

  /** A branch's commits that aren't in the default branch, or its latest commits when none. */
  async function loadCommits(b) {
    const data = await graphql(COMMITS_QUERY, { ...split(b.repo), head: b.name, qualified: `refs/heads/${b.name}` });
    const d = data.repository?.defaultBranchRef;
    const c = d?.compare;
    const mapCommit = (n) => ({
      oid: n.oid, short: n.abbreviatedOid, headline: n.messageHeadline, date: n.committedDate, url: n.url,
      author: n.author?.user?.login || n.author?.name || ''
    });
    return {
      base: d?.name || null,
      ahead: c?.aheadBy ?? null,
      behind: c?.behindBy ?? null,
      total: c?.commits?.totalCount ?? 0,
      // Newest first.
      commits: (c?.commits?.nodes || []).filter(Boolean).map(mapCommit).reverse(),
      latest: (data.repository?.ref?.target?.history?.nodes || []).filter(Boolean).map(mapCommit)
    };
  }

  const api = {
    STALE_DAYS, MAX_REPOS, REPOS_PER_QUERY, FILTERS,
    keyOf, pickRepos, toBranch, isMine, statusOf, isStale, blockedReason, mainPr, matches,
    groupByName, nameCounts, tally, risks, range, compareQuery, branchesQuery, chunks,
    loadRepos, loadBranchesMany, compareMany, loadCommits, pool
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.BranchesCore = api;
})(typeof window !== 'undefined' ? window : globalThis);
