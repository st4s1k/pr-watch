// ---------- What waits for your call, plainly: on its My PRs card, in the page's header and the menu-bar panel ----------
// A call (bin/needsyou.py: a card's pr.calls) is a finding gone to you, a teammate's comment your session left to you
// (bin/teamcomments/), a push of the settled fixes held by what only you can clear, or a dev session Auto-fix could not
// start (bin/devstart.py). Its card says an amber "needs your call" under its state (· 2 for more), opens, and comes
// first in My PRs (order()); the header's "Needs you · 2" goes to the first of them (#my-prs/<repo>/<n>), the panel's
// to the same card in the dashboard (at(): the address of a hash where it is drawn). The page's recency and esc.
const needsYouUi = (() => {
  const {html, render} = htmPreact;
  const count = pr => (pr.calls || []).length;
  const tag = pr => count(pr) ? `<span class="needscall">needs your call${count(pr) > 1 ? ` · ${count(pr)}` : ""}</span>` : "";
  const order = (a, b) => (count(b) > 0) - (count(a) > 0) || (count(a) && count(b) ? recency.newer(a, b) : 0);   // calls first, newest first
  const hashOf = pr => `my-prs/${encodeURIComponent(pr.repo)}/${pr.number}`;   // the card's link (the page's lineHash)

  function Link({prs, at}) {                            // prs: My PRs' cards
    const waiting = prs.filter(count).sort(order), n = waiting.reduce((sum, pr) => sum + count(pr), 0);
    return n ? html`<a class="needsyou" href=${at(hashOf(waiting[0]))} title=${`${n === 1 ? "A decision waits" : `${n} decisions wait`} for you on My PRs: ${
      waiting.map(pr => `${pr.repo} #${pr.number}`).join(", ")}. This opens the first`}>Needs you · ${n}</a>` : null;
  }

  const draw = (el, props) => render(html`<${Link} ...${props}/>`, el);
  const card = (calls, more = {}) => Object.assign({repo: "api", number: 199, calls, activeAt: "2026-10-07T09:00:00Z"}, more);
  const call = {key: "call:f2", id: "f2", text: "f2: 3 rounds without agreement"};
  const at = hash => "#" + hash;
  return Object.assign(part("needsyou", {kind: "other", note: "What waits for your call.", draw, frame: "needsyou-frame", states: {
    "one call": {prs: [card([call])], at},
    "three on two PRs": {prs: [card([call, Object.assign({}, call, {key: "push:ab12", id: ""})]), card([call], {number: 204})], at},
    "nothing waits": {prs: [card([])], at},
  }}), {tag, order, count});
})();
