// ---------- My PRs: the ticket's criteria, in the Review part's fold (the record's "acs") ----------
// Named as the ticket names them, its numbers only if it has them, where they came from; or that it has none
// (specs/acs-kinds-accepted.png). A review from before ("acs_from" unknown): "AC" and its numbers. My PRs' Review row
// says count() on its button and shows html() in the review it opens; the gallery shows them (part "criteria"). The page's esc.
const criteriaUi = (() => {
  const AC = /^\W*(?:acceptance\s*criteri|a\.?c\.?s?(?![a-z]))/i;   // "Acceptance criteria", "ACs": the fold says "AC"

  function summary(rows, from) {                        // "AC 6 of 7 met · 1 out of scope", "Definition of done: 2 of 2 met"; a partly or missed one is a row of its own
    const count = verdict => rows.filter(row => row.verdict === verdict).length;
    const met = `${count("met")} of ${rows.length} met`;
    return [!from || AC.test(from) ? `AC ${met}` : `${from}: ${met}`, count("out of scope") && `${count("out of scope")} out of scope`].filter(Boolean).join(" · ");
  }

  const placeOf = row => `${esc(row.file.split("/").pop())}${row.line ? `<span class="acln">:${esc(row.line)}</span>` : ""}`;   // file name:line
  const headOf = (row, numbered) => `${numbered ? `AC ${row.ac}` : row.ac}${row.file ? ` · ${row.file.split("/").pop()}${row.line ? `:${row.line}` : ""}` : ""}`;   // the quote's head: "AC 9 · RetentionJob.java:117"

  function where(row) {                                 // file name:line (the path on hover; at the head read), then its test or "no test"
    const test = row.test ? `<span class="actest" title="${esc(row.test)}">${esc(row.test)}</span>` : `<span class="acnotest">no test</span>`;
    if (!row.file) return row.verdict === "missed" ? `<span class="acnotest">Not in the change</span>`
      : row.verdict === "out of scope" && !row.test ? "" : test;
    const place = placeOf(row);
    return (row.link ? `<a class="acfile" href="${esc(row.link)}" target="_blank" rel="noopener" title="${esc(row.file)}: where the code meets it, on GitHub">${place}</a>`
      : `<span class="acfile" title="${esc(row.file)}">${place}</span>`) + test;
  }

  function rowHtml(row, numbered, key) {                // number or bullet · the ticket's words, where under · verdict, Ask › under it
    const under = where(row);
    return `<div class="acrow ac-${esc(String(row.verdict).replace(/ /g, "-"))}"><span class="acn">${numbered ? esc(row.ac) : "•"}</span>`
      + `<div><div class="acsays">${esc(row.says || "")}</div>${under ? `<div class="acwhere">${under}</div>` : ""}</div>`
      + `<span class="acv"><span>${esc(row.verdict)}</span>${askRow.html(`${key} ac-${row.ac}`, headOf(row, numbered), row.says || "")}</span></div>`;
  }

  const ticket = r => r.acs_key || r.ticket || "";
  const source = r => r.acs_from                        // "From ABC-4590 · Acceptance criteria"
    ? `<div class="acsrc">From ${ticket(r) ? `${esc(ticket(r))} · ` : ""}<b>${esc(r.acs_from)}</b></div>` : "";
  const none = r => `<div class="acnone"><b>${esc(ticket(r))}</b> has no acceptance criteria · checked against the description</div>`;

  const numbered = r => r.acs_numbered === true || !("acs_from" in r);
  function html(pr) {                                   // each criterion, the line of none, or "" (no ticket, a review from before it)
    const r = pr.review || {}, rows = r.acs || [];
    if (!rows.length) return r.noCriteria ? none(r) : "";
    const list = rs => `<div class="acrows">${rs.map(row => rowHtml(row, numbered(r), `${pr.repo}#${pr.number}`)).join("")}</div>`;
    const out = rows.filter(row => row.verdict === "out of scope"), shown = rows.filter(row => !out.includes(row));
    const words = out.map(row => `${numbered(r) ? `${row.ac} ` : ""}${row.says || ""}`).join(" · ");
    const fold = out.length ? `<div class="acout" title="${esc(words)}">Out of scope: ${esc(words)}</div>` : "";
    return `<div class="aclist">${shown.length ? list(shown) : ""}${fold}${source(r)}</div>`;
  }
  function count(pr) {                                  // its summary, the dropdown of the Review row: "AC 8 of 10 met · 1 out of scope"; or ""
    const r = pr.review || {}, rows = r.acs || [];
    return rows.length ? summary(rows, r.acs_from) : "";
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
  }}), {summary, html, count});
})();
