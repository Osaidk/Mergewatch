'use strict';

// Notification pop-up. The engine sends cards; each stays for a few seconds and leaves. Pointing
// at the cards keeps them. Builds every element with textContent, so PR titles can't inject HTML.

(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const stack = document.getElementById('stack');

  /** How long a card stays. Cards with a decision to make stay longer. */
  const STAY_MS = { review_requested: 10000, ready_to_merge: 12000 };
  const DEFAULT_STAY_MS = 7000;
  /** How long a merge button waits for its second click. */
  const CONFIRM_MS = 5000;
  /** How long the window stays after a click opens the main window. */
  const OPEN_HOLD_MS = 4000;

  const cards = new Map(); // id -> { node, left, started, timer, hold }
  let hovering = false;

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

  // ---------- Timing ----------

  function run(id) {
    const c = cards.get(id);
    if (!c || c.timer || c.hold || hovering) return;
    c.started = Date.now();
    c.timer = setTimeout(() => dismiss(id), c.left);
  }

  function pause(id) {
    const c = cards.get(id);
    if (!c?.timer) return;
    clearTimeout(c.timer);
    c.timer = null;
    c.left = Math.max(1500, c.left - (Date.now() - c.started));
  }

  stack.addEventListener('mouseenter', () => { hovering = true; for (const id of cards.keys()) pause(id); });
  stack.addEventListener('mouseleave', () => { hovering = false; for (const id of cards.keys()) run(id); });

  // ---------- Cards ----------

  /** Takes a card away. hold keeps the window open that much longer after the last card, so
   *  the main window, opening from a click, starts on the web view that's already running. */
  function dismiss(id, hold = 0) {
    const c = cards.get(id);
    if (!c || c.leaving) return;
    c.leaving = true;
    clearTimeout(c.timer);
    c.node.classList.add('leaving');
    const done = () => {
      c.node.remove();
      cards.delete(id);
      setTimeout(() => invoke('popup_dismiss', { id }), hold);
    };
    c.node.addEventListener('animationend', done, { once: true });
    setTimeout(() => { if (cards.has(id)) done(); }, 400); // In case the animation doesn't run.
  }

  /** The merge button: the first click asks to confirm, the second merges. */
  function mergeButton(card, id, note) {
    let armed = null;
    const button = el('button', {
      class: 'btn primary', type: 'button', text: card.mergeLabel,
      title: 'Merge on GitHub. Asks you to confirm first.',
      onclick: async (e) => {
        e.stopPropagation();
        const c = cards.get(id);
        if (!armed) {
          button.textContent = `Confirm: ${card.mergeLabel}`;
          button.classList.add('confirm');
          note.textContent = 'Select again to merge.';
          note.className = 'note';
          note.hidden = false;
          if (c) { c.hold = true; pause(id); }
          armed = setTimeout(() => {
            armed = null;
            button.textContent = card.mergeLabel;
            button.classList.remove('confirm');
            note.hidden = true;
            if (c) { c.hold = false; run(id); }
          }, CONFIRM_MS);
          return;
        }
        clearTimeout(armed);
        button.disabled = true;
        button.textContent = 'Merging…';
        note.hidden = true;
        const r = await invoke('merge_pr', { prId: card.prId, method: null }).catch((err) => ({ ok: false, error: String(err) }));
        if (r.ok) {
          button.textContent = 'Merged';
          setTimeout(() => dismiss(id), 2500);
        } else {
          armed = null;
          button.disabled = false;
          button.textContent = card.mergeLabel;
          button.classList.remove('confirm');
          note.textContent = `Could not merge: ${r.error}`;
          note.className = 'note error';
          note.hidden = false;
          if (c) { c.hold = false; c.left = DEFAULT_STAY_MS * 2; run(id); }
        }
      }
    });
    return button;
  }

  function add(card) {
    if (cards.has(card.id)) return;
    const id = card.id;
    const note = el('p', { class: 'note', hidden: '' });
    const actions = [];
    if (card.mergeLabel && card.prId) actions.push(mergeButton(card, id, note));
    if (card.url && (card.kind === 'review_requested' || card.mergeLabel)) {
      actions.push(el('button', {
        class: 'btn', type: 'button', text: 'Open on GitHub',
        onclick: (e) => {
          e.stopPropagation();
          invoke('open_pr', { url: card.url, prId: card.prId });
          dismiss(id);
        }
      }));
    }
    const node = el('article', {
      class: `card ${card.kind}`, tabindex: '0',
      'aria-label': [card.title, card.quote && `“${card.quote}”`, card.body].filter(Boolean).join('. '),
      title: 'Show in Mergewatch',
      onclick: () => { invoke('popup_open', { prId: card.prId }); dismiss(id, OPEN_HOLD_MS); },
      onkeydown: (e) => { if (e.key === 'Enter' && e.target === node) node.click(); if (e.key === 'Escape') dismiss(id); }
    }, [
      el('div', { class: 'head' }, [
        el('img', { src: 'assets/mark.svg', alt: '' }),
        el('span', { class: 'app', text: 'Mergewatch' }),
        el('span', { class: 'when', text: 'now' }),
        el('button', {
          class: 'close', type: 'button', text: '×', 'aria-label': 'Dismiss', title: 'Dismiss',
          onclick: (e) => { e.stopPropagation(); dismiss(id); }
        })
      ]),
      el('p', { class: 'title', text: card.title }),
      card.quote ? el('blockquote', { class: 'quote', text: card.quote }) : null,
      card.body ? el('p', { class: 'body', text: card.body }) : null,
      note,
      actions.length ? el('div', { class: 'actions' }, actions) : null
    ]);
    stack.append(node);
    cards.set(id, { node, left: STAY_MS[card.kind] || DEFAULT_STAY_MS, started: 0, timer: null, hold: false });
    run(id);
  }

  // ---------- Size ----------

  // The window fits its cards, so the empty corner of the screen stays clickable.
  let lastHeight = 0;
  new ResizeObserver(() => {
    // Without cards, the window shrinks to almost nothing until it closes.
    if (!cards.size && !lastHeight) return; // Not shown yet.
    const h = cards.size ? Math.ceil(stack.getBoundingClientRect().height) : 1;
    if (h !== lastHeight) {
      lastHeight = h;
      invoke('popup_resize', { height: h });
    }
  }).observe(stack);

  // ---------- Start ----------

  (async () => {
    await listen('popup:add', (e) => add(e.payload));
    await listen('popup:remove', (e) => dismiss(e.payload));
    const r = await invoke('popup_ready');
    if (r.theme === 'light' || r.theme === 'dark') document.documentElement.dataset.theme = r.theme;
    for (const card of r.cards) add(card);
  })();
})();
