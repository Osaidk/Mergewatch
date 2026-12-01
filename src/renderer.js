'use strict';

// Window logic. Builds every element with textContent, so PR titles can't inject HTML.

const $ = (id) => document.getElementById(id);
let current = null;
let filter = 'all';

// ---------- Icons ----------

// 16 x 16 stroke icons, drawn for this app.
const ICONS = {
  prOpen: { d: ['M4 5.25v5.5', 'M12 10.75V7a3 3 0 0 0-3-3H7.5', 'M9 2.5 7.5 4 9 5.5'], c: [[4, 3.5, 1.75], [4, 12.5, 1.75], [12, 12.5, 1.75]] },
  prDraft: { d: ['M4 5.25v5.5', 'M12 10.25v-.5', 'M12 7.25v-.5', 'M12 4.25v-.5'], c: [[4, 3.5, 1.75], [4, 12.5, 1.75], [12, 12.5, 1.75]] },
  merged: { d: ['M4 5.25v5.5', 'M4 5.5c.5 1.75 2.5 2.5 6.25 2.5'], c: [[4, 3.5, 1.75], [4, 12.5, 1.75], [12, 8, 1.75]] },
  closed: { d: ['M4 5.25v5.5', 'M10.5 3.5l3 3', 'M13.5 3.5l-3 3', 'M12 9v1.75'], c: [[4, 3.5, 1.75], [4, 12.5, 1.75], [12, 12.5, 1.75]] },
  check: { d: ['M3.5 8.5 6.5 11.5 12.5 4.5'] },
  x: { d: ['M4.5 4.5l7 7', 'M11.5 4.5l-7 7'] },
  dot: { c: [[8, 8, 3, true]] },
  comment: { d: ['M2.75 3.25h10.5v7.5h-5.5l-3 2.5v-2.5h-2z'] },
  refresh: { d: ['M13.25 8a5.25 5.25 0 1 1-1.54-3.71', 'M13.25 2.5v3h-3'] },
  settings: { d: ['M2.5 4.5h7', 'M12.5 4.5h1', 'M2.5 11.5h1', 'M6.5 11.5h7'], c: [[11, 4.5, 1.5], [5, 11.5, 1.5]] },
  more: { c: [[3.5, 8, 1.1, true], [8, 8, 1.1, true], [12.5, 8, 1.1, true]] },
  chevron: { d: ['M6 3.5 10.5 8 6 12.5'] },
  commit: { d: ['M1.75 8h3.5', 'M10.75 8h3.5'], c: [[8, 8, 2.75]] },
  branch: { d: ['M5 5v6', 'M11 6.5c0 3-6 2-6 4.5'], c: [[5, 3.5, 1.5], [5, 12.5, 1.5], [11, 5, 1.5]] },
  // Customize mode for analytics blocks.
  grip: { c: [[6, 4, 1, true], [10, 4, 1, true], [6, 8, 1, true], [10, 8, 1, true], [6, 12, 1, true], [10, 12, 1, true]] },
  up: { d: ['M8 12.5v-9', 'M4.5 7 8 3.5 11.5 7'] },
  down: { d: ['M8 3.5v9', 'M4.5 9 8 12.5 11.5 9'] },
  widen: { d: ['M2.5 8h11', 'M5 5.5 2.5 8 5 10.5', 'M11 5.5l2.5 2.5L11 10.5'] },
  narrow: { d: ['M6.5 8h-4', 'M9.5 8h4', 'M4.5 5.5 7 8l-2.5 2.5', 'M11.5 5.5 9 8l2.5 2.5'] },
  eye: { d: ['M1.75 8s2.25-4.25 6.25-4.25S14.25 8 14.25 8 12 12.25 8 12.25 1.75 8 1.75 8z'], c: [[8, 8, 2]] },
  eyeOff: { d: ['M1.75 8s2.25-4.25 6.25-4.25S14.25 8 14.25 8 12 12.25 8 12.25 1.75 8 1.75 8z', 'M2.5 2.5l11 11'] },
  stack: { d: ['M8 2.5 13.5 5 8 7.5 2.5 5z', 'M2.5 8 8 10.5 13.5 8', 'M2.5 11 8 13.5 13.5 11'] },
  clipboard: { d: ['M5.5 3H4.25v10.5h7.5V3H10.5', 'M6 2.25h4v1.75H6z', 'M6 7.5h4', 'M6 10h3'] },
  search: { d: ['M10.5 10.5 13.5 13.5'], c: [[7, 7, 4.25]] },
  play: { d: ['M5 3.5v9l7-4.5z'] },
  sun: { d: ['M8 1.75v1.5', 'M8 12.75v1.5', 'M1.75 8h1.5', 'M12.75 8h1.5', 'M3.58 3.58l1.06 1.06', 'M11.36 11.36l1.06 1.06', 'M3.58 12.42l1.06-1.06', 'M11.36 4.64l1.06-1.06'], c: [[8, 8, 2.75]] },
  moon: { d: ['M13.25 9.6A5.5 5.5 0 0 1 6.4 2.75a5.5 5.5 0 1 0 6.85 6.85z'] },
  monitor: { d: ['M2.25 3.25h11.5v7.5H2.25z', 'M5.75 13.75h4.5', 'M8 10.75v3'] },
  rocket: { d: ['M8 2c2.5 1.5 3.5 4 3 7l-1.5 1.5h-3L5 9c-.5-3 .5-5.5 3-7z', 'M6 12.5 5 14', 'M10 12.5l1 1.5'], c: [[8, 6.5, 1]] },
  userPlus: { d: ['M2.5 13.5c0-2.5 1.75-4 4-4s4 1.5 4 4', 'M12.5 4.5v4', 'M10.5 6.5h4'], c: [[6.5, 5, 2.25]] },
  reply: { d: ['M6.5 4 2.5 8l4 4', 'M2.75 8h6.5a4 4 0 0 1 4 4v.5'] },
  auto: { d: ['M4 5.25v5.5', 'M4 5.5c.5 1.75 2.5 2.5 5 2.5', 'M11.5 6l2 2-2 2'], c: [[4, 3.5, 1.75], [4, 12.5, 1.75]] },
  external: { d: ['M9.5 2.5h4v4', 'M13.5 2.5 7.5 8.5', 'M11.5 9.5v4h-9v-9h4'] }
};

function icon(name, title) {
  const NS = 'http://www.w3.org/2000/svg';
  const spec = ICONS[name];
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', title ? 'false' : 'true');
  if (title) {
    const t = document.createElementNS(NS, 'title');
    t.textContent = title;
    svg.append(t);
  }
  for (const d of spec.d || []) {
    const p = document.createElementNS(NS, 'path');
    p.setAttribute('d', d);
    svg.append(p);
  }
  for (const [cx, cy, r, fill] of spec.c || []) {
    const c = document.createElementNS(NS, 'circle');
    c.setAttribute('cx', cx);
    c.setAttribute('cy', cy);
    c.setAttribute('r', r);
    if (fill) { c.setAttribute('fill', 'currentColor'); c.setAttribute('stroke', 'none'); }
    svg.append(c);
  }
  return svg;
}

// ---------- Helpers ----------

function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') node.className = v;
    else if (k === 'text') node.textContent = v;
    else if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v);
  }
  for (const c of [].concat(children)) if (c) node.append(c);
  return node;
}

function since(iso) {
  return Math.max(0, Math.round((Date.now() - new Date(iso).getTime()) / 1000));
}

/** Long form, such as "5 minutes ago". */
function ago(iso) {
  if (!iso) return '';
  const s = since(iso);
  const unit = (n, w) => `${n} ${w}${n === 1 ? '' : 's'} ago`;
  if (s < 45) return 'just now';
  if (s < 3600) return unit(Math.max(1, Math.round(s / 60)), 'minute');
  if (s < 86400) return unit(Math.round(s / 3600), 'hour');
  return unit(Math.round(s / 86400), 'day');
}

/** Short form for tight columns, such as "5m". */
function short(iso) {
  if (!iso) return '';
  const s = since(iso);
  if (s < 60) return 'now';
  if (s < 3600) return `${Math.round(s / 60)}m`;
  if (s < 86400) return `${Math.round(s / 3600)}h`;
  return `${Math.round(s / 86400)}d`;
}

/** Whether an optional feature is on. Features missing from older settings count as on. */
const feature = (key) => current?.settings?.features?.[key] !== false;

/** Whether notifications from a repository are muted. */
const repoMuted = (repo) => (current?.settings?.mutedRepos || []).includes(repo);

/** Copies text, with a fallback for when the clipboard API is unavailable. */
async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = el('textarea', { class: 'offscreen' });
    area.value = text;
    document.body.append(area);
    area.select();
    const ok = document.execCommand('copy');
    area.remove();
    return ok;
  }
}

/** The open PR whose branch this PR merges into, for stacked PRs. */
function stackParent(pr) {
  return current.data.prs.find((p) => p.id !== pr.id && p.repo === pr.repo && p.headRef === pr.baseRef) || null;
}

/** A merged PR whose branch this PR still merges into, so its base needs to change. */
function mergedBase(pr) {
  return (current.merged || []).find((m) => m.repo === pr.repo && m.headRef === pr.baseRef && m.baseRef && m.baseRef !== pr.baseRef) || null;
}

/** Profile name for a login when GitHub has one, otherwise the login. */
function displayName(login) {
  return current?.people?.[login] || login;
}

/** Names joined for display, such as "Reed Hamilton, ss237868". You show as "you". */
const names = (logins) => logins.map((l) => (l.toLowerCase() === String(current?.data?.viewer || '').toLowerCase() ? 'you' : displayName(l))).join(', ');

/** Latest decisive review per reviewer, such as { alice: 'APPROVED' }. */
function latestReviews(pr) {
  const out = {};
  for (const r of pr.reviews) {
    if (r.state === 'APPROVED' || r.state === 'CHANGES_REQUESTED') out[r.author] = r.state;
    else if (r.state === 'DISMISSED') delete out[r.author];
  }
  return out;
}

/**
 * Who approved, who requested changes, and who hasn't reviewed yet.
 * full: GitHub says the PR is approved. partial: at least one approval, but not full.
 */
function approvalInfo(pr) {
  const reviews = latestReviews(pr);
  const approved = Object.keys(reviews).filter((k) => reviews[k] === 'APPROVED');
  const changes = Object.keys(reviews).filter((k) => reviews[k] === 'CHANGES_REQUESTED');
  const waiting = pr.requestedReviewers.filter((r) => !reviews[r]);
  const total = new Set([...approved, ...changes, ...waiting]).size;
  const full = pr.reviewDecision === 'APPROVED';
  return { approved, changes, waiting, total, full, partial: !full && approved.length > 0, any: full || approved.length > 0 };
}

function prState(pr) {
  if (pr.isDraft) return { cls: 'draft', icon: 'prDraft', label: 'Draft' };
  if (pr.reviewDecision === 'CHANGES_REQUESTED') return { cls: 'changes', icon: 'prOpen', label: 'Changes requested' };
  if (pr.reviewDecision === 'APPROVED') return { cls: 'approved', icon: 'prOpen', label: 'Approved' };
  if (pr.reviewDecision === 'REVIEW_REQUIRED') return { cls: 'open', icon: 'prOpen', label: 'Review required' };
  return { cls: 'open', icon: 'prOpen', label: 'Open' };
}

const CI = {
  SUCCESS: { cls: 'success', icon: 'check', label: 'All checks passed' },
  FAILURE: { cls: 'failure', icon: 'x', label: 'Some checks failed' },
  ERROR: { cls: 'failure', icon: 'x', label: 'Checks errored' },
  PENDING: { cls: 'pending', icon: 'dot', label: 'Checks in progress' },
  EXPECTED: { cls: 'pending', icon: 'dot', label: 'Checks expected' }
};

/** Your PR, as opposed to one that asks for your review or that you reviewed. */
const isMine = (pr) => pr.relation === 'author';

const FILTERS = [
  ['all', 'All', () => true],
  ['turn', 'Your turn', (pr) => !!pr.yourTurn],
  // A PR you reviewed needs your attention only when it's your turn or has news.
  ['attention', 'Needs attention', (pr, s) => pr.yourTurn || !!s.unread[pr.id] || (pr.relation !== 'reviewed'
    && (pr.reviewDecision === 'CHANGES_REQUESTED' || pr.ciState === 'FAILURE' || pr.ciState === 'ERROR' || pr.mergeable === 'CONFLICTING'))],
  ['waiting', 'Awaiting review', (pr) => isMine(pr) && pr.reviewDecision === 'REVIEW_REQUIRED' && !pr.isDraft && !approvalInfo(pr).any],
  // Your PRs with any approval, and other people's PRs you approved. Partly approved PRs carry a
  // "Partially approved" label.
  ['approved', 'Approved', (pr) => (isMine(pr) ? approvalInfo(pr).any : pr.viewerReview === 'APPROVED')],
  ['ready', 'Ready to merge', (pr) => !!pr.readyToMerge],
  ['stale', 'Stale', (pr) => !!pr.stale],
  ['drafts', 'Drafts', (pr) => isMine(pr) && pr.isDraft],
  ['review', 'Review requests', (pr) => pr.relation === 'review-requested'],
  ['reviewed', 'Reviewed by you', (pr) => pr.relation === 'reviewed']
];

/** Tabs that appear only when they have something, unless selected. */
const HIDE_WHEN_EMPTY = new Set(['drafts', 'review', 'reviewed', 'stale', 'ready']);

// ---------- Updating indicator ----------

// While a view loads from GitHub, a line moves along the bottom of the app bar and the
// status pill says what's happening. Short updates stay visible briefly, so nothing flickers.
const MIN_BUSY_MS = 800;
const busy = { prs: false, analytics: false };
const busyStarted = {};
const busyTimers = {};
let view = 'prs';

function setBusy(key, on) {
  clearTimeout(busyTimers[key]);
  if (on) {
    if (!busy[key]) busyStarted[key] = Date.now();
    busy[key] = true;
    applyBusy();
    return;
  }
  if (!busy[key]) return;
  const finish = () => {
    busy[key] = false;
    applyBusy();
    if (key === 'prs') renderStatus();
    else window.AnalyticsView?.renderStatus();
  };
  const left = MIN_BUSY_MS - (Date.now() - busyStarted[key]);
  if (left > 0) busyTimers[key] = setTimeout(finish, left);
  else finish();
}

function applyBusy() {
  const on = !!busy[view];
  $('progress').classList.toggle('on', on);
  document.body.classList.toggle('is-busy', on);
}

/** Sets a status pill's text and look: 'busy', 'ok', 'error', or '' for plain text. */
function setPill(node, text, tone) {
  // Only real changes are written, so screen readers don't repeat the same status.
  if (node.textContent !== text) node.textContent = text;
  const cls = `status${tone ? ` pill ${tone}` : ''}`;
  if (node.className !== cls) node.className = cls;
}

// ---------- App bar ----------

function renderStatus() {
  if (!current) return;
  const { data, settings, polling, nextPollAt } = current;
  // This runs every second, so it writes only what changed and the window doesn't redraw for nothing.
  const account = data.viewer ? `${data.viewerName || data.viewer} · ${settings.host}` : settings.host;
  if ($('account').textContent !== account) $('account').textContent = account;
  if ($('account').title !== (data.viewer || '')) $('account').title = data.viewer || '';
  const next = nextPollAt ? Math.max(0, Math.round((nextPollAt - Date.now()) / 1000)) : null;
  const status = $('status');
  if (polling || busy.prs) setPill(status, data.lastUpdated ? 'Updating…' : 'Loading pull requests…', 'busy');
  else if (data.error) setPill(status, next !== null ? `Update failed · retrying in ${next}s` : 'Update failed', 'error');
  // The countdown lives in the tooltip. Changing the visible text every second redrew the window
  // every second; "Updated 2 minutes ago" changes once a minute.
  else if (data.lastUpdated) setPill(status, `Updated ${ago(data.lastUpdated)}`, 'ok');
  else setPill(status, '', '');
  const tip = [
    next !== null && !data.error ? `Next check in ${next}s` : '',
    data.rateLimit ? `GitHub points left: ${data.rateLimit.remaining} of ${data.rateLimit.limit}` : ''
  ].filter(Boolean).join(' · ');
  if (status.title !== tip) status.title = tip;
  const refresh = $('refresh');
  if (refresh.disabled !== !!polling) refresh.disabled = !!polling;
  refresh.classList.toggle('spinning', !!(polling || busy.prs));
}

function renderError() {
  const err = current?.data?.error;
  $('error').hidden = !err;
  $('error-text').textContent = err || '';
}

