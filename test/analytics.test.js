'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { compute, pickStatsRepos, weekStart, median } = require('../src/analytics-core');

const DAY = 86400000;
// Wednesday 2026-11-18 12:00 UTC.
const NOW = Date.UTC(2026, 10, 18, 12);
const iso = (ms) => new Date(ms).toISOString();
const wk = (ms) => Math.floor(weekStart(ms) / 1000);

const authored = [
  // Opened 10 days ago, first review by someone else after 2 hours, merged after 1 day.
  {
    createdAt: iso(NOW - 10 * DAY), mergedAt: iso(NOW - 9 * DAY), repository: { nameWithOwner: 'o/a' },
    reviews: { nodes: [
      { submittedAt: iso(NOW - 10 * DAY + 1800000), author: { login: 'github-actions' } },
      { submittedAt: iso(NOW - 10 * DAY + 3600000), author: { login: 'me' } },
      { submittedAt: iso(NOW - 10 * DAY + 2 * 3600000), author: { login: 'rh' } }
    ] }
  },
  // Opened 3 days ago, merged after 3 days.
  { createdAt: iso(NOW - 3 * DAY), mergedAt: iso(NOW), repository: { nameWithOwner: 'o/a' }, reviews: { nodes: [] } },
  // Opened 2 days ago, still open.
  { createdAt: iso(NOW - 2 * DAY), mergedAt: null, repository: { nameWithOwner: 'o/b' }, reviews: { nodes: [] } },
  // Outside a 30-day range.
  { createdAt: iso(NOW - 60 * DAY), mergedAt: null, repository: { nameWithOwner: 'o/old' }, reviews: { nodes: [] } }
];

const reviewed = [
  { repository: { nameWithOwner: 'o/b' }, author: { login: 'amy', name: 'Amy Lee' }, reviews: { nodes: [
    { submittedAt: iso(NOW - DAY), state: 'APPROVED' },
    { submittedAt: iso(NOW - 40 * DAY), state: 'COMMENTED' }
  ] } }
];

const stats = {
  'o/a': { status: 'ok', contributors: [
    { author: { login: 'rh' }, weeks: [{ w: wk(NOW - 7 * DAY), c: 9, a: 90, d: 9 }, { w: wk(NOW - 70 * DAY), c: 50, a: 1, d: 1 }] },
    { author: { login: 'Me' }, weeks: [{ w: wk(NOW - 7 * DAY), c: 4, a: 40, d: 4 }, { w: wk(NOW), c: 2, a: 20, d: 2 }] },
    { author: { login: 'jo' }, weeks: [{ w: wk(NOW), c: 1, a: 1, d: 1 }] },
    { author: { login: 'idle' }, weeks: [{ w: wk(NOW), c: 0, a: 0, d: 0 }] }
  ] },
  'o/b': { status: 'computing' }
};

const run = () => compute({ days: 30, now: NOW, viewer: 'me', authored, reviewed, stats });

test('PR totals count only the period', () => {
  const r = run();
  assert.equal(r.totals.prsOpened, 3);
  assert.equal(r.totals.prsMerged, 2);
});

test('median time to merge and to first review', () => {
  const r = run();
  assert.equal(r.totals.medianMergeMs, 2 * DAY); // 1 day and 3 days
  assert.equal(r.totals.medianFirstReviewMs, 2 * 3600000); // your own review is ignored
  assert.equal(r.totals.firstReviewSample, 1);
});

test('reviews count only those submitted in the period', () => {
  const r = run();
  assert.equal(r.totals.reviewsGiven, 1);
  assert.equal(r.repos.find((x) => x.repo === 'o/b').reviews, 1);
});

test('rank compares commits in the period, ignoring older weeks and idle contributors', () => {
  const a = run().repos.find((x) => x.repo === 'o/a');
  assert.equal(a.commits, 6);
  assert.equal(a.rank, 2); // rh has 9 in range; their 50 old commits don't count
  assert.equal(a.contributors, 3);
  assert.equal(a.share, 6 / 16);
  assert.equal(a.additions, 60);
});

test('repos without stats keep their status', () => {
  const b = run().repos.find((x) => x.repo === 'o/b');
  assert.equal(b.stats, 'computing');
  assert.equal(b.commits, null);
});

