// ---------- My PRs: the ticket's criteria, in the Review part's fold (the record's "acs") ----------
// Named as the ticket names them, its numbers only if it has them, where they came from; or that it has none
// (specs/acs-kinds-accepted.png). A review from before ("acs_from" unknown): "AC" and its numbers. My PRs' Review part
// says words() on its line and shows html() in its fold; the gallery shows its folds (part "criteria"). The page's esc.
const criteriaUi = (() => {
  const OTHERS = ["partly", "missed", "out of scope"];  // counted after "met", in this order
  const AC = /^\W*(?:acceptance\s*criteri|a\.?c\.?s?(?![a-z]))/i;   // "Acceptance criteria", "ACs": the fold says "AC"

  function summary(rows, from) {                        // "AC 6 of 7 met · 1 partly", "Definition of done: 2 of 2 met"
    const count = verdict => rows.filter(row => row.verdict === verdict).length;
    const met = `${count("met")} of ${rows.length} met`;
    return [!from || AC.test(from) ? `AC ${met}` : `${from}: ${met}`, ...OTHERS.filter(count).map(v => `${count(v)} ${v}`)].join(" · ");
  }

  function where(row) {                                 // file:line (at the head read), then its test or "no test"
    const test = row.test ? `<span class="actest">${esc(row.test)}</span>` : `<span class="acnotest">no test</span>`;
    if (!row.file) return row.verdict === "missed" ? `<span class="acnotest">Not in the change</span>`
      : row.verdict === "out of scope" && !row.test ? "" : test;
    const place = `${esc(row.file)}${row.line ? `<span class="acln">:${esc(row.line)}</span>` : ""}`;
    return (row.link ? `<a href="${esc(row.link)}" target="_blank" rel="noopener" title="Where the code meets it, on GitHub">${place}</a>` : `<span>${place}</span>`) + test;
  }

  function rowHtml(row, numbered) {                     // number or bullet · the ticket's words, where under · verdict
    const under = where(row);
    return `<div class="acrow ac-${esc(String(row.verdict).replace(/ /g, "-"))}"><span class="acn">${numbered ? esc(row.ac) : "•"}</span>`
      + `<div><div class="acsays">${esc(row.says || "")}</div>${under ? `<div class="acwhere">${under}</div>` : ""}</div>`
      + `<span class="acv">${esc(row.verdict)}</span></div>`;
  }

  const ticket = r => r.acs_key || r.ticket || "";
  const source = r => r.acs_from                        // "From ABC-4590 · Acceptance criteria"
    ? `<div class="acsrc">From ${ticket(r) ? `${esc(ticket(r))} · ` : ""}<b>${esc(r.acs_from)}</b></div>` : "";
  const none = r => `<div class="acnone"><b>${esc(ticket(r))}</b> has no acceptance criteria · checked against the description</div>`;

  const numbered = r => r.acs_numbered === true || !("acs_from" in r);
  const opened = new Set();                             // "api#199": its out-of-scope fold, open through a redraw
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  function html(pr) {                                   // each criterion, the line of none, or "" (no ticket, a review from before it)
    const r = pr.review || {}, rows = r.acs || [];
    if (!rows.length) return r.noCriteria ? none(r) : "";
    const list = rs => `<div class="acrows">${rs.map(row => rowHtml(row, numbered(r))).join("")}</div>`;
    const out = rows.filter(row => row.verdict === "out of scope"), shown = rows.filter(row => !out.includes(row));
    const fold = out.length ? `<details class="acout" data-acout="${esc(keyOf(pr))}"${opened.has(keyOf(pr)) ? " open" : ""}><summary>${out.length} out of scope</summary>${list(out)}</details>` : "";
    return `<div class="aclist">${shown.length ? list(shown) : ""}${fold}${source(r)}</div>`;
  }
  function bind(root) {                                 // the out-of-scope fold stays as you left it
    root.querySelectorAll("details[data-acout]").forEach(d => d.ontoggle = () => d.open ? opened.add(d.dataset.acout) : opened.delete(d.dataset.acout));
  }
  function words(pr) {                                  // its summary as HTML, the met count bold: "AC <b>4</b> of 6 met · 1 partly"; or ""
    const r = pr.review || {}, rows = r.acs || [];
    return rows.length ? esc(summary(rows, r.acs_from)).replace(/^(AC |[^:]+: )(\d+)/, "$1<b>$2</b>") : "";
  }

  const criterion = (ac, says, verdict, more) => Object.assign({ac, says, verdict}, more);
  const card = acs => ({review: {acs_key: "ABC-4590", acs_from: "Acceptance criteria", acs_numbered: true, acs}});
  const NUMBERS = [criterion("1", "Retries three times.", "met", {file: "src/a.py", line: 4, test: "shouldRetryThreeTimes"}),
    criterion("2", "Never pays twice.", "partly", {file: "src/a.py", line: 9}), criterion("3", "Archived tiers leave the list.", "missed")];
  return Object.assign(part("criteria", {frame: "panel", draw: (el, {pr}) => { el.innerHTML = html(pr); }, states: {
    "numbers only": {pr: card(NUMBERS)},
    "named by a word": {pr: card(NUMBERS.slice(0, 2).concat(criterion("Metric", "Counts each rejected control.", "partly"),
      criterion("WARN log", "Logs a WARN line for each skipped row.", "partly")))},
    "some out of scope": {pr: card(NUMBERS.slice(0, 1).concat(criterion("4", "Sends no mail.", "out of scope"),
      criterion("5", "Moves the batch job.", "out of scope")))},
    "a name past 9em": {pr: card(NUMBERS.slice(0, 1).concat(criterion("Observability requirements", "Traces each payment.", "met")))},
  }}), {summary, html, words, bind});
})();