// ---------- PR list ----------

// ---------- Saved views ----------

const savedViews = () => current?.settings?.savedViews || [];

/** Whether a PR matches a saved view. Empty parts of a view match everything. */
function viewTest(v) {
  const text = (v.text || '').toLowerCase();
  return (pr) => (!v.repos.length || v.repos.includes(pr.repo))
    && (!v.labels.length || (pr.labels || []).some((l) => v.labels.includes(l)))
    && (!v.authors.length || v.authors.includes(pr.author))
    && (!text || `${pr.title} ${pr.repo} ${pr.headRef}`.toLowerCase().includes(text));
}

/** The selected tab as [key, label, test], built in or saved. */
function currentFilter() {
  if (filter.startsWith('view:')) {
    const v = savedViews().find((x) => `view:${x.id}` === filter);
    if (v) return [filter, v.name, viewTest(v)];
    filter = 'all';
  }
  return FILTERS.find((f) => f[0] === filter) || FILTERS[0];
}

let editingView = null;

/** Opens the view dialog to create a view, or to edit one. */
function openViewDialog(v) {
  editingView = v || null;
  const f = $('view-form');
  $('view-title').textContent = v ? 'Edit view' : 'New view';
  f.elements.name.value = v?.name || '';
  f.elements.text.value = v?.text || '';
  $('view-delete').hidden = !v;
  const prs = current.data.prs;
  const pick = (id, values, chosen, label, empty) => {
    const all = [...new Set([...values, ...chosen])].sort((a, b) => a.localeCompare(b));
    const wrap = $(id);
    wrap.replaceChildren();
    if (!all.length) { wrap.append(el('small', { text: empty })); return; }
    for (const value of all) {
      wrap.append(el('label', { class: 'check' }, [
        el('input', { type: 'checkbox', value, checked: chosen.includes(value) ? '' : null }),
        document.createTextNode(` ${label(value)}`)
      ]));
    }
  };
  pick('view-repos', prs.map((p) => p.repo), v?.repos || [], (r) => r, 'No repositories yet.');
  pick('view-labels', prs.flatMap((p) => p.labels || []), v?.labels || [], (l) => l, 'Your pull requests have no labels yet.');
  pick('view-authors', prs.map((p) => p.author), v?.authors || [], (a) => (displayName(a) === a ? a : `${displayName(a)} (${a})`), 'No authors yet.');
  $('view-dialog').showModal();
  f.elements.name.focus();
}

const picked = (id) => [...$(id).querySelectorAll('input:checked')].map((i) => i.value);

$('view-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = $('view-form');
  if (!f.reportValidity()) return;
  const view = {
    id: editingView?.id || Date.now().toString(36),
    name: f.elements.name.value.trim(),
    repos: picked('view-repos'),
    labels: picked('view-labels'),
    authors: picked('view-authors'),
    text: f.elements.text.value.trim()
  };
  const views = savedViews().filter((v) => v.id !== view.id);
  const at = savedViews().findIndex((v) => v.id === view.id);
  views.splice(at < 0 ? views.length : at, 0, view);
  await window.api.saveViews(views);
  filter = `view:${view.id}`;
  $('view-dialog').close();
  render();
});
$('view-cancel').addEventListener('click', () => $('view-dialog').close());
$('view-delete').addEventListener('click', async () => {
  if (!editingView) return;
  const remaining = savedViews().filter((v) => v.id !== editingView.id);
  // Back to All right away, so the deleted view's tab and Edit view don't linger.
  filter = 'all';
  $('view-dialog').close();
  if (current?.settings) current.settings.savedViews = remaining;
  render();
  await window.api.saveViews(remaining);
});
$('edit-view').addEventListener('click', () => {
  const v = savedViews().find((x) => `view:${x.id}` === filter);
  if (v) openViewDialog(v);
});

function renderFilters() {
  currentFilter(); // Falls back to All when the selected view no longer exists.
  const wrap = $('filters');
  wrap.replaceChildren();
  const tab = (key, label, count, title) => el('button', {
    class: 'tab', type: 'button', role: 'tab', 'aria-selected': String(filter === key), title,
    onclick: () => { filter = key; render(); }
  }, [document.createTextNode(label), el('span', { class: 'count', text: String(count) })]);
  for (const [key, label, test] of FILTERS) {
    if ((key === 'review' || key === 'reviewed') && !current.settings.includeReviewRequests) continue;
    const count = current.data.prs.filter((pr) => test(pr, current)).length;
    if (HIDE_WHEN_EMPTY.has(key) && count === 0 && filter !== key) continue;
    wrap.append(tab(key, label, count));
  }
  for (const v of savedViews()) {
    wrap.append(tab(`view:${v.id}`, v.name, current.data.prs.filter(viewTest(v)).length, 'Saved view'));
  }
  wrap.append(el('button', {
    class: 'tab add-view', type: 'button', title: 'Save a view: filter by repository, label, or author', 'aria-label': 'New view',
    onclick: () => openViewDialog(null)
  }, [document.createTextNode('+')]));
  $('edit-view').hidden = !filter.startsWith('view:');
}

function reviewSummary(pr) {
  const reviews = latestReviews(pr);
  // On someone else's PR, your own review shows as a label or "You approved" instead.
  const others = (k) => isMine(pr) || k.toLowerCase() !== viewerLogin();
  const by = (state) => Object.keys(reviews).filter((k) => reviews[k] === state && others(k));
  const approved = by('APPROVED');
  const changes = by('CHANGES_REQUESTED');
  const waiting = pr.requestedReviewers.filter((r) => !reviews[r]);
  const items = [];
  const item = (cls, ic, text, logins) => el('span', { class: `review-item ${cls}`, title: logins.join(', ') }, [
    icon(ic), document.createTextNode(`${text} ${names(logins)}`)
  ]);
  if (changes.length) items.push(item('changes', 'x', 'Changes requested by', changes));
  if (approved.length) items.push(item('approved', 'check', 'Approved by', approved));
  if (waiting.length) {
    // How long each reviewer has had the request, from when they were last asked.
    const who = waiting.map((login) => {
      const at = pr.requestedAt?.[login];
      return at ? `${displayName(login)} for ${ago(at).replace(' ago', '').replace('just now', 'a moment')}` : displayName(login);
    });
    const asked = waiting.filter((l) => pr.requestedAt?.[l])
      .map((l) => `${l}: asked ${new Date(pr.requestedAt[l]).toLocaleString()}`).join('\n');
    items.push(el('span', { class: 'review-item pending', title: asked || waiting.join(', ') }, [
      icon('dot'), document.createTextNode(`Waiting on ${who.join(', ')}`)
    ]));
  }
  // Progress against the branch rules, and code owners who still need to review.
  const required = pr.rules?.requiredApprovals || 0;
  // With one required approval, the Approved label and the blocked-on chip already say enough.
  if (feature('approvals') && pr.relation === 'author' && required > 1) {
    const have = Math.min(pr.approvals || 0, required);
    const dots = [];
    for (let i = 0; i < required; i += 1) dots.push(el('span', { class: `dot${i < have ? ' on' : ''}` }));
    items.push(el('span', {
      class: 'review-item approval-progress', role: 'img', 'aria-label': `${pr.approvals || 0} of ${required} required approvals`,
      title: `The branch rules for ${pr.baseRef} need ${required} approval${required === 1 ? '' : 's'}.${pr.rules.threadsResolved ? ' Review threads must be resolved.' : ''}`
    }, [el('span', { class: 'dots', 'aria-hidden': 'true' }, dots), document.createTextNode(`${pr.approvals || 0} of ${required} approvals`)]));
  }
  const owners = (pr.codeOwners || []).filter((o) => !reviews[o]);
  if (feature('approvals') && owners.length) {
    items.push(el('span', { class: 'review-item pending', title: 'Requested as code owners for files this pull request changes' }, [
      icon('dot'), document.createTextNode(`Code owner review: ${names(owners)}`)
    ]));
  }
  if (pr.reReview?.length && pr.viewerCanUpdate) {
    const people = names(pr.reReview.map((r) => r.login));
    items.push(el('button', {
      class: 'inline-action', type: 'button', text: 'Ask again',
      title: `You pushed after ${people} reviewed. Ask ${people} to review again.`,
      onclick: (e) => reRequestReview(pr, e.currentTarget)
    }));
  }
  if (feature('sinceReview') && pr.sinceReviewUrl) {
    items.push(el('button', {
      class: 'inline-action', type: 'button', text: 'Changes since your review',
      title: 'Open the diff from the commit you last reviewed to the latest commit',
      onclick: () => window.api.openPr(pr.sinceReviewUrl, pr.id)
    }));
  }
  return items.length ? el('div', { class: 'pr-review' }, items) : null;
}

// ---------- Branch state: conflicts, behind, and stacked PRs ----------

