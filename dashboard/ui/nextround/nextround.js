// ---------- Next: one PR at a time, from a Next button on the lit card ----------
// No new view: the same cards, one at a time. The order: Ready for your approval, then Your turn, each oldest first,
// counted when the round starts. Before a round, the first card of that order (and a card a notification opened)
// shows "1 of 5" and Next ›; Next starts the round there. One PR alone in the bands has no round: no card shows them. In a round, only its card shows them, lit, with Skip and
// Open on GitHub beside its own buttons: Next or Skip moves the light to the next card (scrolled to); Skip leaves the PR
// as it is. A PR that leaves the two bands mid-round is passed over; one that arrives joins the end; your card leaving
// them after your Approve or Review now counts and moves on. After the last: a frame in place of the bands, "Nothing
// left" when both are empty and "All seen" while a skipped PR waits, with the round's numbers and Back to the list. Choosing All or a repo's tab ends a round (My PRs keeps it).
// The maintainer (2026-10-08) picked it from the layouts investigation, then "yes" to panel 2 of the mockup
// layouts-picked. The page's esc, EXT_ICON (common.js), recency (ui/recency/), cardBar (ui/cardbar/), approveButton
// (ui/approve/) and cardFocus (ui/cardfocus/).
const nextRound = (() => {
  const BANDS = {ready: "Ready for your approval", me: "Your turn"};   // the round's bands, in its order
  const DID = {approve: "approved", revnow: "reviewed"};             // a card's button (data-<name>) → what you did
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  let drawn = {tab: "", bandOf: new Map()};             // the last draw: its tab, and each PR of the two bands → its band
  let round = null;                                     // {tab, order: [{key, band}], at, did: {key: "approved"}}
  let offered = "";                                     // a card a notification opened: Next starts the round there
  let link = null;                                      // the page's last link to a card (a notification's): a new one is news
  let ended = null;                                     // {tab, done, did}: the finished round, until Back to the list
  let moved = false;                                    // the light moved: the next draw scrolls to it

  function orderOf(bandOf, first) {                     // [{key, band}]: the card named first, then the bands in order
    const all = [...bandOf].map(([key, band]) => ({key, band}));
    return all.filter(o => o.key === first).concat(all.filter(o => o.key !== first));
  }
  const current = () => round && round.order[round.at];
  const onCard = () => (current() || {}).key || "";   // "web#80": the card the round is on, its band kept open (ui/bandfold/)

  function update({tab, ready, me, wanted}) {           // at each draw of the bands, before the cards
    const bandOf = new Map();
    for (const [band, list] of [["ready", ready], ["me", me]])
      recency.oldestFirst(list).forEach(pr => bandOf.set(keyOf(pr), band));
    drawn = {tab, bandOf};
    if (round && round.tab !== tab) round = null;
    if (ended && ended.tab !== tab) ended = null;
    const linked = cardFocus.key(wanted);
    if (wanted !== link) { link = wanted; if (linked) ended = null; }   // a new link: the end frame gives way to its card
    if (linked && !round && bandOf.has(linked)) offered = linked;
    if (!bandOf.has(offered)) offered = "";
    if (round) follow(bandOf);
  }
  function follow(bandOf) {                             // the round against the bands drawn now
    const r = round, keys = new Set(r.order.map(o => o.key)), now = current();
    r.order = r.order.filter((o, i) => i <= r.at || bandOf.has(o.key));   // passed over: left before their turn
    for (const [key, band] of bandOf) if (!keys.has(key)) r.order.push({key, band});   // arrived: at the end
    if (!bandOf.has(now.key)) {                         // yours left the bands: by your Approve or Review now, or not
      if (r.did[now.key]) r.at++; else r.order.splice(r.at, 1);
      moved = true;
    }
    if (r.at >= r.order.length) finish();
  }
  function finish() {
    ended = {tab: round.tab, done: round.order.slice(0, round.at), did: round.did};
    round = null; moved = true;
  }
  function refused(key) {                               // the server refused your Approve or Review now: not counted
    const did = (round || ended || {}).did;
    if (did) delete did[key];
  }

  function place(key) {                                 // {n, total, then}: where a card is in the round, or would be
    const order = round ? round.order : orderOf(drawn.bandOf, key), at = order.findIndex(o => o.key === key);
    const later = order.slice(at + 1).find(o => o.band !== order[at].band);
    return {n: at + 1, total: order.length, then: later ? BANDS[later.band] : ""};
  }
  function shows(key) {                                 // the round's card; before a round, the first and the one opened
    if (round) return current().key === key;
    if (drawn.bandOf.size < 2) return false;            // a lone PR has no round to walk
    return key === offered || key === drawn.bandOf.keys().next().value;
  }
  function roundParts(key, url, {n, total, then}, parts) {   // the card bar's parts (ui/cardbar/) on the round's card
    return Object.assign({}, parts, {main: (parts.main || "")
      + `<button class="linkbtn" data-roundskip="${esc(key)}" title="The next PR; this one stays as it is">Skip</button>`
      + `<a class="linkbtn roundgh" href="${esc(url)}" target="_blank" rel="noopener">Open on GitHub ${EXT_ICON}</a>`,
      round: `<span class="roundhint"><b>${n} of ${total}</b>${then ? ` · then ${esc(then)}` : ""}</span>`
        + `<button class="roundnext" data-roundnext="${esc(key)}" title="The next PR: Ready for your approval first, then Your turn, oldest first">Next ›</button>`});
  }
  function bar(pr, parts) {                             // a card's bar parts, with the round's on its card
    const key = keyOf(pr);
    return shows(key) ? roundParts(key, pr.url, place(key), parts) : parts;
  }

  function endFacts({done, did}, bandOf) {              // the numbers, and where the skipped ones are now
    const what = o => did[o.key] || "skipped", count = word => done.filter(o => what(o) === word).length;
    const staying = done.filter(o => what(o) === "skipped" && bandOf.has(o.key));
    return {empty: bandOf.size === 0, total: done.length, approved: count("approved"), reviewed: count("reviewed"), skipped: count("skipped"),
      staying: staying.length, stay: Object.keys(BANDS).filter(band => staying.some(o => bandOf.get(o.key) === band)).map(band => BANDS[band])};
  }
  function endText(f) {                                 // "5 of 5: 2 approved, 1 reviewed, 2 skipped. The skipped ones stay in Your turn."
    const stay = f.staying ? ` The skipped ${f.staying === 1 ? "one stays" : "ones stay"} in ${f.stay.join(" and ")}.` : "";
    return `${f.total} of ${f.total}: ${f.approved} approved, ${f.reviewed} reviewed, ${f.skipped} skipped.${stay}`;
  }
  const endHtml = facts => `<div class="roundend"><h3>${facts.empty ? "Nothing left" : "All seen"}</h3><p>${esc(endText(facts))}</p>`
    + '<button class="linkbtn" data-roundback>Back to the list</button></div>';
  const end = () => ended ? endHtml(endFacts(ended, drawn.bandOf)) : "";   // the end frame in place of the bands, or ""

  function step(key, redraw) {                          // Next or Skip: the round starts here, or moves on
    if (!round) round = {tab: drawn.tab, order: orderOf(drawn.bandOf, key), at: 0, did: {}};
    else if (current().key !== key) return;             // a button of a card the round has left
    offered = ""; round.at++; moved = true;
    if (round.at >= round.order.length) finish();
    redraw();
  }
  const counted = new WeakSet();                        // the buttons that count what you did already
  function bind(root, redraw) {                         // after the cards are drawn: the round's buttons, its card lit
    root.querySelectorAll("[data-roundnext], [data-roundskip]").forEach(b => {
      b.onclick = () => step(b.dataset.roundnext || b.dataset.roundskip, redraw);
    });
    const back = root.querySelector("[data-roundback]");
    if (back) back.onclick = () => { ended = null; redraw(); };
    const on = current(), card = on && document.getElementById("pr-" + on.key.replace("#", "-"));   // cardOf's id
    if (card) {
      card.classList.add("onround");
      for (const name in DID) {                         // what you did on it, counted at the end
        const button = card.querySelector(`[data-${name}]`);
        if (button && !counted.has(button)) {           // a kept card keeps its listeners: one per button, reading the round now
          counted.add(button);
          button.addEventListener("click", () => { const now = current(); if (now && now.key === on.key) round.did[on.key] = DID[name]; });
        }
      }
    }
    if (!moved) return;
    moved = false;
    scrollHold.moved();
    if (card) { card.scrollIntoView({block: "center"}); (card.querySelector("[data-roundnext]") || card).focus({preventScroll: true}); }
    else if (back) { back.scrollIntoView({block: "center"}); back.focus({preventScroll: true}); }
  }

  const approve = () => approveButton.html({repo: "web", number: 80, head: "5c1d0e2", turn: "ready"}, new Set());   // the tour's and the gallery's
  function sample(card) {                               // the tour's example: a Ready card as the round's second of five
    const bar = card.querySelector(".cardbar"), box = document.createElement("div");
    box.innerHTML = cardBar.html("", roundParts("", "#", {n: 2, total: 5, then: BANDS.me}, {main: approve()}));
    if (bar) bar.replaceWith(box.firstElementChild); else card.append(box.firstElementChild);
    card.classList.add("onround");
    return card;
  }
  function draw(el, {place: at, main, end: facts}) {   // the gallery
    el.innerHTML = facts ? endHtml(facts) : cardBar.html("", roundParts("web#80", "#", at, {main: main()}));
  }

  return Object.assign(part("nextround", {draw, frame: "panel", states: {
    "a Ready card, 2 of 5": {place: {n: 2, total: 5, then: BANDS.me}, main: approve},
    "a Your turn card, the last": {place: {n: 5, total: 5, then: ""}, main: () => '<button class="linkbtn revnow">Review now</button>'},
    "the end": {end: {total: 5, approved: 2, reviewed: 1, skipped: 2, staying: 2, stay: [BANDS.me]}},
    "the end, nothing waits": {end: {empty: true, total: 5, approved: 3, reviewed: 2, skipped: 0, staying: 0, stay: []}},
    "the end, a skipped one in each band": {end: {total: 3, approved: 1, reviewed: 0, skipped: 2, staying: 2, stay: [BANDS.ready, BANDS.me]}},
  }}), {update, bar, end, bind, refused, sample, endText, onCard});
})();
