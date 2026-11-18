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
  eyeOff: { d: ['M1.75 8s2.25-4.25 6.25-4.25S14.25 8 14.25 8 12 12.25 8 12.25 1.75 8 1.75 8z', 'M2.5 2.5l11 11'] }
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

/** Profile name for a login when GitHub has one, otherwise the login. */
function displayName(login) {
  return current?.people?.[login] || login;
}

/** Names joined for display, such as "Reed Hamilton, ss237868". */
const names = (logins) => logins.map(displayName).join(', ');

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

const FILTERS = [
  ['all', 'All', () => true],
  ['turn', 'Your turn', (pr) => !!pr.yourTurn],
  ['attention', 'Needs attention', (pr, s) => pr.yourTurn || pr.reviewDecision === 'CHANGES_REQUESTED' || !!s.unread[pr.id]
    || pr.ciState === 'FAILURE' || pr.ciState === 'ERROR' || pr.mergeable === 'CONFLICTING'],
  ['waiting', 'Awaiting review', (pr) => pr.relation === 'author' && pr.reviewDecision === 'REVIEW_REQUIRED' && !pr.isDraft && !approvalInfo(pr).any],
  // Any approval counts here. Partly approved PRs carry a "Partially approved" label.
  ['approved', 'Approved', (pr) => approvalInfo(pr).any],
  ['ready', 'Ready to merge', (pr) => !!pr.readyToMerge],
  ['stale', 'Stale', (pr) => !!pr.stale],
  ['drafts', 'Drafts', (pr) => pr.isDraft],
  ['review', 'Review requests', (pr) => pr.relation === 'review-requested']
];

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
  $('account').textContent = data.viewer ? `${data.viewerName || data.viewer} · ${settings.host}` : settings.host;
  $('account').title = data.viewer || '';
  const next = nextPollAt ? Math.max(0, Math.round((nextPollAt - Date.now()) / 1000)) : null;
  const status = $('status');
  if (polling || busy.prs) setPill(status, data.lastUpdated ? 'Updating…' : 'Loading pull requests…', 'busy');
  else if (data.error) setPill(status, next !== null ? `Update failed · retrying in ${next}s` : 'Update failed', 'error');
  else if (data.lastUpdated) setPill(status, `Updated ${ago(data.lastUpdated)}${next !== null ? ` · next in ${next}s` : ''}`, 'ok');
  else setPill(status, '', '');
  status.title = data.rateLimit ? `GitHub points left: ${data.rateLimit.remaining} of ${data.rateLimit.limit}` : '';
  const refresh = $('refresh');
  refresh.disabled = polling;
  refresh.classList.toggle('spinning', polling || busy.prs);
}

function renderError() {
  const err = current?.data?.error;
  $('error').hidden = !err;
  $('error-text').textContent = err || '';
}

// ---------- PR list ----------

function renderFilters() {
  const wrap = $('filters');
  wrap.replaceChildren();
  for (const [key, label, test] of FILTERS) {
    if (key === 'review' && !current.settings.includeReviewRequests) continue;
    const count = current.data.prs.filter((pr) => test(pr, current)).length;
    // Drafts, Review requests, Stale, and Ready to merge only appear when they have something, unless selected.
    if ((key === 'drafts' || key === 'review' || key === 'stale' || key === 'ready') && count === 0 && filter !== key) continue;
    wrap.append(el('button', {
      class: 'tab', type: 'button', role: 'tab', 'aria-selected': String(filter === key),
      onclick: () => { filter = key; render(); }
    }, [document.createTextNode(label), el('span', { class: 'count', text: String(count) })]));
  }
}

function reviewSummary(pr) {
  const reviews = latestReviews(pr);
  const by = (state) => Object.keys(reviews).filter((k) => reviews[k] === state);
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
  if (pr.reReview?.length && pr.viewerCanUpdate) {
    const people = names(pr.reReview.map((r) => r.login));
    items.push(el('button', {
      class: 'inline-action', type: 'button', text: 'Ask again',
      title: `You pushed after ${people} reviewed. Ask ${people} to review again.`,
      onclick: (e) => reRequestReview(pr, e.currentTarget)
    }));
  }
  return items.length ? el('div', { class: 'pr-review' }, items) : null;
}