/** A line under the PR for branch problems you can act on. */
function branchLine(pr) {
  const parts = [];
  const mine = pr.relation === 'author' && pr.viewerCanUpdate;
  if (feature('conflicts') && pr.mergeable === 'CONFLICTING') {
    parts.push(el('span', { class: 'branch-issue conflict' }, [icon('x'), document.createTextNode(`Conflicts with ${pr.baseRef}`)]));
    parts.push(el('button', {
      class: 'inline-action', type: 'button', text: 'Resolve on GitHub',
      title: 'Open GitHub\'s conflict editor. Complex conflicts need a local merge or rebase.',
      onclick: () => window.api.openPr(`${pr.url}/conflicts`, pr.id)
    }));
  } else if (feature('conflicts') && (pr.behindBy > 0 || pr.mergeState === 'BEHIND')) {
    const n = pr.behindBy;
    const text = n > 0 ? `${n} commit${n === 1 ? '' : 's'} behind ${pr.baseRef}` : `Behind ${pr.baseRef}`;
    parts.push(el('span', {
      class: `branch-issue behind${pr.mergeState === 'BEHIND' ? ' required' : ''}`,
      title: pr.mergeState === 'BEHIND' ? 'The branch rules require it to be up to date before merging' : 'The base branch has commits this branch doesn\'t have'
    }, [icon('branch'), document.createTextNode(text)]));
    if (mine) {
      parts.push(el('button', {
        class: 'inline-action', type: 'button', text: 'Update branch',
        title: `Merge the latest ${pr.baseRef} into ${pr.headRef} on GitHub`,
        onclick: (e) => updateBranch(pr, e.currentTarget)
      }));
    }
  }
  if (feature('stacked')) {
    const merged = mergedBase(pr);
    const parent = stackParent(pr);
    if (merged && !parent) {
      parts.push(el('span', { class: 'branch-issue behind', title: `${merged.headRef} was merged into ${merged.baseRef}` }, [
        icon('stack'), document.createTextNode(`Base #${merged.number} was merged`)
      ]));
      if (mine) {
        parts.push(el('button', {
          class: 'inline-action', type: 'button', text: `Change base to ${merged.baseRef}`,
          onclick: (e) => retarget(pr, merged.baseRef, e.currentTarget)
        }));
      }
    } else if (parent) {
      parts.push(el('button', {
        class: 'stack-link', type: 'button', title: `This pull request merges into ${parent.headRef}, the branch of #${parent.number}`,
        onclick: () => focusPr(parent.id)
      }, [icon('stack'), document.createTextNode(`Stacked on #${parent.number}`)]));
    }
    const children = current.data.prs.filter((p) => p.repo === pr.repo && p.baseRef === pr.headRef && p.id !== pr.id);
    if (children.length) {
      parts.push(el('span', { class: 'stack-note', title: children.map((c) => `#${c.number} ${c.title}`).join('\n') }, [
        document.createTextNode(`${children.length} stacked on this: ${children.map((c) => `#${c.number}`).join(', ')}`)
      ]));
    }
  }
  return parts.length ? el('div', { class: 'pr-branch' }, parts) : null;
}

// Failed check details, loaded when you open them. Keyed by PR ID and head commit, so a new
// push loads fresh details.
const checkOpen = new Set();
const checkDetails = new Map();

const openCheck = (pr, c) => window.api.openPr(c.url || `${pr.url}/checks`).then((ok) => ok || window.api.openPr(`${pr.url}/checks`));

const CHECK_ORDER = { FAILURE: 0, PENDING: 1, SUCCESS: 2, SKIPPED: 3 };
const CHECK_WORD = { FAILURE: 'Failed', PENDING: 'Running', SUCCESS: 'Passed', SKIPPED: 'Skipped' };
const CHECKS_SHOWN = 8;
const checksExpanded = new Set(); // PRs whose full check list is showing.

/** Every check on the latest commit as a dot and its name: green for passed, red for failed,
 *  a ring for running or skipped. Failures come first. */
function checksLine(pr) {
  const failed = pr.failedChecks || [];
  // Data saved before the full check list existed has only the failures.
  const all = pr.checks?.length ? pr.checks : failed.map((c) => ({ name: c.name, state: 'FAILURE', url: c.url }));
  const checks = [...all].sort((a, b) => (CHECK_ORDER[a.state] ?? 9) - (CHECK_ORDER[b.state] ?? 9));
  if (!checks.length && !failed.length) return null;
  const expanded = checksExpanded.has(pr.id);
  const shown = expanded ? checks : checks.slice(0, CHECKS_SHOWN);
  const flaky = new Map(failed.map((c) => [c.name, c.flaky]));
  const links = shown.map((c) => {
    const state = (c.state || 'PENDING').toLowerCase();
    const times = flaky.get(c.name) || 0;
    return el('button', {
      class: `check-dot ${state}`, type: 'button',
      title: `${CHECK_WORD[c.state] || c.state}: ${c.name}. Open on GitHub.`,
      // Runs hosted outside GitHub open the PR's Checks tab instead.
      onclick: () => openCheck(pr, c)
    }, [
      el('span', { class: 'dot', 'aria-hidden': 'true' }),
      el('span', { class: 'name', text: c.name }),
      feature('ciDetails') && c.state === 'FAILURE' && times > 0 ? el('span', {
        class: 'label flaky', text: 'flaky',
        title: `This check failed and then passed on the same commit ${times} time${times === 1 ? '' : 's'} in the last 30 days. Re-running it might be enough.`
      }) : null
    ]);
  });
  if (checks.length > CHECKS_SHOWN) {
    links.push(el('button', {
      class: 'text-btn checks-more', type: 'button', 'aria-expanded': String(expanded),
      text: expanded ? 'Show less' : `${checks.length - CHECKS_SHOWN} more`,
      onclick: () => { if (expanded) checksExpanded.delete(pr.id); else checksExpanded.add(pr.id); renderList(); }
    }));
  }
  const key = `${pr.id}|${pr.headOid}`;
  const open = checkOpen.has(key);
  const tools = [];
  if (feature('ciDetails') && failed.length) {
    tools.push(el('button', {
      class: 'text-btn details-toggle', type: 'button', 'aria-expanded': String(open),
      text: open ? 'Hide details' : 'Details',
      onclick: () => toggleCheckDetails(pr)
    }));
    const runs = [...new Set(failed.map((c) => c.runId).filter(Boolean))];
    if (runs.length) {
      tools.push(el('button', {
        class: 'inline-action', type: 'button', text: runs.length > 1 ? `Re-run failed jobs (${runs.length} runs)` : 'Re-run failed jobs',
        title: 'Run the failed GitHub Actions jobs again',
        onclick: (e) => rerunFailed(pr, runs, e.currentTarget)
      }));
    }
  }
  const passed = checks.filter((c) => c.state === 'SUCCESS').length;
  const line = el('div', { class: 'pr-checks', role: 'group', 'aria-label': `Checks: ${passed} of ${checks.length} passed` }, [...links, ...tools]);
  if (!open) return line;
  return el('div', {}, [line, checkPanel(pr, key)]);
}

async function toggleCheckDetails(pr) {
  const key = `${pr.id}|${pr.headOid}`;
  if (checkOpen.has(key)) {
    checkOpen.delete(key);
    renderList();
    return;
  }
  checkOpen.add(key);
  renderList();
  if (checkDetails.has(key)) return;
  checkDetails.set(key, { loading: true });
  const r = await window.api.checkDetails(pr.id);
  checkDetails.set(key, r);
  renderList();
}

/** The failing step and log excerpt for each failed check. */
function checkPanel(pr, key) {
  const d = checkDetails.get(key);
  if (!d || d.loading) return el('div', { class: 'check-panel muted', text: 'Loading check details…' });
  if (!d.ok) return el('div', { class: 'check-panel error', text: `Could not load check details: ${d.error}` });
  return el('div', { class: 'check-panel' }, d.checks.map((c) => el('div', { class: 'check-detail' }, [
    el('div', { class: 'check-head' }, [
      el('strong', { text: c.name }),
      c.step ? el('span', { class: 'muted', text: ` failed at “${c.step}”` }) : null,
      c.runAttempt > 1 ? el('span', { class: 'muted', text: ` · attempt ${c.runAttempt}` }) : null,
      el('span', { class: 'spacer' }),
      el('button', { class: 'text-btn', type: 'button', text: 'Open run', onclick: () => openCheck(pr, c) })
    ]),
    c.excerpt
      ? el('pre', { class: 'log', text: c.excerpt, tabindex: '0', 'aria-label': `Log excerpt for ${c.name}` })
      : el('p', { class: 'muted', text: c.error ? `Could not load the log: ${c.error}` : c.jobId ? 'The log is no longer available.' : 'This check runs outside GitHub Actions. Open it for details.' })
  ])));
}

async function rerunFailed(pr, runs, button) {
  if (button) button.disabled = true;
  for (const run of runs) {
    const r = await window.api.rerunFailed(pr.id, run);
    if (!r.ok) {
      toast(`Could not re-run the failed jobs: ${r.error}`, 'error');
      if (button) button.disabled = false;
      return;
    }
  }
  toast(`Re-running the failed jobs on #${pr.number}.`);
}

async function updateBranch(pr, button) {
  if (button) button.disabled = true;
  const r = await window.api.updateBranch(pr.id);
  if (r.ok) toast(`Updating ${pr.headRef} with the latest ${pr.baseRef}. Checks run again.`);
  else {
    toast(`Could not update the branch: ${r.error}`, 'error');
    if (button) button.disabled = false;
  }
}

async function retarget(pr, base, button) {
  if (button) button.disabled = true;
  const r = await window.api.retarget(pr.id, base);
  if (r.ok) toast(`#${pr.number} now merges into ${base}.`);
  else {
    toast(`Could not change the base branch: ${r.error}`, 'error');
    if (button) button.disabled = false;
  }
}

// ---------- Blocked on ----------

const escapeRe = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Why a PR waits, with logins replaced by profile names. */
function blockedReason(pr) {
  let text = pr.blocked?.reason || '';
  const logins = new Set([...(pr.blocked?.who || []), ...(pr.reReview || []).map((r) => r.login), ...(pr.requestedReviewers || [])]);
  for (const login of logins) text = text.replace(new RegExp(`(^|[\\s,])${escapeRe(login)}(?=$|[\\s,])`, 'g'), (m, pre) => pre + displayName(login));
  return text;
}

/** A short chip saying who the PR waits on, such as "On you" or "On Reed Hamilton". */
function blockedChip(pr) {
  const b = pr.blocked;
  if (!feature('blockedOn') || !b) return null;
  let text;
  let cls = b.kind;
  if (b.kind === 'reviewers') text = b.who.length === 1 ? `On ${displayName(b.who[0])}` : b.who.length ? `On ${b.who.length} reviewers` : 'On reviewers';
  else if (b.kind === 'author') { text = `On ${displayName(b.who[0] || pr.author)}`; cls = 'reviewers'; }
  else if (b.kind === 'ci') { text = b.who.length ? 'On you' : 'On CI'; cls = b.who.length ? 'you' : 'ci'; }
  else text = 'On you';
  return el('span', { class: `blocked ${cls}`, title: blockedReason(pr) }, [document.createTextNode(text)]);
}

// ---------- Changes to pull requests ----------

const toastEl = el('div', { class: 'toast', role: 'status', hidden: '' });
document.body.append(toastEl);
let toastTimer = null;

/** A short message at the bottom of the window. tone is 'ok' or 'error'. */
function toast(text, tone = 'ok') {
  clearTimeout(toastTimer);
  toastEl.textContent = text;
  toastEl.className = `toast ${tone}`;
  toastEl.hidden = false;
  toastTimer = setTimeout(() => { toastEl.hidden = true; }, tone === 'error' ? 8000 : 4000);
}

async function reRequestReview(pr, button) {
  if (button) button.disabled = true;
  const r = await window.api.reRequestReview(pr.id);
  if (r.ok) toast(`Asked ${names(r.logins)} to review #${pr.number} again.`);
  else {
    toast(`Could not ask for a review: ${r.error}`, 'error');
    if (button) button.disabled = false;
  }
}

async function setDraft(pr, draft) {
  const r = await window.api.setDraft(pr.id, draft);
  if (r.ok) toast(draft ? `#${pr.number} is a draft now.` : `#${pr.number} is ready for review.`);
  else toast(`Could not change #${pr.number}: ${r.error}`, 'error');
}

// ---------- Reviews ----------

const viewerLogin = () => String(current?.data?.viewer || '').toLowerCase();

/** Whether you can review this PR from here: someone else's PR, and not already approved by
 *  you on its latest commit. */
function canReview(pr) {
  if (!current?.data?.viewer || pr.author.toLowerCase() === viewerLogin()) return false;
  return !youApproved(pr);
}

/** Your approval on the PR's latest commit, if any. */
function youApproved(pr) {
  const mine = (pr.reviews || []).filter((r) => r.author.toLowerCase() === viewerLogin() && r.state !== 'COMMENTED');
  const last = mine[mine.length - 1];
  return last?.state === 'APPROVED' && (!last.commitOid || !pr.headOid || last.commitOid === pr.headOid);
}

let reviewFor = null;

const REVIEW_TEXT = {
  APPROVE: { button: 'Approve', placeholder: 'Leave a comment (optional)', hint: 'Approves the latest commit. If someone pushes first, GitHub turns the review down, and you can look again.' },
  COMMENT: { button: 'Comment', placeholder: 'Write a comment', hint: 'Posts a general comment without approving or asking for changes.' },
  REQUEST_CHANGES: { button: 'Request changes', placeholder: 'Say what needs to change', hint: 'Blocks merging until you approve or dismiss your review. A comment is required.' }
};

function reviewEvent() {
  return $('review-form').elements['review-event'].value;
}

function updateReviewForm() {
  const t = REVIEW_TEXT[reviewEvent()];
  const body = $('review-body');
  body.placeholder = t.placeholder;
  $('review-hint').textContent = t.hint;
  const submit = $('review-submit');
  submit.textContent = t.button;
  submit.disabled = reviewEvent() !== 'APPROVE' && !body.value.trim();
}

/** Opens the review dialog for a PR. event picks the starting choice. */
function openReview(pr, event = 'APPROVE') {
  reviewFor = pr;
  const f = $('review-form');
  f.elements['review-event'].value = event;
  $('review-body').value = '';
  $('review-pr').textContent = `${pr.repo.split('/').pop()} #${pr.number} · ${pr.title}`;
  $('review-status').textContent = '';
  $('review-status').className = 'test-result';
  updateReviewForm();
  $('review-dialog').showModal();
  (event === 'APPROVE' ? $('review-submit') : $('review-body')).focus();
}

$('review-form').addEventListener('input', updateReviewForm);
$('review-form').addEventListener('submit', async (e) => {
  if (e.submitter?.value === 'close') return;
  e.preventDefault();
  const pr = reviewFor;
  if (!pr) return;
  const event = reviewEvent();
  const submit = $('review-submit');
  submit.disabled = true;
  $('review-status').textContent = 'Sending…';
  const r = await window.api.submitReview(pr.id, event, $('review-body').value).catch((err) => ({ ok: false, error: String(err) }));
  if (!r.ok) {
    $('review-status').textContent = r.error;
    $('review-status').className = 'test-result fail';
    updateReviewForm();
    return;
  }
  $('review-dialog').close();
  toast({ APPROVE: `Approved #${pr.number}.`, COMMENT: `Commented on #${pr.number}.`, REQUEST_CHANGES: `Asked for changes on #${pr.number}.` }[event]);
});

/** Your review on someone else's PR, as a label. */
const YOUR_REVIEW = {
  APPROVED: { cls: 'approved', text: 'You approved an older commit', title: 'Commits were pushed after your approval. Approve again to cover the latest changes.' },
  CHANGES_REQUESTED: { cls: 'changes', text: 'You requested changes', title: 'It stays here until it merges or closes.' },
  COMMENTED: { cls: '', text: 'You commented', title: 'You left a review comment. It stays here until it merges or closes.' }
};

/** The buttons under a PR: Merge on yours, Approve and Review on other people's. */
function prActions(pr) {
  if (canMerge(pr)) {
    return el('div', { class: 'pr-actions' }, [
      el('button', {
        class: 'act-btn approve', type: 'button', title: `Merge into ${pr.baseRef} on GitHub`,
        onclick: () => openMerge(pr, 'merge')
      }, [icon('merged'), document.createTextNode(mergeLabel(pickMethod(pr)))])
    ]);
  }
  if (youApproved(pr) && pr.author.toLowerCase() !== viewerLogin()) {
    return el('div', { class: 'pr-actions' }, [el('span', { class: 'you-approved' }, [icon('check'), document.createTextNode('You approved')])]);
  }
  if (!canReview(pr)) return null;
  return el('div', { class: 'pr-actions' }, [
    el('button', { class: 'act-btn approve', type: 'button', title: 'Approve this pull request on GitHub', onclick: () => openReview(pr, 'APPROVE') }, [icon('check'), document.createTextNode('Approve')]),
    el('button', { class: 'act-btn', type: 'button', title: 'Comment or ask for changes', onclick: () => openReview(pr, 'COMMENT') }, [icon('comment'), document.createTextNode('Review')])
  ]);
}

// ---------- Merging ----------

const MERGE_TEXT = {
  MERGE: { label: 'Merge', hint: 'Adds all commits to the base branch with a merge commit.' },
  SQUASH: { label: 'Squash and merge', hint: 'Combines all commits into one commit on the base branch.' },
  REBASE: { label: 'Rebase and merge', hint: 'Adds each commit to the base branch, without a merge commit.' }
};
const mergeLabel = (method) => MERGE_TEXT[method]?.label || 'Merge';

/** The method to offer first: the one you used last in the repository, or the first allowed. */
function pickMethod(pr) {
  const allowed = pr.mergeMethods || [];
  return allowed.includes(pr.defaultMergeMethod) ? pr.defaultMergeMethod : allowed[0] || 'MERGE';
}

/** Your PR that GitHub would merge now: ready, or clean with nothing required. */
function canMerge(pr) {
  return isMine(pr) && pr.viewerCanUpdate && !pr.isDraft && (pr.mergeMethods || []).length > 0
    && (pr.readyToMerge || ['CLEAN', 'HAS_HOOKS', 'UNSTABLE'].includes(pr.mergeState));
}

/** Your PR that can wait for its requirements and merge by itself. */
const canAutoMerge = (pr) => isMine(pr) && pr.viewerCanUpdate && !pr.autoMerge && pr.autoMergeAllowed
  && pr.viewerCanEnableAutoMerge && (pr.mergeMethods || []).length > 0;

let mergeFor = null; // { pr, mode: 'merge' or 'auto' }

/** Opens the merge dialog. mode 'merge' merges now; 'auto' turns on auto-merge. */
function openMerge(pr, mode) {
  mergeFor = { pr, mode };
  const box = $('merge-methods');
  const first = pickMethod(pr);
  box.replaceChildren(...(pr.mergeMethods || []).map((m) => el('label', {}, [
    el('input', { type: 'radio', name: 'merge-method', value: m, checked: m === first ? '' : null }),
    el('span', { text: mergeLabel(m) })
  ])));
  $('merge-title').textContent = mode === 'auto' ? 'Turn on auto-merge' : 'Merge pull request';
  $('merge-pr').textContent = `${pr.repo.split('/').pop()} #${pr.number} · ${pr.title}`;
  $('merge-status').textContent = '';
  $('merge-status').className = 'test-result';
  updateMergeForm();
  $('merge-dialog').showModal();
  $('merge-submit').focus();
}

function mergeMethod() {
  return $('merge-form').elements['merge-method']?.value || pickMethod(mergeFor.pr);
}

function updateMergeForm() {
  if (!mergeFor) return;
  const { pr, mode } = mergeFor;
  const m = mergeMethod();
  $('merge-hint').textContent = mode === 'auto'
    ? `${MERGE_TEXT[m]?.hint || ''} GitHub merges it into ${pr.baseRef} after the required reviews and checks pass.`
    : `${MERGE_TEXT[m]?.hint || ''} Merges ${pr.headRef} into ${pr.baseRef}. If someone pushes first, GitHub stops the merge, and you can look again.`;
  $('merge-submit').textContent = mode === 'auto' ? `Turn on: ${mergeLabel(m)}` : mergeLabel(m);
}

$('merge-form').addEventListener('change', updateMergeForm);
$('merge-form').addEventListener('submit', async (e) => {
  if (e.submitter?.value === 'close') return;
  e.preventDefault();
  if (!mergeFor) return;
  const { pr, mode } = mergeFor;
  const method = mergeMethod();
  const submit = $('merge-submit');
  submit.disabled = true;
  $('merge-status').textContent = mode === 'auto' ? 'Turning on…' : 'Merging…';
  const r = await (mode === 'auto' ? window.api.setAutoMerge(pr.id, true, method) : window.api.mergePr(pr.id, method))
    .catch((err) => ({ ok: false, error: String(err) }));
  submit.disabled = false;
  if (!r.ok) {
    $('merge-status').textContent = r.error;
    $('merge-status').className = 'test-result fail';
    return;
  }
  $('merge-dialog').close();
  toast(mode === 'auto' ? `Auto-merge is on for #${pr.number}.` : `Merged #${pr.number} into ${pr.baseRef}.`);
});

async function disableAutoMerge(pr) {
  const r = await window.api.setAutoMerge(pr.id, false, null);
  if (r.ok) toast(`Auto-merge is off for #${pr.number}.`);
  else toast(`Could not turn off auto-merge: ${r.error}`, 'error');
}

// ---------- Adding reviewers ----------

let reviewersFor = null;

/** People who reviewed your other PRs in the same repository, most frequent first. */
function recentReviewers(pr) {
  const counts = new Map();
  for (const p of current.data.prs) {
    if (!isMine(p) || p.repo !== pr.repo) continue;
    for (const login of new Set([...(p.reviews || []).map((r) => r.author), ...(p.requestedReviewers || [])])) {
      counts.set(login, (counts.get(login) || 0) + 1);
    }
  }
  return [...counts.entries()].sort((a, b) => b[1] - a[1]).map(([login]) => login);
}

/** Opens the Add reviewers dialog, with people to pick from. */
async function openReviewers(pr) {
  reviewersFor = pr;
  $('reviewers-pr').textContent = `${pr.repo.split('/').pop()} #${pr.number} · ${pr.title}`;
  $('reviewers-input').value = '';
  $('reviewers-status').textContent = '';
  $('reviewers-status').className = 'test-result';
  const skip = new Set([pr.author, viewerLogin(), ...(pr.requestedReviewers || [])].map((l) => String(l).toLowerCase()));
  const fill = (logins) => {
    const box = $('reviewers-pick');
    const chosen = new Set([...box.querySelectorAll('input:checked')].map((i) => i.value));
    const list = [...new Set(logins)].filter((l) => !skip.has(l.toLowerCase()) && !/\[bot\]$/i.test(l));
    box.replaceChildren(...(list.length ? list.map((login) => el('label', { class: 'check' }, [
      el('input', { type: 'checkbox', value: login, checked: chosen.has(login) ? '' : null }),
      document.createTextNode(` ${displayName(login) === login ? login : `${displayName(login)} (${login})`}`)
    ])) : [el('small', { text: 'No suggestions. Type logins in the box.' })]));
  };
  const recent = recentReviewers(pr);
  fill(recent);
  $('reviewers-dialog').showModal();
  $('reviewers-input').focus();
  const r = await window.api.suggestReviewers(pr.id).catch(() => null);
  if (reviewersFor !== pr || !r?.ok) return;
  for (const p of r.people) if (p.name && current.people) current.people[p.login] ||= p.name;
  fill([...r.people.map((p) => p.login), ...recent]);
}

$('reviewers-form').addEventListener('submit', async (e) => {
  if (e.submitter?.value === 'close') return;
  e.preventDefault();
  const pr = reviewersFor;
  if (!pr) return;
  const typed = $('reviewers-input').value.split(/[\s,]+/).map((s) => s.trim().replace(/^@/, '')).filter(Boolean);
  const picked = [...$('reviewers-pick').querySelectorAll('input:checked')].map((i) => i.value);
  const names = [...new Set([...picked, ...typed])];
  const status = $('reviewers-status');
  if (!names.length) {
    status.textContent = 'Pick someone, or type a login.';
    status.className = 'test-result fail';
    return;
  }
  $('reviewers-submit').disabled = true;
  status.textContent = 'Sending…';
  status.className = 'test-result';
  const r = await window.api.addReviewers(pr.id, names).catch((err) => ({ ok: false, error: String(err) }));
  $('reviewers-submit').disabled = false;
  if (!r.ok) {
    status.textContent = r.error;
    status.className = 'test-result fail';
    return;
  }
  $('reviewers-dialog').close();
  toast(`Asked ${names.map((n) => displayName(n)).join(', ')} to review #${pr.number}.`);
});

// ---------- Copying ----------

/** Commands that check out a PR's branch: from the same repository, or from a fork. */
function checkoutCommand(pr) {
  const branch = pr.headRef;
  return pr.crossRepo
    ? `git fetch origin pull/${pr.number}/head:${branch} && git switch ${branch}`
    : `git fetch origin ${branch} && git switch ${branch}`;
}

async function copyAndSay(text, what) {
  if (await copyText(text)) toast(`Copied ${what}.`);
  else toast(`Could not copy ${what}.`, 'error');
}

let selectedId = null; // The PR picked with J and K.
let flash = { id: null, until: 0 }; // The PR opened from a notification, highlighted briefly.

// ---------- Row menu (snooze and mute) ----------

const menu = el('div', { class: 'menu', role: 'menu', hidden: '' });
document.body.append(menu);
let menuFor = null;

function closeMenu() {
  menu.hidden = true;
  menuFor?.setAttribute('aria-expanded', 'false');
  menuFor = null;
}

function snoozeInfo(prId) {
  const s = current?.snoozed?.[prId];
  if (!s) return null;
  if (s.until === null) return { text: 'Muted', title: 'No notifications until you unmute or it closes' };
  if (new Date(s.until).getTime() <= Date.now()) return null;
  const until = new Date(s.until);
  const sameDay = until.toDateString() === new Date().toDateString();
  const when = until.toLocaleString(undefined, sameDay ? { hour: 'numeric', minute: '2-digit' } : { weekday: 'short', hour: 'numeric', minute: '2-digit' });
  return { text: `Snoozed until ${when}`, title: 'No notifications until then' };
}

function openMenu(button, pr) {
  if (menuFor === button) { closeMenu(); return; }
  closeMenu();
  placeMenu(button, rowMenuItems(pr));
}

/** The row menu's items: changes on GitHub, copying, and snoozing. */
function rowMenuItems(pr) {
  const snoozed = !!snoozeInfo(pr.id);
  const item = (label, mode) => el('button', {
    type: 'button', role: 'menuitem', class: 'menu-item', text: label,
    onclick: () => { window.api.snooze(pr.id, mode); closeMenu(); }
  });
  const action = (label, run) => el('button', {
    type: 'button', role: 'menuitem', class: 'menu-item', text: label,
    onclick: () => { closeMenu(); run(); }
  });
  const items = [];
  // Changes on GitHub, for your own PRs.
  if (isMine(pr) && pr.viewerCanUpdate) {
    if (canMerge(pr)) items.push(action(`${mergeLabel(pickMethod(pr))}…`, () => openMerge(pr, 'merge')));
    if (pr.autoMerge && pr.viewerCanDisableAutoMerge !== false) items.push(action('Turn off auto-merge', () => disableAutoMerge(pr)));
    else if (canAutoMerge(pr)) items.push(action('Turn on auto-merge…', () => openMerge(pr, 'auto')));
    items.push(action('Add reviewers…', () => openReviewers(pr)));
    if (pr.reReview?.length) items.push(action(`Ask ${names(pr.reReview.map((r) => r.login))} to review again`, () => reRequestReview(pr)));
    if (feature('conflicts') && pr.mergeable !== 'CONFLICTING' && (pr.behindBy > 0 || pr.mergeState === 'BEHIND')) {
      items.push(action(`Update branch from ${pr.baseRef}`, () => updateBranch(pr)));
    }
    items.push(pr.isDraft
      ? action('Mark ready for review', () => setDraft(pr, false))
      : action('Convert to draft', () => setDraft(pr, true)));
    items.push(el('div', { class: 'menu-sep' }));
  }
  if (canReview(pr)) {
    items.push(action('Approve…', () => openReview(pr, 'APPROVE')));
    items.push(action('Request changes…', () => openReview(pr, 'REQUEST_CHANGES')));
    items.push(el('div', { class: 'menu-sep' }));
  }
  items.push(action('Copy link', () => copyAndSay(pr.url, `the link to #${pr.number}`)));
  if (pr.headRef) {
    items.push(action('Copy branch name', () => copyAndSay(pr.headRef, `the branch name ${pr.headRef}`)));
    items.push(action('Copy checkout command', () => copyAndSay(checkoutCommand(pr), `the command that checks out ${pr.headRef}`)));
  }
  items.push(el('div', { class: 'menu-sep' }));
  items.push(
    item('Snooze for 1 hour', '1h'),
    item('Snooze for 1 day', '1d'),
    item('Mute until it closes', 'mute')
  );
  if (snoozed) {
    items.push(item(current.snoozed[pr.id].until === null ? 'Unmute' : 'Stop snoozing', 'clear'));
  }
  const repoName = pr.repo.split('/').pop();
  items.push(repoMuted(pr.repo)
    ? action(`Unmute ${repoName}`, () => window.api.muteRepo(pr.repo, false))
    : action(`Mute all of ${repoName}`, () => {
      window.api.muteRepo(pr.repo, true);
      toast(`No notifications from ${pr.repo}. To undo, open the row menu or Settings.`);
    }));
  return items;
}

/** Shows the shared menu under a button, or above it when there's no room below. */
function placeMenu(button, items) {
  menu.replaceChildren(...items);
  menu.hidden = false;
  const r = button.getBoundingClientRect();
  const w = menu.offsetWidth;
  const h = menu.offsetHeight;
  menu.style.left = `${Math.max(8, r.right - w)}px`;
  menu.style.top = `${r.bottom + 4 + h > window.innerHeight ? r.top - h - 4 : r.bottom + 4}px`;
  button.setAttribute('aria-expanded', 'true');
  menuFor = button;
  menu.querySelector('button')?.focus();
}

/** Shows the shared menu at a point, such as where you right-clicked. anchor is the button the
 *  menu belongs to. */
function placeMenuAt(x, y, anchor, items) {
  menu.replaceChildren(...items);
  menu.hidden = false;
  const w = menu.offsetWidth;
  const h = menu.offsetHeight;
  menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - w - 8))}px`;
  menu.style.top = `${y + h > window.innerHeight - 8 ? Math.max(8, y - h) : y}px`;
  anchor.setAttribute('aria-expanded', 'true');
  menuFor = anchor;
  menu.querySelector('button')?.focus();
}

document.addEventListener('click', (e) => {
  if (menuFor && !menu.contains(e.target) && !menuFor.contains(e.target)) closeMenu();
});
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeMenu(); });

/** T-shirt size by lines changed, a common convention for review effort. */
function sizeLabel(lines) {
  if (lines < 10) return 'XS';
  if (lines < 100) return 'S';
  if (lines < 500) return 'M';
  if (lines < 1000) return 'L';
  return 'XL';
}

function row(pr) {
  const unread = current.unread[pr.id] || 0;
  const snooze = snoozeInfo(pr.id);
  const state = prState(pr);
  const ci = CI[pr.ciState];
  const [owner, name] = pr.repo.includes('/') ? pr.repo.split('/') : ['', pr.repo];

  const labels = [];
  if (snooze) labels.push(el('span', { class: 'label', text: snooze.text, title: snooze.title }));
  if (repoMuted(pr.repo)) labels.push(el('span', { class: 'label', text: 'Repository muted', title: 'No notifications from this repository. Unmute it from the row menu or Settings.' }));
  const threads = pr.threads || [];
  if (feature('threads') && threads.length) {
    const waiting = threads.filter((t) => t.lastAuthor.toLowerCase() !== String(current.data.viewer || '').toLowerCase()).length;
    labels.push(el('button', {
      class: `label threads${waiting ? ' waiting' : ''}`, type: 'button',
      text: `${threads.length} unresolved`,
      title: `${threads.length} unresolved review thread${threads.length === 1 ? '' : 's'}${waiting ? `, ${waiting} waiting on your reply` : ''}. Show them in Comments.`,
      onclick: () => showComments(pr.id)
    }));
  }
  if (pr.yourTurn) {
    labels.push(el('span', {
      class: 'label turn', text: 'Your turn',
      title: pr.relation === 'review-requested'
        ? 'Your review is requested'
        : pr.relation === 'reviewed'
          ? `${displayName(pr.author)} responded ${ago(pr.yourTurnSince)}, after your last review`
          : `A reviewer responded ${ago(pr.yourTurnSince)}, after your last comment or commit`
    }));
  }
  if (pr.stale) {
    labels.push(el('span', {
      class: 'label stale', text: `Quiet for ${ago(pr.lastActivityAt).replace(' ago', '')}`,
      title: `No comments, reviews, or commits since ${new Date(pr.lastActivityAt).toLocaleString()}`
    }));
  }
  // With the conflicts feature on, the branch line shows conflicts with a way to resolve them.
  if (pr.mergeable === 'CONFLICTING' && !feature('conflicts')) {
    labels.push(el('span', { class: 'label conflict', text: 'Merge conflict', title: 'This branch has conflicts that must be resolved' }));
  }
  const ap = approvalInfo(pr);
  if (pr.readyToMerge) {
    labels.push(el('span', { class: 'label ready', text: 'Ready to merge', title: 'Approved, checks passing, and no conflicts' }));
  } else if (ap.full) labels.push(el('span', { class: 'label approved', text: 'Approved' }));
  else if (ap.partial) {
    const required = feature('approvals') ? pr.rules?.requiredApprovals || 0 : 0;
    const of = required > 0 ? ` · ${pr.approvals} of ${required}` : ap.total > ap.approved.length ? ` · ${ap.approved.length} of ${ap.total}` : '';
    labels.push(el('span', {
      class: 'label partial', text: `Partially approved${of}`,
      title: `Approved by ${names(ap.approved)}. Branch rules still need more approvals or no change requests.`
    }));
  }
  if (pr.isDraft) labels.push(el('span', { class: 'label', text: 'Draft' }));
  if (pr.relation === 'review-requested') labels.push(el('span', { class: 'label', text: 'Review requested' }));
  const yours = YOUR_REVIEW[pr.viewerReview];
  // An approval on the latest commit shows as "You approved" next to the review buttons instead.
  if (pr.relation === 'reviewed' && yours && !youApproved(pr)) labels.push(el('span', { class: `label ${yours.cls}`, text: yours.text, title: yours.title }));
  if (pr.autoMerge) {
    labels.push(el('span', {
      class: 'label auto-merge', text: 'Auto-merge',
      title: `Merges with “${mergeLabel(pr.autoMerge.method)}” when the requirements are met. Turned on by ${names([pr.autoMerge.enabledBy])}.`
    }));
  }

  const lines = (pr.additions || 0) + (pr.deletions || 0);
  const size = el('span', {
    class: 'pr-size',
    title: `${pr.changedFiles} file${pr.changedFiles === 1 ? '' : 's'} changed · size ${sizeLabel(lines)}`
  }, [
    document.createTextNode('· '),
    el('span', { class: 'add', text: `+${pr.additions.toLocaleString()}` }),
    document.createTextNode(' '),
    el('span', { class: 'del', text: `−${pr.deletions.toLocaleString()}` })
  ]);
  // Grouped rows sit under a repository heading, so they show only the number.
  const meta = el('div', { class: 'pr-meta' }, [
    !grouping.on && owner ? el('span', { class: 'repo-owner', text: `${owner}/` }) : null,
    !grouping.on ? el('span', { class: 'repo-name', text: name }) : null,
    el('span', { class: 'num', text: grouping.on ? `#${pr.number}` : ` #${pr.number}` }),
    document.createTextNode(
      !isMine(pr)
        ? ` · opened ${ago(pr.createdAt)} by ${displayName(pr.author)} `
        : ` · opened ${ago(pr.createdAt)} `
    ),
    size
  ]);

  const side = el('div', { class: 'pr-side' }, [
    blockedChip(pr),
    // The check dots under the title replace the summary icon when there are checks to show.
    ci && !pr.checks?.length && !pr.failedChecks?.length ? el('span', { class: `side-item ci ${ci.cls}`, title: ci.label }, [icon(ci.icon, ci.label)]) : null,
    el('span', { class: 'side-item', title: `${pr.commentCount} comment${pr.commentCount === 1 ? '' : 's'}` }, [
      icon('comment'), document.createTextNode(String(pr.commentCount))
    ]),
    el('span', { class: 'side-time', title: `Updated ${ago(pr.updatedAt)}`, text: short(pr.updatedAt) }),
    unread ? el('button', {
      class: 'unread-dot', type: 'button',
      title: `${unread} new update${unread === 1 ? '' : 's'}. Mark as read.`,
      'aria-label': 'Mark as read',
      onclick: () => window.api.markRead(pr.id)
    }) : el('span', { class: 'unread-spacer' }),
    el('button', {
      class: 'icon-btn row-more', type: 'button', title: 'More actions', 'aria-label': `More actions for ${pr.title}`,
      'aria-haspopup': 'menu', 'aria-expanded': 'false',
      onclick: (e) => openMenu(e.currentTarget, pr)
    }, [icon('more')])
  ]);

  return el('li', { class: `pr${unread ? ' unread' : ''}${snooze ? ' snoozed' : ''}${pr.id === selectedId ? ' selected' : ''}${pr.id === flash.id && Date.now() < flash.until ? ' flash' : ''}`, 'data-id': pr.id }, [
    el('span', { class: `pr-state ${state.cls}`, title: state.label }, [icon(state.icon, state.label)]),
    el('div', { class: 'pr-main' }, [
      el('div', {}, [
        el('button', {
          class: 'pr-title', type: 'button', text: pr.title,
          title: unread ? `${unread} new update${unread === 1 ? '' : 's'}. Open on GitHub.` : 'Open on GitHub',
          onclick: () => window.api.openPr(pr.url, pr.id)
        }),
        ...labels
      ]),
      meta,
      checksLine(pr),
      reviewSummary(pr),
      branchLine(pr),
      prActions(pr)
    ]),
    side
  ]);
}

