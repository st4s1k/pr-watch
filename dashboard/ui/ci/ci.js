// ---------- CI on My PRs: a card's failing checks (bin/minechecks.py; others' cards: the page's check pills) ----------
// One line per failing check under the card's first line, "test failed · required · 19:42", the name opening the
// check's Details on GitHub: red when GitHub requires it, amber when not; running checks say nothing. The card's
// colour follows: red while a required one fails (the review's word stays), amber for only others over a calm green
// or grey. The panel's row says "test failed" when nothing more urgent shows there. The page's esc; when is a prop.
const ciUi = (() => {
  const failing = pr => (pr.ci || {}).failing || [];
  const first = pr => failing(pr).find(c => c.required) || failing(pr)[0];   // the one to name: a required one first

  function lines(pr, when) {                            // the card's lines, required first (bin/cardread.py's order)
    return failing(pr).map(c => {
      const name = c.url ? `<a href="${esc(c.url)}" target="_blank" rel="noopener" title="${esc(c.name)}: its Details on GitHub">${esc(c.name)}</a>` : esc(c.name);
      return `<div class="cifail ${c.required ? "red" : "amber"}">${name} failed${c.required ? " · required" : ""}${c.at ? ` · ${esc(when(c.at))}` : ""}</div>`;
    }).join("");
  }
  function over(pr, s) {                                // s: the card's state by its review; with its checks' colour
    const red = failing(pr).find(c => c.required);
    if (red) return Object.assign({}, s, {colour: "red", needs: true, rank: Math.min(s.rank, 1),
      panel: s.needs || s.kind === "reviewing" ? "" : `${red.name} failed`});
    return failing(pr).length && (s.colour === "green" || s.colour === "grey") ? Object.assign({}, s, {colour: "amber"}) : s;
  }

  function draw(el, {pr, when}) { el.innerHTML = `<div class="card">${lines(pr, when)}</div>`; }
  const check = (name, required, more = {}) => Object.assign({name, required, url: `https://github.com/acme/api/actions/runs/1/job/${name.length}`,
    at: "2026-10-06T19:42:00Z"}, more);
  const of = (...checks) => ({pr: {ci: {state: checks.some(c => c.required) ? "red" : "amber", failing: checks}}, when: () => "19:42"});
  return Object.assign(part("ci", {draw, frame: "panel ci-frame", states: {
    "a required check": of(check("test", true)),
    "only one not required": of(check("PR Size Labeler", false)),
    "both, a long name, no link": of(check("integration-tests-against-the-staging-database-with-seed-data", true, {url: null}),
      check("labeler", false, {at: null})),
  }}), {lines, over, first});
})();
