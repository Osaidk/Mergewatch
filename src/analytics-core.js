'use strict';

// Analytics: commits, PR throughput, reviews, and where you rank in each repo. They run in the
// window because they're needed only while it's open, so the code that runs in the tray stays
// small. compute() is pure and tested
// with Node; load() reads GitHub through GhAnalytics.

(function (root) {
  const BOT_PATTERNS = [/\[bot\]$/i, /^github-actions$/i, /-bot$/i, /^dependabot/i, /^renovate/i];
  const isBot = (login) => BOT_PATTERNS.some((re) => re.test(String(login || '')));
  const github = () => root.GhAnalytics;

  const DAY = 24 * 60 * 60 * 1000;
  const WEEK = 7 * DAY;
  const MAX_STATS_REPOS = 12;

  /** Start of the week (Sunday 00:00 UTC), matching GitHub's contributor stats weeks. */
  function weekStart(ms) {
    const d = new Date(ms);
    d.setUTCHours(0, 0, 0, 0);
    d.setUTCDate(d.getUTCDate() - d.getUTCDay());
    return d.getTime();
  }

  function median(values) {
    const v = values.filter((x) => Number.isFinite(x)).sort((a, b) => a - b);
    if (!v.length) return null;
    const mid = Math.floor(v.length / 2);
    return v.length % 2 ? v[mid] : (v[mid - 1] + v[mid]) / 2;
  }

  const time = (iso) => (iso ? new Date(iso).getTime() : NaN);

  // PR sizes by lines changed, the same buckets as the size shown on each PR row.
  const SIZES = [
    { key: 'XS', label: 'XS', range: 'Under 10 lines', max: 10 },
    { key: 'S', label: 'S', range: '10–99 lines', max: 100 },
    { key: 'M', label: 'M', range: '100–499 lines', max: 500 },
    { key: 'L', label: 'L', range: '500–999 lines', max: 1000 },
    { key: 'XL', label: 'XL', range: '1,000 lines or more', max: Infinity }
  ];
  const sizeOf = (lines) => SIZES.find((s) => lines < s.max).key;

  /** Merged PRs by how many change requests they got: none, 1, 2, and 3 or more. */
  function roundsSummary(rounds) {
    const buckets = [
      { key: '0', label: 'None', count: 0 },
      { key: '1', label: '1 round', count: 0 },
      { key: '2', label: '2 rounds', count: 0 },
      { key: '3', label: '3 or more', count: 0 }
    ];
    for (const n of rounds) buckets[Math.min(n, 3)].count += 1;
    const total = rounds.reduce((s, n) => s + n, 0);
    return { merged: rounds.length, average: rounds.length ? total / rounds.length : null, buckets };
  }

  /**
   * Builds the analytics view model.
   * input: { days, now, viewer, authored: [PR], reviewed: [PR], stats: { repo: {status, contributors} },
   *          authoredTruncated, reviewedTruncated }
   */
  function compute(input) {
    const { days, now, viewer } = input;
    const from = now - days * DAY;
    const firstWeek = weekStart(from);
    const lastWeek = weekStart(now);
    const me = String(viewer || '').toLowerCase();

    const weeks = [];
    for (let w = firstWeek; w <= lastWeek; w += WEEK) weeks.push({ start: w, commits: 0, opened: 0, merged: 0, mergeTimes: [], firstReviewTimes: [] });
    const weekIndex = (ms) => {
      const i = Math.round((weekStart(ms) - firstWeek) / WEEK);
      return i >= 0 && i < weeks.length ? i : -1;
    };

    const repos = new Map();
    const repoRow = (name) => {
      if (!repos.has(name)) {
        repos.set(name, {
          repo: name, prs: 0, merged: 0, reviews: 0,
          commits: null, additions: null, deletions: null, rank: null, contributors: null, share: null, stats: 'not-loaded'
        });
      }
      return repos.get(name);
    };

    // Review balance: who reviews your PRs, and whose PRs you review.
    const people = {};
    const reviewers = new Map();
    const authors = new Map();
    const tally = (map, login, prKey) => {
      const key = String(login);
      const row = map.get(key) || { login: key, reviews: 0, prs: new Set() };
      row.reviews += 1;
      row.prs.add(prKey);
      map.set(key, row);
    };
    let reviewsReceived = 0;

    // Pull requests you opened.
    const mergeTimes = [];
    const firstReviewTimes = [];
    const sizes = new Map(SIZES.map((s) => [s.key, { ...s, count: 0, times: [] }]));
    const rounds = [];
    let opened = 0;
    let merged = 0;
    for (const pr of input.authored || []) {
      const created = time(pr.createdAt);
      if (!(created >= from)) continue;
      opened += 1;
      const row = repoRow(pr.repository?.nameWithOwner || 'unknown');
      row.prs += 1;
      const wi = weekIndex(created);
      if (wi >= 0) weeks[wi].opened += 1;

      const mergedAt = time(pr.mergedAt);
      if (Number.isFinite(mergedAt)) {
        row.merged += 1;
        if (mergedAt >= from) {
          merged += 1;
          const mi = weekIndex(mergedAt);
          if (mi >= 0) weeks[mi].merged += 1;
        }
        mergeTimes.push(mergedAt - created);
        const mi = weekIndex(mergedAt);
        if (mi >= 0) weeks[mi].mergeTimes.push(mergedAt - created);
        // Size against time to merge, by lines changed.
        const size = sizes.get(sizeOf((pr.additions || 0) + (pr.deletions || 0)));
        size.count += 1;
        size.times.push(mergedAt - created);
        // Rounds of changes: change requests from people before the PR merged.
        rounds.push((pr.reviews?.nodes || []).filter((r) => r.state === 'CHANGES_REQUESTED'
          && String(r.author?.login || '').toLowerCase() !== me && !isBot(r.author?.login)
          && time(r.submittedAt) <= mergedAt).length);
      }
      for (const r of pr.reviews?.nodes || []) {
        const login = r.author?.login;
        // Bot reviews, such as automated checks, aren't people reviewing your work.
        if (!login || login.toLowerCase() === me || isBot(login) || !r.submittedAt || r.state === 'PENDING') continue;
        if (time(r.submittedAt) < from) continue;
        if (r.author.name) people[login] = r.author.name;
        reviewsReceived += 1;
        tally(reviewers, login, `${pr.repository?.nameWithOwner}#${pr.number}`);
      }
      const firstReview = (pr.reviews?.nodes || [])
        .filter((r) => r.submittedAt && String(r.author?.login || '').toLowerCase() !== me && !isBot(r.author?.login))
        .map((r) => time(r.submittedAt))
        .sort((a, b) => a - b)[0];
      if (Number.isFinite(firstReview)) {
        firstReviewTimes.push(firstReview - created);
        if (wi >= 0) weeks[wi].firstReviewTimes.push(firstReview - created);
      }
    }

    // Reviews you gave on other people's PRs.
    let reviewsGiven = 0;
    const reviewDates = [];
    for (const pr of input.reviewed || []) {
      const given = (pr.reviews?.nodes || []).filter((r) => time(r.submittedAt) >= from && r.state !== 'PENDING');
      for (const r of given) reviewDates.push(r.submittedAt);
      const inRange = given.length;
      if (!inRange) continue;
      reviewsGiven += inRange;
      repoRow(pr.repository?.nameWithOwner || 'unknown').reviews += inRange;
      const author = pr.author?.login;
      if (author) {
        if (pr.author.name) people[author] = pr.author.name;
        for (let i = 0; i < inRange; i += 1) tally(authors, author, `${pr.repository?.nameWithOwner}#${pr.number}`);
      }
    }

    // Commits and rank from each repo's contributor stats.
    let commits = 0;
    let additions = 0;
    let deletions = 0;
    for (const [name, result] of Object.entries(input.stats || {})) {
      const row = repoRow(name);
      row.stats = result.status;
      if (result.status !== 'ok') continue;
      const totals = result.contributors.map((c) => {
        let sum = 0; let add = 0; let del = 0;
        for (const w of c.weeks || []) {
          const ms = w.w * 1000;
          if (ms < firstWeek) continue;
          sum += w.c; add += w.a; del += w.d;
          if (String(c.author?.login || '').toLowerCase() === me) {
            const wi = weekIndex(ms);
            if (wi >= 0) weeks[wi].commits += w.c;
          }
        }
        return { login: c.author?.login || '', commits: sum, additions: add, deletions: del };
      });
      const mine = totals.find((t) => t.login.toLowerCase() === me) || { commits: 0, additions: 0, deletions: 0 };
      const active = totals.filter((t) => t.commits > 0);
      const all = active.reduce((s, t) => s + t.commits, 0);
      row.commits = mine.commits;
      row.additions = mine.additions;
      row.deletions = mine.deletions;
      row.contributors = active.length;
      row.rank = mine.commits > 0 ? 1 + active.filter((t) => t.commits > mine.commits).length : null;
      row.share = all > 0 ? mine.commits / all : null;
      commits += mine.commits;
      additions += mine.additions;
      deletions += mine.deletions;
    }

    const activity = (r) => (r.commits || 0) + r.prs * 3 + r.reviews;
    const repoList = [...repos.values()].sort((a, b) => activity(b) - activity(a) || a.repo.localeCompare(b.repo));

    const top = (map) => [...map.values()]
      .map((r) => ({ login: r.login, name: people[r.login] || null, reviews: r.reviews, prs: r.prs.size }))
      .sort((a, b) => b.reviews - a.reviews || a.login.localeCompare(b.login))
      .slice(0, 6);

    return {
      days,
      balance: { given: reviewsGiven, received: reviewsReceived, reviewers: top(reviewers), authors: top(authors) },
      from: new Date(from).toISOString(),
      to: new Date(now).toISOString(),
      totals: {
        commits, additions, deletions,
        prsOpened: opened, prsMerged: merged, reviewsGiven,
        medianMergeMs: median(mergeTimes), mergeSample: mergeTimes.length,
        medianFirstReviewMs: median(firstReviewTimes), firstReviewSample: firstReviewTimes.length
      },
      weeks: weeks.map(({ mergeTimes: m, firstReviewTimes: f, ...w }) => ({
        ...w, start: new Date(w.start).toISOString(), medianMergeMs: median(m), medianFirstReviewMs: median(f)
      })),
      sizes: [...sizes.values()].map(({ times, ...s }) => ({ ...s, medianMergeMs: median(times) })),
      rounds: roundsSummary(rounds),
      // Raw timestamps; the window groups them into days in the viewer's time zone.
      heat: {
        commits: (input.commitDates || []).filter((d) => time(d) >= from),
        reviews: reviewDates,
        commitsAvailable: !!input.commitDates,
        commitsTruncated: !!input.commitDatesTruncated
      },
      repos: repoList,
      statsRepos: Object.keys(input.stats || {}).length,
      truncated: { authored: !!input.authoredTruncated, reviewed: !!input.reviewedTruncated }
    };
  }

  /** Picks the repos worth fetching contributor stats for: the most PR and review activity. */
  function pickStatsRepos(authored, reviewed, limit = MAX_STATS_REPOS) {
    const score = new Map();
    const bump = (name, n) => name && score.set(name, (score.get(name) || 0) + n);
    for (const pr of authored) bump(pr.repository?.nameWithOwner, 3);
    for (const pr of reviewed) bump(pr.repository?.nameWithOwner, 1);
    return [...score.entries()].sort((a, b) => b[1] - a[1]).slice(0, limit).map(([name]) => name);
  }

  /** Fetches everything for one date range. onProgress(text) reports what it's loading. */
  async function load({ host, token, viewer, days, parts = {}, onProgress = () => {} }) {
    const want = { stats: parts.stats !== false, commitDays: parts.commitDays !== false };
    const now = Date.now();
    const since = new Date(now - days * DAY).toISOString().slice(0, 10);
    let requests = 0;

    // Your commit days don't depend on the rest, so they load alongside it.
    const commitsJob = want.commitDays
      ? github().fetchCommitDates({ login: viewer, since }).then((r) => ({ r }), (e) => ({ e }))
      : null;

    onProgress('Loading pull requests and reviews');
    const [authored, reviewed] = await Promise.all([
      github().fetchAuthoredPrs({ since }),
      github().fetchReviewedPrs({ login: viewer, since })
    ]);
    requests += authored.pages + reviewed.pages;

    // Per-repo statistics are the most requests, so they load only when a visible block uses
    // them, a few at a time. GitHub often computes them on the first request, and each retry
    // waits, so running them together saves most of the wait.
    const repos = want.stats ? pickStatsRepos(authored.nodes, reviewed.nodes) : [];
    const stats = {};
    let done = 0;
    let rateLimited = null;
    if (repos.length) onProgress(`Loading commit stats (0 of ${repos.length})`);
    await pool(repos, STATS_AT_ONCE, async (repo) => {
      if (rateLimited) return;
      try {
        stats[repo] = await github().fetchContributorStats({ repo });
        requests += stats[repo].attempts || 1;
      } catch (e) {
        if (e.retryAt) { rateLimited = e; return; }
        stats[repo] = { status: 'unavailable', error: e.message };
        requests += 1;
      }
      done += 1;
      onProgress(`Loading commit stats (${done} of ${repos.length})`);
    });
    if (rateLimited) throw rateLimited;

    // Daily commits for the heatmap. Contributor stats only have weekly totals.
    let commits = null;
    if (commitsJob) {
      onProgress('Loading commit days');
      const { r, e } = await commitsJob;
      if (e) {
        if (e.retryAt) throw e;
        requests += 1;
      } else {
        commits = r;
        requests += commits.pages;
        if (commits.unavailable) commits = null;
      }
    }

    const result = compute({
      days, now, viewer,
      authored: authored.nodes, reviewed: reviewed.nodes, stats,
      authoredTruncated: authored.truncated, reviewedTruncated: reviewed.truncated,
      commitDates: commits ? commits.dates : null, commitDatesTruncated: !!commits?.truncated
    });
    return { ...result, generatedAt: new Date(now).toISOString(), requests, loaded: want };
  }

  /** Repositories whose statistics load at once. */
  const STATS_AT_ONCE = 4;

  /** Runs job on each item, at most size at a time. */
  async function pool(items, size, job) {
    let next = 0;
    const worker = async () => {
      while (next < items.length) await job(items[next++]);
    };
    await Promise.all(Array.from({ length: Math.min(size, items.length) }, worker));
  }

  const api = { compute, load, pickStatsRepos, weekStart, median, roundsSummary, SIZES };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.AnalyticsCore = api;
})(typeof window !== 'undefined' ? window : globalThis);