function emptyState(title, text) {
  return el('li', { class: 'empty' }, [el('strong', { text: title }), document.createTextNode(text)]);
}

/** Placeholder rows shaped like PR rows, shown until the first check finishes. */
function skeletonRows(n) {
  const rows = [];
  for (let i = 0; i < n; i += 1) {
    rows.push(el('li', { class: 'skeleton-row', 'aria-hidden': 'true' }, [
      el('span', { class: 'sk sk-dot' }),
      el('span', { class: 'sk-lines' }, [
        el('span', { class: `sk sk-title w${i % 3}` }),
        el('span', { class: 'sk sk-meta' })
      ]),
      el('span', { class: 'sk sk-chip' })
    ]));
  }
  return rows;
}

// ---------- Grouping by repository ----------

// Grouping and collapsed groups are per-viewer preferences, kept in browser storage.
// Storage can be unavailable, so every read and write is guarded and defaults apply.
const grouping = { on: false, collapsed: new Set() };
try {
  // Keys named prd.* are from before the app was renamed.
  const read = (key) => localStorage.getItem(`mw.${key}`) ?? localStorage.getItem(`prd.${key}`);
  grouping.on = read('groupByRepo') === '1';
  grouping.collapsed = new Set(JSON.parse(read('collapsedRepos') || '[]'));
} catch { /* defaults */ }

function saveGrouping() {
  try {
    localStorage.setItem('mw.groupByRepo', grouping.on ? '1' : '0');
    localStorage.setItem('mw.collapsedRepos', JSON.stringify([...grouping.collapsed]));
  } catch { /* not saved; still works for this session */ }
}

function setGrouping(on) {
  grouping.on = on;
  $('group-toggle').setAttribute('aria-pressed', String(on));
  saveGrouping();
  renderList();
}

function toggleGroup(repo) {
  if (grouping.collapsed.has(repo)) grouping.collapsed.delete(repo);
  else grouping.collapsed.add(repo);
  saveGrouping();
  renderList();
}