/** Failed checks on the latest commit, each linking to its run. */
function checksLine(pr) {
  const failed = pr.failedChecks || [];
  if (!failed.length) return null;
  const shown = failed.slice(0, 4);
  const more = failed.length - shown.length;
  const links = [];
  shown.forEach((c, i) => {
    if (i) links.push(document.createTextNode(', '));
    links.push(el('button', {
      class: 'check-link', type: 'button', text: c.name,
      title: 'Open this check run on GitHub',
      // Runs hosted outside GitHub open the PR's Checks tab instead.
      onclick: () => window.api.openPr(c.url || `${pr.url}/checks`).then((ok) => ok || window.api.openPr(`${pr.url}/checks`))
    }));
  });
  if (more > 0) {
    links.push(document.createTextNode(', '));
    links.push(el('button', { class: 'check-link', type: 'button', text: `${more} more`, onclick: () => window.api.openPr(`${pr.url}/checks`) }));
  }
  return el('div', { class: 'pr-checks' }, [icon('x'), document.createTextNode(`Failed check${failed.length === 1 ? '' : 's'}: `), ...links]);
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
  if (pr.relation === 'author' && pr.viewerCanUpdate) {
    if (pr.reReview?.length) items.push(action(`Ask ${names(pr.reReview.map((r) => r.login))} to review again`, () => reRequestReview(pr)));
    items.push(pr.isDraft
      ? action('Mark ready for review', () => setDraft(pr, false))
      : action('Convert to draft', () => setDraft(pr, true)));
    items.push(el('div', { class: 'menu-sep' }));
  }
  items.push(
    item('Snooze for 1 hour', '1h'),
    item('Snooze for 1 day', '1d'),
    item('Mute until it closes', 'mute')
  );
  if (snoozed) {
    items.push(el('div', { class: 'menu-sep' }), item(current.snoozed[pr.id].until === null ? 'Unmute' : 'Stop snoozing', 'clear'));
  }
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
  if (pr.yourTurn) {
    labels.push(el('span', {
      class: 'label turn', text: 'Your turn',
      title: pr.relation === 'review-requested'
        ? 'Your review is requested'
        : `A reviewer responded ${ago(pr.yourTurnSince)}, after your last comment or commit`
    }));
  }
  if (pr.stale) {
    labels.push(el('span', {
      class: 'label stale', text: `Quiet for ${ago(pr.lastActivityAt).replace(' ago', '')}`,
      title: `No comments, reviews, or commits since ${new Date(pr.lastActivityAt).toLocaleString()}`
    }));
  }
  if (pr.mergeable === 'CONFLICTING') {
    labels.push(el('span', { class: 'label conflict', text: 'Merge conflict', title: 'This branch has conflicts that must be resolved' }));
  }
  const ap = approvalInfo(pr);
  if (pr.readyToMerge) {
    labels.push(el('span', { class: 'label ready', text: 'Ready to merge', title: 'Approved, checks passing, and no conflicts' }));
  } else if (ap.full) labels.push(el('span', { class: 'label approved', text: 'Approved' }));
  else if (ap.partial) {
    const of = ap.total > ap.approved.length ? ` · ${ap.approved.length} of ${ap.total}` : '';
    labels.push(el('span', {
      class: 'label partial', text: `Partially approved${of}`,
      title: `Approved by ${names(ap.approved)}. Branch rules still need more approvals or no change requests.`
    }));
  }
  if (pr.isDraft) labels.push(el('span', { class: 'label', text: 'Draft' }));
  if (pr.relation === 'review-requested') labels.push(el('span', { class: 'label', text: 'Review requested' }));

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
      pr.relation === 'review-requested'
        ? ` · opened ${ago(pr.createdAt)} by ${displayName(pr.author)} `
        : ` · opened ${ago(pr.createdAt)} `
    ),
    size
  ]);

  const side = el('div', { class: 'pr-side' }, [
    ci ? el('span', { class: `side-item ci ${ci.cls}`, title: ci.label }, [icon(ci.icon, ci.label)]) : null,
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
      reviewSummary(pr),
      checksLine(pr)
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
  const test = (FILTERS.find((f) => f[0] === filter) || FILTERS[0])[2];
  return current.data.prs
    .filter((pr) => test(pr, current))
    .filter((pr) => !q || pr.title.toLowerCase().includes(q) || pr.repo.toLowerCase().includes(q));
}

function renderList() {
  const wrap = $('cards');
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
  wrap.replaceChildren();
  if (prs.length) {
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
    return;
  }
  const { data } = current;
  if (!data.lastUpdated && data.error) wrap.append(emptyState('Could not load pull requests', 'Check the message above, or review your settings.'));
  else if (!data.lastUpdated) wrap.append(...skeletonRows(5));
  else if (q) wrap.append(emptyState('No matches', 'No pull requests match your search.'));
  else if (!data.prs.length) wrap.append(emptyState('No open pull requests', 'Pull requests you open will appear here.'));
  else wrap.append(emptyState('Nothing here', 'No pull requests match this view.'));
}

// ---------- Activity ----------

const ACTIVITY = {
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
          el('div', { class: 'act-pr', text: `${e.repo.split('/').pop()} #${e.number} · ${e.title}`, title: `${e.repo}#${e.number}: ${e.title}` }),
          el('div', { class: 'act-time', text: ago(e.at) })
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
  const tab = (FILTERS.find((f) => f[0] === filter) || FILTERS[0])[1];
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
          el('div', { class: 'act-line commit-msg', text: pr.lastCommitMessage || '(no message)', title: pr.lastCommitMessage || '' }),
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
            el('div', { class: 'act-line merged-title', text: m.title, title: m.title }),
            el('div', { class: 'act-pr', text: `#${m.number}${m.headRef ? ` · ${m.headRef} → ${m.baseRef}` : ''}` }),
            el('div', { class: 'act-time', text: `Merged ${ago(m.mergedAt)}${by}`, title: new Date(m.mergedAt).toLocaleString() })
          ])
        ])
      ]));
    }
    wrap.append(ol);
  }
}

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
}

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
  setField('startAtLogin', s.startAtLogin);
  setField('closeToTray', s.closeToTray);
  setField('showRankings', s.showRankings);
  $('test-result').textContent = '';
  $('test-result').className = 'test-result';
  updateSettingsHints();
  renderUsage();
  $('settings').showModal();
}

