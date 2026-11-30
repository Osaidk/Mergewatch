'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const C = require('../src/branches-core');

const DAY = 86400000;
const NOW = Date.UTC(2026, 10, 23, 12);
const iso = (ms) => new Date(ms).toISOString();

/** A branch with sensible defaults. */
function br(over = {}) {
  return {
    repo: 'o/a', name: 'feat/x', oid: 'a'.repeat(40), date: iso(NOW - DAY), headline: 'Add x',
    author: { name: 'Me', login: 'me' }, prs: [], isDefault: false, protectedBranch: false,
    ahead: 2, behind: 0, ...over
  };
}
const pr = (state, over = {}) => ({ number: 1, title: 'T', url: 'u', state, isDraft: false, headRefOid: null, author: 'me', ...over });

test('picks unarchived repositories, newest push first, each once', () => {
  const { repos, skipped } = C.pickRepos([
    [{ nameWithOwner: 'o/a', pushedAt: '2026-01-01' }, { nameWithOwner: 'o/old', pushedAt: '2025-01-01' }],
    [{ nameWithOwner: 'o/a', pushedAt: '2026-01-01' }, { nameWithOwner: 'o/b', pushedAt: '2026-06-01' }, { nameWithOwner: 'o/gone', isArchived: true, pushedAt: '2026-09-01' }]
  ], 2);
  assert.deepEqual(repos.map((r) => r.nameWithOwner), ['o/b', 'o/a']);
  assert.equal(skipped, 1);
});

test('reads a ref node', () => {
  const b = C.toBranch({
    name: 'main',
    branchProtectionRule: { allowsDeletions: false },
    target: { oid: 'f'.repeat(40), committedDate: '2026-11-01T00:00:00Z', messageHeadline: 'm', author: { name: 'Me', user: { login: 'me' } } },
    associatedPullRequests: { nodes: [{ number: 3, title: 't', url: 'u', state: 'MERGED', headRefOid: 'x', author: { login: 'me' } }, null] }
  }, { nameWithOwner: 'o/a', defaultBranch: 'main' });
  assert.equal(b.isDefault, true);
  assert.equal(b.protectedBranch, true);
  assert.equal(b.prs.length, 1);
  assert.equal(b.prs[0].author, 'me');
  assert.equal(b.ahead, null);
});

test('a branch is yours by its commit, its pull request, or your name', () => {
  assert.equal(C.isMine(br(), 'ME', 'Me'), true);
  assert.equal(C.isMine(br({ author: { name: 'Pat', login: 'pat' } }), 'me', 'Me'), false);
  assert.equal(C.isMine(br({ author: { name: 'Pat', login: 'pat' }, prs: [pr('OPEN')] }), 'me', 'Me'), true);
  assert.equal(C.isMine(br({ author: { name: 'me', login: null } }), 'x', 'Me'), true);
  // A name alone doesn't count when the commit belongs to someone's account.
  assert.equal(C.isMine(br({ author: { name: 'Me', login: 'other' } }), 'x', 'Me'), false);
  assert.equal(C.isMine(br(), '', ''), false);
});

test('status: default, open, merged, closed, unmerged, unknown', () => {
  assert.equal(C.statusOf(br({ isDefault: true })), 'default');
  assert.equal(C.statusOf(br({ prs: [pr('OPEN')] })), 'open');
  assert.equal(C.statusOf(br({ ahead: 0 })), 'merged');
  // A squash merge leaves commits behind, but the pull request merged the latest commit.
  assert.equal(C.statusOf(br({ ahead: 3, prs: [pr('MERGED', { headRefOid: 'a'.repeat(40) })] })), 'merged');
  // Commits pushed after the merge aren't merged.
  assert.equal(C.statusOf(br({ ahead: 3, prs: [pr('MERGED', { headRefOid: 'b'.repeat(40) })] })), 'unmerged');
  assert.equal(C.statusOf(br({ ahead: 3, prs: [pr('CLOSED')] })), 'closed');
  assert.equal(C.statusOf(br({ ahead: 3 })), 'unmerged');
  assert.equal(C.statusOf(br({ ahead: null })), 'unknown');
  // A merged pull request decides before the comparison arrives.
  assert.equal(C.statusOf(br({ ahead: null, prs: [pr('MERGED')] })), 'merged');
});

test('blocks the default branch, protected branches, and read-only repositories', () => {
  assert.match(C.blockedReason(br({ isDefault: true }), { viewerPermission: 'ADMIN' }), /default/);
  assert.match(C.blockedReason(br(), { viewerPermission: 'READ' }), /write access/);
  assert.match(C.blockedReason(br({ protectedBranch: true }), { viewerPermission: 'WRITE' }), /protection/);
  assert.equal(C.blockedReason(br(), { viewerPermission: 'MAINTAIN' }), null);
});

