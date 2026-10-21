// ---------- Settings › Usage's chart: PR Watch's use of the week against its week budget (bin/planusage/chart.py) ----------
// Two views, Week and Day (this Mac's midnight to midnight), picked in a dropdown. html(chart, pick): the dropdown, the
// SVG and the words under it, from GET /api/usage's "chart". The budget line is dashed amber with "budget" on it, the
// go-on line (the resume row on) dashed green, the use so far a green line over its area with a dot and "now 6 %", the
// zig-zag from now at PR Watch's usual pace dotted, a ring where passes pause and where they go on, the red dashed line
// where the week runs out and the thin grey dashed one where the budget line catches up with the use. Each time on top
// of its line, the later one a row up when they would touch. esc, dropdown: the page's.
const usageChart = (() => {
  const W = 560, LEFT = 44, RIGHT = 552, BOTTOM = 118, ROW = 14, TOUCH = 52;   // the picture's size, its plot, a row of times, how near two times may be
  const PICKS = [{value: "week", label: "Week"}, {value: "day", label: "Day"}];
  const num = n => Math.round(n * 100) / 100;
  const at80 = line => Math.floor((line.length - 1) * 0.8);   // where "budget" sits on its line: clear of the times at its end

  function frame(view, top) {                           // the grid, its labels, the days or hours under it
    const x = at => LEFT + at / 100 * (RIGHT - LEFT), y = v => BOTTOM - (v - view.ymin) / (view.ymax - view.ymin) * (BOTTOM - top);
    const grid = view.xticks.map(t => `<line x1="${num(x(t.x))}" y1="${top}" x2="${num(x(t.x))}" y2="${BOTTOM}" stroke="var(--line)" opacity=".5"/>`
      + `<text x="${num(x(t.x) + 6)}" y="${BOTTOM + 16}" fill="var(--muted)" font-size="11">${esc(t.label)}</text>`).join("")
      + view.yticks.map(v => `<line x1="${LEFT}" y1="${num(y(v))}" x2="${RIGHT}" y2="${num(y(v))}" stroke="var(--line)"${v === view.ymin ? "" : ' opacity=".5"'}/>`
        + `<text x="${LEFT - 6}" y="${num(y(v) + 4)}" fill="var(--muted)" font-size="11" text-anchor="end">${v} %</text>`).join("");
    return {x, y, grid};
  }

  const path = (points, x, y) => points.map(([px, py]) => `${num(x(px))},${num(y(py))}`).join(" ");

  function times(view, x) {                              // each time on top of its line, the later one a row up when they would touch
    const found = [view.out && {x: view.out.x, text: view.out.time, colour: "var(--red)", line: view.out},
      view.catch && {x: view.catch.x, text: view.catch.time, colour: "var(--muted)", line: view.catch}].filter(Boolean).sort((a, b) => a.x - b.x);
    const rows = [];
    found.forEach(t => {
      t.px = x(t.x);
      t.row = rows.findIndex(row => row.every(o => Math.abs(o.px - t.px) >= TOUCH));
      if (t.row < 0) { t.row = rows.length; rows.push([]); }
      rows[t.row].push(t);
    });
    return {found, count: rows.length};
  }

  function svg(view) {
    const laid = times(view, at => LEFT + at / 100 * (RIGHT - LEFT)), top = 12 + laid.count * ROW, {x, y, grid} = frame(view, top);
    const used = view.used.length ? `<polygon points="${path(view.used, x, y)} ${num(x(view.used[view.used.length - 1][0]))},${BOTTOM} ${num(x(view.used[0][0]))},${BOTTOM}" fill="var(--green)" opacity=".18"/>`
      + `<polyline points="${path(view.used, x, y)}" fill="none" stroke="var(--green)" stroke-width="2.5"/>` : "";
    const now = view.now ? `<circle cx="${num(x(view.now[0]))}" cy="${num(y(view.now[1]))}" r="4" fill="var(--green)"/>`
      + `<text x="${num(x(view.now[0]) + 8)}" y="${num(y(view.now[1]) - 6)}" fill="var(--text)" font-size="11">now ${num(view.now[1])} %</text>` : "";
    const budget = view.budget.length ? `<polyline points="${path(view.budget, x, y)}" fill="none" stroke="var(--amber)" stroke-width="2" stroke-dasharray="6 5"/>`
      + `<text x="${num(x(view.budget[at80(view.budget)][0]))}" y="${num(y(view.budget[at80(view.budget)][1]) - 8)}" fill="var(--amber)" font-size="11" text-anchor="middle">budget</text>` : "";
    const resume = view.resume ? `<polyline points="${path(view.resume, x, y)}" fill="none" stroke="var(--green)" stroke-width="1.5" stroke-dasharray="6 5"/>` : "";
    const zig = view.zig ? `<polyline points="${path(view.zig, x, y)}" fill="none" stroke="var(--text)" stroke-width="1.5" stroke-dasharray="1.5 3"/>` : "";
    const rings = view.rings.map(r => `<circle cx="${num(x(r.x))}" cy="${num(y(r.y))}" r="3.5" fill="none" stroke="var(--amber)" stroke-width="1.5"/>`).join("");
    const catching = view.catch ? `<line x1="${num(x(view.now ? view.now[0] : 0))}" y1="${num(y(view.catch.y))}" x2="${num(x(view.catch.x))}" y2="${num(y(view.catch.y))}" stroke="var(--muted)" stroke-width="1" stroke-dasharray="4 4"/>` : "";
    const marks = laid.found.map(t => `<line x1="${num(t.px)}" y1="${top}" x2="${num(t.px)}" y2="${BOTTOM}" stroke="${t.colour}" stroke-width="1" stroke-dasharray="3 3"/>`
      + `<text x="${num(t.px)}" y="${12 + (laid.count - 1 - t.row) * ROW - 2}" fill="${t.colour}" font-size="11" text-anchor="${t.px > RIGHT - 34 ? "end" : "middle"}">${esc(t.text)}</text>`).join("");
    return `<svg class="uchart" width="${W}" height="${BOTTOM + 24}" viewBox="0 0 ${W} ${BOTTOM + 24}" role="img" aria-label="${esc(view.name)}: PR Watch's use against its budget">`
      + grid + budget + resume + used + catching + zig + marks + rings + now + "</svg>";
  }

  function html(chart, pick = "week") {
    const view = chart[pick] || chart.week;
    return `<div class="uchartbox">${dropdown.box(PICKS, pick, 'data-chart-pick aria-label="Chart view"')}${svg(view)}`
      + view.texts.map(text => `<div class="small${/^runs out/.test(text) ? " out" : ""}">${esc(text)}</div>`).join("") + "</div>";
  }

  function wire(box, chart) {                           // a pick in the dropdown draws the other view
    const draw = pick => { box.innerHTML = html(chart, pick); };
    box.addEventListener("input", e => { if (e.target.matches("[data-chart-pick]")) draw(e.target.value); });
    draw("week");
  }
  return {html, wire};
})();
