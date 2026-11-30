'use strict';

// Branches view: your branches on GitHub, grouped by repository or by name, with their commits,
// and a way to prune many at once across repositories. Pruned branches can be restored for 30
// days. Uses el(), icon(), ago(), toast(), copyText(), and current from renderer.js.

(() => {
  const Core = window.BranchesCore;
  const $ = (id) => document.getElementById(id);
  /** A list newer than this shows without reloading. */
  const FRESH_MS = 10 * 60 * 1000;
  const PREFS_KEY = 'mergewatch.branches';

  let data = null; // { host, viewer, viewerName, skipped, repos, loadedAt, done }
  let loading = false;
  let comparing = false;
  let progress = '';
  let error = null;
  let pruned = [];
  let lastBatch = null; // { kind: 'pruned' | 'restored', items }

  const selected = new Map(); // key -> branch
  const expanded = new Set(); // keys with commits shown
  const commits = new Map(); // key -> { loading, error, result }
  const collapsed = new Set(); // group keys
  let order = []; // visible prunable keys, in the order shown
  let lastClicked = null;

  const prefs = (() => {
    try { return { group: 'repo', scope: 'mine', ...JSON.parse(localStorage.getItem(PREFS_KEY) || '{}') }; }
    catch { return { group: 'repo', scope: 'mine' }; }
  })();
  let filter = 'all';
  let query = '';

  function savePrefs() {
    try { localStorage.setItem(PREFS_KEY, JSON.stringify({ group: prefs.group, scope: prefs.scope })); } catch { /* Not saved. */ }
  }

  const message = (e) => String(e?.message || e);
  const plural = (n, word, many = `${word}s`) => `${n.toLocaleString()} ${n === 1 ? word : many}`;
  const host = () => String(current?.settings?.host || 'github.com');
  const enc = (name) => name.split('/').map(encodeURIComponent).join('/');
  const repoOf = (b) => data?.repos.find((r) => r.repo === b.repo);
  /** A repository's name without its owner, when every repository has the same owner. */
  function repoLabel(full) {
    const owners = new Set((data?.repos || []).map((r) => r.repo.split('/')[0]));
    return owners.size === 1 && full.startsWith(`${[...owners][0]}/`) ? full.slice(full.indexOf('/') + 1) : full;
  }
  /** Commits shown before Show all. */
  const COMMITS_SHOWN = 10;
  const prunable = (b) => !Core.blockedReason(b, repoOf(b));
  const open = (url) => window.api.openPr(url);

  // ---------- Data ----------

  function allBranches() {
    return (data?.repos || []).flatMap((r) => r.branches);
  }

  /** Branches in scope and matching the search, before the status filter. */
  function scoped() {
    return allBranches().filter((b) => !b.isDefault && (prefs.scope === 'all' || b.mine) && Core.matches(b, query));
  }

  function visible() {
    const now = Date.now();
    const test = Core.FILTERS[filter] || Core.FILTERS.all;
    return scoped().filter((b) => test(b, now));
  }

  /** Points selections and open commit lists at the branches of a new list, by key. */
  function remap() {
    const byKey = new Map(allBranches().map((b) => [Core.keyOf(b), b]));
    for (const k of [...selected.keys()]) {
      const b = byKey.get(k);
      if (b && b.oid === selected.get(k).oid && prunable(b)) selected.set(k, b);
      else selected.delete(k);
    }
    for (const k of [...expanded]) if (!byKey.has(k)) expanded.delete(k);
  }

  function setProgress(text) {
    progress = text;
    const s = $('br-status');
    if (s) s.textContent = text || (data?.loadedAt ? `Loaded ${ago(new Date(data.loadedAt).toISOString())}` : '');
    $('br-refresh').classList.toggle('spinning', loading || comparing);
    $('br-refresh').disabled = loading;
  }

  let frame = 0;
  function scheduleRender() {
    if (frame) return;
    frame = requestAnimationFrame(() => { frame = 0; render(); });
  }

  /** Compares branches that need it. Each request covers branches from several repositories. */
  async function compareRepos(repos, test) {
    const jobs = repos.map((r) => ({ repo: r, branches: r.branches.filter((b) => !b.isDefault && b.ahead == null && test(b)) })).filter((j) => j.branches.length);
    if (!jobs.length) return;
    try { await Core.compareMany(jobs); } catch (e) { for (const j of jobs) j.repo.compareError = message(e); }
    scheduleRender();
  }

  /** Loads the branches of a few repositories, in one request when none has over 100. */
  async function loadBatch(repos, viewer, viewerName) {
    let results;
    try { results = await Core.loadBranchesMany(repos); } catch (e) { results = repos.map(() => ({ error: message(e) })); }
    repos.forEach((repo, i) => {
      const r = results[i];
      if (r.error) {
        repo.error = r.error;
      } else {
        Object.assign(repo, r, { error: null });
        for (const b of repo.branches) b.mine = Core.isMine(b, viewer, viewerName);
      }
      repo.loaded = true;
    });
  }

  const inScope = (b) => prefs.scope === 'all' || b.mine;

  async function load() {
    if (loading) return;
    loading = true;
    error = null;
    commits.clear();
    setProgress('Finding your repositories…');
    render();
    try {
      const base = await Core.loadRepos();
      const next = { ...base, host: host(), loadedAt: null, done: 0 };
      const keep = data && data.host === next.host ? data : null;
      data = next;
      if (keep) {
        // Keeps the old branches on screen until each repository loads again.
        for (const r of next.repos) {
          const old = keep.repos.find((o) => o.repo === r.repo);
          if (old) Object.assign(r, { branches: old.branches, total: old.total, loaded: true, stale: true });
        }
      }
      setProgress(`Loading branches · 0 of ${next.repos.length} repositories`);
      render();
      await Core.pool(Core.chunks(next.repos, Core.REPOS_PER_QUERY), async (batch) => {
        await loadBatch(batch, next.viewer, next.viewerName);
        for (const repo of batch) repo.stale = false;
        next.done += batch.length;
        if (data === next) setProgress(`Loading branches · ${next.done} of ${next.repos.length} repositories`);
        remap();
        scheduleRender();
        await compareRepos(batch, inScope);
      });
      next.loadedAt = Date.now();
    } catch (e) {
      error = message(e);
    } finally {
      loading = false;
      remap();
      setProgress('');
      render();
    }
  }

  /** Loads some repositories again, after a restore. */
  async function reloadRepos(names) {
    if (!data) return;
    const repos = data.repos.filter((r) => names.includes(r.repo));
    await Core.pool(Core.chunks(repos, Core.REPOS_PER_QUERY), (batch) => loadBatch(batch, data.viewer, data.viewerName));
    await compareRepos(repos, inScope);
    remap();
    render();
  }

  async function loadPruned() {
    try { pruned = await window.__TAURI__.core.invoke('pruned_branches'); } catch { pruned = []; }
    renderPruned();
  }

  // ---------- Pieces ----------

  const STATUS = {
    merged: { cls: 'approved', text: 'Merged' },
    open: { cls: 'turn', text: 'Open PR' },
    closed: { cls: 'stale', text: 'PR closed' },
    unmerged: { cls: 'stale', text: 'Not merged' },
    unknown: { cls: '', text: 'Checking…' }
  };

  function statusTitle(b, base) {
    const s = Core.statusOf(b);
    const pr = Core.mainPr(b);
    if (s === 'merged') return b.ahead === 0 ? `Every commit is in ${base}.` : `Pull request #${pr?.number} merged with this branch's latest commit.`;
    if (s === 'open') return `Pull request #${pr.number} is open. Pruning the branch closes it.`;
    const notIn = b.ahead == null ? `It has commits that aren't in ${base}` : `${plural(b.ahead, 'commit')} ${b.ahead === 1 ? 'isn\'t' : 'aren\'t'} in ${base}`;
    if (s === 'closed') return `Pull request #${pr?.number} closed without merging. ${notIn}.`;
    if (s === 'unmerged') return `${notIn}, and there's no pull request.`;
    return 'Comparing with the default branch…';
  }

  function statusLabel(b, base) {
    const s = Core.statusOf(b);
    const pr = Core.mainPr(b);
    const st = STATUS[s] || STATUS.unknown;
    const text = s === 'open' && pr ? `${pr.isDraft ? 'Draft PR' : 'Open PR'} #${pr.number}` : st.text;
    return el('span', { class: `label ${st.cls} br-status`, text, title: statusTitle(b, base) });
  }

  function aheadBehind(b, base) {
    if (b.ahead == null) return null;
    const parts = [];
    if (b.ahead) parts.push(el('span', { class: 'br-ab', title: `${plural(b.ahead, 'commit')} not in ${base}` }, [icon('up'), document.createTextNode(String(b.ahead))]));
    if (b.behind) parts.push(el('span', { class: 'br-ab muted', title: `${plural(b.behind, 'commit')} in ${base} that this branch doesn't have` }, [icon('down'), document.createTextNode(String(b.behind))]));
    return parts.length ? el('span', { class: 'br-abs' }, parts) : null;
  }

  function checkbox(b) {
    const key = Core.keyOf(b);
    const reason = Core.blockedReason(b, repoOf(b));
    const box = el('input', {
      type: 'checkbox', class: 'br-check', 'data-key': key, 'data-fk': `check:${key}`,
      'aria-label': `Select ${b.name} in ${b.repo}`,
      title: reason || 'Select to prune. Shift-click selects a range.',
      disabled: reason ? '' : null
    });
    box.checked = selected.has(key);
    box.addEventListener('click', (e) => toggle(b, box.checked, e.shiftKey));
    return box;
  }

  /** A row for one branch. In a feature group, the row names the repository instead. */
  function row(b, { showRepo, showName, counts }) {
    const key = Core.keyOf(b);
    const repo = repoOf(b);
    const base = repo?.defaultBranch || 'the default branch';
    const isOpen = expanded.has(key);
    const pr = Core.mainPr(b);
    const reason = Core.blockedReason(b, repo);
    const shared = counts?.get(b.name) || 0;

    const title = el('div', { class: 'br-title' }, [
      showName ? el('span', { class: 'br-name', text: b.name, title: b.name }) : null,
      showRepo ? el('span', { class: showName ? 'br-repo' : 'br-name br-repo-main', text: repoLabel(b.repo), title: b.repo }) : null,
      statusLabel(b, base),
      shared > 1 && prefs.group === 'repo'
        ? el('button', {
          type: 'button', class: 'label br-shared', text: `In ${shared} repos`,
          title: 'Branches with this name in other repositories. Select to see them together.',
          onclick: () => showFeature(b.name)
        })
        : null,
      reason && !b.isDefault ? el('span', { class: 'label', text: b.protectedBranch ? 'Protected' : 'Read only', title: reason }) : null
    ]);

    const sub = el('div', { class: 'br-sub' }, [
      pr ? el('button', { type: 'button', class: 'text-btn br-pr', text: `#${pr.number} ${pr.title}`, title: 'Open the pull request on GitHub', onclick: () => open(pr.url) }) : null,
      el('span', { class: 'br-headline', text: b.headline || 'No commit message', title: b.headline }),
      el('span', { class: 'br-who', text: [b.author?.login || b.author?.name, b.date ? ago(b.date) : ''].filter(Boolean).join(' · ') })
    ]);

    const toggleBtn = el('button', {
      type: 'button', class: 'icon-btn br-expand', 'aria-expanded': String(isOpen), 'data-fk': `expand:${key}`,
      'aria-label': `${isOpen ? 'Hide' : 'Show'} commits for ${b.name}`, title: isOpen ? 'Hide commits' : 'Show commits',
      onclick: () => toggleCommits(b)
    }, [icon('chevron')]);

    const li = el('li', {
      class: `br-row${selected.has(key) ? ' selected' : ''}${Core.isStale(b) ? ' is-stale' : ''}`, 'data-key': key
    }, [
      checkbox(b),
      toggleBtn,
      el('div', { class: 'br-main' }, [title, sub]),
      el('div', { class: 'br-side' }, [
        aheadBehind(b, base),
        el('span', { class: 'br-age', text: b.date ? short(b.date) : '', title: b.date ? new Date(b.date).toLocaleString() : '' })
      ]),
      el('div', { class: 'br-actions' }, [
        el('button', { type: 'button', class: 'icon-btn', title: 'Copy branch name', 'aria-label': `Copy ${b.name}`, onclick: () => copy(b.name) }, [icon('clipboard')]),
        el('button', { type: 'button', class: 'icon-btn', title: 'Open on GitHub', 'aria-label': `Open ${b.name} on GitHub`, onclick: () => repo && open(`${repo.url}/tree/${enc(b.name)}`) }, [icon('external')])
      ])
    ]);
    if (isOpen) li.append(commitsPanel(b));
    return li;
  }

  async function copy(text) {
    const ok = await copyText(text);
    toast(ok ? `Copied ${text}` : 'Could not copy.', ok ? 'ok' : 'error');
  }

  function commitItem(c, repo) {
    return el('li', { class: 'br-commit' }, [
      el('button', { type: 'button', class: 'br-sha', text: c.short, title: 'Open the commit on GitHub', onclick: () => open(c.url) }),
      el('span', { class: 'br-commit-msg', text: c.headline, title: c.headline }),
      el('span', { class: 'br-commit-meta', text: [c.author, c.date ? ago(c.date) : ''].filter(Boolean).join(' · ') })
    ]);
  }

  function commitsPanel(b) {
    const key = Core.keyOf(b);
    const repo = repoOf(b);
    const entry = commits.get(key);
    const panel = el('div', { class: 'br-commits', 'data-for': key });
    if (!entry || entry.loading) {
      panel.append(el('p', { class: 'muted-note', text: 'Loading commits…' }));
      return panel;
    }
    if (entry.error) {
      panel.append(el('p', { class: 'br-error', text: `Could not load commits: ${entry.error}` }),
        el('button', { type: 'button', class: 'text-btn', text: 'Try again', onclick: () => { commits.delete(key); fetchCommits(b); } }));
      return panel;
    }
    const r = entry.result;
    const base = r.base || repo?.defaultBranch || 'the default branch';
    const compareUrl = repo ? `${repo.url}/compare/${enc(base)}...${enc(b.name)}` : null;
    if (r.ahead > 0) {
      const head = [`${plural(r.ahead, 'commit')} not in ${base}`];
      if (r.behind) head.push(`${plural(r.behind, 'commit')} behind`);
      panel.append(el('div', { class: 'br-commits-head' }, [
        el('span', { text: head.join(' · ') }),
        compareUrl ? el('button', { type: 'button', class: 'text-btn', text: 'Compare on GitHub', onclick: () => open(compareUrl) }) : null
      ]));
      const list = entry.all ? r.commits : r.commits.slice(0, COMMITS_SHOWN);
      panel.append(el('ol', { class: 'br-commit-list' }, list.map((c) => commitItem(c, repo))));
      if (list.length < r.commits.length) {
        panel.append(el('button', {
          type: 'button', class: 'text-btn br-more', text: `Show all ${r.commits.length}`, 'data-fk': `more:${key}`,
          onclick: () => { entry.all = true; redrawRow(b); }
        }));
      } else if (r.total > r.commits.length) {
        panel.append(el('p', { class: 'muted-note', text: `Showing the latest ${r.commits.length} of ${r.total.toLocaleString()}. Compare on GitHub to see the rest.` }));
      }
    } else {
      panel.append(el('div', { class: 'br-commits-head' }, [
        el('span', { text: `Every commit is in ${base}${r.behind ? `, which has ${plural(r.behind, 'newer commit')}` : ''}. Latest commits on this branch:` })
      ]));
      panel.append(el('ol', { class: 'br-commit-list' }, r.latest.map((c) => commitItem(c, repo))));
    }
    return panel;
  }

  async function fetchCommits(b) {
    const key = Core.keyOf(b);
    if (commits.get(key)?.result || commits.get(key)?.loading) return;
    commits.set(key, { loading: true });
    redrawRow(b);
    try {
      const result = await Core.loadCommits(b);
      commits.set(key, { result });
      // The commit list is fresher than the comparison from the list.
      if (result.ahead != null) { b.ahead = result.ahead; b.behind = result.behind; }
    } catch (e) {
      commits.set(key, { error: message(e) });
    }
    redrawRow(b);
  }

  function toggleCommits(b) {
    const key = Core.keyOf(b);
    if (expanded.has(key)) expanded.delete(key);
    else { expanded.add(key); fetchCommits(b); }
    redrawRow(b);
  }

  /** Draws one row again in place, keeping the focus. */
  function redrawRow(b) {
    const key = Core.keyOf(b);
    const old = document.querySelector(`#br-list .br-row[data-key="${CSS.escape(key)}"]`);
    if (!old) return;
    const focusKey = document.activeElement?.dataset?.fk;
    const next = row(b, rowContext(old));
    old.replaceWith(next);
    if (focusKey) next.querySelector(`[data-fk="${CSS.escape(focusKey)}"]`)?.focus();
  }

  function rowContext(node) {
    return { showRepo: node.closest('[data-feature]') !== null || node.closest('.br-singles') !== null, showName: node.closest('[data-feature]') === null, counts: Core.nameCounts(scoped()) };
  }

  function summaryText(list) {
    const t = Core.tally(list);
    const parts = [plural(t.total, 'branch', 'branches')];
    if (t.merged) parts.push(`${t.merged} merged`);
    if (t.unmerged) parts.push(`${t.unmerged} not merged`);
    if (t.open) parts.push(`${t.open} open PR${t.open === 1 ? '' : 's'}`);
    return parts.join(' · ');
  }

  function groupCheckbox(list, label) {
    const box = el('input', { type: 'checkbox', class: 'br-check br-group-check', 'aria-label': label, 'data-group-keys': '' });
    box._branches = list.filter(prunable);
    box.disabled = !box._branches.length;
    box.title = box.disabled ? 'Nothing here can be pruned.' : 'Select every branch shown here';
    box.addEventListener('click', () => {
      const all = box._branches.every((b) => selected.has(Core.keyOf(b)));
      for (const b of box._branches) setSelected(b, !all);
      syncSelection();
    });
    return box;
  }

  function collapseButton(key, label) {
    const isCollapsed = collapsed.has(key);
    return el('button', {
      type: 'button', class: 'icon-btn br-collapse', 'aria-expanded': String(!isCollapsed), 'data-fk': `collapse:${key}`,
      'aria-label': `${isCollapsed ? 'Expand' : 'Collapse'} ${label}`, title: isCollapsed ? 'Expand' : 'Collapse',
      onclick: () => { if (collapsed.has(key)) collapsed.delete(key); else collapsed.add(key); render(); }
    }, [icon('chevron')]);
  }

  // ---------- Groups ----------

  /** The narrowest a block gets before the grid drops a column. */
  const BLOCK_MIN = 440;
  const BLOCK_GAP = 12;
  let columnCount = 0;

  function columnsFor(blocks) {
    const width = $('br-list').clientWidth || BLOCK_MIN;
    return Math.max(1, Math.min(blocks, Math.floor((width + BLOCK_GAP) / (BLOCK_MIN + BLOCK_GAP))));
  }

  /**
   * Lays blocks out in columns, each going to the shortest column so far. Sizes come from
   * row counts, not from the page, so a block stays put when you open its commits or
   * collapse it.
   */
  function masonry(blocks, sizes) {
    const n = columnsFor(blocks.length);
    columnCount = n;
    const cols = Array.from({ length: n }, () => el('div', { class: 'br-col' }));
    const heights = new Array(n).fill(0);
    blocks.forEach((block, i) => {
      const c = heights.indexOf(Math.min(...heights));
      cols[c].append(block);
      heights[c] += sizes[i] + 2;
    });
    return el('div', { class: 'br-blocks' }, cols);
  }

  function repoGroups(list, counts) {
    const byRepo = new Map();
    for (const b of list) {
      if (!byRepo.has(b.repo)) byRepo.set(b.repo, []);
      byRepo.get(b.repo).push(b);
    }
    const latest = (bs) => bs.reduce((m, b) => (b.date && b.date > m ? b.date : m), '');
    const repos = [...byRepo.entries()].sort((a, b) => latest(b[1]).localeCompare(latest(a[1])));
    const blocks = repos.map(([name, bs]) => {
      const repo = data.repos.find((r) => r.repo === name);
      const gkey = `repo:${name}`;
      const isCollapsed = collapsed.has(gkey);
      bs.sort((a, b) => String(b.date || '').localeCompare(String(a.date || '')));
      if (!isCollapsed) order.push(...bs.filter(prunable).map(Core.keyOf));
      return el('section', { class: 'panel br-group', 'data-repo': name }, [
        el('header', { class: 'br-group-head' }, [
          groupCheckbox(bs, `Select every branch shown in ${name}`),
          collapseButton(gkey, name),
          el('button', { type: 'button', class: 'br-group-name', text: repoLabel(name), title: `Open ${name} on GitHub`, onclick: () => repo && open(repo.url) }),
          repo?.defaultBranch ? el('span', { class: 'br-default', title: 'Default branch' }, [icon('branch'), document.createTextNode(repo.defaultBranch)]) : null,
          el('span', { class: 'spacer' }),
          el('span', { class: 'br-group-sum', text: summaryText(bs) }),
          repo?.truncated ? el('span', { class: 'label stale', text: `First ${repo.branches.length} of ${repo.total}`, title: 'Only the newest branches were read.' }) : null,
          repo?.stale ? el('span', { class: 'muted-note', text: 'Updating…' }) : null
        ]),
        isCollapsed ? null : el('ul', { class: 'br-rows' }, bs.map((b) => row(b, { showName: true, counts })))
      ]);
    });
    return masonry(blocks, repos.map(([, bs]) => bs.length));
  }

  function featureTally(bs) {
    const t = Core.tally(bs);
    if (t.merged === t.total) return { text: 'All merged', cls: 'approved' };
    if (t.open) return { text: `${t.open} open PR${t.open === 1 ? '' : 's'}`, cls: 'turn' };
    if (t.unmerged) return { text: `${t.unmerged} not merged`, cls: 'stale' };
    return { text: 'Checking…', cls: '' };
  }

  function featureGroups(list) {
    const { features, singles } = Core.groupByName(list);
    const out = [];
    if (features.length) {
      out.push(el('h3', { class: 'br-section', text: `Shared across repositories · ${features.length}` }));
      out.push(el('p', { class: 'br-section-note', text: 'Branches with the same name in several repositories, which usually make up one feature.' }));
      const blocks = [];
      for (const f of features) {
        const gkey = `feature:${f.name}`;
        const isCollapsed = collapsed.has(gkey);
        const st = featureTally(f.branches);
        if (!isCollapsed) order.push(...f.branches.filter(prunable).map(Core.keyOf));
        blocks.push(el('section', { class: 'panel br-group br-feature', 'data-feature': f.name }, [
          el('header', { class: 'br-group-head' }, [
            groupCheckbox(f.branches, `Select ${f.name} in every repository`),
            collapseButton(gkey, f.name),
            el('span', { class: 'br-feature-name', title: f.name }, [icon('branch'), document.createTextNode(f.name)]),
            el('span', { class: 'br-feature-count', text: `${f.branches.length} repositories` }),
            el('span', { class: `label ${st.cls}`, text: st.text }),
            el('span', { class: 'spacer' }),
            el('span', { class: 'br-group-sum', text: f.latest ? `Latest commit ${ago(f.latest)}` : '' })
          ]),
          isCollapsed ? null : el('ul', { class: 'br-rows' }, f.branches.map((b) => row(b, { showRepo: true, showName: false })))
        ]));
      }
      out.push(masonry(blocks, features.map((f) => f.branches.length)));
    }
    if (singles.length) {
      out.push(el('h3', { class: 'br-section', text: `In one repository · ${singles.length}` }));
      order.push(...singles.filter(prunable).map(Core.keyOf));
      out.push(el('section', { class: 'panel br-group br-singles' }, [
        el('ul', { class: 'br-rows' }, singles.map((b) => row(b, { showRepo: true, showName: true })))
      ]));
    }
    return out;
  }

  /** Switches to the Features grouping and shows a feature. */
  function showFeature(name) {
    prefs.group = 'feature';
    savePrefs();
    collapsed.delete(`feature:${name}`);
    for (const r of document.querySelectorAll('input[name="br-group"]')) r.checked = r.value === 'feature';
    if (!visible().some((b) => b.name === name)) { filter = 'all'; }
    render();
    const node = document.querySelector(`#br-list [data-feature="${CSS.escape(name)}"]`);
    if (node) {
      node.scrollIntoView({ block: 'start', behavior: 'smooth' });
      node.classList.remove('flash');
      void node.offsetWidth;
      node.classList.add('flash');
    }
  }

  // ---------- Rendering ----------

  function renderFilters(list) {
    const now = Date.now();
    const tabs = [
      ['all', 'All', 'Every branch shown'],
      ['merged', 'Merged', 'Every commit is in the default branch, or the pull request merged. Safe to prune.'],
      ['unmerged', 'Not merged', 'Has commits that aren\'t in the default branch'],
      ['open', 'Open PR', 'Has an open pull request. Pruning closes it.'],
      ['stale', 'Stale', `No commits in ${Core.STALE_DAYS} days`]
    ];
    $('br-filters').replaceChildren(...tabs.map(([key, label, title]) => {
      const n = list.filter((b) => Core.FILTERS[key](b, now)).length;
      return el('button', {
        class: 'tab', type: 'button', role: 'tab', 'aria-selected': String(filter === key), title,
        onclick: () => { filter = key; render(); }
      }, [document.createTextNode(label), el('span', { class: 'count', text: String(n) })]);
    }));
  }

  function empty(title, text, action) {
    return el('div', { class: 'empty' }, [el('strong', { text: title }), el('span', { text }), action || null]);
  }

  function skeleton() {
    return el('section', { class: 'panel br-group br-skeleton', 'aria-hidden': 'true' },
      Array.from({ length: 6 }, () => el('div', { class: 'br-skel-row' }, [el('span'), el('span')])));
  }

  function render() {
    const view = $('view-branches');
    if (!view || view.hidden) return;
    const focusKey = document.activeElement?.dataset?.fk;
    const list = $('br-list');
    const inScope = scoped();
    renderFilters(inScope);
    const shown = visible();
    order = [];

    $('br-error').hidden = !error;
    $('br-error-text').textContent = error ? `Could not load branches: ${error}` : '';
    $('br-select-merged').disabled = !shown.some((b) => Core.statusOf(b) === 'merged' && prunable(b));

    const nodes = [];
    if (!data || (!data.repos.some((r) => r.loaded) && loading)) {
      nodes.push(masonry([skeleton(), skeleton(), skeleton()], [6, 6, 6]));
    } else if (!shown.length) {
      const anyMine = allBranches().some((b) => b.mine && !b.isDefault);
      if (loading) nodes.push(skeleton());
      else if (query || filter !== 'all') {
        nodes.push(empty('Nothing matches', 'Try another search or filter.',
          el('button', { type: 'button', class: 'btn', text: 'Show all', onclick: () => { query = ''; $('br-q').value = ''; filter = 'all'; render(); } })));
      } else if (prefs.scope === 'mine' && !anyMine) {
        nodes.push(empty('No branches of yours', 'A branch is yours when you made its latest commit or its pull request.',
          el('button', { type: 'button', class: 'btn', text: 'Show everyone\'s branches', onclick: () => setScope('all') })));
      } else if (!error) {
        nodes.push(empty('No branches', 'Only default branches here.'));
      }
    } else if (prefs.group === 'feature') {
      nodes.push(...featureGroups(shown));
    } else {
      nodes.push(repoGroups(shown, Core.nameCounts(inScope)));
    }
    if (data && !loading) {
      const failed = data.repos.filter((r) => r.error);
      const note = [`Looked at ${plural(data.repos.length, 'repository', 'repositories')} you pushed to or belong to.`];
      if (data.skipped) note.push(`${plural(data.skipped, 'older repository', 'older repositories')} not shown.`);
      if (failed.length) note.push(`Could not read ${failed.map((r) => r.repo).join(', ')}.`);
      nodes.push(el('p', { class: 'br-foot muted-note', text: note.join(' ') }));
    }
    list.replaceChildren(...nodes);
    if (focusKey) list.querySelector(`[data-fk="${CSS.escape(focusKey)}"]`)?.focus();
    syncSelection();
    setProgress(progress);
  }

  function renderPruned() {
    const box = $('br-pruned');
    if (!box) return;
    box.hidden = !pruned.length;
    $('br-pruned-count').textContent = String(pruned.length);
    $('br-restore-all').textContent = pruned.length > 1 ? `Restore all ${pruned.length}` : 'Restore';
    $('br-pruned-list').replaceChildren(...pruned.map((p) => el('li', { class: 'br-pruned-row' }, [
      el('span', { class: 'br-name', text: p.name, title: p.name }),
      el('span', { class: 'br-repo', text: repoLabel(p.repo), title: p.repo }),
      el('span', { class: 'br-who', text: `Pruned ${ago(p.prunedAt)}` }),
      el('span', { class: 'spacer' }),
      el('button', { type: 'button', class: 'btn', text: 'Restore', onclick: (e) => restore([p], e.currentTarget) }),
      el('button', {
        type: 'button', class: 'icon-btn', title: 'Forget', 'aria-label': `Forget ${p.name}`,
        onclick: async () => { pruned = await window.__TAURI__.core.invoke('forget_pruned', { items: [ref(p)] }); renderPruned(); }
      }, [icon('x')])
    ])));
  }

  // ---------- Selection ----------

  function setSelected(b, on) {
    const key = Core.keyOf(b);
    if (on && prunable(b)) selected.set(key, b);
    else selected.delete(key);
  }

  function toggle(b, on, shift) {
    const key = Core.keyOf(b);
    if (shift && lastClicked) {
      const byKey = new Map(visible().map((x) => [Core.keyOf(x), x]));
      for (const k of Core.range(order, lastClicked, key)) if (byKey.has(k)) setSelected(byKey.get(k), on);
    } else {
      setSelected(b, on);
    }
    lastClicked = key;
    syncSelection();
  }

  /** Updates checkboxes, group checkboxes, and the selection bar without drawing again. */
  function syncSelection() {
    for (const box of document.querySelectorAll('#br-list .br-check[data-key]')) {
      box.checked = selected.has(box.dataset.key);
      box.closest('.br-row')?.classList.toggle('selected', box.checked);
    }
    for (const box of document.querySelectorAll('#br-list .br-group-check')) {
      const n = box._branches.filter((b) => selected.has(Core.keyOf(b))).length;
      box.checked = n > 0 && n === box._branches.length;
      box.indeterminate = n > 0 && n < box._branches.length;
    }
    const n = selected.size;
    const bar = $('br-bar');
    bar.hidden = n === 0;
    if (!n) return;
    const repos = new Set([...selected.values()].map((b) => b.repo));
    const shownKeys = new Set(visible().map(Core.keyOf));
    const hidden = [...selected.keys()].filter((k) => !shownKeys.has(k)).length;
    $('br-bar-text').textContent = `${plural(n, 'branch', 'branches')} selected in ${plural(repos.size, 'repository', 'repositories')}${hidden ? ` · ${hidden} hidden by filters` : ''}`;
    $('br-prune').textContent = `Prune ${plural(n, 'branch', 'branches')}`;
  }

  function selectMerged() {
    for (const b of visible()) if (Core.statusOf(b) === 'merged' && prunable(b)) setSelected(b, true);
    syncSelection();
  }

  function clearSelection() {
    selected.clear();
    lastClicked = null;
    syncSelection();
  }

  // ---------- Prune and restore ----------

  const ref = (b) => ({ repo: b.repo, name: b.name, oid: b.oid });

  function openPrune() {
    const items = [...selected.values()];
    if (!items.length) return;
    const { open: openPrs, unmerged } = Core.risks(items);
    $('prune-title').textContent = `Prune ${plural(items.length, 'branch', 'branches')}?`;
    const warn = [];
    if (openPrs.length) warn.push(el('p', { class: 'br-warn', text: `${plural(openPrs.length, 'branch has', 'branches have')} an open pull request. Pruning a branch closes its pull request.` }));
    if (unmerged.length) warn.push(el('p', { class: 'br-warn', text: `${plural(unmerged.length, 'branch has', 'branches have')} commits that aren't in the default branch.` }));
    $('prune-warnings').replaceChildren(...warn);
    const byRepo = new Map();
    for (const b of items) {
      if (!byRepo.has(b.repo)) byRepo.set(b.repo, []);
      byRepo.get(b.repo).push(b);
    }
    // Branches with an open pull request or unmerged commits come first, so they're seen.
    const risky = new Set([...openPrs, ...unmerged].map(Core.keyOf));
    const riskOf = (bs) => (bs.some((b) => risky.has(Core.keyOf(b))) ? 0 : 1);
    const groups = [...byRepo.entries()].sort((a, b) => riskOf(a[1]) - riskOf(b[1]) || a[0].localeCompare(b[0]));
    $('prune-list').replaceChildren(...groups.map(([repo, bs]) => el('li', {}, [
      el('span', { class: 'prune-repo', text: repoLabel(repo), title: repo }),
      el('ul', {}, bs.sort((a, b) => riskOf([a]) - riskOf([b]) || a.name.localeCompare(b.name)).map((b) => el('li', { class: 'prune-item', 'data-key': Core.keyOf(b) }, [
        el('span', { class: 'br-name', text: b.name, title: b.name }),
        statusLabel(b, repoOf(b)?.defaultBranch || 'the default branch'),
        el('span', { class: 'prune-result' })
      ])))
    ])));
    $('prune-status').textContent = '';
    $('prune-status').className = 'test-result';
    $('prune-submit').hidden = false;
    $('prune-submit').disabled = false;
    $('prune-submit').textContent = `Prune ${plural(items.length, 'branch', 'branches')}`;
    $('prune-cancel').textContent = 'Cancel';
    $('prune-dialog').showModal();
    $('prune-cancel').focus();
  }

  async function runPrune() {
    const items = [...selected.values()];
    const submit = $('prune-submit');
    submit.disabled = true;
    submit.textContent = 'Pruning…';
    $('prune-status').textContent = '';
    let res;
    try {
      res = await window.__TAURI__.core.invoke('prune_branches', { items: items.map(ref) });
    } catch (e) {
      $('prune-status').textContent = message(e);
      $('prune-status').className = 'test-result fail';
      submit.disabled = false;
      submit.textContent = `Prune ${plural(items.length, 'branch', 'branches')}`;
      return;
    }
    pruned = res.pruned || [];
    renderPruned();
    const okKeys = new Set(res.results.filter((r) => r.ok).map((r) => Core.keyOf(r)));
    const done = items.filter((b) => okKeys.has(Core.keyOf(b)));
    for (const r of data?.repos || []) r.branches = r.branches.filter((b) => !okKeys.has(Core.keyOf(b)));
    for (const k of okKeys) { selected.delete(k); expanded.delete(k); }
    const failed = res.results.filter((r) => !r.ok);
    if (done.length) showNotice('pruned', done.map(ref));
    render();
    if (!failed.length) {
      $('prune-dialog').close();
      return;
    }
    // Shows what failed, and why, in the dialog.
    for (const r of res.results) {
      const li = $('prune-list').querySelector(`.prune-item[data-key="${CSS.escape(Core.keyOf(r))}"]`);
      const out = li?.querySelector('.prune-result');
      if (!out) continue;
      out.textContent = r.ok ? 'Pruned' : r.error;
      out.className = `prune-result ${r.ok ? 'ok' : 'fail'}`;
    }
    $('prune-list').querySelector('.prune-result.fail')?.closest('.prune-item')?.scrollIntoView({ block: 'center' });
    $('prune-status').textContent = `Pruned ${done.length} of ${items.length}. ${plural(failed.length, 'branch', 'branches')} could not be pruned.`;
    $('prune-status').className = 'test-result fail';
    submit.hidden = true;
    $('prune-cancel').textContent = 'Close';
  }

  async function restore(items, button) {
    if (button) button.disabled = true;
    let res;
    try {
      res = await window.__TAURI__.core.invoke('restore_branches', { items: items.map(ref) });
    } catch (e) {
      toast(`Could not restore: ${message(e)}`, 'error');
      if (button) button.disabled = false;
      return;
    }
    pruned = res.pruned || [];
    renderPruned();
    const ok = res.results.filter((r) => r.ok);
    const failed = res.results.filter((r) => !r.ok);
    if (failed.length) toast(`Could not restore ${failed[0].name}: ${failed[0].error}`, 'error');
    else toast(`Restored ${plural(ok.length, 'branch', 'branches')}.`);
    if (ok.length) {
      showNotice('restored', ok);
      await reloadRepos([...new Set(ok.map((r) => r.repo))]);
    } else if (button) {
      button.disabled = false;
    }
  }

  function showNotice(kind, items) {
    lastBatch = { kind, items };
    const n = $('br-notice');
    const text = kind === 'pruned' ? `Pruned ${plural(items.length, 'branch', 'branches')}.` : `Restored ${plural(items.length, 'branch', 'branches')}.`;
    n.replaceChildren(...[
      icon(kind === 'pruned' ? 'check' : 'refresh'),
      el('span', { text }),
      kind === 'pruned' ? el('button', { type: 'button', class: 'text-btn', text: 'Undo', onclick: (e) => { const b = lastBatch; hideNotice(); if (b?.kind === 'pruned') restore(b.items, e.currentTarget); } }) : null,
      el('span', { class: 'spacer' }),
      el('button', { type: 'button', class: 'icon-btn', title: 'Dismiss', 'aria-label': 'Dismiss', onclick: hideNotice }, [icon('x')])
    ].filter(Boolean));
    n.hidden = false;
  }

  function hideNotice() {
    lastBatch = null;
    $('br-notice').hidden = true;
  }

  // ---------- Controls ----------

  function setScope(scope) {
    prefs.scope = scope;
    savePrefs();
    for (const r of document.querySelectorAll('input[name="br-scope"]')) r.checked = r.value === scope;
    render();
    if (scope === 'all' && data && !comparing) {
      // Everyone's branches haven't been compared yet.
      comparing = true;
      setProgress('Comparing branches…');
      compareRepos(data.repos.filter((r) => r.loaded), () => true).finally(() => { comparing = false; setProgress(''); render(); });
    }
  }

  for (const r of document.querySelectorAll('input[name="br-group"]')) {
    r.checked = r.value === prefs.group;
    r.addEventListener('change', () => { prefs.group = r.value; savePrefs(); render(); });
  }
  for (const r of document.querySelectorAll('input[name="br-scope"]')) {
    r.checked = r.value === prefs.scope;
    r.addEventListener('change', () => setScope(r.value));
  }
  let searchTimer = 0;
  $('br-q').addEventListener('input', (e) => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => { query = e.target.value.trim(); render(); }, 120);
  });
  $('br-q').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { e.target.value = ''; query = ''; e.target.blur(); render(); }
  });
  $('br-refresh').append(icon('refresh'));
  $('br-refresh').addEventListener('click', () => load());
  $('br-select-merged').addEventListener('click', selectMerged);
  $('br-clear').addEventListener('click', clearSelection);
  $('br-prune').addEventListener('click', openPrune);
  $('br-restore-all').addEventListener('click', (e) => restore(pruned, e.currentTarget));
  $('prune-form').addEventListener('submit', (e) => { e.preventDefault(); runPrune(); });
  $('prune-cancel').addEventListener('click', () => $('prune-dialog').close());

  // Lays the blocks out again when the window gains or loses room for a column.
  new ResizeObserver(() => {
    const blocks = document.querySelectorAll('#br-list .br-blocks > .br-col > .br-group').length;
    if (blocks && columnsFor(blocks) !== columnCount) scheduleRender();
  }).observe($('br-list'));

  window.BranchesView = {
    show() {
      render();
      loadPruned();
      const fresh = data && data.host === host() && data.loadedAt && Date.now() - data.loadedAt < FRESH_MS;
      if (!fresh && !loading) load();
    },
    reload: () => load(),
    /** Esc clears the selection. Returns whether it did. */
    clearSelection() {
      if (!selected.size) return false;
      clearSelection();
      return true;
    }
  };
})();