test('filters and stale branches', () => {
  const old = br({ date: iso(NOW - 40 * DAY) });
  assert.equal(C.isStale(old, NOW), true);
  assert.equal(C.isStale(br(), NOW), false);
  assert.equal(C.FILTERS.stale(old, NOW), true);
  assert.equal(C.FILTERS.stale({ ...old, isDefault: true }, NOW), false);
  assert.equal(C.FILTERS.unmerged(br({ prs: [pr('CLOSED')] })), true);
  assert.equal(C.FILTERS.merged(br({ ahead: 0 })), true);
});

test('search matches every word across name, repository, pull request, and commit', () => {
  const b = br({ name: 'feature/ui-migration', repo: 'org/web-ui', headline: 'Move pages', prs: [pr('OPEN', { number: 42, title: 'Migrate UI' })] });
  assert.equal(C.matches(b, ''), true);
  assert.equal(C.matches(b, 'ui-migration'), true);
  assert.equal(C.matches(b, 'web-ui #42'), true);
  assert.equal(C.matches(b, 'migrate pages'), true);
  assert.equal(C.matches(b, 'migrate nope'), false);
});

test('groups branch names shared across repositories as features', () => {
  const list = [
    br({ repo: 'o/b', name: 'shared', date: iso(NOW - 2 * DAY) }),
    br({ repo: 'o/a', name: 'shared', date: iso(NOW - 5 * DAY) }),
    br({ repo: 'o/a', name: 'newer', date: iso(NOW - DAY) }),
    br({ repo: 'o/c', name: 'newer', date: iso(NOW - 9 * DAY) }),
    br({ repo: 'o/a', name: 'alone', date: iso(NOW - 3 * DAY) }),
    br({ repo: 'o/b', name: 'alone-too', date: iso(NOW) })
  ];
  const { features, singles } = C.groupByName(list);
  assert.deepEqual(features.map((f) => f.name), ['newer', 'shared']);
  assert.deepEqual(features[1].branches.map((b) => b.repo), ['o/a', 'o/b']);
  assert.deepEqual(singles.map((b) => b.name), ['alone-too', 'alone']);
  assert.equal(C.nameCounts(list).get('shared'), 2);
});

test('tally and risks', () => {
  const list = [br({ ahead: 0 }), br({ prs: [pr('OPEN')] }), br({ ahead: 4 }), br({ ahead: null }), br({ ahead: 0, date: iso(NOW - 60 * DAY) })];
  assert.deepEqual(C.tally(list, NOW), { total: 5, merged: 2, unmerged: 1, open: 1, stale: 1, unknown: 1 });
  const r = C.risks(list);
  assert.equal(r.open.length, 1);
  // Not compared yet counts as risky.
  assert.equal(r.unmerged.length, 2);
});

test('Shift-click range in either direction', () => {
  const order = ['a', 'b', 'c', 'd'];
  assert.deepEqual(C.range(order, 'b', 'd'), ['b', 'c', 'd']);
  assert.deepEqual(C.range(order, 'd', 'b'), ['b', 'c', 'd']);
  assert.deepEqual(C.range(order, 'x', 'c'), ['c']);
});

test('the comparison query covers several repositories, one variable per branch', () => {
  const q = C.compareQuery([2, 1]);
  assert.match(q, /\$o0: String!, \$n0: String!, \$h0_0: String!, \$h0_1: String!, \$o1: String!, \$n1: String!, \$h1_0: String!/);
  assert.match(q, /c0: repository\(owner: \$o0, name: \$n0\)/);
  assert.match(q, /b1: compare\(headRef: \$h0_1\)/);
  assert.match(q, /c1: repository[\s\S]*b0: compare\(headRef: \$h1_0\)/);
  assert.doesNotMatch(q, /\$h1_1|\$o2/);
});

test('the branches query reads several repositories at once', () => {
  const q = C.branchesQuery(3);
  assert.match(q, /query\(\$o0: String!, \$n0: String!, \$o1: String!, \$n1: String!, \$o2: String!, \$n2: String!\)/);
  assert.match(q, /r2: repository\(owner: \$o2, name: \$n2\)/);
  assert.equal((q.match(/refs\(/g) || []).length, 3);
  assert.doesNotMatch(q, /\$after/);
});

test('chunks splits a list into pieces', () => {
  assert.deepEqual(C.chunks([1, 2, 3, 4, 5], 2), [[1, 2], [3, 4], [5]]);
  assert.deepEqual(C.chunks([], 2), []);
});

test('pool runs every job, a few at a time', async () => {
  let running = 0;
  let most = 0;
  const done = [];
  await C.pool([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], async (n) => {
    running += 1;
    most = Math.max(most, running);
    await new Promise((r) => setTimeout(r, 5));
    done.push(n);
    running -= 1;
  });
  assert.equal(done.length, 10);
  assert.ok(most <= 6);
});