function readForm() {
  const f = form.elements;
  const notify = {};
  for (const k of Object.keys(current.settings.notify)) notify[k] = f[`notify.${k}`].checked;
  return {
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
  await window.api.saveSettings(readForm());
  $('settings').close();
});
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
  // The poll status and refresh button belong to the PR list.
  $('status').hidden = next !== 'prs';
  $('refresh').hidden = next !== 'prs';
  if (next === 'analytics' && window.AnalyticsView) window.AnalyticsView.show();
}
for (const b of document.querySelectorAll('.view-switch button')) b.addEventListener('click', () => setView(b.dataset.view));
document.body.dataset.view = view;

$('refresh').append(icon('refresh'));
$('open-settings').append(icon('settings'));
$('refresh').addEventListener('click', () => window.api.pollNow());
$('open-settings').addEventListener('click', openSettings);
$('error-settings').addEventListener('click', openSettings);
$('clear-activity').addEventListener('click', () => window.api.clearActivity());
$('search').addEventListener('input', () => { renderList(); renderCommits(); });
$('group-toggle').setAttribute('aria-pressed', String(grouping.on));
$('group-toggle').addEventListener('click', () => setGrouping(!grouping.on));
$('sort').addEventListener('change', renderList);

// ---------- Keyboard shortcuts ----------

function visibleRows() {
  return [...document.querySelectorAll('#cards .pr')];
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
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const typing = e.target.closest('input, select, textarea');
  if (e.key === 'Escape' && e.target === $('search')) { $('search').value = ''; $('search').blur(); renderList(); renderCommits(); return; }
  if (typing || document.querySelector('dialog[open]')) return;

  const pr = selectedPr();
  switch (e.key) {
    case '1': setView('prs'); break;
    case '2': setView('analytics'); break;
    case 'r': case 'R':
      if (view === 'prs') window.api.pollNow();
      else document.getElementById('an-refresh').click();
      break;
    case '/': setView('prs'); $('search').focus(); break;
    case ',': openSettings(); break;
    case 'g': case 'G': if (view === 'prs') setGrouping(!grouping.on); break;
    case 'c': case 'C': if (view === 'analytics') window.AnalyticsView?.toggleCustomize(); break;
    case '?': $('shortcuts').showModal(); break;
    case 'j': case 'J': if (view === 'prs') selectRow(1); break;
    case 'k': case 'K': if (view === 'prs') selectRow(-1); break;
    case 'Enter': case 'o': case 'O': if (pr) window.api.openPr(pr.url, pr.id); break;
    case 'm': case 'M': if (pr) window.api.markRead(pr.id); break;
    case 's': case 'S': {
      const btn = document.querySelector(`#cards .pr[data-id="${CSS.escape(selectedId || '')}"] .row-more`);
      if (pr && btn) openMenu(btn, pr);
      break;
    }
    default: return;
  }
  e.preventDefault();
});

// Each state has a sequence number, so an older reply never replaces a newer update.
function accept(s) {
  if (current && s.seq <= current.seq) return;
  current = s;
  setBusy('prs', !!s.polling);
  render();
  if ($('settings').open) renderUsage();
  // Settings such as "Show my rank" also change the analytics view.
  if (view === 'analytics' && window.AnalyticsView) window.AnalyticsView.rerender();
}
window.api.onState(accept);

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
  const rowFor = () => document.querySelector(`#cards .pr[data-id="${CSS.escape(prId)}"]`);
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
