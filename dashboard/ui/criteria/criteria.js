// ---------- My PRs: the ticket's criteria, folded under a private review's findings (the record's "acs") ----------
// "AC 6 of 7 met · 1 partly", then each one's verdict, what it asks, where the code meets it and its test. The page's esc.
const criteriaUi = (() => {
  const shown = new Set();                              // "api#199 <head>": its table opened
  const OTHERS = ["partly", "missed", "out of scope"];  // counted after "met", in this order

  function summary(rows) {                              // "AC 6 of 7 met · 1 partly"
    const count = verdict => rows.filter(row => row.verdict === verdict).length;
    return [`AC ${count("met")} of ${rows.length} met`, ...OTHERS.filter(count).map(v => `${count(v)} ${v}`)].join(" · ");
  }

  const where = row => [row.file ? `<a href="${esc(row.link || "")}" target="_blank" rel="noopener" title="Where the code meets it, on GitHub">${esc(row.file)}${row.line ? `:${row.line}` : ""}</a>` : "",
    row.test ? `test <code>${esc(row.test)}</code>` : ""].filter(Boolean).join(" · ");

  function html(pr) {                                   // "" with no table (no ticket, or a review from before it)
    const r = pr.review || {}, rows = r.acs || [], key = `${pr.repo}#${pr.number} ${r.head}`;
    if (!rows.length) return "";
    return `<details class="aclist" data-acs="${esc(key)}"${shown.has(key) ? " open" : ""}><summary>${esc(summary(rows))}</summary>`
      + rows.map(row => `<div class="acrow ac-${esc(String(row.verdict).replace(/ /g, "-"))}"><span class="acid">AC ${esc(row.ac)}</span>`
        + `<span class="acv">${esc(row.verdict)}</span><span class="acsays">${esc(row.says || "")}</span>`
        + (where(row) ? `<div class="acwhere">${where(row)}</div>` : "") + "</div>").join("") + "</details>";
  }

  function bind(root) {                                 // a status read draws it again: it stays as you left it
    root.querySelectorAll("details[data-acs]").forEach(d => d.ontoggle = () =>
      d.open ? shown.add(d.dataset.acs) : shown.delete(d.dataset.acs));
  }

  return {summary, html, bind};
})();
