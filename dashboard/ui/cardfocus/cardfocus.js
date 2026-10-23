// ---------- The card a link names: #api/209, #my-prs/api/199 (a notification's click, the panel, a queue row), #my-prs/ticket/API-7 ----------
// After each draw of the cards, show() finds that card (or its line in Merged), opens the fold it is in, scrolls it once, when first
// drawn, to the middle and lights it (.lit) for a moment, also through the redraws meanwhile; the panel's Terminal
// (#api/209/terminal) opens its terminal once, and a card's Map (#my-prs/api/199/map, a teammate's PR: #api/209/map) its "Where it is". Not
// drawn: a PR of yours goes to My PRs; any other gets one line on top, "api #209 is no longer open.", with its GitHub
// link, until it is drawn or you choose another tab. That line waits for cards read after the link (want.made: the page's reads before it) and for a check that runs: it may bring the
// card (a new PR's comes with the check that told of it). A ticket's link (My tickets' "My PRs") lights that
// ticket's group on My PRs, and waits while the groups are not drawn. It gives back what is still wanted. The way back,
// "My tickets" on a group, lands through ui/tickettab/, which lights the row for the same LIT_MS. The page's $ and esc.
const cardFocus = (() => {
  const LIT_MS = 3400;                                  // how long it stays lit (.lit, cardfocus.css)
  const repoOf = want => want.repo || want.name;
  const cardId = want => `${want.mine ? "mine" : "pr"}-${repoOf(want)}-${want.pr}`;
  const key = want => want && want.pr && !want.mine ? `${repoOf(want)}#${want.pr}` : "";   // "api#209": a card of the bands
  const yours = (state, want) => (state.myPrs || []).concat((state.merged || {}).mine || [])
    .some(pr => pr.repo === repoOf(want) && pr.number === want.pr);
  let lit = null;                                       // {id, until}: the one lit now

  function relight() {                                  // a redraw drew it again: lit until its time is up
    const el = lit && $(lit.id), on = !!lit && Date.now() < lit.until;
    if (el) el.classList.toggle("lit", on);
    if (!on) lit = null;
  }
  function light(el) {
    const before = lit && $(lit.id); if (before) before.classList.remove("lit");
    const fold = el.closest("details"); if (fold) fold.open = true;
    scrollHold.moved();                                 // a scroll on purpose inside a redraw: the hold leaves it
    el.scrollIntoView({block: "center"});
    lit = {id: el.id, until: Date.now() + LIT_MS}; relight();
    setTimeout(relight, LIT_MS + 50);
  }
  function github(state, want) {                        // a repo's address is its PR list, …/pulls; a PR is …/pull/<n>
    const repo = (state.repos || []).find(r => r.name === repoOf(want));
    return repo && repo.url ? `${repo.url.replace(/\/pulls$/, "")}/pull/${want.pr}` : "";
  }
  function gone(state, want) {
    const url = github(state, want);
    return `<div class="clear cardgone">${esc(repoOf(want))} #${want.pr} is no longer open.${url
      ? ` <a href="${esc(url)}" target="_blank" rel="noopener">Open on GitHub ↗</a>` : ""}</div>`;
  }
  function found(el, want, openTerminal) {
    light(el);
    if (want.map) {                                     // a card's Map: opened here once, the address back to the card's
      history.replaceState(null, "", `${location.pathname}${location.search}#${want.mine ? "my-prs/" : ""}${encodeURIComponent(repoOf(want))}/${want.pr}`);
      const link = el.querySelector("[data-map]");
      if (link) link.click();
    }
    if (!want.terminal) return;                         // the panel's Terminal: opened here once (a reload does not)
    history.replaceState(null, "", location.pathname + location.search + "#" + encodeURIComponent(want.name) + "/" + want.pr);
    const term = el.querySelector("[data-term]");
    if (term) openTerminal(term);
  }
  function show(want, state, {mineTab, openTerminal, drawnRead}) {
    relight();
    if (!want) return null;
    if (want.ticket) {                                  // a group of My PRs: wait for it, never "no longer open"
      const group = $("ticket-" + want.ticket);
      if (group) { light(group); return null; }
      return want;
    }
    const el = $(cardId(want)) || $(`merged-${repoOf(want)}-${want.pr}`);
    if (el) { found(el, want, openTerminal); return null; }
    if (!want.mine && yours(state, want)) return {name: mineTab, repo: repoOf(want), pr: want.pr, mine: true, terminal: false, made: want.made};
    const fresh = want.made === undefined || drawnRead > want.made;
    if (fresh && !(state.watcher || {}).checking) $("prs").insertAdjacentHTML("afterbegin", gone(state, want));
    return want;
  }
  return {show, key, LIT_MS};
})();