function groupHeader(repo, list, collapsed) {
  const [owner, name] = repo.includes('/') ? repo.split('/') : ['', repo];
  const unread = list.filter((pr) => current.unread[pr.id]).length;
  const turn = list.filter((pr) => pr.yourTurn).length;
  const notes = [];
  if (turn) notes.push(el('span', { class: 'label turn', text: `${turn} your turn` }));
  if (unread) notes.push(el('span', { class: 'group-unread', title: `${unread} with new activity`, 'aria-label': `${unread} with new activity` }));
  return el('li', { class: 'group-head' }, [
    el('button', {
      type: 'button', class: 'group-toggle', 'aria-expanded': String(!collapsed),
      title: collapsed ? 'Show pull requests' : 'Hide pull requests',
      onclick: () => toggleGroup(repo)
    }, [
      el('span', { class: `chev${collapsed ? '' : ' open'}` }, [icon('chevron')]),
      el('span', {}, [
        owner ? el('span', { class: 'repo-owner', text: `${owner}/` }) : null,
        el('span', { class: 'repo-name', text: name })
      ]),
      el('span', { class: 'count', text: String(list.length) })
    ]),
    ...notes
  ]);
}

/** PRs in the selected tab that match the search. */
function viewPrs() {
  const q = $('search').value.trim().toLowerCase();
  const test = currentFilter()[2];
  return current.data.prs
    .filter((pr) => test(pr, current))
    .filter((pr) => !q || pr.title.toLowerCase().includes(q) || pr.repo.toLowerCase().includes(q));
}

/** Fills one list with rows, grouped by repository when grouping is on, or with `empty`. */
function fillList(wrap, prs, empty) {
  wrap.replaceChildren();
  if (!prs.length) {
    wrap.append(...empty);
    return;
  }
  if (!grouping.on) {
    for (const pr of prs) wrap.append(row(pr));
    return;
  }
  // Groups appear in the order of their first PR, so the chosen sort still applies across groups.
  const groups = new Map();
  for (const pr of prs) {
    if (!groups.has(pr.repo)) groups.set(pr.repo, []);
    groups.get(pr.repo).push(pr);
  }
  for (const [repo, list] of groups) {
    const collapsed = grouping.collapsed.has(repo);
    wrap.append(groupHeader(repo, list, collapsed));
    if (!collapsed) for (const pr of list) wrap.append(row(pr));
  }
}

/** What an empty list shows: loading rows, an error, or why nothing matches. */
function emptyRows(q, title, text) {
  const { data } = current;
  if (!data.lastUpdated && data.error) return [emptyState('Could not load pull requests', 'Check the message above, or review your settings.')];
  if (!data.lastUpdated) return skeletonRows(3);
  if (q) return [emptyState('No matches', 'No pull requests match your search.')];
  return [emptyState(title, text)];
}

function renderList() {
  const q = $('search').value.trim().toLowerCase();
  const sort = $('sort').value;
  const prs = viewPrs()
    .sort((a, b) => {
      if (sort === 'created') return b.createdAt.localeCompare(a.createdAt);
      if (sort === 'repo') return a.repo.localeCompare(b.repo) || a.number - b.number;
      return b.updatedAt.localeCompare(a.updatedAt);
    });

  // Rows are rebuilt, so a menu opened on an old row must close.
  closeMenu();
  const on = splitActive();
  applySplit(on);
  const approvedView = filter === 'approved';
  const mine = prs.filter(isMine);
  const others = prs.filter((p) => !isMine(p));
  const heads = approvedView ? ['Your approved pull requests', 'Approved by you'] : ['Your pull requests', 'Reviews'];
  if (!on) {
    // Approved splits into your PRs and the ones you approved, even without the split panes.
    if (approvedView && mine.length && others.length) {
      fillList($('cards'), mine, []);
      $('cards').prepend(sectionHead(heads[0], mine.length));
      const rest = el('ul', {});
      fillList(rest, others, []);
      $('cards').append(sectionHead(heads[1], others.length), ...rest.children);
      return;
    }
    const none = current.data.prs.length
      ? ['Nothing here', 'No pull requests match this view.']
      : ['No open pull requests', 'Pull requests you open will appear here.'];
    fillList($('cards'), prs, emptyRows(q, ...none));
    return;
  }
  $('pane-mine-title').textContent = heads[0];
  $('pane-review-title').textContent = heads[1];
  $('pane-mine-count').textContent = String(mine.length);
  $('pane-review-count').textContent = String(others.length);
  fillList($('cards'), mine, emptyRows(q, 'Nothing here', approvedView ? 'None of your pull requests have an approval yet.' : 'None of your pull requests are in this view.'));
  fillList($('review-cards'), others, emptyRows(q, approvedView ? 'Nothing approved' : 'Nothing to review',
    approvedView ? 'Pull requests you approve stay here until they merge or close.'
      : filter === 'all' ? 'Pull requests that ask for your review, and the ones you reviewed, appear here until they merge or close.'
        : 'None of them are in this view.'));
}

/** A heading inside a list, such as "Approved by you". */
function sectionHead(text, count) {
  return el('li', { class: 'section-head' }, [el('h2', { text }), el('span', { class: 'count', text: String(count) })]);
}

// ---------- Split panes ----------

// Your PRs on top, PRs that need your review below. Split and the divider's position are
// per-viewer preferences, kept in browser storage when available.
const split = { on: true, ratio: 0.6 };
try {
  const on = localStorage.getItem('mw.split');
  if (on !== null) split.on = on === '1';
  const r = Number.parseFloat(localStorage.getItem('mw.splitRatio'));
  if (r >= 0.15 && r <= 0.85) split.ratio = r;
} catch { /* defaults */ }

/** Split needs review requests, which Settings can turn off. */
const splitActive = () => split.on && !!current?.settings?.includeReviewRequests;

function applySplit(on) {
  const box = $('list-split');
  box.classList.toggle('split', on);
  box.style.setProperty('--top', `${split.ratio}fr`);
  box.style.setProperty('--bottom', `${1 - split.ratio}fr`);
  for (const head of box.querySelectorAll('.pane-head')) head.hidden = !on;
  $('splitter').hidden = !on;
  $('pane-review').hidden = !on;
  $('splitter').setAttribute('aria-valuenow', String(Math.round(split.ratio * 100)));
  const toggle = $('split-toggle');
  toggle.hidden = !current?.settings?.includeReviewRequests;
  toggle.setAttribute('aria-pressed', String(on));
  if (!on) $('review-cards').replaceChildren();
}

function saveSplit() {
  try {
    localStorage.setItem('mw.split', split.on ? '1' : '0');
    localStorage.setItem('mw.splitRatio', String(split.ratio));
  } catch { /* not saved; still works for this session */ }
}

function setSplit(on) {
  split.on = on;
  saveSplit();
  renderList();
}

function setRatio(r) {
  split.ratio = Math.min(0.85, Math.max(0.15, r));
  applySplit(splitActive());
}

$('split-toggle').addEventListener('click', () => setSplit(!split.on));
$('splitter').setAttribute('aria-valuemin', '15');
$('splitter').setAttribute('aria-valuemax', '85');
$('splitter').addEventListener('pointerdown', (e) => {
  const bar = $('splitter');
  const box = $('list-split').getBoundingClientRect();
  bar.setPointerCapture(e.pointerId);
  bar.classList.add('dragging');
  const move = (ev) => setRatio((ev.clientY - box.top) / (box.height - bar.offsetHeight));
  const up = () => {
    bar.classList.remove('dragging');
    bar.removeEventListener('pointermove', move);
    bar.removeEventListener('pointerup', up);
    bar.removeEventListener('pointercancel', up);
    saveSplit();
  };
  bar.addEventListener('pointermove', move);
  bar.addEventListener('pointerup', up);
  bar.addEventListener('pointercancel', up);
  e.preventDefault();
});
$('splitter').addEventListener('keydown', (e) => {
  const step = { ArrowUp: -0.05, ArrowDown: 0.05 }[e.key];
  if (step) setRatio(split.ratio + step);
  else if (e.key === 'Home') setRatio(0.15);
  else if (e.key === 'End') setRatio(0.85);
  else return;
  e.preventDefault();
  e.stopPropagation();
  saveSplit();
});
// Double-click puts the divider back in the middle.
$('splitter').addEventListener('dblclick', () => { setRatio(0.5); saveSplit(); });

// ---------- Activity ----------

const ACTIVITY = {
  review_requested: { icon: 'eye', verb: 'asked for your review' },
  ready_to_merge: { icon: 'merged', verb: 'ready to merge' },
  comment: { icon: 'comment', verb: 'commented' },
  review_comment: { icon: 'comment', verb: 'reviewed' },
  approved: { icon: 'check', verb: 'approved' },
  changes_requested: { icon: 'x', verb: 'requested changes' },
  ci_failed: { icon: 'x', verb: 'checks failed' },
  conflict: { icon: 'x', verb: 'merge conflicts' },
  stale: { icon: 'dot', verb: 'no recent activity' },
  merged: { icon: 'merged', verb: 'Merged' },
  closed: { icon: 'closed', verb: 'Closed' }
};

// The side panel shows a few entries per section, so the sections below stay in view.
const SIDE_PREVIEW = 8;
const sideExpanded = new Set();

/** A Show all or Show fewer button for a section with more entries than the preview. */
function moreButton(key, total, list) {
  if (total <= SIDE_PREVIEW) return;
  const open = sideExpanded.has(key);
  list.append(el('li', { class: 'side-more' }, [el('button', {
    type: 'button', class: 'text-btn', text: open ? 'Show fewer' : `Show all ${total}`,
    onclick: () => { if (open) sideExpanded.delete(key); else sideExpanded.add(key); renderSide(); }
  })]));
}

function renderActivity() {
  const list = $('activity-list');
  list.replaceChildren();
  $('activity-count').textContent = current.activity.length ? String(current.activity.length) : '';
  if (!current.activity.length) {
    list.append(el('li', { class: 'activity-empty', text: 'Comments, reviews, and merges on your pull requests appear here.' }));
    return;
  }
  const shown = sideExpanded.has('activity') ? current.activity.slice(0, 100) : current.activity.slice(0, SIDE_PREVIEW);
  for (const e of shown) {
    const a = ACTIVITY[e.type] || { icon: 'dot', verb: e.type };
    // summary covers grouped activity, such as "approved and left 2 review comments".
    const what = e.summary || a.verb;
    const line = e.actor
      ? el('div', { class: 'act-line' }, [el('strong', { text: displayName(e.actor), title: e.actor }), document.createTextNode(` ${what}`)])
      : el('div', { class: 'act-line' }, [el('strong', { text: what.charAt(0).toUpperCase() + what.slice(1) })]);
    list.append(el('li', {}, [
      el('button', {
        class: 'activity-item', type: 'button', title: 'Open on GitHub',
        onclick: () => e.url && window.api.openPr(e.url, e.prId)
      }, [
        el('span', { class: `act-icon ${e.type}` }, [icon(a.icon)]),
        el('div', {}, [
          line,
          e.excerpt ? el('div', { class: 'act-quote', text: e.excerpt, title: e.excerpt }) : null,
          el('div', { class: 'act-title', text: e.title, title: e.title }),
          el('div', { class: 'act-pr', text: `${e.repo.split('/').pop()} #${e.number} · ${ago(e.at)}`, title: `${e.repo}#${e.number} · ${new Date(e.at).toLocaleString()}` })
        ])
      ])
    ]));
  }
  moreButton('activity', Math.min(current.activity.length, 100), list);
}

// ---------- Latest commits ----------

/** The newest commit on each PR in the selected tab, newest first, with its branches. */
function renderCommits() {
  const list = $('commit-list');
  list.replaceChildren();
  const tab = currentFilter()[1];
  const searching = !!$('search').value.trim();
  $('commits-note').textContent = searching ? `${tab}, matching your search` : tab;
  const prs = viewPrs()
    .filter((pr) => pr.headOid)
    .sort((a, b) => String(b.lastCommitAt || '').localeCompare(String(a.lastCommitAt || '')));
  $('commits-count').textContent = prs.length ? String(prs.length) : '';
  if (!prs.length) {
    list.append(el('li', { class: 'activity-empty', text: current.data.lastUpdated ? 'No pull requests in this tab.' : 'Loading.' }));
    return;
  }
  const shown = sideExpanded.has('commits') ? prs : prs.slice(0, SIDE_PREVIEW);
  for (const pr of shown) {
    const sha = String(pr.headOid).slice(0, 7);
    const who = pr.lastCommitAuthor ? displayName(pr.lastCommitAuthor) : '';
    list.append(el('li', {}, [
      el('button', {
        class: 'activity-item', type: 'button', title: `Open commit ${sha} of ${pr.repo}#${pr.number} on GitHub`,
        onclick: () => window.api.openPr(`${pr.url}/commits/${pr.headOid}`)
      }, [
        el('span', { class: 'act-icon' }, [icon('commit')]),
        el('div', {}, [
          el('div', { class: 'act-title', text: pr.lastCommitMessage || '(no message)', title: pr.lastCommitMessage || '' }),
          el('div', { class: 'act-pr', text: `${pr.repo.split('/').pop()} #${pr.number}${who ? ` · ${who}` : ''}`, title: `${pr.repo}#${pr.number}: ${pr.title}` }),
          el('div', { class: 'branch-line', title: `${pr.headRef} into ${pr.baseRef}` }, [
            icon('branch'),
            el('span', { class: 'branch', text: pr.headRef || '?' }),
            el('span', { class: 'arrow', text: '→', 'aria-label': 'into' }),
            el('span', { class: 'branch', text: pr.baseRef || '?' }),
            el('span', { class: 'sha', text: sha })
          ]),
          el('div', { class: 'act-time', text: ago(pr.lastCommitAt) })
        ])
      ])
    ]));
  }
  moreButton('commits', prs.length, list);
}

// ---------- Merged ----------

/** Your PRs merged in the last 1 to 7 days, grouped by repository, newest group first. */
function renderMerged() {
  const wrap = $('merged-list');
  wrap.replaceChildren();
  const days = current.settings.mergedDays || 1;
  const merged = current.merged || [];
  $('merged-note').textContent = days === 1 ? 'Last 24 hours' : `Last ${days} days`;
  $('merged-count').textContent = merged.length ? String(merged.length) : '';
  if (!merged.length) {
    wrap.append(el('p', { class: 'activity-empty', text: days === 1 ? 'No pull requests merged in the last 24 hours.' : `No pull requests merged in the last ${days} days.` }));
    return;
  }
  const groups = new Map();
  for (const m of merged) {
    if (!groups.has(m.repo)) groups.set(m.repo, []);
    groups.get(m.repo).push(m);
  }
  for (const [repo, items] of groups) {
    const [owner, name] = repo.includes('/') ? repo.split('/') : ['', repo];
    wrap.append(el('div', { class: 'merged-repo' }, [
      el('span', {}, [
        owner ? el('span', { class: 'repo-owner', text: `${owner}/` }) : null,
        el('span', { class: 'repo-name', text: name })
      ]),
      el('span', { class: 'count', text: String(items.length) })
    ]));
    const ol = el('ol', { class: 'side-list' });
    for (const m of items) {
      const by = m.mergedBy ? ` by ${displayName(m.mergedBy)}` : '';
      ol.append(el('li', {}, [
        el('button', {
          class: 'activity-item', type: 'button', title: `Open ${m.repo}#${m.number} on GitHub`,
          onclick: () => window.api.openPr(m.url)
        }, [
          el('span', { class: 'act-icon merged' }, [icon('merged')]),
          el('div', {}, [
            el('div', { class: 'act-title', text: m.title, title: m.title }),
            el('div', { class: 'act-pr', text: `#${m.number}${m.headRef ? ` · ${m.headRef} → ${m.baseRef}` : ''}` }),
            el('div', { class: 'act-time', text: `Merged ${ago(m.mergedAt)}${by}`, title: new Date(m.mergedAt).toLocaleString() }),
            releaseChips(m)
          ])
        ])
      ]));
    }
    wrap.append(ol);
  }
}

/** Where a merged PR went: the first release that contains it, and live environments. */
function releaseChips(m) {
  if (!feature('releases')) return null;
  const chips = [];
  if (m.releasedIn) chips.push(el('span', { class: 'label released', text: `Released in ${m.releasedIn}`, title: `The ${m.releasedIn} release contains this merge` }));
  for (const env of m.deployedTo || []) {
    chips.push(el('span', { class: 'label live', text: `Live on ${env}`, title: `The latest successful deployment to ${env} contains this merge` }));
  }
  if (!chips.length) chips.push(el('span', { class: 'label', text: 'Not released yet', title: 'No release or successful deployment contains this merge yet. Checked every 15 minutes.' }));
  return el('div', { class: 'release-line' }, chips);
}

// ---------- Comments view ----------

let commentsFocus = null; // The PR to scroll to when the view opens from a row.
let hideReplied = false;
try { hideReplied = localStorage.getItem('mw.hideReplied') === '1'; } catch { /* default */ }

