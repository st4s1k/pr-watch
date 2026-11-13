// ---------- a row's failing checks: a pill each, its click the check's Details on GitHub ----------
// Red when GitHub requires it, amber when not. Past 3, "+2 more" (red when one of the rest is required, their names on
// hover); its click shows them all, then "Show less" folds them back (the maintainer, 2026-10-23: "allow clicking those
// +2 more and expanding to all"). Neither click opens or folds the row. A line stays open through the page's redraws,
// until Show less or a reload. html(pr, pill): the pills' HTML, pill() the page's; listen(redraw) once, at the start.
const checkPills = (() => {
  const SHOWN = 3;
  const opened = new Set();                             // the PRs whose line shows every check: "repo#number"
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const tone = checks => checks.some(c => c.required) ? "red" : "amber";
  const tip = c => `${c.name} failed. ` + (c.required ? "GitHub requires it: it blocks the merge" : "Not required: it does not block the merge");
  const fold = (key, open, rest) => `<button type="button" class="pill ${tone(rest)}" data-checks="${esc(key)}" aria-expanded="${open}"`
    + ` title="${esc(open ? "Show the first 3 only" : rest.map(c => `${c.name} (${c.required ? "required" : "not required"})`).join(", "))}">`
    + `${open ? "Show less" : `+${rest.length} more`}</button>`;

  function html(pr, pill, open = opened.has(keyOf(pr))) {   // open: the gallery's
    const failing = (pr.ci || {}).failing || [], rest = failing.slice(SHOWN);
    return (open ? failing : failing.slice(0, SHOWN)).map(c => pill(tone([c]), c.name, "cross", c.url, tip(c)))
      .concat(rest.length ? [fold(keyOf(pr), open, rest)] : []);
  }

  function listen(redraw) {                             // first, so the row under it never takes the click
    document.addEventListener("click", e => {
      const button = e.target.closest && e.target.closest("button[data-checks]");
      if (!button) return;
      e.preventDefault(); e.stopPropagation();
      if (!opened.delete(button.dataset.checks)) opened.add(button.dataset.checks);
      redraw();
    }, true);
  }

  const pill = (kind, label, icon, url, title) => `<a class="pill ${kind}" href="${esc(url)}" title="${esc(title)}">${esc(label)}</a>`;
  const check = (name, required) => ({name, required, url: `https://github.com/acme/api/actions/runs/1/job/${name.length}`});
  const pr = {repo: "acme/api", number: 89, ci: {failing: [check("test", true), check("lint", false), check("build", true),
    check("PR Size Labeler", false), check("e2e", true)]}};
  const draw = (el, {open}) => { el.innerHTML = `<div class="pstate"><div class="pills">${html(pr, pill, open).join("")}</div></div>`; };
  return Object.assign(part("checkpills", {kind: "other", note: "A row's failing checks, a pill each.", draw, frame: "panel", states: {"5 failing, folded": {open: false}, "5 failing, opened": {open: true}}}),
    {html, listen});
})();