test('weekly buckets add up to the totals', () => {
  const r = run();
  const sum = (k) => r.weeks.reduce((s, w) => s + w[k], 0);
  assert.equal(sum('commits'), r.totals.commits);
  assert.equal(sum('opened'), r.totals.prsOpened);
  assert.equal(sum('merged'), r.totals.prsMerged);
});

test('review balance counts reviews given and received in the period', () => {
  const r = run();
  assert.equal(r.balance.given, 1);
  assert.equal(r.balance.received, 1); // rh's review; your own review is excluded
  assert.deepEqual(r.balance.reviewers.map((x) => [x.login, x.reviews, x.prs]), [['rh', 1, 1]]);
});

test('repos with the most activity get stats first', () => {
  assert.deepEqual(pickStatsRepos(authored, reviewed, 2), ['o/a', 'o/b']);
});

test('weeks start on Sunday UTC, like GitHub stats', () => {
  assert.equal(new Date(weekStart(NOW)).getUTCDay(), 0);
  assert.equal(median([3, 1, 2]), 2);
  assert.equal(median([]), null);
});

test('weekly trend has median time to first review and to merge', () => {
  const r = run();
  const week = (ms) => r.weeks.find((w) => w.start === iso(weekStart(ms)));
  // The PR opened 10 days ago got its first human review after 2 hours.
  assert.equal(week(NOW - 10 * DAY).medianFirstReviewMs, 2 * 3600000);
  // It merged 9 days ago after 1 day; the other merged today after 3 days.
  assert.equal(week(NOW - 9 * DAY).medianMergeMs, DAY);
  assert.equal(week(NOW).medianMergeMs, 3 * DAY);
  assert.equal(week(NOW - 21 * DAY).medianMergeMs, null);
});

test('merged PRs are grouped by size and by rounds of changes', () => {
  const prs = [
    { createdAt: iso(NOW - 5 * DAY), mergedAt: iso(NOW - 4 * DAY), additions: 5, deletions: 2, repository: { nameWithOwner: 'o/a' },
      reviews: { nodes: [] } },
    { createdAt: iso(NOW - 5 * DAY), mergedAt: iso(NOW - 2 * DAY), additions: 300, deletions: 50, repository: { nameWithOwner: 'o/a' },
      reviews: { nodes: [
        { state: 'CHANGES_REQUESTED', submittedAt: iso(NOW - 4 * DAY), author: { login: 'rh' } },
        { state: 'CHANGES_REQUESTED', submittedAt: iso(NOW - 3 * DAY), author: { login: 'rh' } },
        { state: 'CHANGES_REQUESTED', submittedAt: iso(NOW - 3 * DAY), author: { login: 'dependabot[bot]' } },
        { state: 'APPROVED', submittedAt: iso(NOW - 2.5 * DAY), author: { login: 'rh' } }
      ] } },
    { createdAt: iso(NOW - 5 * DAY), mergedAt: null, additions: 9000, deletions: 0, repository: { nameWithOwner: 'o/a' }, reviews: { nodes: [] } }
  ];
  const r = compute({ days: 30, now: NOW, viewer: 'me', authored: prs, reviewed: [], stats: {} });
  const size = (k) => r.sizes.find((s) => s.key === k);
  assert.equal(size('XS').count, 1);
  assert.equal(size('XS').medianMergeMs, DAY);
  assert.equal(size('M').count, 1);
  assert.equal(size('M').medianMergeMs, 3 * DAY);
  assert.equal(size('XL').count, 0); // Still open, so not counted.
  assert.equal(r.rounds.merged, 2);
  assert.equal(r.rounds.average, 1); // 0 and 2 rounds; the bot doesn't count.
  assert.deepEqual(r.rounds.buckets.map((b) => b.count), [1, 0, 1, 0]);
});

test('heatmap days keep commits and reviews in the period', () => {
  const r = compute({
    days: 30, now: NOW, viewer: 'me', authored: [], reviewed, stats: {},
    commitDates: [iso(NOW - DAY), iso(NOW - 45 * DAY)]
  });
  assert.deepEqual(r.heat.commits, [iso(NOW - DAY)]);
  assert.deepEqual(r.heat.reviews, [iso(NOW - DAY)]);
  assert.equal(r.heat.commitsAvailable, true);
  assert.equal(run().heat.commitsAvailable, false);
});