const repliedLast = (t) => t.lastAuthor.toLowerCase() === String(current?.data?.viewer || '').toLowerCase();

/** Your PRs with unresolved threads, most recent activity first. */
function threadPrs() {
  return current.data.prs
    .filter((pr) => pr.relation === 'author' && (pr.threads || []).length)
    .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

function renderCommentsTab() {
  const on = feature('threads');
  $('comments-tab').hidden = !on;
  if (!on && view === 'comments') setView('prs');
  const waiting = on ? threadPrs().flatMap((pr) => pr.threads).filter((t) => !repliedLast(t)).length : 0;
  $('comments-count').textContent = waiting ? String(waiting) : '';
  $('comments-tab').title = waiting ? `${waiting} review thread${waiting === 1 ? '' : 's'} waiting on your reply` : 'Unresolved review threads';
}

// Which comments the view shows: "threads" (unresolved review threads on your PRs) or "all"
// (conversation comments and reviews on every PR in the list).
let commentsMode = 'threads';
try { if (localStorage.getItem('mw.commentsMode') === 'all') commentsMode = 'all'; } catch { /* default */ }
const textOpen = new Set(); // Long comments shown in full, by key.
const earlierOpen = new Set(); // Threads and PRs showing their earlier comments.

/** Comments longer than this show their start and a Show more button. */
const LONG_CHARS = 600;
const LONG_LINES = 8;
/** All comments shows this many of each PR's latest comments until you ask for the rest. */
const FEED_PREVIEW = 4;

const who = (login) => (login.toLowerCase() === String(current?.data?.viewer || '').toLowerCase() ? 'You' : displayName(login));

/** Comment text, cut after a few lines with a Show more button. key remembers the choice. */
function commentText(text, key) {
  if (!text) return el('p', { class: 'cm-text muted', text: '(no text)' });
  const lines = text.split('\n');
  const long = text.length > LONG_CHARS || lines.length > LONG_LINES;
  const open = !long || textOpen.has(key);
  let shown = text;
  if (!open) {
    // Cut at a line break when it can, and mark only a cut inside a line with an ellipsis.
    shown = lines.slice(0, LONG_LINES).join('\n');
    if (shown.length > LONG_CHARS) shown = `${shown.slice(0, LONG_CHARS).trimEnd()}…`;
  }
  return el('div', { class: 'cm-textwrap' }, [
    el('p', { class: 'cm-text', text: shown }),
    long ? el('button', {
      class: 'text-btn cm-more', type: 'button', text: open ? 'Show less' : 'Show more', 'aria-expanded': String(open),
      onclick: () => { if (open) textOpen.delete(key); else textOpen.add(key); renderComments(); }
    }) : null
  ]);
}

/** A button that shows a thread's or PR's earlier comments. */
function earlierButton(key, n, word, many) {
  return el('li', { class: 'cm-earlier' }, [el('button', {
    class: 'text-btn', type: 'button', text: `Show ${n} earlier ${n === 1 ? word : many}`,
    onclick: () => { earlierOpen.add(key); renderComments(); }
  })]);
}

function renderComments() {
  if (view !== 'comments') return;
  const list = $('cm-list');
  // A reply being typed keeps its focus and cursor when the list redraws.
  const typing = document.activeElement?.classList.contains('reply-body') ? document.activeElement : null;
  const caret = typing ? [typing.id, typing.selectionStart, typing.selectionEnd] : null;
  const scroll = list.scrollTop;
  list.replaceChildren();
  $('cm-hide-wrap').hidden = commentsMode !== 'threads';
  for (const r of document.querySelectorAll('input[name="cm-mode"]')) r.checked = r.value === commentsMode;
  if (commentsMode === 'all') fillAllComments(list); else fillThreads(list);
  const focused = commentsFocus && list.querySelector(`.cm-pr[data-id="${CSS.escape(commentsFocus)}"]`);
  if (focused) focused.scrollIntoView({ block: 'start' });
  else list.scrollTop = scroll;
  commentsFocus = null;
  const area = caret && document.getElementById(caret[0]);
  if (area) {
    area.focus({ preventScroll: true });
    area.setSelectionRange(caret[1], caret[2]);
  }
}

function fillThreads(list) {
  const prs = threadPrs();
  const all = prs.flatMap((pr) => pr.threads);
  const replied = all.filter(repliedLast).length;
  $('cm-note').textContent = all.length
    ? `${all.length} unresolved on ${plural(prs.length, 'pull request')}${replied ? ` · you replied last on ${replied}` : ''}`
    : '';
  if (!all.length) {
    list.append(el('div', { class: 'empty' }, [
      el('strong', { text: current.data.lastUpdated ? 'Nothing to address' : 'Loading' }),
      document.createTextNode(current.data.lastUpdated ? 'Unresolved review threads on your pull requests appear here.' : '')
    ]));
    return;
  }
  for (const pr of prs) {
    const threads = pr.threads.filter((t) => !hideReplied || !repliedLast(t));
    if (!threads.length) continue;
    const rule = pr.rules?.threadsResolved;
    list.append(el('section', { class: `panel cm-pr${pr.id === commentsFocus ? ' flash' : ''}`, 'data-id': pr.id }, [
      el('div', { class: 'cm-head' }, [
        el('button', { class: 'pr-title', type: 'button', text: pr.title, title: 'Open on GitHub', onclick: () => window.api.openPr(pr.url, pr.id) }),
        el('span', { class: 'cm-meta', text: `${pr.repo.split('/').pop()} #${pr.number}` }),
        rule ? el('span', { class: 'label stale', text: 'Must be resolved to merge', title: `The branch rules for ${pr.baseRef} require resolved review threads` }) : null
      ]),
      el('ol', { class: 'cm-threads' }, threads.map((t) => threadItem(pr, t)))
    ]));
  }
}

/** One reply in a thread. */
function replyItem(c, key) {
  return el('li', { class: 'cm-reply' }, [
    el('div', { class: 'cm-line' }, [
      el('strong', { text: who(c.author), title: c.author }),
      el('span', { class: 'act-time', text: ago(c.createdAt), title: new Date(c.createdAt).toLocaleString() })
    ]),
    commentText(c.body, key)
  ]);
}

function threadItem(pr, t) {
  const where = t.line ? `${t.path}:${t.line}` : t.path;
  const mine = repliedLast(t);
  // Data saved before comment text existed has only the first comment.
  const comments = t.comments?.length ? t.comments : [{ author: t.author, body: t.body, createdAt: t.createdAt, url: t.url }];
  const [first, ...replies] = comments;
  // A long thread shows its latest reply until you ask for the earlier ones.
  const hidden = replies.length > 3 && !earlierOpen.has(t.id) ? replies.length - 1 : 0;
  const beyond = Math.max(0, t.replies + 1 - comments.length);
  const last = t.comments?.length ? '' : t.replies ? `${t.replies} repl${t.replies === 1 ? 'y' : 'ies'} · last by ${mine ? 'you' : displayName(t.lastAuthor)} ${ago(t.lastAt)}` : '';
  return el('li', { class: `cm-thread${mine ? ' replied' : ''}` }, [
    el('span', { class: 'act-icon' }, [icon('comment')]),
    el('div', { class: 'cm-body' }, [
      el('div', { class: 'cm-line' }, [
        el('strong', { text: who(t.author), title: t.author }),
        el('span', { class: 'cm-path', text: where, title: where }),
        t.outdated ? el('span', { class: 'label', text: 'Outdated', title: 'The code this comment is on has changed since' }) : null,
        el('span', { class: 'act-time', text: ago(t.createdAt), title: new Date(t.createdAt).toLocaleString() })
      ]),
      commentText(first.body, `${t.id}:0`),
      replies.length ? el('ol', { class: 'cm-replies', 'aria-label': 'Replies' }, [
        hidden ? earlierButton(t.id, hidden, 'reply', 'replies') : null,
        ...replies.slice(hidden).map((c, i) => replyItem(c, `${t.id}:${hidden + i + 1}`))
      ]) : null,
      beyond ? el('p', { class: 'cm-beyond muted', text: `${beyond} more on GitHub` }) : null,
      el('div', { class: 'cm-foot' }, [
        el('span', { class: 'muted', text: last || (replies.length ? (mine ? 'You replied last' : '') : 'No replies yet') }),
        el('span', { class: 'spacer' }),
        el('button', { class: 'text-btn', type: 'button', text: 'Open', onclick: () => window.api.openPr(t.url || pr.url, pr.id) }),
        replyOpen.has(t.id) ? null : el('button', {
          class: 'inline-action', type: 'button', text: 'Reply', title: 'Reply in this thread on GitHub',
          onclick: () => { replyOpen.add(t.id); renderComments(); $(`reply-${t.id}`)?.focus(); }
        }),
        t.viewerCanResolve ? el('button', {
          class: 'inline-action', type: 'button', text: 'Resolve',
          title: 'Mark this thread as resolved on GitHub',
          onclick: (e) => resolveThread(pr, t, e.currentTarget)
        }) : null
      ]),
      replyOpen.has(t.id) ? replyForm(pr, t) : null
    ])
  ]);
}

// ---------- All comments ----------

const REVIEW_STATES = {
  APPROVED: { cls: 'approved', text: 'Approved', icon: 'check' },
  CHANGES_REQUESTED: { cls: 'changes', text: 'Requested changes', icon: 'x' },
  COMMENTED: { cls: '', text: 'Reviewed', icon: 'comment' },
  DISMISSED: { cls: '', text: 'Dismissed', icon: 'dot' }
};

/** A PR's conversation comments and reviews, oldest first. A review that only replied in a
 *  thread shows that reply's text, when the thread is still open. */
function conversation(pr) {
  const items = (pr.comments || []).map((c) => ({ id: c.id, author: c.author, at: c.createdAt, url: c.url, body: c.body || '' }));
  const inline = new Map();
  for (const t of pr.threads || []) {
    for (const c of t.comments || []) {
      if (c.reviewId && !inline.has(c.reviewId)) inline.set(c.reviewId, { body: c.body, path: t.path });
    }
  }
  for (const r of pr.reviews || []) {
    if (!REVIEW_STATES[r.state] || !r.submittedAt) continue;
    const reply = !r.body && inline.get(r.id);
    items.push({ id: r.id, author: r.author, at: r.submittedAt, url: r.url, body: r.body || reply?.body || '', state: r.state, path: reply?.path, count: r.commentCount || 0 });
  }
  return items.sort((a, b) => a.at.localeCompare(b.at));
}

function feedItem(pr, it) {
  const st = it.state && REVIEW_STATES[it.state];
  const mine = who(it.author) === 'You';
  // An approval without a summary needs no text: its label says it all.
  const note = it.count ? `Left ${it.count} review comment${it.count === 1 ? '' : 's'}` : st ? '' : 'No text';
  return el('li', { class: `cm-thread${mine ? ' mine' : ''}` }, [
    el('span', { class: `act-icon ${st ? { APPROVED: 'approved', CHANGES_REQUESTED: 'changes_requested' }[it.state] || '' : ''}` }, [icon(st ? st.icon : 'comment')]),
    el('div', { class: 'cm-body' }, [
      el('div', { class: 'cm-line' }, [
        el('strong', { text: who(it.author), title: it.author }),
        st ? el('span', { class: `label ${st.cls}`, text: st.text }) : null,
        it.path ? el('span', { class: 'cm-path', text: it.path, title: it.path }) : null,
        el('span', { class: 'act-time', text: ago(it.at), title: new Date(it.at).toLocaleString() }),
        el('span', { class: 'spacer' }),
        it.url || pr.url ? el('button', { class: 'text-btn', type: 'button', text: 'Open', title: 'Open on GitHub', onclick: () => window.api.openPr(it.url || pr.url, pr.id) }) : null
      ]),
      it.body ? commentText(it.body, `${pr.id}:${it.id}`) : note ? el('p', { class: 'cm-text muted', text: note }) : null
    ])
  ]);
}

function fillAllComments(list) {
  const prs = current.data.prs
    .map((pr) => ({ pr, items: conversation(pr) }))
    .filter((x) => x.items.length)
    .sort((a, b) => b.items[b.items.length - 1].at.localeCompare(a.items[a.items.length - 1].at));
  const total = prs.reduce((n, x) => n + x.items.length, 0);
  const reviews = prs.reduce((n, x) => n + x.items.filter((it) => it.state).length, 0);
  const parts = [total - reviews ? plural(total - reviews, 'comment') : '', reviews ? plural(reviews, 'review') : ''].filter(Boolean);
  $('cm-note').textContent = total ? `${parts.join(' and ')} on ${plural(prs.length, 'pull request')}` : '';
  if (!total) {
    list.append(el('div', { class: 'empty' }, [
      el('strong', { text: current.data.lastUpdated ? 'No comments yet' : 'Loading' }),
      document.createTextNode(current.data.lastUpdated ? 'Comments and reviews on your pull requests, and on the ones you review, appear here.' : '')
    ]));
    return;
  }
  for (const { pr, items } of prs) {
    const hidden = items.length > FEED_PREVIEW && !earlierOpen.has(pr.id) ? items.length - FEED_PREVIEW : 0;
    const role = pr.relation === 'author' ? null : el('span', { class: 'label', text: pr.relation === 'review-requested' ? 'Your review' : 'You reviewed' });
    list.append(el('section', { class: 'panel cm-pr', 'data-id': pr.id }, [
      el('div', { class: 'cm-head' }, [
        el('button', { class: 'pr-title', type: 'button', text: pr.title, title: 'Open on GitHub', onclick: () => window.api.openPr(pr.url, pr.id) }),
        el('span', { class: 'cm-meta', text: `${pr.repo.split('/').pop()} #${pr.number}` }),
        role
      ]),
      el('ol', { class: 'cm-threads' }, [
        hidden ? earlierButton(pr.id, hidden, 'comment', 'comments') : null,
        ...items.slice(hidden).map((it) => feedItem(pr, it))
      ])
    ]));
  }
}

// Open reply boxes and their text, kept while the list redraws after each check.
const replyOpen = new Set();
const replyDrafts = new Map();

function replyForm(pr, t) {
  const area = el('textarea', {
    id: `reply-${t.id}`, class: 'reply-body', rows: '3', 'aria-label': `Reply to ${displayName(t.author)} on ${t.path}`,
    placeholder: 'Write a reply',
    oninput: (e) => { replyDrafts.set(t.id, e.target.value); send.disabled = !e.target.value.trim(); },
    onkeydown: (e) => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); if (!send.disabled) send.click(); }
      if (e.key === 'Escape') { e.stopPropagation(); close(); }
    }
  });
  area.value = replyDrafts.get(t.id) || '';
  const close = () => { replyOpen.delete(t.id); replyDrafts.delete(t.id); renderComments(); };
  const send = el('button', {
    class: 'btn primary', type: 'button', text: 'Reply', disabled: area.value.trim() ? null : '',
    onclick: async () => {
      send.disabled = true;
      status.textContent = 'Sending…';
      const r = await window.api.replyThread(pr.id, t.id, area.value).catch((err) => ({ ok: false, error: String(err) }));
      if (!r.ok) {
        status.textContent = r.error;
        status.className = 'test-result fail';
        send.disabled = false;
        return;
      }
      t.lastAuthor = String(current.data.viewer || t.lastAuthor);
      t.lastAt = new Date().toISOString();
      t.replies += 1;
      if (t.comments?.length) t.comments.push({ author: t.lastAuthor, body: area.value.trim(), createdAt: t.lastAt });
      close();
      renderCommentsTab();
      toast(`Replied on ${t.path}.`);
    }
  });
  const status = el('span', { class: 'test-result', 'aria-live': 'polite' });
  return el('div', { class: 'reply-form' }, [
    area,
    el('div', { class: 'reply-foot' }, [
      status,
      el('span', { class: 'spacer' }),
      el('small', { class: 'muted', text: 'Ctrl+Enter sends' }),
      el('button', { class: 'btn', type: 'button', text: 'Cancel', onclick: close }),
      send
    ])
  ]);
}

async function resolveThread(pr, t, button) {
  button.disabled = true;
  const r = await window.api.resolveThread(pr.id, t.id);
  if (r.ok) {
    pr.threads = pr.threads.filter((x) => x.id !== t.id);
    renderComments();
    renderCommentsTab();
    toast(`Resolved the thread on ${t.path}.`);
  } else {
    toast(`Could not resolve the thread: ${r.error}`, 'error');
    button.disabled = false;
  }
}

function showComments(prId) {
  commentsFocus = prId || null;
  // A PR's thread count opens its unresolved threads.
  if (prId) commentsMode = 'threads';
  setView('comments');
}

