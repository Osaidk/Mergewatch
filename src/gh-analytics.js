'use strict';

// GitHub reads for analytics, made from the window. Each request goes through the app's
// github_graphql and github_rest commands, which add the token, count the request, and allow
// only reads. The queries match the Electron app's github.js.

(function (root) {
  const invoke = (cmd, args) => root.__TAURI__.core.invoke(cmd, args);
  const graphql = (query, variables) => invoke('github_graphql', { query, variables });
  const rest = (path, accept) => invoke('github_rest', { path, accept: accept || null });

  const USER = 'login ... on User { id name }';

  const AUTHORED_QUERY = `
query($q: String!, $after: String) {
  rateLimit { cost remaining }
  search(query: $q, type: ISSUE, first: 100, after: $after) {
    issueCount
    pageInfo { hasNextPage endCursor }
    nodes { ... on PullRequest {
      number title url createdAt mergedAt closedAt state isDraft additions deletions
      repository { nameWithOwner }
      reviews(first: 30) { nodes { submittedAt state author { ${USER} } } }
    } }
  }
}`;

  const REVIEWED_QUERY = `
query($q: String!, $login: String!, $after: String) {
  rateLimit { cost remaining }
  search(query: $q, type: ISSUE, first: 100, after: $after) {
    issueCount
    pageInfo { hasNextPage endCursor }
    nodes { ... on PullRequest {
      number repository { nameWithOwner }
      author { ${USER} }
      reviews(author: $login, last: 30) { nodes { submittedAt state } }
    } }
  }
}`;

  const REVIEW_LOAD_QUERY = `
query($q: String!) {
  search(query: $q, type: ISSUE, first: 50) {
    issueCount
    nodes { ... on PullRequest {
      id number title url createdAt isDraft
      repository { nameWithOwner }
      author { ${USER} }
      timelineItems(itemTypes: [REVIEW_REQUESTED_EVENT], last: 20) { nodes { ... on ReviewRequestedEvent {
        createdAt requestedReviewer { ... on User { login } ... on Team { teamName: name } }
      } } }
    } }
  }
}`;

  async function searchAll(query, variables, maxPages) {
    const nodes = [];
    let after = null;
    let total = 0;
    let pages = 0;
    for (let page = 0; page < maxPages; page += 1) {
      const data = await graphql(query, { ...variables, after });
      pages += 1;
      total = data.search.issueCount;
      nodes.push(...data.search.nodes.filter(Boolean));
      if (!data.search.pageInfo.hasNextPage) break;
      after = data.search.pageInfo.endCursor;
    }
    return { nodes, total, pages, truncated: nodes.length < total };
  }

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  /** When each reviewer or team was last asked to review. */
  function requestTimes(node) {
    const out = {};
    for (const e of node.timelineItems?.nodes || []) {
      const who = e?.requestedReviewer?.login || e?.requestedReviewer?.teamName;
      if (who && e.createdAt && (!out[who] || e.createdAt > out[who])) out[who] = e.createdAt;
    }
    return out;
  }

  root.GhAnalytics = {
    /** PRs you opened since a date (YYYY-MM-DD), up to maxPages x 100. */
    fetchAuthoredPrs: ({ since, maxPages = 3 }) => searchAll(AUTHORED_QUERY, { q: `is:pr author:@me created:>=${since}` }, maxPages),

    /** PRs by others that you reviewed and that changed since a date, with your reviews on each. */
    fetchReviewedPrs: ({ login, since, maxPages = 3 }) =>
      searchAll(REVIEWED_QUERY, { q: `is:pr reviewed-by:@me -author:@me updated:>=${since}`, login }, maxPages),

    /** Weekly commit stats for a repo. GitHub answers 202 while it computes them, so this retries. */
    async fetchContributorStats({ repo, retries = 3 }) {
      let attempts = 0;
      for (let attempt = 0; attempt <= retries; attempt += 1) {
        attempts += 1;
        const { status, body } = await rest(`/repos/${repo}/stats/contributors`);
        if (status === 200 && Array.isArray(body)) return { status: 'ok', contributors: body, attempts };
        if (status === 204) return { status: 'ok', contributors: [], attempts };
        if (status !== 202) return { status: 'unavailable', code: status, attempts };
        if (attempt < retries) await sleep(2000 * 2 ** attempt);
      }
      return { status: 'computing', attempts };
    },

    /** Your commits since a date, from commit search, for the activity heatmap. */
    async fetchCommitDates({ login, since, maxPages = 3 }) {
      const dates = [];
      let total = 0;
      let pages = 0;
      for (let page = 1; page <= maxPages; page += 1) {
        const q = encodeURIComponent(`author:${login} committer-date:>=${since}`);
        // The cloak preview type makes older Enterprise Server versions accept commit search.
        const { status, body } = await rest(`/search/commits?q=${q}&per_page=100&page=${page}`, 'application/vnd.github.cloak-preview+json');
        pages += 1;
        if (status !== 200 || !body) return { dates, total, pages, truncated: false, unavailable: status !== 200 };
        total = body.total_count || 0;
        for (const item of body.items || []) {
          const d = item.commit?.author?.date || item.commit?.committer?.date;
          if (d) dates.push(d);
        }
        if (dates.length >= total || !(body.items || []).length) break;
      }
      return { dates, total, pages, truncated: dates.length < total };
    },

    /** Open PRs that wait on your review, oldest request first. */
    async fetchReviewLoad({ login }) {
      const data = await graphql(REVIEW_LOAD_QUERY, { q: 'is:pr is:open review-requested:@me archived:false' });
      const me = String(login).toLowerCase();
      const items = (data.search?.nodes || []).filter((n) => n?.id).map((n) => {
        const times = requestTimes(n);
        const mine = Object.entries(times).find(([who]) => who.toLowerCase() === me)?.[1];
        const team = Object.values(times).sort().pop();
        const people = {};
        if (n.author?.login && n.author.name) people[n.author.login] = n.author.name;
        return {
          id: n.id, number: n.number, title: n.title, url: n.url, isDraft: !!n.isDraft,
          repo: n.repository?.nameWithOwner || '', author: n.author?.login || 'ghost', people,
          since: mine || team || n.createdAt, viaTeam: !mine && !!team
        };
      });
      items.sort((a, b) => a.since.localeCompare(b.since));
      return { total: data.search?.issueCount || items.length, items };
    }
  };
})(window);
