'use strict';

// Gives the window its window.api object, backed by Tauri commands and events. renderer.js and
// analytics-view.js use only this object to reach the app.
// Uses `current` from renderer.js when analytics load, after both scripts have run.

(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const subscribe = (event, callback) => {
    const done = listen(event, (e) => callback(e.payload));
    return () => done.then((unlisten) => unlisten());
  };

  const progressListeners = new Set();
  const reportProgress = (text) => progressListeners.forEach((f) => f(text));

  const state = () => (typeof current !== 'undefined' ? current : null);
  const normalizeHost = (h) => String(h || '').trim().replace(/^https?:\/\//i, '').replace(/\/+$/, '') || 'github.com';

  // ---------- Analytics ----------
  // Analytics change slowly and cost more requests than a check, so results are cached for
  // 6 hours. Reload ignores the cache, but never more than once a minute per range.
  const ANALYTICS_TTL_MS = 6 * 60 * 60 * 1000;
  const MIN_REFRESH_MS = 60 * 1000;
  const ALLOWED_DAYS = [30, 90, 365];
  let cache = null;
  const inFlight = new Map();

  async function getAnalytics(days, force, needs = {}) {
    const d = ALLOWED_DAYS.includes(Number(days)) ? Number(days) : 90;
    const s = state();
    const viewer = s?.data?.viewer;
    if (!viewer) return { error: 'Pull requests have not loaded yet. Try again in a moment.' };
    // Hidden blocks skip their data: per-repository statistics and commit search.
    const parts = { stats: needs.stats !== false, commitDays: needs.commitDays !== false };
    const key = `v3|${normalizeHost(s.settings.host)}|${viewer}|${d}`;

    if (!cache) cache = await invoke('analytics_cache_load');
    const cached = cache[key];
    const age = cached ? Date.now() - new Date(cached.generatedAt).getTime() : Infinity;
    // A cached result that skipped a part a block now needs doesn't count.
    const covers = cached && (!parts.stats || cached.loaded?.stats !== false) && (!parts.commitDays || cached.loaded?.commitDays !== false);
    if (covers && ((age < ANALYTICS_TTL_MS && !force) || age < MIN_REFRESH_MS)) return { ...cached, fromCache: true };

    const jobKey = `${key}|${parts.stats}|${parts.commitDays}`;
    if (inFlight.has(jobKey)) return inFlight.get(jobKey);
    const job = (async () => {
      try {
        const result = await window.AnalyticsCore.load({ viewer, days: d, parts, onProgress: reportProgress });
        cache[key] = result;
        await invoke('analytics_cache_save', { cache });
        return result;
      } catch (e) {
        const message = String(e?.message || e);
        return cached ? { ...cached, fromCache: true, error: message } : { error: message };
      } finally {
        inFlight.delete(jobKey);
      }
    })();
    inFlight.set(jobKey, job);
    return job;
  }

  // Reviews waiting on you change during the day, so they're cached for 5 minutes.
  const REVIEW_LOAD_TTL_MS = 5 * 60 * 1000;
  let reviewLoad = null;

  /**
   * Reviews waiting on you, from the PRs the app already checks, so the card sends no request.
   * Null when the check doesn't include review requests.
   */
  function reviewLoadFromState(s) {
    if (!s?.settings?.includeReviewRequests || !s.data?.lastUpdated) return null;
    const me = String(s.data.viewer).toLowerCase();
    const items = s.data.prs.filter((p) => p.relation === 'review-requested').map((p) => {
      const times = p.requestedAt || {};
      const mine = Object.entries(times).find(([who]) => who.toLowerCase() === me)?.[1];
      const team = Object.values(times).sort().pop();
      const name = s.people?.[p.author];
      return {
        id: p.id, number: p.number, title: p.title, url: p.url, isDraft: !!p.isDraft,
        repo: p.repo, author: p.author || 'ghost', people: name ? { [p.author]: name } : {},
        since: mine || team || p.createdAt, viaTeam: !mine && !!team
      };
    });
    items.sort((a, b) => a.since.localeCompare(b.since));
    return { total: items.length, items, at: s.data.lastUpdated };
  }

  async function getReviewLoad(force) {
    const s = state();
    const viewer = s?.data?.viewer;
    if (!viewer) return { error: 'Pull requests have not loaded yet. Try again in a moment.' };
    const local = reviewLoadFromState(s);
    if (local) return local;
    const key = `${normalizeHost(s.settings.host)}|${viewer}`;
    const fresh = reviewLoad?.key === key && Date.now() - reviewLoad.at < (force ? MIN_REFRESH_MS : REVIEW_LOAD_TTL_MS);
    if (fresh) return reviewLoad.result;
    try {
      const result = { ...(await window.GhAnalytics.fetchReviewLoad({ login: viewer })), at: new Date().toISOString() };
      reviewLoad = { key, at: Date.now(), result };
      return result;
    } catch (e) {
      const message = String(e?.message || e);
      return reviewLoad?.key === key ? { ...reviewLoad.result, error: message } : { error: message };
    }
  }

  window.api = {
    getState: () => invoke('get_state'),
    saveSettings: (input) => invoke('save_settings', { input }),
    testConnection: (input) => invoke('test_connection', { input }),
    pollNow: () => invoke('poll_now'),
    openPr: (url, prId) => invoke('open_pr', { url, prId: prId || null }),
    markRead: (prId) => invoke('mark_read', { prId }),
    snooze: (prId, mode) => invoke('snooze', { prId, mode }),
    clearActivity: () => invoke('clear_activity'),
    reRequestReview: (prId) => invoke('re_request_review', { prId }),
    setDraft: (prId, draft) => invoke('set_draft', { prId, draft }),
    saveLayout: (layout) => invoke('save_layout', { layout }),
    exportCsv: (csv, name) => invoke('export_csv', { csv, name }),
    updateBranch: (prId) => invoke('update_branch', { prId }),
    retarget: (prId, base) => invoke('retarget', { prId, base }),
    resolveThread: (prId, threadId) => invoke('resolve_thread', { prId, threadId }),
    rerunFailed: (prId, runId) => invoke('rerun_failed', { prId, runId }),
    setTheme: (theme) => invoke('set_theme', { theme }),
    submitReview: (prId, event, body) => invoke('submit_review', { prId, event, body: body || null }),
    mergePr: (prId, method) => invoke('merge_pr', { prId, method: method || null }),
    setAutoMerge: (prId, enable, method) => invoke('set_auto_merge', { prId, enable, method: method || null }),
    addReviewers: (prId, reviewers) => invoke('add_reviewers', { prId, reviewers }),
    suggestReviewers: (prId) => invoke('suggest_reviewers', { prId }),
    replyThread: (prId, threadId, body) => invoke('reply_thread', { prId, threadId, body }),
    checkDetails: (prId) => invoke('check_details', { prId }),
    standup: (since) => invoke('standup', { since }),
    muteRepo: (repo, muted) => invoke('mute_repo', { repo, muted }),
    saveViews: (views) => invoke('save_views', { views }),
    hideWindow: () => invoke('hide_window'),
    onSwitcher: (callback) => subscribe('switcher:open', (fromHotkey) => callback(!!fromHotkey)),
    getAnalytics,
    getReviewLoad,
    onAnalyticsProgress: (callback) => {
      progressListeners.add(callback);
      return () => progressListeners.delete(callback);
    },
    onFocusPr: (callback) => subscribe('pr:focus', (id) => callback(String(id))),
    onState: (callback) => subscribe('state', callback),
    onPolling: (callback) => subscribe('polling', callback)
  };
})();