for (const r of document.querySelectorAll('input[name="cm-mode"]')) {
  r.addEventListener('change', () => {
    commentsMode = r.value;
    try { localStorage.setItem('mw.commentsMode', commentsMode); } catch { /* not saved */ }
    $('cm-list').scrollTop = 0;
    renderComments();
  });
}

$('cm-hide-replied').checked = hideReplied;
$('cm-hide-replied').addEventListener('change', (e) => {
  hideReplied = e.target.checked;
  try { localStorage.setItem('mw.hideReplied', hideReplied ? '1' : '0'); } catch { /* not saved */ }
  renderComments();
});

// ---------- Side panel ----------

// Collapsed sections are a per-viewer preference, kept in browser storage when available.
const sideCollapsed = new Set();
try {
  for (const k of JSON.parse(localStorage.getItem('mw.sideCollapsed') || '[]')) sideCollapsed.add(k);
} catch { /* all open */ }

function applySideCollapsed() {
  for (const section of document.querySelectorAll('.side-section')) {
    const open = !sideCollapsed.has(section.dataset.section);
    section.classList.toggle('collapsed', !open);
    const toggle = section.querySelector('.side-toggle');
    toggle.setAttribute('aria-expanded', String(open));
    toggle.querySelector('.chev').classList.toggle('open', open);
  }
}

for (const section of document.querySelectorAll('.side-section')) {
  const chev = section.querySelector('.chev');
  chev.append(icon('chevron'));
  section.querySelector('.side-toggle').addEventListener('click', () => {
    const key = section.dataset.section;
    if (sideCollapsed.has(key)) sideCollapsed.delete(key);
    else sideCollapsed.add(key);
    try { localStorage.setItem('mw.sideCollapsed', JSON.stringify([...sideCollapsed])); } catch { /* not saved */ }
    applySideCollapsed();
  });
}
applySideCollapsed();

// ---------- Side panel width ----------

// The divider between the PR list and the side panel. The width is a per-viewer preference,
// kept in browser storage when available. The PR list always keeps at least 360px.
const SIDE_DEFAULT = 320;
const SIDE_MIN = 240;
let sideWidth = SIDE_DEFAULT; // Applied now.
let sidePreferred = SIDE_DEFAULT; // Chosen by dragging, kept when the window gets smaller.
try {
  const w = Number.parseInt(localStorage.getItem('mw.sideWidth'), 10);
  if (w >= SIDE_MIN) sidePreferred = w;
} catch { /* default */ }

function sideMax() {
  const layout = $('view-prs').getBoundingClientRect();
  // A hidden view measures 0, so it doesn't limit the width.
  if (!layout.width) return 900;
  return Math.max(SIDE_MIN, Math.min(900, layout.width - 32 - 16 - 360));
}

function setSideWidth(w, save) {
  sideWidth = Math.round(Math.min(sideMax(), Math.max(SIDE_MIN, w)));
  if (save) sidePreferred = sideWidth;
  $('view-prs').style.setProperty('--side-width', `${sideWidth}px`);
  const bar = $('side-splitter');
  bar.setAttribute('aria-valuenow', String(sideWidth));
  bar.setAttribute('aria-valuemin', String(SIDE_MIN));
  bar.setAttribute('aria-valuemax', String(sideMax()));
  if (save) {
    try { localStorage.setItem('mw.sideWidth', String(sideWidth)); } catch { /* not saved */ }
  }
}

$('side-splitter').addEventListener('pointerdown', (e) => {
  const bar = $('side-splitter');
  const right = $('view-prs').getBoundingClientRect().right - 16; // The layout's right padding.
  bar.setPointerCapture(e.pointerId);
  bar.classList.add('dragging');
  document.body.classList.add('resizing');
  const move = (ev) => setSideWidth(right - ev.clientX, false);
  const up = () => {
    bar.classList.remove('dragging');
    document.body.classList.remove('resizing');
    bar.removeEventListener('pointermove', move);
    bar.removeEventListener('pointerup', up);
    bar.removeEventListener('pointercancel', up);
    setSideWidth(sideWidth, true);
  };
  bar.addEventListener('pointermove', move);
  bar.addEventListener('pointerup', up);
  bar.addEventListener('pointercancel', up);
  e.preventDefault();
});
$('side-splitter').addEventListener('keydown', (e) => {
  // Left widens the side panel, because the divider moves left.
  const step = { ArrowLeft: 20, ArrowRight: -20 }[e.key];
  if (step) setSideWidth(sideWidth + step, true);
  else if (e.key === 'Home') setSideWidth(sideMax(), true);
  else if (e.key === 'End') setSideWidth(SIDE_MIN, true);
  else return;
  e.preventDefault();
  e.stopPropagation();
});
$('side-splitter').addEventListener('dblclick', () => setSideWidth(SIDE_DEFAULT, true));
// A smaller window can't fit a wide side panel, so the width shrinks to fit without being saved.
window.addEventListener('resize', () => setSideWidth(sidePreferred, false));
setSideWidth(sidePreferred, false);

function renderSide() {
  renderActivity();
  renderCommits();
  renderMerged();
}

function render() {
  if (!current) return;
  renderStatus();
  renderError();
  renderFilters();
  renderList();
  renderSide();
  renderCommentsTab();
  renderComments();
  $('open-standup').hidden = !feature('standup');
}

// ---------- Standup summary ----------

/** Midnight at the start of the period the summary covers, in local time. */
function standupStart(range) {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  if (range === 'day') return new Date(Date.now() - 24 * 3600 * 1000);
  if (range === 'week') { d.setDate(d.getDate() - 7); return d; }
  // The last working day: Friday on Saturday, Sunday, and Monday; otherwise yesterday.
  const back = { 0: 2, 1: 3, 6: 1 }[d.getDay()] || 1;
  d.setDate(d.getDate() - back);
  return d;
}

const prRef = (repo, number) => `${repo.split('/').pop()} #${number}`;
const ymd = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** Plain text for a chat message: sections of "- repo #1: Title" lines. */
function standupText(start, data) {
  const since = start.getTime();
  const after = (iso) => iso && new Date(iso).getTime() >= since;
  const lines = [];
  const section = (title, items) => {
    if (!items.length) return;
    lines.push('', title, ...items.map((i) => `- ${i}`));
  };
  const merged = (data.merged?.nodes || []).filter((n) => after(n.mergedAt));
  const opened = (data.opened?.nodes || []).filter((n) => after(n.createdAt));
  const verbs = { APPROVED: 'approved', CHANGES_REQUESTED: 'requested changes', COMMENTED: 'commented' };
  const reviewed = (data.reviewed?.nodes || []).map((n) => {
    const mine = (n.reviews?.nodes || []).filter((r) => after(r.submittedAt));
    if (!mine.length) return null;
    const last = mine[mine.length - 1];
    return `${prRef(n.repository.nameWithOwner, n.number)}: ${n.title} (${verbs[last.state] || 'reviewed'})`;
  }).filter(Boolean);
  section('Merged', merged.map((n) => `${prRef(n.repository.nameWithOwner, n.number)}: ${n.title}`));
  section('Opened', opened.map((n) => `${prRef(n.repository.nameWithOwner, n.number)}: ${n.title}${n.isDraft ? ' (draft)' : ''}`));
  section('Reviewed', reviewed);
  const mine = current.data.prs.filter((p) => p.relation === 'author' && p.blocked);
  const onMe = mine.filter((p) => !(p.blocked.kind === 'reviewers' || (p.blocked.kind === 'ci' && !p.blocked.who.length)));
  const onOthers = mine.filter((p) => !onMe.includes(p));
  const reason = (p) => { const r = blockedReason(p); return r.charAt(0).toLowerCase() + r.slice(1); };
  section('In progress', onMe.map((p) => `${prRef(p.repo, p.number)}: ${p.title} (${reason(p)})`));
  section('Waiting on others', onOthers.map((p) => `${prRef(p.repo, p.number)}: ${p.title} (${reason(p)})`));
  const day = start.toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' });
  const head = `Since ${day}`;
  return lines.length ? [head, ...lines].join('\n') : `${head}\n\nNo pull request activity.`;
}

async function loadStandup() {
  const range = document.querySelector('input[name="standup-range"]:checked')?.value || 'workday';
  const start = standupStart(range);
  // GitHub's date search uses UTC days, so search from the day before and filter by time here.
  const searchFrom = new Date(start.getTime() - 24 * 3600 * 1000);
  $('standup-note').textContent = `From ${start.toLocaleString(undefined, { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })} to now`;
  $('standup-status').className = 'test-result';
  $('standup-status').textContent = 'Loading…';
  const r = await window.api.standup(ymd(searchFrom));
  if (!r.ok) {
    $('standup-status').className = 'test-result fail';
    $('standup-status').textContent = r.error;
    return;
  }
  $('standup-text').value = standupText(start, r.data);
  $('standup-status').textContent = '';
}

$('open-standup').addEventListener('click', () => { $('standup').showModal(); loadStandup(); });
for (const radio of document.querySelectorAll('input[name="standup-range"]')) radio.addEventListener('change', loadStandup);
$('standup-copy').addEventListener('click', async () => {
  const ok = await copyText($('standup-text').value);
  $('standup-status').className = `test-result ${ok ? 'ok' : 'fail'}`;
  $('standup-status').textContent = ok ? 'Copied' : 'Could not copy. Select the text and copy it.';
});

// ---------- Quick switcher ----------

const sw = { fromHotkey: false, items: [], index: 0 };

/** PRs matching the query: title, repository, number, or branch. Your turn first, then newest. */
function switcherMatches(q) {
  const words = q.toLowerCase().replace(/^#/, '').split(/\s+/).filter(Boolean);
  return current.data.prs
    .filter((pr) => {
      const hay = `${pr.title} ${pr.repo} #${pr.number} ${pr.number} ${pr.headRef}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    })
    .sort((a, b) => (b.yourTurn - a.yourTurn) || b.updatedAt.localeCompare(a.updatedAt))
    .slice(0, 12);
}

function renderSwitcher() {
  sw.items = current ? switcherMatches($('sw-q').value) : [];
  sw.index = Math.min(sw.index, Math.max(0, sw.items.length - 1));
  const list = $('sw-list');
  list.replaceChildren();
  if (!sw.items.length) {
    list.append(el('li', { class: 'sw-empty', text: current?.data?.lastUpdated ? 'No matching pull requests.' : 'Loading pull requests…' }));
    $('sw-q').removeAttribute('aria-activedescendant');
    return;
  }
  sw.items.forEach((pr, i) => {
    const state = prState(pr);
    const why = feature('blockedOn') && pr.blocked ? ` · ${blockedReason(pr)}` : '';
    list.append(el('li', {
      id: `sw-${i}`, role: 'option', class: `sw-item${i === sw.index ? ' active' : ''}`, 'aria-selected': String(i === sw.index),
      onmousemove: () => { if (sw.index !== i) { sw.index = i; renderSwitcher(); } },
      onclick: () => switcherAction('open')
    }, [
      el('span', { class: `pr-state ${state.cls}` }, [icon(state.icon)]),
      el('div', { class: 'sw-text' }, [
        el('div', { class: 'sw-title', text: pr.title }),
        el('div', { class: 'sw-meta', text: `${prRef(pr.repo, pr.number)}${why}` })
      ]),
      current.unread[pr.id] ? el('span', { class: 'unread-dot', 'aria-label': 'New activity' }) : null
    ]));
  });
  $('sw-q').setAttribute('aria-activedescendant', `sw-${sw.index}`);
  $(`sw-${sw.index}`)?.scrollIntoView({ block: 'nearest' });
}

function openSwitcher(fromHotkey) {
  if (!current || $('settings').open) return;
  for (const d of document.querySelectorAll('dialog[open]')) if (d.id !== 'switcher') d.close();
  sw.fromHotkey = !!fromHotkey;
  sw.index = 0;
  $('sw-q').value = '';
  if (!$('switcher').open) $('switcher').showModal();
  renderSwitcher();
  $('sw-q').focus();
}

/** Closes the switcher. After it was opened from another app, the window goes away too. */
function closeSwitcher(putAway) {
  $('switcher').close();
  if (putAway && sw.fromHotkey) window.api.hideWindow();
  sw.fromHotkey = false;
}

async function switcherAction(kind) {
  const pr = sw.items[sw.index];
  if (!pr) return;
  if (kind === 'open') { window.api.openPr(pr.url, pr.id); closeSwitcher(true); }
  else if (kind === 'show') { sw.fromHotkey = false; closeSwitcher(false); focusPr(pr.id); }
  else if (kind === 'copy') {
    const ok = await copyText(pr.url);
    toast(ok ? `Copied the link to #${pr.number}.` : 'Could not copy the link.', ok ? 'ok' : 'error');
    closeSwitcher(true);
  } else if (kind === 'snooze') { window.api.snooze(pr.id, '1h'); toast(`Snoozed #${pr.number} for 1 hour.`); renderSwitcher(); }
  else if (kind === 'read') { window.api.markRead(pr.id); renderSwitcher(); }
}

$('sw-icon').append(icon('search'));
$('sw-q').addEventListener('input', () => { sw.index = 0; renderSwitcher(); });
$('switcher').addEventListener('keydown', (e) => {
  const q = $('sw-q');
  const noSelection = q.selectionStart === q.selectionEnd;
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    const n = sw.items.length;
    if (n) sw.index = (sw.index + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
    renderSwitcher();
  } else if (e.key === 'Enter') {
    e.preventDefault();
    switcherAction(e.shiftKey ? 'show' : 'open');
  } else if (e.key === 'Escape') {
    e.preventDefault();
    closeSwitcher(true);
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'c' && noSelection) {
    e.preventDefault();
    switcherAction('copy');
  } else if (e.altKey && e.key.toLowerCase() === 's') {
    e.preventDefault();
    switcherAction('snooze');
  } else if (e.altKey && e.key.toLowerCase() === 'm') {
    e.preventDefault();
    switcherAction('read');
  }
});
// A click on the backdrop closes it.
$('switcher').addEventListener('click', (e) => { if (e.target === $('switcher')) closeSwitcher(true); });
$('open-switcher').addEventListener('click', () => openSwitcher(false));
window.api.onSwitcher((fromHotkey) => openSwitcher(fromHotkey));

// ---------- Settings dialog ----------

const form = $('settings-form');

function setField(name, value) {
  const f = form.elements[name];
  if (!f) return;
  if (f instanceof RadioNodeList) { for (const r of f) r.checked = r.value === value; return; }
  if (f.type === 'checkbox') f.checked = !!value;
  else f.value = value ?? '';
}

function updateSettingsHints() {
  const s = current.settings;
  const pat = form.elements.tokenSource.value === 'pat';
  $('pat-fields').hidden = !pat;
  $('gh-note').hidden = pat;
  form.elements.token.placeholder = s.hasToken ? 'Saved. Leave blank to keep it.' : 'Paste a personal access token';
  $('encryption-note').textContent = s.encryptionAvailable
    ? 'Stored encrypted in your system keychain.'
    : 'No system keychain is available, so the token is stored unencrypted.';
  $('shortcut-row').hidden = !form.elements['features.quickSwitcher'].checked;
  const v = Number(form.elements.intervalSeconds.value);
  $('interval-note').textContent = v && v < 60
    ? `Intervals under 60 seconds use more API requests. Range: ${s.minInterval}–${s.maxInterval}.`
    : `GitHub recommends 60 seconds or more. Range: ${s.minInterval}–${s.maxInterval}.`;
  updateUsageNote();
}

const plural = (n, word) => `${n.toLocaleString()} ${word}${n === 1 ? '' : 's'}`;
const clock = (iso) => new Date(iso).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });

