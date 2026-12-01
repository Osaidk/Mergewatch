'use strict';

// Analytics view: summary tiles, weekly charts, size and rounds, the activity heatmap, reviews
// waiting on you, review balance, and the repository table.
// Uses el(), icon(), ago(), and current from renderer.js.

(() => {
  const SVG = 'http://www.w3.org/2000/svg';
  const num = new Intl.NumberFormat();
  const compactNum = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
  let days = 90;
  let result = null;
  let loading = false;
  let progress = '';

  // ---------- Formatting ----------

  const count = (n) => (n == null ? '—' : n >= 10000 ? compactNum.format(n) : num.format(n));

  function duration(ms) {
    if (ms == null) return '—';
    const h = ms / 3600000;
    if (h < 1) return `${Math.max(1, Math.round(ms / 60000))}m`;
    if (h < 48) return `${h < 10 ? h.toFixed(1) : Math.round(h)}h`;
    const d = h / 24;
    return `${d < 10 ? d.toFixed(1) : Math.round(d)}d`;
  }

  const weekLabel = (iso) => new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' });

  function webOrigin() {
    const h = String(current?.settings?.host || 'github.com').replace(/^https?:\/\//, '').replace(/\/+$/, '');
    return h === 'github.com' ? 'https://github.com' : `https://${h}`;
  }

  function svgEl(tag, attrs = {}) {
    const n = document.createElementNS(SVG, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
    return n;
  }

  // ---------- Tooltip ----------

  const tip = document.getElementById('tooltip');

  function showTip(evt, title, rows) {
    tip.replaceChildren(
      el('div', { class: 'tt-title', text: title }),
      ...rows.map((r) => el('div', { class: 'tt-row' }, [
        r.swatch ? el('span', { class: `swatch ${r.swatch}` }) : null,
        el('span', { text: r.label }),
        el('span', { class: 'tt-value', text: r.value })
      ]))
    );
    tip.hidden = false;
    const pad = 12;
    const { innerWidth: vw, innerHeight: vh } = window;
    const box = tip.getBoundingClientRect();
    let x = evt.clientX + pad;
    let y = evt.clientY + pad;
    if (x + box.width > vw - 8) x = evt.clientX - box.width - pad;
    if (y + box.height > vh - 8) y = evt.clientY - box.height - pad;
    tip.style.left = `${Math.max(8, x)}px`;
    tip.style.top = `${Math.max(8, y)}px`;
  }
  const hideTip = () => { tip.hidden = true; };

  // ---------- Bar chart ----------

  /** Smallest clean axis top with at most 4 integer steps. */
  function niceScale(max) {
    const steps = [1, 2, 5];
    for (let mag = 1; ; mag *= 10) {
      for (const s of steps) {
        const step = s * mag;
        const n = Math.ceil(max / step);
        if (n <= 4) return { top: Math.max(step, n * step), step };
      }
    }
  }

  /** Column with a 4px rounded top and a square base. */
  function columnPath(x, y, w, h) {
    const r = Math.min(4, w / 2, h);
    return `M${x},${y + h}V${y + r}Q${x},${y} ${x + r},${y}H${x + w - r}Q${x + w},${y} ${x + w},${y + r}V${y + h}Z`;
  }

  /**
   * Draws weekly columns. series: [{ key, label, cls }]. One series draws single columns;
   * two series draw grouped columns with a 2px gap between them.
   */
  function barChart(host, weeks, series, title) {
    host.replaceChildren();
    const max = Math.max(0, ...weeks.flatMap((w) => series.map((s) => w[s.key] || 0)));
    if (!weeks.length || max === 0) {
      host.append(el('div', { class: 'chart-empty', text: 'No activity in this period.' }));
      return;
    }
    const W = Math.max(280, host.clientWidth - 14);
    const H = Math.max(120, host.clientHeight - 6);
    const m = { l: 30, r: 4, t: 8, b: 22 };
    const pw = W - m.l - m.r;
    const ph = H - m.t - m.b;
    const { top, step } = niceScale(max);
    const y = (v) => m.t + ph - (v / top) * ph;

    const total = weeks.reduce((s, w) => s + series.reduce((t, x) => t + (w[x.key] || 0), 0), 0);
    const svg = svgEl('svg', {
      viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: 'img',
      'aria-label': `${title}: ${num.format(total)} in total across ${weeks.length} weeks, highest week ${num.format(max)}.`
    });

    for (let v = step; v <= top; v += step) {
      svg.append(svgEl('line', { class: 'grid', x1: m.l, x2: W - m.r, y1: y(v), y2: y(v) }));
    }
    for (let v = 0; v <= top; v += step) {
      const t = svgEl('text', { class: 'tick', x: m.l - 6, y: y(v) + 4, 'text-anchor': 'end' });
      t.textContent = num.format(v);
      svg.append(t);
    }

    const band = pw / weeks.length;
    const gap = 2;
    const barW = Math.max(2, Math.min(24, (band * 0.7 - gap * (series.length - 1)) / series.length));
    const groupW = barW * series.length + gap * (series.length - 1);
    const every = Math.max(1, Math.ceil(weeks.length / Math.max(1, Math.floor(pw / 56))));

    weeks.forEach((w, i) => {
      const x0 = m.l + i * band + (band - groupW) / 2;
      series.forEach((s, j) => {
        const v = w[s.key] || 0;
        if (v <= 0) return;
        const h = Math.max(1, (v / top) * ph);
        svg.append(svgEl('path', { class: `bar ${s.cls}`, d: columnPath(x0 + j * (barW + gap), m.t + ph - h, barW, h) }));
      });
      if (i % every === 0) {
        const t = svgEl('text', { class: 'tick', x: m.l + i * band + band / 2, y: H - 6, 'text-anchor': 'middle' });
        t.textContent = weekLabel(w.start);
        svg.append(t);
      }
    });
    svg.append(svgEl('line', { class: 'baseline', x1: m.l, x2: W - m.r, y1: m.t + ph, y2: m.t + ph }));

    // Hover targets cover each week's full column, larger than the bars.
    weeks.forEach((w, i) => {
      const hit = svgEl('rect', { class: 'hit', x: m.l + i * band, y: m.t, width: band, height: ph });
      const rows = series.map((s) => ({ swatch: series.length > 1 ? s.cls : null, label: s.label, value: num.format(w[s.key] || 0) }));
      hit.addEventListener('mousemove', (e) => showTip(e, `Week of ${weekLabel(w.start)}`, rows));
      hit.addEventListener('mouseleave', hideTip);
      svg.append(hit);
    });
    host.append(svg);
  }

  function dataTable(host, weeks, series) {
    const head = el('tr', {}, [el('th', { text: 'Week of' }), ...series.map((s) => el('th', { text: s.label }))]);
    const rows = weeks.map((w) => el('tr', {}, [
      el('td', { text: weekLabel(w.start) }),
      ...series.map((s) => el('td', { text: num.format(w[s.key] || 0) }))
    ]));
    host.replaceChildren(el('table', {}, [el('thead', {}, head), el('tbody', {}, rows)]));
  }

  // ---------- Tiles ----------

  function tile(label, value, sub, title) {
    return el('div', { class: 'tile', title }, [
      el('div', { class: 'tile-label', text: label }),
      el('div', { class: 'tile-value', text: value }),
      el('div', { class: 'tile-sub', text: sub || ' ' })
    ]);
  }

  function renderTiles(r) {
    const t = r.totals;
    const active = r.repos.filter((x) => x.prs || x.reviews || x.commits).length;
    document.getElementById('an-tiles').replaceChildren(
      tile('Commits', count(t.commits), r.statsRepos ? `+${count(t.additions)} / −${count(t.deletions)} lines` : 'No commit data',
        'Commits on default branches of your most active repositories'),
      tile('Pull requests opened', count(t.prsOpened), `${count(t.prsMerged)} merged`),
      tile('Reviews given', count(t.reviewsGiven), 'On others’ pull requests'),
      tile('Time to merge', duration(t.medianMergeMs), t.mergeSample ? `Median of ${t.mergeSample} merged` : 'Nothing merged yet',
        'Median time from opening a pull request to merging it'),
      tile('Time to first review', duration(t.medianFirstReviewMs), t.firstReviewSample ? `Median of ${t.firstReviewSample} reviewed` : 'No reviews yet',
        'Median time from opening a pull request to the first review by someone else'),
      tile('Repositories', count(active), 'With your activity')
    );
  }

  // ---------- Repository table ----------

  function statsCell(row, value, render) {
    if (row.stats === 'ok') return render ? render(value) : el('td', { text: count(value) });
    if (row.stats === 'computing') return el('td', { class: 'dim', text: 'Computing', title: 'GitHub is still computing statistics. Reload in a minute.' });
    if (row.stats === 'unavailable') return el('td', { class: 'dim', text: '—', title: 'GitHub did not return statistics for this repository.' });
    return el('td', { class: 'dim', text: '—', title: 'Commit statistics load for your 12 most active repositories.' });
  }

  function renderRepos(r) {
    const showRank = current?.settings?.showRankings !== false;
    const table = document.getElementById('an-repos');
    const cols = ['', 'Repository', 'Commits', 'Pull requests', 'Reviews', 'Lines changed'];
    if (showRank) cols.push('Rank', 'Share of commits');
    const head = el('thead', {}, el('tr', {}, cols.map((c, i) => el('th', { class: i === 0 ? 'pos' : null, text: c, scope: 'col' }))));

    const rows = r.repos.map((row, i) => {
      const [owner, name] = row.repo.includes('/') ? row.repo.split('/') : ['', row.repo];
      const cells = [
        el('td', { class: 'pos', text: String(i + 1) }),
        el('td', {}, [
          el('button', {
            class: 'text-btn repo-link', type: 'button', title: `Open ${row.repo} on GitHub`,
            onclick: () => window.api.openPr(`${webOrigin()}/${row.repo}`)
          }, [el('span', { class: 'repo-owner', text: owner ? `${owner}/` : '' }), el('span', { class: 'repo-name', text: name })])
        ]),
        statsCell(row, row.commits),
        el('td', { text: count(row.prs), title: `${row.merged} merged` }),
        el('td', { text: count(row.reviews) }),
        statsCell(row, null, () => (!row.commits ? el('td', { class: 'dim', text: '—' }) : el('td', {}, [
          el('span', { class: 'add', text: `+${count(row.additions)}` }),
          document.createTextNode(' '),
          el('span', { class: 'del', text: `−${count(row.deletions)}` })
        ])))
      ];
      if (showRank) {
        cells.push(statsCell(row, null, () => (row.rank
          ? el('td', { class: row.rank === 1 ? 'rank-top' : null, text: `#${row.rank} of ${row.contributors}`, title: 'By commits in this period' })
          : el('td', { class: 'dim', text: '—', title: 'No commits from you in this period' }))));
        cells.push(statsCell(row, null, () => el('td', {}, !row.share ? [el('span', { class: 'dim', text: '—' })] : [
          el('span', { class: 'share' }, [
            el('span', { class: 'meter', 'aria-hidden': 'true' }, [el('span', { class: `w${Math.round(row.share * 100)}` })]),
            el('span', { text: `${Math.round(row.share * 100)}%` })
          ])
        ])));
      }
      return el('tr', {}, cells);
    });

    table.replaceChildren(head, el('tbody', {}, rows.length ? rows : [
      el('tr', {}, el('td', { class: 'dim', colspan: String(cols.length), text: 'No repository activity in this period.' }))
    ]));
    // Meter widths are set here because the page's security policy blocks inline style attributes in markup.
    table.querySelectorAll('.meter > span').forEach((s) => { s.style.width = `${s.className.slice(1)}%`; });

    document.getElementById('repos-sub').textContent = showRank
      ? 'Ranked by your activity · rank compares commits in this period'
      : 'Ranked by your activity';
  }

  // ---------- Review balance ----------

  function barList(host, rows, unit) {
    host.replaceChildren();
    if (!rows?.length) {
      host.append(el('li', { class: 'dim', text: 'No reviews in this period.' }));
      return;
    }
    const max = Math.max(...rows.map((r) => r.reviews));
    for (const r of rows) {
      const fill = el('span', { class: 'bar-fill' });
      fill.style.width = `${Math.max(2, (r.reviews / max) * 100)}%`;
      host.append(el('li', { title: `${r.login}: ${r.reviews} review${r.reviews === 1 ? '' : 's'} on ${r.prs} pull request${r.prs === 1 ? '' : 's'}` }, [
        el('span', { class: 'bar-name', text: r.name || r.login }),
        el('span', { class: 'bar-track', 'aria-hidden': 'true' }, [fill]),
        el('span', { class: 'bar-value', text: `${num.format(r.reviews)}` }),
        el('span', { class: 'bar-unit', text: `${r.prs} ${unit}` })
      ]));
    }
  }

  // ---------- Review time trend ----------

  /**
   * Weekly lines with 2px strokes and 8px markers. Values are durations in milliseconds; weeks
   * without a value leave a gap. Hovering a week shows a crosshair and both values.
   */
  function lineChart(host, weeks, series, title) {
    host.replaceChildren();
    const values = weeks.flatMap((w) => series.map((s) => w[s.key])).filter((v) => v != null);
    if (!weeks.length || !values.length) {
      host.append(el('div', { class: 'chart-empty', text: 'No reviewed or merged pull requests in this period.' }));
      return;
    }
    // Hours for up to 3 days, days beyond that.
    const maxH = Math.max(...values) / 3600000;
    const unit = maxH > 72 ? { ms: 86400000, suffix: 'd' } : { ms: 3600000, suffix: 'h' };
    const W = Math.max(280, host.clientWidth - 14);
    const H = Math.max(120, host.clientHeight - 6);
    const m = { l: 34, r: 8, t: 10, b: 22 };
    const pw = W - m.l - m.r;
    const ph = H - m.t - m.b;
    const { top, step } = niceScale(Math.max(1, Math.max(...values) / unit.ms));
    const y = (ms) => m.t + ph - (ms / unit.ms / top) * ph;
    const band = pw / weeks.length;
    const x = (i) => m.l + i * band + band / 2;

    const svg = svgEl('svg', {
      viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: 'img',
      'aria-label': `${title}. ${series.map((s) => {
        const v = weeks.map((w) => w[s.key]).filter((n) => n != null);
        return `${s.label}: ${v.length} weeks with data, latest ${duration(v[v.length - 1])}`;
      }).join('. ')}.`
    });
    for (let v = step; v <= top; v += step) svg.append(svgEl('line', { class: 'grid', x1: m.l, x2: W - m.r, y1: y(v * unit.ms), y2: y(v * unit.ms) }));
    for (let v = 0; v <= top; v += step) {
      const t = svgEl('text', { class: 'tick', x: m.l - 6, y: y(v * unit.ms) + 4, 'text-anchor': 'end' });
      t.textContent = `${num.format(v)}${unit.suffix}`;
      svg.append(t);
    }
    const every = Math.max(1, Math.ceil(weeks.length / Math.max(1, Math.floor(pw / 56))));
    weeks.forEach((w, i) => {
      if (i % every) return;
      const t = svgEl('text', { class: 'tick', x: x(i), y: H - 6, 'text-anchor': 'middle' });
      t.textContent = weekLabel(w.start);
      svg.append(t);
    });
    svg.append(svgEl('line', { class: 'baseline', x1: m.l, x2: W - m.r, y1: m.t + ph, y2: m.t + ph }));

    const cross = svgEl('line', { class: 'crosshair', x1: 0, x2: 0, y1: m.t, y2: m.t + ph, visibility: 'hidden' });
    svg.append(cross);
    for (const s of series) {
      // Gaps split the line into separate runs.
      let d = '';
      let pen = false;
      weeks.forEach((w, i) => {
        const v = w[s.key];
        if (v == null) { pen = false; return; }
        d += `${pen ? 'L' : 'M'}${x(i).toFixed(1)},${y(v).toFixed(1)}`;
        pen = true;
      });
      svg.append(svgEl('path', { class: `line ${s.cls}`, d }));
      weeks.forEach((w, i) => {
        if (w[s.key] != null) svg.append(svgEl('circle', { class: `dot ${s.cls}`, cx: x(i), cy: y(w[s.key]), r: 4 }));
      });
    }
    weeks.forEach((w, i) => {
      const hit = svgEl('rect', { class: 'hit', x: m.l + i * band, y: m.t, width: band, height: ph });
      const rows = series.map((s) => ({ swatch: s.cls, label: s.label, value: w[s.key] == null ? '—' : duration(w[s.key]) }));
      hit.addEventListener('mousemove', (e) => {
        cross.setAttribute('x1', x(i));
        cross.setAttribute('x2', x(i));
        cross.setAttribute('visibility', 'visible');
        showTip(e, `Week of ${weekLabel(w.start)}`, rows);
      });
      hit.addEventListener('mouseleave', () => { cross.setAttribute('visibility', 'hidden'); hideTip(); });
      svg.append(hit);
    });
    host.append(svg);
  }

  function trendTable(host, weeks, series) {
    const head = el('tr', {}, [el('th', { text: 'Week of' }), ...series.map((s) => el('th', { text: `Median ${s.label.toLowerCase()}` }))]);
    const rows = weeks.map((w) => el('tr', {}, [
      el('td', { text: weekLabel(w.start) }),
      ...series.map((s) => el('td', { text: duration(w[s.key]) }))
    ]));
    host.replaceChildren(el('table', {}, [el('thead', {}, head), el('tbody', {}, rows)]));
  }

  // ---------- Size and rounds ----------

  /** Horizontal bars. rows: [{ name, detail, value, text, unit, title }]. */
  function metricBars(host, rows, empty) {
    host.replaceChildren();
    const max = Math.max(0, ...rows.map((r) => r.value || 0));
    if (!max) {
      host.append(el('li', { class: 'dim', text: empty }));
      return;
    }
    for (const r of rows) {
      const fill = el('span', { class: 'bar-fill' });
      fill.style.width = r.value ? `${Math.max(2, (r.value / max) * 100)}%` : '0';
      host.append(el('li', { title: r.title || '' }, [
        el('span', { class: 'bar-name' }, [el('strong', { text: r.name }), r.detail ? el('span', { class: 'bar-detail', text: ` ${r.detail}` }) : null]),
        el('span', { class: 'bar-track', 'aria-hidden': 'true' }, [fill]),
        el('span', { class: 'bar-value', text: r.text }),
        el('span', { class: 'bar-unit', text: r.unit })
      ]));
    }
  }

  function renderSizes(r) {
    const sizes = r.sizes || [];
    const merged = sizes.reduce((s, x) => s + x.count, 0);
    document.getElementById('sizes-sub').textContent = merged ? `Median time to merge · ${num.format(merged)} merged` : '';
    metricBars(document.getElementById('an-sizes'), sizes.map((s) => ({
      name: s.label, detail: s.range, value: s.medianMergeMs, text: duration(s.medianMergeMs),
      unit: `${s.count} PR${s.count === 1 ? '' : 's'}`,
      title: s.count ? `${s.count} merged pull request${s.count === 1 ? '' : 's'} of ${s.range.toLowerCase()}: median ${duration(s.medianMergeMs)} to merge` : `No merged pull requests of ${s.range.toLowerCase()}`
    })), 'No merged pull requests in this period.');
  }

  function renderRounds(r) {
    const x = r.rounds;
    document.getElementById('rounds-sub').textContent = x?.merged
      ? `Average ${x.average.toFixed(1)} per merged pull request`
      : '';
    metricBars(document.getElementById('an-rounds'), (x?.buckets || []).map((b) => ({
      name: b.label, value: b.count, text: num.format(b.count),
      unit: x.merged ? `${Math.round((b.count / x.merged) * 100)}%` : '',
      title: `${b.count} merged pull request${b.count === 1 ? '' : 's'} with ${b.label === 'None' ? 'no change requests' : `${b.label.toLowerCase()} of change requests`}`
    })), 'No merged pull requests in this period.');
  }

  // ---------- Activity heatmap ----------

  const dayKey = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const dayLabel = (d) => d.toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric' });

  /** Counts per local day: { 'YYYY-MM-DD': { commits, reviews } }. */
  function binDays(heat) {
    const out = {};
    const add = (iso, k) => {
      const key = dayKey(new Date(iso));
      out[key] = out[key] || { commits: 0, reviews: 0 };
      out[key][k] += 1;
    };
    for (const d of heat?.commits || []) add(d, 'commits');
    for (const d of heat?.reviews || []) add(d, 'reviews');
    return out;
  }

  /** The summary's narrowest width beside the grid, in pixels. Matches .heat-side in styles.css.
   *  The summary takes whatever room the grid leaves. */
  const SIDE_WIDTH = 280;

  /** Facts about the period beside the heatmap: active days, the longest run of active days,
   *  the busiest day, and activity by weekday. days: [{ d, t }] inside the period, oldest first. */
  function heatSummary(days, sum) {
    const active = days.filter((x) => sum(x.t) > 0);
    let streak = 0;
    let run = 0;
    for (const x of days) {
      run = sum(x.t) > 0 ? run + 1 : 0;
      streak = Math.max(streak, run);
    }
    const busiest = active.reduce((best, x) => (!best || sum(x.t) > sum(best.t) ? x : best), null);
    const total = active.reduce((n, x) => n + sum(x.t), 0);
    const fact = (label, value, title) => el('div', { class: 'heat-fact', title: title || '' }, [
      el('span', { class: 'heat-fact-label', text: label }),
      el('strong', { text: value })
    ]);
    const facts = el('div', { class: 'heat-facts' }, [
      fact('Active days', `${num.format(active.length)} of ${num.format(days.length)}`),
      fact('Longest streak', `${streak} day${streak === 1 ? '' : 's'}`, 'The most days in a row with at least one commit or review'),
      fact('Busiest day', busiest ? `${num.format(sum(busiest.t))} on ${busiest.d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}` : 'None',
        busiest ? dayLabel(busiest.d) : ''),
      fact('Per active day', active.length ? (total / active.length).toFixed(1) : '0', 'Commits and reviews on an average day with any activity')
    ]);

    // Activity by weekday, Monday first, since most work happens on weekdays.
    const byWeekday = [0, 0, 0, 0, 0, 0, 0];
    for (const x of days) byWeekday[x.d.getDay()] += sum(x.t);
    const order = [1, 2, 3, 4, 5, 6, 0];
    const names = order.map((i) => new Date(2026, 0, 4 + i).toLocaleDateString(undefined, { weekday: 'short' }));
    const bars = el('ol', { class: 'bars heat-weekdays', 'aria-label': 'Activity by weekday' });
    metricBars(bars, order.map((i, k) => ({
      name: names[k], value: byWeekday[i], text: num.format(byWeekday[i]), unit: '',
      title: `${num.format(byWeekday[i])} commits and reviews on ${new Date(2026, 0, 4 + i).toLocaleDateString(undefined, { weekday: 'long' })}s`
    })), 'No activity in this period.');
    return el('div', { class: 'heat-side' }, [facts, el('h3', { class: 'heat-side-title', text: 'By weekday' }), bars]);
  }

  /** A calendar grid: one column per week, one row per weekday, darker for busier days. */
  function renderHeat(r) {
    const host = document.getElementById('an-heat');
    const heat = r.heat || {};
    const byDay = binDays(heat);
    const end = new Date(r.to);
    end.setHours(0, 0, 0, 0);
    const start = new Date(r.from);
    start.setHours(0, 0, 0, 0);
    start.setDate(start.getDate() - start.getDay()); // Back to Sunday.
    const days = [];
    for (const d = new Date(start); d <= end; d.setDate(d.getDate() + 1)) days.push(new Date(d));
    const totals = days.map((d) => byDay[dayKey(d)] || { commits: 0, reviews: 0 });
    const sum = (t) => t.commits + t.reviews;
    const max = Math.max(0, ...totals.map(sum));
    const level = (v) => (v === 0 ? 0 : Math.min(4, Math.ceil((v / max) * 4)));
    const from = new Date(r.from);

    // Cells grow to fill their room, between 11 and 32 pixels. A summary sits beside the grid
    // when the card is wide enough, and under it otherwise.
    const gap = 3;
    const left = 30;
    const topPad = 18;
    const cols = Math.ceil(days.length / 7);
    const width = Math.max(200, host.clientWidth - 28);
    const beside = width >= 720;
    const room = beside ? width - SIDE_WIDTH - 32 : width;
    const cell = Math.max(11, Math.min(32, Math.floor((room - left) / cols) - gap));
    const W = left + cols * (cell + gap);
    const H = topPad + 7 * (cell + gap);
    const activeDays = totals.filter((t) => sum(t) > 0).length;
    const commitTotal = totals.reduce((s, t) => s + t.commits, 0);
    const reviewTotal = totals.reduce((s, t) => s + t.reviews, 0);
    const svg = svgEl('svg', {
      class: 'heat', viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: 'img',
      'aria-label': `Activity by day: ${commitTotal} commits and ${reviewTotal} reviews on ${activeDays} days.`
    });
    ['Mon', 'Wed', 'Fri'].forEach((name, i) => {
      const t = svgEl('text', { class: 'tick', x: 0, y: topPad + (2 * i + 1) * (cell + gap) + cell - 2 });
      t.textContent = name;
      svg.append(t);
    });
    let lastMonth = -1;
    days.forEach((d, i) => {
      const col = Math.floor(i / 7);
      const row = d.getDay();
      if (row === 0 && d.getMonth() !== lastMonth && col < cols - 1) {
        lastMonth = d.getMonth();
        const t = svgEl('text', { class: 'tick', x: left + col * (cell + gap), y: 11 });
        t.textContent = d.toLocaleDateString(undefined, { month: 'short' });
        svg.append(t);
      }
      const outside = d < new Date(from.getFullYear(), from.getMonth(), from.getDate()) || d > end;
      const t = totals[i];
      const rect = svgEl('rect', {
        class: `day l${outside ? 'x' : level(sum(t))}`, x: left + col * (cell + gap), y: topPad + row * (cell + gap),
        width: cell, height: cell, rx: 2
      });
      if (!outside) {
        const rows = [{ label: 'Reviews', value: num.format(t.reviews) }];
        if (heat.commitsAvailable) rows.unshift({ label: 'Commits', value: num.format(t.commits) });
        rect.addEventListener('mousemove', (e) => showTip(e, dayLabel(d), rows));
        rect.addEventListener('mouseleave', hideTip);
      }
      svg.append(rect);
    });

    const legend = el('div', { class: 'heat-legend' }, [
      el('span', { text: 'Less' }),
      ...[0, 1, 2, 3, 4].map((l) => el('span', { class: `heat-key l${l}`, 'aria-hidden': 'true' })),
      el('span', { text: 'More' })
    ]);
    const inRange = days.map((d, i) => ({ d, t: totals[i] })).filter(({ d }) => d >= new Date(from.getFullYear(), from.getMonth(), from.getDate()) && d <= end);
    host.replaceChildren(
      el('div', { class: `heat-body${beside ? ' beside' : ''}` }, [
        el('div', { class: 'heat-grid' }, [el('div', { class: 'heat-scroll' }, [svg]), legend]),
        heatSummary(inRange, sum)
      ])
    );

    const parts = [];
    if (heat.commitsAvailable) parts.push(`${num.format(commitTotal)} commit${commitTotal === 1 ? '' : 's'}`);
    parts.push(`${num.format(reviewTotal)} review${reviewTotal === 1 ? '' : 's'}`);
    document.getElementById('heat-sub').textContent = `${parts.join(' and ')} on ${activeDays} day${activeDays === 1 ? '' : 's'}`
      + (heat.commitsAvailable ? '' : ' · commit search isn’t available, so only reviews show');

    const active = days.map((d, i) => ({ d, t: totals[i] })).filter((x) => sum(x.t) > 0).reverse();
    const head = el('tr', {}, [el('th', { text: 'Day' }), el('th', { text: 'Commits' }), el('th', { text: 'Reviews' })]);
    document.getElementById('table-heat').replaceChildren(active.length
      ? el('table', {}, [el('thead', {}, head), el('tbody', {}, active.map((x) => el('tr', {}, [
        el('td', { text: dayLabel(x.d) }), el('td', { text: num.format(x.t.commits) }), el('td', { text: num.format(x.t.reviews) })
      ])))])
      : el('p', { text: 'No activity in this period.' }));
  }

  // ---------- Reviews waiting on you ----------

  let reviewLoad = null;
  let loadBusy = false;

  async function fetchReviewLoad(force) {
    if (loadBusy) return;
    loadBusy = true;
    try {
      reviewLoad = await window.api.getReviewLoad(force);
    } catch (e) {
      reviewLoad = { error: e.message };
    } finally {
      loadBusy = false;
      renderLoad();
    }
  }

  function renderLoad() {
    const list = document.getElementById('an-load');
    const sub = document.getElementById('load-sub');
    if (!reviewLoad) {
      list.replaceChildren(el('li', { class: 'dim', text: 'Loading…' }));
      sub.textContent = '';
      return;
    }
    if (reviewLoad.error && !reviewLoad.items) {
      list.replaceChildren(el('li', { class: 'dim', text: `Could not load: ${reviewLoad.error}` }));
      sub.textContent = '';
      return;
    }
    const items = reviewLoad.items || [];
    sub.textContent = items.length
      ? `${num.format(reviewLoad.total)} waiting · oldest ${ago(items[0].since).replace(' ago', '')}`
      : (current?.settings?.includeReviewRequests ? 'Updated with each check' : 'Updated every 5 minutes');
    if (!items.length) {
      list.replaceChildren(el('li', { class: 'dim', text: 'Nothing is waiting on your review.' }));
      return;
    }
    const DAY = 86400000;
    list.replaceChildren(...items.slice(0, 8).map((it) => {
      const waited = Date.now() - new Date(it.since).getTime();
      const author = it.people?.[it.author] || displayName(it.author);
      return el('li', {}, [
        el('button', {
          class: 'load-item', type: 'button', title: `Open ${it.repo}#${it.number} on GitHub`,
          onclick: () => window.api.openPr(it.url)
        }, [
          el('span', { class: 'load-title', text: it.title }),
          el('span', { class: 'load-meta', text: `${it.repo.split('/').pop()} #${it.number} · ${author}${it.viaTeam ? ' · team request' : ''}${it.isDraft ? ' · draft' : ''}` })
        ]),
        el('span', {
          class: `load-age${waited >= 2 * DAY ? ' old' : ''}`,
          title: `Asked ${new Date(it.since).toLocaleString()}`,
          text: ago(it.since).replace(' ago', '').replace('just now', 'now')
        })
      ]);
    }));
    if (items.length > 8) list.append(el('li', { class: 'dim', text: `${items.length - 8} more on GitHub` }));
  }

  // ---------- Layout and Customize mode ----------

  const grid = document.getElementById('an-grid');
  const DEFAULT_ORDER = [...grid.children].map((b) => b.dataset.block);
  const blockEl = (id) => grid.querySelector(`[data-block="${id}"]`);
  const allBlocks = () => [...grid.children];
  let layout = { order: [], hidden: [], sizes: {} };
  let editing = false;

  // Optional data each block uses. When no visible block uses a part, it isn't loaded.
  const NEEDS = { summary: ['stats'], commits: ['stats'], repos: ['stats'], heat: ['commitDays'] };
  const isVisible = (id) => !layout.hidden.includes(id);
  function needs() {
    const visible = DEFAULT_ORDER.filter(isVisible);
    const uses = (part) => visible.some((id) => (NEEDS[id] || []).includes(part));
    return { stats: uses('stats'), commitDays: uses('commitDays') };
  }

  /** Block order: saved order first, then any blocks the saved layout doesn't know yet. */
  function orderedIds() {
    const saved = layout.order.filter((id) => DEFAULT_ORDER.includes(id));
    return [...saved, ...DEFAULT_ORDER.filter((id) => !saved.includes(id))];
  }

  function applyLayout() {
    for (const id of orderedIds()) grid.append(blockEl(id));
    for (const b of allBlocks()) {
      const id = b.dataset.block;
      b.classList.toggle('is-hidden', !isVisible(id));
      b.classList.toggle('size-full', (layout.sizes[id] || b.dataset.size) === 'full');
      b.draggable = editing;
    }
    grid.classList.toggle('editing', editing);
    updateBars();
  }

  function blockButton(name, label, onclick) {
    return el('button', { class: 'icon-btn', type: 'button', title: label, 'aria-label': label, 'data-action': name, onclick }, [icon(name)]);
  }

  /** Adds the Customize toolbar to each block once. */
  function buildBars() {
    for (const b of allBlocks()) {
      const id = b.dataset.block;
      const label = b.dataset.label;
      b.prepend(el('div', { class: 'block-bar', role: 'toolbar', 'aria-label': `${label} block` }, [
        el('span', { class: 'grip', title: 'Drag to move', 'aria-hidden': 'true' }, [icon('grip')]),
        el('span', { class: 'block-name', text: label }),
        el('span', { class: 'spacer-flex' }),
        blockButton('up', `Move ${label} earlier`, () => move(id, -1)),
        blockButton('down', `Move ${label} later`, () => move(id, 1)),
        blockButton('widen', `Make ${label} full width`, () => toggleSize(id)),
        blockButton('eyeOff', `Hide ${label}`, () => toggleHidden(id))
      ]));
    }
  }

  /** Keeps each toolbar's buttons in step with the layout. */
  function updateBars() {
    const ids = orderedIds();
    for (const b of allBlocks()) {
      const id = b.dataset.block;
      const label = b.dataset.label;
      const bar = b.querySelector('.block-bar');
      const i = ids.indexOf(id);
      bar.querySelector('[data-action="up"]').disabled = i === 0;
      bar.querySelector('[data-action="down"]').disabled = i === ids.length - 1;
      const full = b.classList.contains('size-full');
      const size = bar.querySelector('[data-action="widen"]');
      size.replaceChildren(icon(full ? 'narrow' : 'widen'));
      size.title = full ? `Make ${label} half width` : `Make ${label} full width`;
      size.setAttribute('aria-label', size.title);
      size.hidden = !isVisible(id);
      const hide = bar.querySelector('[data-action="eyeOff"]');
      hide.replaceChildren(icon(isVisible(id) ? 'eyeOff' : 'eye'));
      hide.title = isVisible(id) ? `Hide ${label}` : `Show ${label}`;
      hide.setAttribute('aria-label', hide.title);
    }
  }

  /** Saves the layout, redraws what changed size, and loads data a newly shown block needs. */
  function commit(changedId) {
    applyLayout();
    window.api.saveLayout(layout);
    if (!result?.weeks) return;
    const n = needs();
    if ((n.stats && result.loaded?.stats === false) || (n.commitDays && result.loaded?.commitDays === false)) load(false);
    else {
      renderCharts();
      renderHeat(result);
    }
    if (changedId === 'load' && isVisible('load') && !reviewLoad) fetchReviewLoad(false);
  }

  function move(id, step) {
    const ids = orderedIds();
    const i = ids.indexOf(id);
    const j = i + step;
    if (j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    layout = { ...layout, order: ids };
    commit(id);
    // Keep focus on the same button, so repeated presses keep moving the block.
    blockEl(id).querySelector(`[data-action="${step < 0 ? 'up' : 'down'}"]`)?.focus();
  }

  function toggleSize(id) {
    const b = blockEl(id);
    const full = (layout.sizes[id] || b.dataset.size) === 'full';
    const sizes = { ...layout.sizes };
    const next = full ? 'half' : 'full';
    if (next === b.dataset.size) delete sizes[id];
    else sizes[id] = next;
    layout = { ...layout, sizes };
    commit(id);
  }

  function toggleHidden(id) {
    const hidden = isVisible(id) ? [...layout.hidden, id] : layout.hidden.filter((x) => x !== id);
    layout = { ...layout, hidden };
    commit(id);
    blockEl(id).querySelector('[data-action="eyeOff"]')?.focus();
  }

  function setEditing(on) {
    editing = on;
    document.getElementById('an-customize').hidden = !on;
    document.getElementById('an-customize-btn').setAttribute('aria-pressed', String(on));
    hideTip();
    applyLayout();
  }

  /** Picks up the saved layout from settings, unless you're in the middle of changing it. */
  function syncLayout() {
    const saved = current?.settings?.analyticsLayout;
    if (!saved || editing) return;
    if (JSON.stringify(saved) !== JSON.stringify(layout)) {
      layout = { order: [...saved.order], hidden: [...saved.hidden], sizes: { ...saved.sizes } };
      applyLayout();
    }
  }

  // Drag and drop. Blocks move as the pointer passes over others, then the order saves on release.
  let dragId = null;
  grid.addEventListener('dragstart', (e) => {
    const b = e.target.closest?.('.an-block');
    if (!editing || !b) { e.preventDefault(); return; }
    dragId = b.dataset.block;
    b.classList.add('dragging');
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', dragId);
  });
  grid.addEventListener('dragover', (e) => {
    if (!dragId) return;
    e.preventDefault();
    const over = e.target.closest?.('.an-block');
    const dragged = blockEl(dragId);
    if (!over || over === dragged) return;
    const r = over.getBoundingClientRect();
    const oneColumn = getComputedStyle(grid).gridTemplateColumns.split(' ').length < 2;
    const vertical = oneColumn || over.classList.contains('size-full') || over.classList.contains('is-hidden');
    const after = vertical ? e.clientY > r.top + r.height / 2 : e.clientX > r.left + r.width / 2;
    if (after && over.nextElementSibling !== dragged) over.after(dragged);
    else if (!after && over.previousElementSibling !== dragged) over.before(dragged);
  });
  grid.addEventListener('drop', (e) => e.preventDefault());
  grid.addEventListener('dragend', () => {
    if (!dragId) return;
    blockEl(dragId)?.classList.remove('dragging');
    const id = dragId;
    dragId = null;
    layout = { ...layout, order: allBlocks().map((b) => b.dataset.block) };
    commit(id);
  });

  buildBars();
  applyLayout();
  document.getElementById('an-customize-btn').addEventListener('click', () => setEditing(!editing));
  document.getElementById('an-layout-done').addEventListener('click', () => setEditing(false));
  document.getElementById('an-layout-reset').addEventListener('click', () => {
    layout = { order: [], hidden: [], sizes: {} };
    commit(null);
    if (isVisible('load') && !reviewLoad) fetchReviewLoad(false);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && editing && !document.querySelector('dialog[open]')) setEditing(false);
  });

  function renderBalance(r) {
    const b = r.balance;
    document.getElementById('balance-sub').textContent = b
      ? `You gave ${num.format(b.given)} · you received ${num.format(b.received)}`
      : '';
    barList(document.getElementById('balance-reviewers'), b?.reviewers, 'PRs');
    barList(document.getElementById('balance-authors'), b?.authors, 'PRs');
  }

  // ---------- CSV export ----------

  function csvCell(v) {
    const s = v == null ? '' : String(v);
    return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  }
  const csvRow = (cells) => cells.map(csvCell).join(',');

  /** One CSV with three sections: summary, weekly activity, and repositories. */
  function toCsv(r) {
    const t = r.totals;
    const hours = (ms) => (ms == null ? '' : (ms / 3600000).toFixed(1));
    const out = [
      csvRow(['Summary', `${r.from.slice(0, 10)} to ${r.to.slice(0, 10)}`]),
      csvRow(['Metric', 'Value']),
      csvRow(['Commits', t.commits]),
      csvRow(['Lines added', t.additions]),
      csvRow(['Lines removed', t.deletions]),
      csvRow(['Pull requests opened', t.prsOpened]),
      csvRow(['Pull requests merged', t.prsMerged]),
      csvRow(['Reviews given', t.reviewsGiven]),
      csvRow(['Reviews received', r.balance?.received ?? '']),
      csvRow(['Median hours to merge', hours(t.medianMergeMs)]),
      csvRow(['Median hours to first review', hours(t.medianFirstReviewMs)]),
      csvRow(['Average rounds of changes', r.rounds?.average == null ? '' : r.rounds.average.toFixed(2)]),
      '',
      csvRow(['Week of', 'Commits', 'Pull requests opened', 'Pull requests merged', 'Median hours to first review', 'Median hours to merge']),
      ...r.weeks.map((w) => csvRow([w.start.slice(0, 10), w.commits, w.opened, w.merged, hours(w.medianFirstReviewMs), hours(w.medianMergeMs)])),
      '',
      csvRow(['Size', 'Lines changed', 'Merged pull requests', 'Median hours to merge']),
      ...(r.sizes || []).map((s) => csvRow([s.label, s.range, s.count, hours(s.medianMergeMs)])),
      '',
      csvRow(['Rounds of changes', 'Merged pull requests']),
      ...(r.rounds?.buckets || []).map((b) => csvRow([b.label, b.count])),
      '',
      csvRow(['Repository', 'Commits', 'Pull requests', 'Merged', 'Reviews', 'Lines added', 'Lines removed', 'Rank', 'Contributors', 'Share of commits']),
      ...r.repos.map((x) => csvRow([
        x.repo, x.commits, x.prs, x.merged, x.reviews, x.additions, x.deletions, x.rank, x.contributors,
        x.share == null ? '' : `${Math.round(x.share * 100)}%`
      ]))
    ];
    return `${out.join('\r\n')}\r\n`;
  }

  async function exportCsv() {
    if (!result?.weeks) return;
    const name = `mergewatch-analytics-${result.days}d-${result.to.slice(0, 10)}.csv`;
    const saved = await window.api.exportCsv(toCsv(result), name);
    const status = document.getElementById('an-status');
    if (saved) setPill(status, `Saved ${saved.split(/[\\/]/).pop()}`, 'ok');
  }

  // ---------- Page ----------

  function renderNotes(r) {
    const notes = [
      'Commits are the ones GitHub links to your account on each repository’s default branch, for your 12 most active repositories.',
      'Pull requests are ones you opened in this period. Reviews are yours on other people’s pull requests.'
    ];
    if (r.truncated?.authored || r.truncated?.reviewed) notes.push('Only the first 300 pull requests are counted.');
    notes.push(`Loaded with ${r.requests} GitHub requests and cached for 6 hours.`);
    document.getElementById('an-notes').textContent = notes.join(' ');
  }

  const charts = {
    commits: [{ key: 'commits', label: 'Commits', cls: 's1' }],
    prs: [{ key: 'opened', label: 'Opened', cls: 's1' }, { key: 'merged', label: 'Merged', cls: 's2' }],
    trend: [{ key: 'medianFirstReviewMs', label: 'First review', cls: 's1' }, { key: 'medianMergeMs', label: 'Merge', cls: 's2' }]
  };

  function renderCharts() {
    if (!result || result.error && !result.weeks) return;
    barChart(document.getElementById('chart-commits'), result.weeks, charts.commits, 'Commits per week');
    barChart(document.getElementById('chart-prs'), result.weeks, charts.prs, 'Pull requests per week');
    lineChart(document.getElementById('chart-trend'), result.weeks, charts.trend, 'Median review times by week');
  }

  function skeletonTile() {
    return el('div', { class: 'tile skeleton', 'aria-hidden': 'true' }, [
      el('span', { class: 'sk sk-label' }), el('span', { class: 'sk sk-value' }), el('span', { class: 'sk sk-sub' })
    ]);
  }

  /**
   * First load: placeholders shaped like the tiles, charts, and tables.
   * Reload with data on screen: the old numbers stay visible, dimmed, until new ones arrive.
   */
  function renderLoading() {
    const page = document.getElementById('view-analytics');
    const first = loading && !result?.weeks;
    page.classList.toggle('is-first-load', first);
    page.classList.toggle('is-refreshing', loading && !!result?.weeks);
    page.setAttribute('aria-busy', String(loading));
    const tiles = document.getElementById('an-tiles');
    if (first && !tiles.querySelector('.skeleton')) {
      tiles.replaceChildren(...Array.from({ length: 6 }, skeletonTile));
    }
  }

  function renderStatus() {
    const status = document.getElementById('an-status');
    const working = loading || busy.analytics;
    if (working) setPill(status, progress || (result?.weeks ? 'Updating…' : 'Loading analytics…'), 'busy');
    else if (result?.error) setPill(status, 'Could not update', 'error');
    else if (result?.generatedAt) setPill(status, `Updated ${ago(result.generatedAt)}`, 'ok');
    else setPill(status, '', '');
    const btn = document.getElementById('an-refresh');
    btn.disabled = loading;
    document.getElementById('an-export').disabled = loading || !result?.weeks;
    btn.classList.toggle('spinning', working);
    renderLoading();
  }

  function render() {
    syncLayout();
    renderStatus();
    const err = result?.error;
    document.getElementById('an-error').hidden = !err;
    document.getElementById('an-error-text').textContent = err ? `Could not load analytics: ${err}` : '';
    if (!result?.weeks) {
      // Nothing loaded, so placeholders would only suggest it's still working.
      const tiles = document.getElementById('an-tiles');
      if (tiles.querySelector('.skeleton')) tiles.replaceChildren();
      return;
    }
    renderTiles(result);
    renderCharts();
    dataTable(document.getElementById('table-commits'), result.weeks, charts.commits);
    dataTable(document.getElementById('table-prs'), result.weeks, charts.prs);
    trendTable(document.getElementById('table-trend'), result.weeks, charts.trend);
    renderSizes(result);
    renderHeat(result);
    renderRounds(result);
    renderBalance(result);
    renderRepos(result);
    renderNotes(result);
  }

  async function load(force) {
    if (loading) return;
    loading = true;
    progress = '';
    setBusy('analytics', true);
    renderStatus();
    try {
      result = await window.api.getAnalytics(days, force, needs());
    } catch (e) {
      result = { error: e.message };
    } finally {
      loading = false;
      setBusy('analytics', false);
      render();
      document.body.dataset.analytics = 'ready';
    }
  }

  window.api.onAnalyticsProgress((text) => { progress = text; renderStatus(); });

  for (const r of document.querySelectorAll('input[name="an-range"]')) {
    r.addEventListener('change', () => { days = Number(r.value); result = null; load(false); });
  }
  const refreshBtn = document.getElementById('an-refresh');
  refreshBtn.append(icon('refresh'));
  refreshBtn.addEventListener('click', () => {
    load(true);
    if (isVisible('load')) fetchReviewLoad(true);
  });
  document.getElementById('an-export').addEventListener('click', exportCsv);

  let resizeTimer = null;
  window.addEventListener('resize', () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => {
      if (document.getElementById('view-analytics').hidden || !result?.weeks) return;
      renderCharts();
      renderHeat(result);
    }, 120);
  });
  setInterval(renderStatus, 30000);

  window.AnalyticsView = {
    show() {
      syncLayout();
      if (!result || result.days !== days) load(false);
      else render();
      // Reviews waiting on you come from the app's PRs, or from a search cached for 5 minutes.
      if (isVisible('load')) fetchReviewLoad(false);
    },
    rerender: render,
    /** Updates Reviews waiting on you after a check changed the PRs. */
    refreshLoad() {
      if (isVisible('load')) fetchReviewLoad(false);
    },
    renderStatus,
    /** Turns Customize mode on or off. */
    toggleCustomize: () => setEditing(!editing),
    /** The CSV that Export would save, or null before analytics load. */
    csv: () => (result?.weeks ? toCsv(result) : null)
  };
})();
