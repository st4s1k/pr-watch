// ---------- My PRs: the ticket's criteria, folded under a private review's findings (the record's "acs") ----------
// Named as the ticket names them, its numbers only if it has them, where they came from; or that it has none
// (specs/acs-kinds-accepted.png). A review from before ("acs_from" unknown): "AC" and its numbers. The page's esc.
const criteriaUi = (() => {
  const shown = new Set();                              // "api#199 <head>": its table opened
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

  function html(pr) {                                   // the fold, the line of none, or "" (no ticket, a review from before it)
    const r = pr.review || {}, rows = r.acs || [], key = `${pr.repo}#${pr.number} ${r.head}`;
    if (!rows.length) return r.noCriteria ? none(r) : "";
    const numbered = r.acs_numbered === true || !("acs_from" in r);
    return `<details class="aclist" data-acs="${esc(key)}"${shown.has(key) ? " open" : ""}><summary>${esc(summary(rows, r.acs_from))}</summary>`
      + `<div class="acrows">${rows.map(row => rowHtml(row, numbered)).join("")}</div>${source(r)}</details>`;
  }

  function bind(root) {                                 // a status read draws it again: it stays as you left it
    root.querySelectorAll("details[data-acs]").forEach(d => d.ontoggle = () =>
      d.open ? shown.add(d.dataset.acs) : shown.delete(d.dataset.acs));
  }

  return {summary, html, bind};
})();