/** Fills the Usage section: requests the app sent, and GitHub's points left this hour. */
function renderUsage() {
  const u = current?.usage;
  const rl = current?.data?.rateLimit;
  if (!u) return;
  const parts = [];
  if (u.lastHour.check) parts.push(plural(u.lastHour.check, 'check'));
  if (u.lastHour.analytics) parts.push(`${u.lastHour.analytics.toLocaleString()} analytics`);
  if (u.lastHour.branches) parts.push(`${u.lastHour.branches.toLocaleString()} branches`);
  if (u.lastHour.action) parts.push(plural(u.lastHour.action, 'change'));
  if (u.lastHour.test) parts.push(plural(u.lastHour.test, 'test'));
  if (u.lastHour.other) parts.push(`${u.lastHour.other.toLocaleString()} other`);
  $('usage-hour').textContent = u.lastHour.total.toLocaleString();
  $('usage-hour-sub').textContent = parts.join(' · ') || 'No requests yet';
  $('usage-day').textContent = u.lastDay.total.toLocaleString();
  $('usage-start').textContent = `Counting since ${clock(u.startedAt)}`;

  const meter = $('usage-meter');
  if (rl?.limit) {
    const used = Math.max(0, rl.limit - rl.remaining);
    const pct = Math.min(100, Math.round((used / rl.limit) * 100));
    $('usage-left').textContent = rl.remaining.toLocaleString();
    $('usage-reset').textContent = `of ${rl.limit.toLocaleString()}${rl.resetAt ? ` · resets at ${clock(rl.resetAt)}` : ''}`;
    $('usage-meter-fill').style.width = `${pct}%`;
    meter.setAttribute('aria-valuenow', String(pct));
    meter.classList.toggle('high', pct >= 80);
    meter.hidden = false;
  } else {
    $('usage-left').textContent = '–';
    $('usage-reset').textContent = 'Shown after the first check';
    meter.hidden = true;
  }
  updateUsageNote();
}

/** Estimates hourly use from the interval in the form, so changes show their cost before saving. */
function updateUsageNote() {
  const v = Number(form.elements.intervalSeconds.value);
  const perHour = v > 0 ? Math.round(3600 / v) : 0;
  const cost = current?.data?.rateLimit?.cost || 1;
  $('usage-note').textContent = perHour
    ? `At this interval, checks use about ${plural(perHour * cost, 'point')} an hour. Each check is one request. Analytics loads are cached for 6 hours, and commit statistics count against GitHub's separate REST limit.`
    : '';
}

function openSettings() {
  const s = current.settings;
  setField('host', s.host);
  setField('tokenSource', s.tokenSource);
  setField('token', '');
  setField('clearToken', false);
  form.elements.intervalSeconds.min = s.minInterval;
  form.elements.intervalSeconds.max = s.maxInterval;
  setField('intervalSeconds', s.intervalSeconds);
  setField('includeReviewRequests', s.includeReviewRequests);
  setField('ignoreBots', s.ignoreBots);
  setField('staleDays', s.staleDays);
  setField('mergedDays', s.mergedDays);
  setField('quiet.enabled', s.quietHours?.enabled);
  setField('quiet.start', s.quietHours?.start);
  setField('quiet.end', s.quietHours?.end);
  setField('quiet.weekends', s.quietHours?.weekends);
  for (const k of Object.keys(s.notify)) setField(`notify.${k}`, s.notify[k]);
  setField('popupNotifications', s.popupNotifications !== false);
  setField('startAtLogin', s.startAtLogin);
  setField('closeToTray', s.closeToTray);
  setField('showRankings', s.showRankings);
  for (const k of Object.keys(s.features || {})) setField(`features.${k}`, s.features[k]);
  setField('switcherShortcut', s.switcherShortcut);
  $('shortcut-note').className = '';
  renderMuted();
  $('test-result').textContent = '';
  $('test-result').className = 'test-result';
  updateSettingsHints();
  renderUsage();
  $('settings').showModal();
}

function readForm() {
  const f = form.elements;
  const notify = {};
  for (const k of Object.keys(current.settings.notify)) if (f[`notify.${k}`]) notify[k] = f[`notify.${k}`].checked;
  const features = {};
  for (const k of Object.keys(current.settings.features || {})) if (f[`features.${k}`]) features[k] = f[`features.${k}`].checked;
  return {
    features,
    switcherShortcut: f.switcherShortcut.value.trim(),
    host: f.host.value,
    tokenSource: f.tokenSource.value,
    token: f.token.value,
    clearToken: f.clearToken.checked,
    intervalSeconds: Number(f.intervalSeconds.value),
    includeReviewRequests: f.includeReviewRequests.checked,
    ignoreBots: f.ignoreBots.checked,
    staleDays: Number(f.staleDays.value),
    mergedDays: Number(f.mergedDays.value),
    quietHours: {
      enabled: f['quiet.enabled'].checked,
      start: f['quiet.start'].value,
      end: f['quiet.end'].value,
      weekends: f['quiet.weekends'].checked
    },
    notify,
    popupNotifications: f.popupNotifications.checked,
    startAtLogin: f.startAtLogin.checked,
    closeToTray: f.closeToTray.checked,
    showRankings: f.showRankings.checked
  };
}

form.addEventListener('change', updateSettingsHints);
form.addEventListener('input', (e) => { if (e.target.name === 'intervalSeconds') updateSettingsHints(); });

$('test').addEventListener('click', async () => {
  const out = $('test-result');
  out.className = 'test-result';
  out.textContent = 'Testing…';
  const r = await window.api.testConnection(readForm());
  if (r.ok) {
    out.className = 'test-result ok';
    out.textContent = `Connected as ${r.viewer} · ${r.count} open`;
  } else {
    out.className = 'test-result fail';
    out.textContent = r.error;
  }
});

form.addEventListener('submit', async (e) => {
  e.preventDefault();
  if (!form.reportValidity()) return;
  const saved = await window.api.saveSettings(readForm());
  // A shortcut another app uses keeps Settings open, so you can pick another.
  if (saved?.shortcutError) {
    setField('switcherShortcut', saved.switcherShortcut);
    $('shortcut-note').textContent = saved.shortcutError;
    $('shortcut-note').className = 'fail-note';
    form.elements.switcherShortcut.focus();
    return;
  }
  $('settings').close();
});

/** Muted repositories, each with an Unmute button that applies right away. */
function renderMuted() {
  const repos = current.settings.mutedRepos || [];
  $('muted-group').hidden = !repos.length;
  $('muted-list').replaceChildren(...repos.map((repo) => el('li', {}, [
    el('span', { text: repo }),
    el('button', {
      type: 'button', class: 'text-btn', text: 'Unmute',
      onclick: async () => {
        await window.api.muteRepo(repo, false);
        current.settings.mutedRepos = repos.filter((r) => r !== repo);
        renderMuted();
      }
    })
  ])));
}

$('cancel').addEventListener('click', () => $('settings').close());

// ---------- Wiring ----------

// ---------- Views ----------

function setView(next) {
  view = next;
  document.body.dataset.view = next;
  applyBusy();
  for (const b of document.querySelectorAll('.view-switch button')) b.setAttribute('aria-selected', String(b.dataset.view === next));
  $('view-prs').hidden = next !== 'prs';
  $('view-analytics').hidden = next !== 'analytics';
  $('view-comments').hidden = next !== 'comments';
  $('view-branches').hidden = next !== 'branches';
  if (next === 'prs') setSideWidth(sidePreferred, false);
  // The poll status and refresh button belong to the views built from each check.
  const ownLoading = next === 'analytics' || next === 'branches';
  $('status').hidden = ownLoading;
  $('refresh').hidden = ownLoading;
  if (next === 'analytics' && window.AnalyticsView) window.AnalyticsView.show();
  if (next === 'branches' && window.BranchesView) window.BranchesView.show();
  if (next === 'comments' && current) renderComments();
}
for (const b of document.querySelectorAll('.view-switch button')) b.addEventListener('click', () => setView(b.dataset.view));
document.body.dataset.view = view;

$('refresh').append(icon('refresh'));
$('open-settings').append(icon('settings'));
$('open-switcher').append(icon('search'));
$('open-standup').append(icon('clipboard'));
$('refresh').addEventListener('click', () => window.api.pollNow());
$('open-settings').addEventListener('click', openSettings);

// ---------- Theme ----------

const THEMES = [
  { value: 'system', label: 'Match system', icon: 'monitor' },
  { value: 'light', label: 'Light', icon: 'sun' },
  { value: 'dark', label: 'Dark', icon: 'moon' }
];

/** Shows a theme: "light" and "dark" pick one, anything else follows the system. */
function applyTheme(theme) {
  const t = THEMES.find((x) => x.value === theme) || THEMES[0];
  const root = document.documentElement;
  if (t.value === 'system') delete root.dataset.theme;
  else root.dataset.theme = t.value;
  try { localStorage.setItem('mw.theme', t.value); } catch { /* theme.js falls back to the system. */ }
  const button = $('open-theme');
  if (button.dataset.icon !== t.icon) {
    button.replaceChildren(icon(t.icon));
    button.dataset.icon = t.icon;
  }
  button.title = `Theme: ${t.label}`;
  button.setAttribute('aria-label', `Theme: ${t.label}`);
}

async function setTheme(theme) {
  applyTheme(theme); // Right away, without waiting for the settings to save.
  if (current?.settings) current.settings.theme = theme;
  const r = await window.api.setTheme(theme).catch((err) => ({ error: String(err) }));
  if (r?.error) toast(`Could not save the theme: ${r.error}`, 'error');
}

$('open-theme').addEventListener('click', (e) => {
  const button = e.currentTarget;
  if (menuFor === button) { closeMenu(); return; }
  closeMenu();
  const chosen = current?.settings?.theme || 'system';
  placeMenu(button, THEMES.map((t) => el('button', {
    type: 'button', role: 'menuitemradio', class: 'menu-item theme-item', 'aria-checked': String(t.value === chosen),
    onclick: () => { closeMenu(); setTheme(t.value); }
  }, [icon(t.icon), el('span', { text: t.label }), t.value === chosen ? icon('check') : null])));
});
applyTheme(document.documentElement.dataset.theme || 'system');

// ---------- Reading a row ----------
// Clicking an unread row marks it read. So does resting the pointer on it for a moment; a
// quick pass on the way somewhere else doesn't count.

const HOVER_READ_MS = 900;
let hoverTimer = null;
let hoverId = null;

function markRowRead(id) {
  if (id && current?.unread?.[id]) window.api.markRead(id);
}

for (const list of document.querySelectorAll('#view-prs .pr-list')) {
  list.addEventListener('click', (e) => markRowRead(e.target.closest('.pr')?.dataset.id));
  list.addEventListener('mouseover', (e) => {
    const id = e.target.closest('.pr.unread')?.dataset.id || null;
    if (id === hoverId) return;
    clearTimeout(hoverTimer);
    hoverId = id;
    if (id) hoverTimer = setTimeout(() => markRowRead(id), HOVER_READ_MS);
  });
  list.addEventListener('mouseleave', () => { clearTimeout(hoverTimer); hoverId = null; });
  // Right-click a row for its menu. The menu key opens it at the row's menu button.
  list.addEventListener('contextmenu', (e) => {
    const li = e.target.closest('.pr');
    const pr = li && current?.data?.prs.find((p) => p.id === li.dataset.id);
    const anchor = li?.querySelector('.row-more');
    if (!pr || !anchor) return;
    e.preventDefault();
    closeMenu();
    if (!e.clientX && !e.clientY) { placeMenu(anchor, rowMenuItems(pr)); return; }
    placeMenuAt(e.clientX, e.clientY, anchor, rowMenuItems(pr));
  });
}
$('error-settings').addEventListener('click', openSettings);
$('clear-activity').addEventListener('click', () => window.api.clearActivity());
$('search').addEventListener('input', () => { renderList(); renderCommits(); });
$('group-toggle').setAttribute('aria-pressed', String(grouping.on));
$('group-toggle').addEventListener('click', () => setGrouping(!grouping.on));
$('sort').addEventListener('change', renderList);

// ---------- Keyboard shortcuts ----------

function visibleRows() {
  return [...document.querySelectorAll('#view-prs .pr-list .pr')];
}

function selectRow(step) {
  const rows = visibleRows();
  if (!rows.length) return;
  let i = rows.findIndex((r) => r.dataset.id === selectedId);
  i = i < 0 ? (step > 0 ? 0 : rows.length - 1) : Math.min(rows.length - 1, Math.max(0, i + step));
  selectedId = rows[i].dataset.id;
  for (const r of rows) r.classList.toggle('selected', r.dataset.id === selectedId);
  rows[i].scrollIntoView({ block: 'nearest' });
}

const selectedPr = () => current?.data?.prs.find((p) => p.id === selectedId) || null;

document.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    if (!$('settings').open) { e.preventDefault(); openSwitcher(false); }
    return;
  }
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const typing = e.target.closest('input, select, textarea');
  if (e.key === 'Escape' && e.target === $('search')) { $('search').value = ''; $('search').blur(); renderList(); renderCommits(); return; }
  if (typing || document.querySelector('dialog[open]')) return;

  const pr = selectedPr();
  switch (e.key) {
    case '1': setView('prs'); break;
    case '2': setView('analytics'); break;
    case '3': if (feature('threads')) setView('comments'); break;
    case '4': setView('branches'); break;
    case 'r': case 'R':
      if (view === 'analytics') document.getElementById('an-refresh').click();
      else if (view === 'branches') window.BranchesView?.reload();
      else window.api.pollNow();
      break;
    case 'Escape': if (view === 'branches' && window.BranchesView?.clearSelection()) break; return;
    case '/': setView('prs'); $('search').focus(); break;
    case ',': openSettings(); break;
    case 'g': case 'G': if (view === 'prs') setGrouping(!grouping.on); break;
    case 'v': case 'V': if (view === 'prs' && current?.settings?.includeReviewRequests) setSplit(!split.on); break;
    case 'c': case 'C': if (view === 'analytics') window.AnalyticsView?.toggleCustomize(); break;
    case '?': $('shortcuts').showModal(); break;
    case 'j': case 'J': if (view === 'prs') selectRow(1); break;
    case 'k': case 'K': if (view === 'prs') selectRow(-1); break;
    case 'Enter': case 'o': case 'O': if (pr) window.api.openPr(pr.url, pr.id); break;
    case 'm': case 'M': if (pr) window.api.markRead(pr.id); break;
    case 's': case 'S': {
      const btn = document.querySelector(`#view-prs .pr-list .pr[data-id="${CSS.escape(selectedId || '')}"] .row-more`);
      if (pr && btn) openMenu(btn, pr);
      break;
    }
    default: return;
  }
  e.preventDefault();
});

// Each state has a sequence number, so an older reply never replaces a newer update.
/** What the last state showed, to skip drawing again when a check found no changes. */
let shownKey = '';
let shownSettings = '';

function accept(s) {
  if (current && s.seq <= current.seq) return;
  // The update time, points left, and request counts change on every check, but only the
  // status line and Settings show them.
  const { lastUpdated, rateLimit, ...data } = s.data || {};
  const settingsKey = JSON.stringify(s.settings);
  const key = JSON.stringify([data, s.activity, s.unread, s.people, s.snoozed, s.merged, settingsKey]);
  const changed = key !== shownKey;
  const settingsChanged = settingsKey !== shownSettings;
  shownKey = key;
  shownSettings = settingsKey;
  current = s;
  applyTheme(s.settings?.theme);
  setBusy('prs', !!s.polling);
  if (changed) render();
  else renderStatus();
  if ($('settings').open) renderUsage();
  if (changed && $('switcher').open) renderSwitcher();
  // Settings such as "Show my rank" also change the analytics view.
  if (settingsChanged && view === 'analytics' && window.AnalyticsView) window.AnalyticsView.rerender();
  else if (changed && view === 'analytics' && window.AnalyticsView) window.AnalyticsView.refreshLoad();
}
window.api.onState(accept);
window.api.onPolling((p) => {
  if (!current) return;
  current.polling = !!p.polling;
  current.nextPollAt = p.nextPollAt;
  setBusy('prs', current.polling);
  renderStatus();
});

/**
 * Opened from a notification: shows the PR list and selects the PR. Clears the search and
 * filter, and expands its group, when those would hide it.
 */
function focusPr(prId) {
  if ($('settings').open) return; // Don't throw away unsaved settings.
  for (const d of document.querySelectorAll('dialog[open]')) d.close();
  setView('prs');
  const pr = current?.data?.prs.find((p) => p.id === prId);
  if (!pr) return;
  const rowFor = () => document.querySelector(`#view-prs .pr-list .pr[data-id="${CSS.escape(prId)}"]`);
  if (grouping.on && grouping.collapsed.delete(pr.repo)) saveGrouping();
  selectedId = prId;
  renderList();
  if (!rowFor()) {
    $('search').value = '';
    filter = 'all';
    render();
  }
  // The row is rebuilt when the next state arrives, so row() keeps the highlight for a moment.
  flash = { id: prId, until: Date.now() + 1600 };
  renderList();
  rowFor()?.scrollIntoView({ block: 'center' });
}
window.api.onFocusPr(focusPr);
window.api.getState().then(accept);

// Keeps "updated" times and the countdown current.
setInterval(renderStatus, 1000);
// Keeps relative times such as "5 minutes ago" current.
setInterval(() => { if (current) { renderList(); renderSide(); } }, 60000);
