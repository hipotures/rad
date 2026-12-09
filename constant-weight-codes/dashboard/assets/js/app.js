/* cwc-dash frontend: generic ChartDelta renderer + diff poller + CWC diagnostics row.
   Preserves frontier-dash's visual grammar, theme switching, zoom modal, and relative URLs. */
(function () {
  'use strict';

  const DIFF_EVERY_SEC = 10;
  const $ = (sel) => document.querySelector(sel);
  const el = (tag, attrs = {}, ...kids) => {
    const n = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (k === 'class') n.className = v; else if (k === 'text') n.textContent = v; else n.setAttribute(k, v);
    }
    for (const k of kids) if (k != null) n.append(k);
    return n;
  };

  const S = {
    allRuns: [], runs: [], filter: 'all', run: null, baseline: '', window: '15m',
    theme: localStorage.getItem('cwcdash.theme') || 'dark',
    paused: false, countdown: DIFF_EVERY_SEC, runsPollTicks: 0, runsSig: '',
    // Follow mode: auto-switch to the newest ACTIVE run whenever a new one appears (persisted).
    follow: localStorage.getItem('cwcdash.follow') === '1', followSeen: null,
    gen: null, rev: null, hostId: null,
    models: new Map(), charts: new Map(), diagCharts: new Map(), layoutKey: '',
    lastPayload: null, lastBytes: 0, lastAt: null, zoom: null, focusedChart: null,
  };

  function readHash() {
    const h = new URLSearchParams(location.hash.slice(1));
    S.run = h.get('run') || null;
    S.baseline = h.get('baseline') || '';
    S.filter = h.get('filter') || 'all';
    const w = h.get('window');
    if (['5m', '15m', '1h', '6h', 'all'].includes(w)) S.window = w;
  }
  function writeHash() {
    const h = new URLSearchParams();
    if (S.filter && S.filter !== 'all') h.set('filter', S.filter);
    if (S.run) h.set('run', S.run);
    if (S.baseline) h.set('baseline', S.baseline);
    if (S.window) h.set('window', S.window);
    history.replaceState(null, '', '#' + h.toString());
  }

  async function api(path) {
    const res = await fetch(path, { credentials: 'same-origin', cache: 'no-store' });
    const body = await res.text();
    S.lastBytes = body.length;
    if (!res.ok) throw new Error('HTTP ' + res.status + ' for ' + path);
    return JSON.parse(body);
  }
  function viewParams(extra) {
    const p = new URLSearchParams({ window: S.window });
    if (S.baseline) p.set('baseline', S.baseline);
    for (const [k, v] of Object.entries(extra || {})) if (v != null) p.set(k, String(v));
    return p.toString();
  }

  const pad = (n) => String(n).padStart(2, '0');
  function fmtTime(ms) {
    const d = new Date(ms);
    return pad(d.getHours()) + ':' + pad(d.getMinutes()) + ':' + pad(d.getSeconds());
  }
  function fmtNum(v) {
    if (v == null || Number.isNaN(v)) return '—';
    const a = Math.abs(v);
    if (a >= 1000) return v.toLocaleString('en-US', { maximumFractionDigits: 1 });
    if (a >= 10) return v.toFixed(1);
    return v.toFixed(3).replace(/\.?0+$/, '') || '0';
  }
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

  // ---------- Generic ChartDelta Renderer ----------
  function buildOption(m, opts = {}) {
    const isTime = m.x_axis.type === 'time';
    const horizontal = !isTime && !!m.horizontal;
    let cats = null;
    if (!isTime) {
      const seen = [];
      for (const s of m.series) for (const p of s.data) if (!seen.includes(String(p[0]))) seen.push(String(p[0]));
      cats = seen;
    }
    const maxRightOffset = Math.max(0, ...m.y_axes.filter((a) => a.position === 'right').map((a) => a.offset || 0));
    const valueAxes = m.y_axes.map((a, i) => ({
      type: 'value', name: a.name, nameGap: horizontal ? 18 : 10,
      nameLocation: horizontal ? 'middle' : 'end',
      position: horizontal ? (a.position === 'right' ? 'top' : 'bottom') : a.position,
      offset: a.offset || 0,
      nameTextStyle: horizontal ? {} : { align: a.position === 'right' ? ((a.offset || 0) > 0 ? 'left' : 'right') : 'left' },
      min: a.min, max: m.percent && i === 0 ? 100 : a.max,
      scale: isTime && a.min == null,
      splitLine: { show: i === 0 }, alignTicks: false,
    }));
    const axisKey = horizontal ? 'xAxisIndex' : 'yAxisIndex';
    const fill = parseFloat(TM.css('--tm-chart-fill-opacity')) || 0.2;
    const series = m.series.map((s, i) => {
      const base = {
        name: s.name, type: s.type, [axisKey]: Math.min(s.y_axis, valueAxes.length - 1),
        stack: s.stack || undefined, connectNulls: false, animation: false,
        data: isTime ? s.data.map((p) => [p[0], p[1]])
          : cats.map((c) => { const p = s.data.find((q) => String(q[0]) === c); return p ? p[1] : null; }),
      };
      if (s.type === 'line') {
        base.lineStyle = { type: s.style || 'solid', width: s.area ? 1.2 : 1.7 };
        base.showSymbol = !isTime || (s.data && s.data.length <= 2);
        base.symbol = i % 2 ? 'emptyRect' : 'rect';
        base.symbolSize = 5;
        if (s.area) base.areaStyle = { opacity: fill };
      }
      return base;
    });
    for (const ml of m.mark_lines || []) {
      const idx = ml.axis === 'x' ? 0 : Math.max(0, series.findIndex((s) => s[axisKey] === ml.y_axis));
      const target = series[idx] || series[0];
      if (!target) continue;
      const t = TM.tone(ml.tone);
      const key = (ml.axis === 'x') !== horizontal ? 'xAxis' : 'yAxis';
      target.markLine = target.markLine || { symbol: 'none', animation: false, data: [] };
      target.markLine.data.push({
        [key]: ml.value, name: ml.label,
        lineStyle: { color: t.color, type: t.type, width: 1 },
        label: { show: true, position: 'insideEndTop', formatter: ml.label, color: t.color, fontFamily: TM.css('--tm-font-mono'), fontSize: 10 },
      });
    }
    const catAxis = { type: 'category', data: cats, name: m.x_axis.name, nameLocation: 'end', nameGap: 4, axisLabel: { interval: 0, hideOverlap: false } };
    const insideZoom = { type: 'inside', filterMode: 'none' };
    if (!opts.zoomed) insideZoom.disabled = !opts.focused;
    if (opts.zoomRange) {
      insideZoom.start = opts.zoomRange.start;
      insideZoom.end = opts.zoomRange.end;
    }
    return {
      legend: { type: 'scroll', data: m.series.map((s) => s.name), right: opts.zoomed ? 8 : 36 },
      grid: horizontal
        ? { left: 8, right: 24, top: 44, bottom: 26, containLabel: true }
        : { left: 52, right: 54 + maxRightOffset, top: 46, bottom: opts.zoomed && isTime ? 62 : 26 },
      tooltip: {
        trigger: 'axis', confine: true, axisPointer: { type: isTime ? 'line' : 'shadow' },
        formatter: (items) => {
          if (!items.length) return '';
          const head = isTime ? fmtTime(items[0].value[0]) : esc(items[0].axisValue);
          const rows = items.filter((it) => (isTime ? it.value[1] : it.value) != null).map((it) => {
            const v = isTime ? it.value[1] : it.value;
            return it.marker + esc(it.seriesName) + ': <b>' + fmtNum(v) + '</b>';
          });
          return '<div style="font-weight:600;margin-bottom:2px">' + head + '</div>' + rows.join('<br>');
        },
      },
      xAxis: isTime ? { type: 'time' } : horizontal ? valueAxes : catAxis,
      yAxis: horizontal ? { ...catAxis, name: '', inverse: true } : valueAxes,
      dataZoom: !isTime ? []
        : opts.zoomed
          ? [insideZoom, { type: 'slider', filterMode: 'none', bottom: 10, height: 18, showDetail: false, brushSelect: false }]
          : [insideZoom],
      series,
    };
  }

  function isZoomableChart(id) {
    const m = S.models.get(id);
    return !!(m && m.x_axis && m.x_axis.type === 'time');
  }

  function setFocusedChart(id) {
    const next = id && S.charts.has(id) && isZoomableChart(id) ? id : null;
    if (S.focusedChart === next) return;
    const prev = S.focusedChart;
    S.focusedChart = next;
    if (prev) {
      const prevCell = document.querySelector('[data-cell="' + prev + '"]');
      if (prevCell) prevCell.classList.remove('tm-cell--focused');
      const prevChart = S.charts.get(prev);
      if (prevChart && isZoomableChart(prev)) {
        prevChart.setOption({ dataZoom: [{ type: 'inside', disabled: true }] });
      }
    }
    if (next) {
      const nextCell = document.querySelector('[data-cell="' + next + '"]');
      if (nextCell) nextCell.classList.add('tm-cell--focused');
      const nextChart = S.charts.get(next);
      if (nextChart) {
        nextChart.setOption({ dataZoom: [{ type: 'inside', disabled: false }] });
      }
    }
  }

  function renderChart(id, opts = {}) {
    const m = S.models.get(id), chart = S.charts.get(id);
    if (!m || !chart) return;
    let zoomRange = null;
    if (opts.preserveZoom && m.x_axis.type === 'time') {
      const cur = chart.getOption();
      const dz = cur && cur.dataZoom && cur.dataZoom[0];
      if (dz && dz.start != null && dz.end != null && (dz.start > 0 || dz.end < 100)) {
        zoomRange = { start: dz.start, end: dz.end };
      }
    }
    chart.setOption(
      buildOption(m, { focused: S.focusedChart === id, zoomRange }),
      { replaceMerge: ['series', 'xAxis', 'yAxis', 'dataZoom'] },
    );
    const notes = document.querySelector('[data-notes="' + id + '"]');
    if (notes) notes.textContent = (m.notes || []).join(' · ');
    if (S.zoom && S.zoom.id === id) renderZoom();
  }

  const EXPAND_ICON = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square">'
    + '<path d="M2 6V2h4M10 2h4v4M14 10v4h-4M6 14H2v-4"/></svg>';

  function openZoom(id) {
    const m = S.models.get(id);
    const dlg = $('#zoom');
    if (!m || !dlg) return;
    setFocusedChart(null);
    closeZoom();
    $('#zoom-title').textContent = m.title;
    dlg.showModal();
    S.zoom = { id, chart: TM.init($('#zoom-chart')) };
    renderZoom();
  }
  function renderZoom() {
    const m = S.models.get(S.zoom.id);
    if (!m) return;
    S.zoom.chart.setOption(buildOption(m, { zoomed: true }), { replaceMerge: ['series', 'xAxis', 'yAxis', 'dataZoom'] });
    $('#zoom-notes').textContent = (m.notes || []).join(' · ');
  }
  function closeZoom() {
    if (!S.zoom) return;
    TM.dispose(S.zoom.chart);
    S.zoom = null;
    const dlg = $('#zoom');
    if (dlg.open) dlg.close();
  }

  function buildLayout(charts) {
    const key = charts.map((c) => c.group + ':' + c.id).join('|');
    if (key === S.layoutKey) return;
    S.focusedChart = null;
    for (const c of S.charts.values()) TM.dispose(c);
    S.charts.clear();
    const root = $('#panels');
    root.replaceChildren();
    const groups = [];
    for (const c of charts) {
      let g = groups.find((x) => x.name === c.group);
      if (!g) groups.push((g = { name: c.group, charts: [] }));
      g.charts.push(c);
    }
    const GROUP_TITLES = {
      search: 'Search Progress & Structural Escape',
      pipeline: 'GPU↔CPU Pipeline Health',
      policy_population: 'Regime / Hole-Policy Yield & Island Population',
      ml_cal: 'ML Meta-Controller Calibration & Top Features',
      ml_routing: 'ML Cohort Routing, PT Auto-Tuner & Shadow Audit',
      host_gpu: 'Host & RTX 4090 Resources',
    };
    for (const g of groups) {
      const body = el('div', { class: 'tm-panel__body' });
      const panel = el('section', { class: 'tm-panel' + (g.charts.length >= 2 ? ' tm-panel--wide' : '') },
        el('header', { class: 'tm-panel__head' },
          el('span', { text: GROUP_TITLES[g.name] || g.charts[0].title }),
          el('small', { text: g.charts.map((c) => c.title).join(' · ') })),
        body);
      for (const c of g.charts) {
        const box = el('div', { class: 'tm-chart', 'data-chart': c.id });
        const zoom = el('button', { type: 'button', class: 'tm-icon-btn tm-cell__zoom', 'aria-label': 'Expand chart: ' + c.title });
        zoom.innerHTML = EXPAND_ICON;
        zoom.addEventListener('click', () => openZoom(c.id));
        const zoomable = !!(c.x_axis && c.x_axis.type === 'time');
        const cell = el('div', { class: 'tm-cell', 'data-cell': c.id },
          el('div', { class: 'tm-cell__title', text: c.title }),
          el('div', { class: 'tm-cell__notes', 'data-notes': c.id }),
          zoom, box);
        if (zoomable) {
          cell.addEventListener('click', (e) => {
            if (e.target.closest('.tm-cell__zoom')) return;
            if (window.getSelection && window.getSelection().toString()) return;
            setFocusedChart(c.id);
          });
        }
        body.append(cell);
      }
      root.append(panel);
    }
    for (const box of root.querySelectorAll('[data-chart]')) S.charts.set(box.dataset.chart, TM.init(box));
    S.layoutKey = key;
  }

  // ---------- Bottom Diagnostics Row (4 Specialized CWC Diagnostics) ----------
  function ensureDiagLayout() {
    const root = $('#diagnostics');
    if (root.dataset.built === '1') return;
    root.replaceChildren();

    const makePanel = (title, sub, id, isChart) => {
      const body = isChart
        ? el('div', { class: 'tm-chart tm-chart--diag', id })
        : el('div', { class: 'tm-log-wrap', id });
      return el('section', { class: 'tm-panel' },
        el('header', { class: 'tm-panel__head' }, el('span', { text: title }), el('small', { text: sub, id: id + '-sub' })),
        body);
    };

    root.append(
      makePanel('Snap-Back / D&R Funnel', 'stage conversion', 'diag-funnel', true),
      makePanel('Island Population Snapshot', 'per-island energy vs stall', 'diag-islands', true),
      makePanel('Pairwise Distance Spectrum', 'best valid vs seed · non-mod-4 highlighted', 'diag-spectrum', true),
      makePanel('Milestone Event Log', 'breakthroughs, checkpoints & warnings', 'diag-events', false),
    );
    for (const cid of ['diag-funnel', 'diag-islands', 'diag-spectrum']) {
      S.diagCharts.set(cid, TM.init($('#' + cid)));
    }
    root.dataset.built = '1';
  }

  function renderDiagnostics(payload) {
    ensureDiagLayout();
    const diag = payload.diagnostics || {};
    const funnel = diag.funnel || [];
    const spec = diag.spectrum || {};
    const events = diag.events || [];
    const q = diag.quantiles || {};

    // 1. Funnel horizontal bar chart
    const cFunnel = S.diagCharts.get('diag-funnel');
    if (cFunnel) {
      cFunnel.setOption({
        animation: false,
        grid: { left: 8, right: 44, top: 14, bottom: 24, containLabel: true },
        tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
        xAxis: { type: 'value' },
        yAxis: { type: 'category', inverse: true, data: funnel.map((f) => f.stage), axisLabel: { interval: 0 } },
        series: [{
          name: 'Count', type: 'bar', data: funnel.map((f) => f.count),
          label: { show: true, position: 'right', fontFamily: TM.css('--tm-font-mono'), fontSize: 10, color: TM.css('--tm-text-2') },
          itemStyle: { color: TM.css('--tm-chart-1') },
        }],
      }, true);
    }

    // 2. Island Population Distribution (Cur E vs PT Temp T when available — fixed X-axis! — else vs Stall)
    const cIsl = S.diagCharts.get('diag-islands');
    const isls = spec.islands || [];
    const hasTemp = diag.mode === 'mode-b' && isls.some((it) => typeof it.temp === 'number' && it.temp > 0);
    $('#diag-islands-sub').textContent = (hasTemp ? 'E(T) Boltzmann map · ' : '')
      + 'p10=' + fmtNum(q.e_p10) + ' p50=' + fmtNum(q.e_p50) + ' p90=' + fmtNum(q.e_p90)
      + ' · inj=' + (q.injected_alive ?? 0);
    if (cIsl) {
      const normalPts = [], injPts = [], reheatPts = [];
      for (const it of isls) {
        const xVal = hasTemp ? (it.temp || 0) : (it.stall || 0);
        const pt = [xVal, it.cur_e || 0, it.id, it.regime || '', it.best_e || 0, it.stall || 0, it.cohort ?? 0];
        if (it.injected) injPts.push(pt);
        else if (it.reheat) reheatPts.push(pt);
        else normalPts.push(pt);
      }
      cIsl.setOption({
        animation: false,
        legend: { top: 4, right: 10, data: ['Normal', 'Reheating/Dip', 'Injected'] },
        grid: { left: 50, right: 18, top: 44, bottom: 32 },
        tooltip: {
          trigger: 'item',
          formatter: (p) => {
            const v = p.value;
            const xLine = hasTemp
              ? 'PT Temp T: <b>' + fmtNum(v[0]) + '</b> · Cohort #' + v[6] + ' · Stall: ' + fmtNum(v[5])
              : 'Stall: <b>' + fmtNum(v[0]) + '</b>';
            return '<b>Island #' + v[2] + '</b> (' + esc(v[3]) + ')<br>Cur E/Drift: <b>' + v[1] + '</b> · Best: ' + v[4] + '<br>' + xLine;
          },
        },
        xAxis: hasTemp
          ? { type: 'log', name: 'PT Temp (T, log)', nameLocation: 'middle', nameGap: 18, min: 0.03 }
          : { type: 'value', name: 'Stall', nameLocation: 'middle', nameGap: 18 },
        yAxis: {
          type: 'value',
          name: diag.mode === 'mode-b' ? 'Cur E' : 'Drift',
          nameGap: 12,
          nameTextStyle: { align: 'left' },
        },
        series: [
          { name: 'Normal', type: 'scatter', symbolSize: 6, data: normalPts, itemStyle: { color: TM.css('--tm-chart-1') } },
          { name: 'Reheating/Dip', type: 'scatter', symbolSize: 7, data: reheatPts, itemStyle: { color: TM.css('--tm-chart-2') } },
          { name: 'Injected', type: 'scatter', symbolSize: 8, symbol: 'diamond', data: injPts, itemStyle: { color: TM.css('--tm-chart-3') } },
        ],
      }, true);
    }

    // 3. Pairwise Distance Spectrum (current best valid vs seed, highlighting non-mod-4 bars!)
    const cSpec = S.diagCharts.get('diag-spectrum');
    const seedH = spec.seed_dist_hist || {};
    const bestH = spec.best_dist_hist || {};
    const dists = Array.from(new Set([...Object.keys(seedH), ...Object.keys(bestH)])).map(Number).sort((a, b) => a - b);
    const nm4Best = spec.best_non_mod4_pairs ?? 0;
    const nm4Seed = spec.seed_non_mod4_pairs ?? 0;
    $('#diag-spectrum-sub').textContent = 'non-mod-4 pairs: best=' + fmtNum(nm4Best) + ' vs seed=' + fmtNum(nm4Seed);
    if (cSpec) {
      const colMod4 = TM.css('--tm-chart-1');
      const colNonMod4 = TM.css('--tm-chart-6');
      const colSeed = TM.css('--tm-chart-7');
      cSpec.setOption({
        animation: false,
        legend: { top: 4, right: 10, data: ['Seed', 'Best Valid (mod4 / non-mod4)'] },
        grid: { left: 56, right: 16, top: 44, bottom: 32 },
        tooltip: {
          trigger: 'axis', axisPointer: { type: 'shadow' },
          formatter: (items) => {
            if (!items.length) return '';
            const dVal = Number(items[0].axisValue);
            const tag = (dVal % 4 !== 0) ? ' <b style="color:' + colNonMod4 + '">[NON-MOD-4]</b>' : ' [mod 4]';
            return '<b>d_H = ' + dVal + '</b>' + tag + '<br>'
              + items.map((it) => it.marker + esc(it.seriesName) + ': <b>' + fmtNum(it.value) + '</b>').join('<br>');
          },
        },
        xAxis: {
          type: 'category',
          data: dists.map(String),
          axisLabel: {
            interval: 0,
            color: (val) => (Number(val) % 4 !== 0 ? colNonMod4 : TM.css('--tm-text-2')),
            fontWeight: (val) => (Number(val) % 4 !== 0 ? 700 : 500),
          },
        },
        yAxis: { type: 'value', name: 'Pairs', nameGap: 12, nameTextStyle: { align: 'left' } },
        series: [
          { name: 'Seed', type: 'bar', data: dists.map((d) => seedH[String(d)] || 0), itemStyle: { color: colSeed, opacity: 0.6 } },
          {
            name: 'Best Valid (mod4 / non-mod4)', type: 'bar',
            data: dists.map((d) => ({
              value: bestH[String(d)] || 0,
              itemStyle: { color: d % 4 !== 0 ? colNonMod4 : colMod4 },
            })),
          },
        ],
      }, true);
    }

    // 4. Milestone Event Log
    const evWrap = $('#diag-events');
    $('#diag-events-sub').textContent = events.length + ' recent events';
    if (!events.length) {
      evWrap.replaceChildren(el('div', { class: 'tm-state', text: 'No milestone events recorded yet.' }));
    } else {
      const tbody = el('tbody', {}, ...events.map((ev) => el('tr', {},
        el('td', { text: (ev.ts || '').replace('T', ' ').replace('Z', ''), style: 'white-space:nowrap' }),
        el('td', {}, el('span', { class: 'tm-ev-badge', 'data-ev': ev.event, text: ev.event })),
        el('td', { text: ev.message }),
      )));
      const tbl = el('table', { class: 'tm-log-table' },
        el('thead', {}, el('tr', {}, el('th', { text: 'UTC Time' }), el('th', { text: 'Event' }), el('th', { text: 'Details' }))),
        tbody);
      const meta = payload.meta || {};
      const mBar = el('div', { class: 'tm-meta-bar' },
        el('span', { text: 'src_sha256: ' + (meta.source_tree_sha256 || '—').slice(0, 16) }),
        el('span', { text: 'seed: ' + (meta.seed_path || '—') }),
        el('span', { text: 'pid: ' + (meta.pid ?? '—') }),
        el('span', { text: 'resumes: ' + (meta.resumed_count ?? 0) }),
      );
      evWrap.replaceChildren(tbl, mBar);
    }
  }

  function renderKpis(kpis) {
    const strip = $('#kpis');
    strip.replaceChildren(...(kpis || []).map((k) => el('div', { class: 'tm-kpi', 'data-tone': k.tone, 'data-key': k.key },
      el('div', { class: 'tm-label', text: k.label }),
      el('div', { class: 'tm-kpi__value' }, el('span', { class: 'tm-mark', 'aria-hidden': 'true' }), k.value),
      el('div', { class: 'tm-kpi__sub', text: k.sub, title: k.sub }))));
  }

  function setStatus(text, isError) {
    const s = $('#status');
    s.textContent = text;
    s.style.color = isError ? 'var(--tm-danger)' : '';
  }

  function showNoRuns(watch) {
    S.run = null; S.gen = null; S.rev = null; S.hostId = null; S.focusedChart = null;
    for (const c of S.charts.values()) TM.dispose(c);
    S.charts.clear(); S.models.clear(); S.layoutKey = '';
    for (const id of ['#run', '#baseline']) fillSelect($(id), [], null);
    $('#kpis').replaceChildren();
    $('#diagnostics').replaceChildren();
    $('#diagnostics').dataset.built = '0';
    const pill = $('#live-pill');
    pill.textContent = 'NO RUNS'; pill.dataset.state = 'IDLE';
    const w = watch || {};
    const lines = ['No CWC telemetry runs discovered yet.'];
    if (w.runs_root) lines.push('Watching ' + w.runs_root + ' for run folders containing meta.json or timeseries.jsonl.');
    lines.push('Launch cwc with --run-dir auto (or --run-dir work/runs/<name>) to stream live metrics.');
    $('#panels').replaceChildren(el('div', { class: 'tm-state' }, ...lines.map((t) => el('p', { text: t }))));
    setStatus('waiting for runs…');
  }

  function fillSelect(sel, opts, value) {
    sel.replaceChildren(...opts.map(([v, label]) => el('option', { value: v, text: label })));
    sel.value = value == null ? '' : value;
    TMSelect.sync(sel);
  }

  function applyFilter() {
    if (S.filter === 'all') S.runs = S.allRuns.slice();
    else if (S.filter.startsWith('mode:')) {
      const m = S.filter.slice(5);
      S.runs = S.allRuns.filter((r) => r.mode === m);
    } else if (S.filter.startsWith('target:')) {
      const t = S.filter.slice(7);
      S.runs = S.allRuns.filter((r) => r.target === t);
    } else S.runs = S.allRuns.slice();
    if (!S.runs.find((r) => r.id === S.run)) S.run = S.runs[0] ? S.runs[0].id : null;
    fillSelect($('#run'), S.runs.map((r) => [r.id, '[' + r.status.slice(0, 3) + '] ' + r.mode + ' · ' + r.target + ' · ' + r.label]), S.run);
    fillSelect($('#baseline'), [['', '— none —']].concat(S.allRuns.filter((r) => r.id !== S.run).map((r) => [r.id, r.mode + ' · ' + r.label])), S.baseline);
  }

  function computeRunsSig(d) {
    return (d.runs || []).map((r) => r.id + ':' + r.status).join('|');
  }

  function runMenuOpen() {
    const tm = $('#run').__tm;
    return !!(tm && tm.root.hasAttribute('data-open'));
  }

  function newestActive(list) {
    const key = (r) => r.started_utc || r.id;
    return list.filter((r) => r.status === 'ACTIVE').sort((a, b) => key(b).localeCompare(key(a)))[0] || null;
  }

  async function loadRuns(preserveIfUnchanged) {
    // Never rebuild the run list under an open dropdown; retry on the next poll instead.
    if (preserveIfUnchanged && runMenuOpen()) return !!S.run;
    const d = await api('./api/runs');
    const sig = computeRunsSig(d);
    if (preserveIfUnchanged && sig === S.runsSig) return !!S.run;
    S.runsSig = sig;
    S.allRuns = d.runs || [];
    const filterOpts = [['all', 'All runs (' + S.allRuns.length + ')']];
    for (const m of d.modes || []) filterOpts.push(['mode:' + m, 'Mode: ' + m]);
    for (const t of d.targets || []) filterOpts.push(['target:' + t, 'Target: ' + t]);
    if (!filterOpts.some(([v]) => v === S.filter)) S.filter = 'all';
    fillSelect($('#filter'), filterOpts, S.filter);
    if (!S.allRuns.length) { showNoRuns(d.watch); return false; }
    applyFilter();
    if (S.follow) {
      const na = newestActive(S.runs);
      if (na && na.id !== S.followSeen) {
        S.followSeen = na.id;
        if (na.id !== S.run) { S.run = na.id; applyFilter(); }
      }
    }
    return !!S.run;
  }

  function applyPayload(d, kind) {
    S.lastPayload = d;
    S.gen = d.gen; S.rev = d.data_rev; S.hostId = d.host_id;
    writeHash();
    const pill = $('#live-pill');
    pill.textContent = d.status || 'IDLE';
    pill.dataset.state = d.status || 'IDLE';
    renderKpis(d.kpis);
    buildLayout(d.charts);
    S.models.clear();
    for (const c of d.charts) { S.models.set(c.id, c); renderChart(c.id, { preserveZoom: kind === 'diff' }); }
    renderDiagnostics(d);
    S.lastAt = new Date();
    setStatus(kind + ' ' + (S.lastBytes / 1024).toFixed(1) + ' KB · rev ' + S.rev + ' · ' + fmtTime(S.lastAt.getTime()));
  }

  async function snapshot() {
    if (!S.run) return;
    setStatus('loading…');
    const d = await api('./api/runs/' + encodeURIComponent(S.run) + '/snapshot?' + viewParams());
    applyPayload(d, 'snap');
  }

  async function diff() {
    if (!S.run || S.gen == null) return loadAll();
    S.runsPollTicks += 1;
    if (S.follow || S.runsPollTicks % 3 === 0) {
      const before = S.run;
      try { await loadRuns(true); } catch (_) {}
      if (S.run !== before) return snapshot();
    }
    const d = await api('./api/runs/' + encodeURIComponent(S.run) + '/diff?' + viewParams({
      gen: S.gen, since_rev: S.rev, since_host_id: S.hostId,
    }));
    if (d.reset) return snapshot();
    S.lastAt = new Date();
    if (d.unchanged) {
      setStatus('idle ' + S.lastBytes + ' B · rev ' + S.rev + ' · ' + fmtTime(S.lastAt.getTime()));
      return;
    }
    applyPayload(d, 'diff');
  }

  async function loadAll() {
    if (await loadRuns()) await snapshot();
  }

  async function guarded(fn) {
    try { await fn(); } catch (e) { setStatus(String(e.message || e), true); }
  }

  function setTheme(t) {
    document.documentElement.classList.add('tm-theme-switching');
    document.documentElement.dataset.tmTheme = t;
    localStorage.setItem('cwcdash.theme', t);
    S.theme = t;
    for (const b of document.querySelectorAll('#theme button')) b.setAttribute('aria-pressed', String(b.dataset.v === t));
    TM.refresh();
    for (const id of S.models.keys()) renderChart(id, { preserveZoom: true });
    if (S.lastPayload) renderDiagnostics(S.lastPayload);
    requestAnimationFrame(() => document.documentElement.classList.remove('tm-theme-switching'));
  }

  function bindSeg(id, current, onPick) {
    const seg = $(id);
    for (const b of seg.querySelectorAll('button')) {
      b.setAttribute('aria-pressed', String(b.dataset.v === String(current)));
      b.addEventListener('click', () => {
        for (const o of seg.querySelectorAll('button')) o.setAttribute('aria-pressed', String(o === b));
        onPick(b.dataset.v);
      });
    }
  }

  function tick() {
    if (!S.paused) {
      S.countdown -= 1;
      if (S.countdown <= 0) { S.countdown = DIFF_EVERY_SEC; guarded(diff); }
    }
    $('#countdown').textContent = S.paused ? 'paused' : 'diff in ' + pad(S.countdown) + 's';
  }

  async function start() {
    readHash();
    document.documentElement.dataset.tmTheme = S.theme;
    for (const sel of document.querySelectorAll('select.tm-select')) TMSelect.enhance(sel);
    bindSeg('#theme', S.theme, setTheme);
    bindSeg('#window', S.window, (v) => { S.window = v; guarded(snapshot); });
    $('#filter').addEventListener('change', (e) => { S.filter = e.target.value; applyFilter(); guarded(snapshot); });
    $('#run').addEventListener('change', (e) => { S.run = e.target.value; applyFilter(); guarded(snapshot); });
    $('#baseline').addEventListener('change', (e) => { S.baseline = e.target.value; guarded(snapshot); });
    $('#pause').addEventListener('click', (e) => {
      S.paused = !S.paused;
      e.currentTarget.setAttribute('aria-pressed', String(S.paused));
      tick();
    });
    const followBtn = $('#follow');
    followBtn.setAttribute('aria-pressed', String(S.follow));
    followBtn.addEventListener('click', () => {
      S.follow = !S.follow;
      S.followSeen = null;
      localStorage.setItem('cwcdash.follow', S.follow ? '1' : '0');
      followBtn.setAttribute('aria-pressed', String(S.follow));
      if (S.follow) guarded(loadAll);
    });
    $('#refresh').addEventListener('click', () => { S.countdown = DIFF_EVERY_SEC; guarded(loadAll); });
    $('#reset-view').addEventListener('click', () => {
      setFocusedChart(null);
      for (const ch of S.charts.values()) ch.dispatchAction({ type: 'dataZoom', start: 0, end: 100 });
      S.window = '15m';
      for (const b of document.querySelectorAll('#window button')) b.setAttribute('aria-pressed', String(b.dataset.v === '15m'));
      guarded(snapshot);
    });
    document.addEventListener('pointerdown', (e) => {
      if (!S.focusedChart) return;
      const cell = e.target && e.target.closest ? e.target.closest('[data-cell]') : null;
      if (!cell || cell.dataset.cell !== S.focusedChart) setFocusedChart(null);
    });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && S.focusedChart && !$('#zoom').open) setFocusedChart(null);
    });
    const dlg = $('#zoom');
    $('#zoom-close').addEventListener('click', closeZoom);
    dlg.addEventListener('close', closeZoom);
    dlg.addEventListener('click', (e) => { if (e.target === dlg) closeZoom(); });
    TM.register();
    await guarded(loadAll);
    setInterval(tick, 1000);
  }

  document.addEventListener('DOMContentLoaded', start);
})();
