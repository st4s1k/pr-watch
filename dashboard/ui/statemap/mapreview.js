// ---------- "Stages" for a teammate's PR you review: the popup its card's and its Quiet row's "Stages" open ----------
// The same popup as a PR's and a ticket's (ui/statemap/statemap.js draws its frame and asks GET /api/map/review?repo=&number=,
// bin/reviews/reviewmap.py): "<repo> #<n> · by <author>", the line "N done · now <state> · N to go", the list by state, never by
// round (ui/statemap/maplist.js: the Reviewing now row lists its rounds in grey under it) and the review's own diagram
// (part "review") lit as a PR's. A part of the reviews' plugin: fetched with GET /api/later when a review's Stages is first
// opened (dashboard/pages.py's LATER).
const mapReview = (() => {
  const {html, render} = htmPreact;

  // map: the answer of /api/map/review; back, onBack, onClose: the popup's head, as a PR's map has it
  const Review = ({map, view}) => {
    const {shown, toggle, reveal} = mapList.useShown();
    const list = mapRows.rows(map, null, view), {line, now} = list;
    const merged = map.now.state === "Merged", tone = merged ? "merged" : mineStrip.tone(now.running);
    return html`
      <p class="sm-line">${merged ? html`<b>${line.done}</b> done · merged`
        : html`<b>${line.done}</b> done · now <b class=${"sm-nowname " + tone}>${line.now}</b>${now.since && ` since ${now.since}`}${line.words && `: ${line.words}`} · <b>${line.toGo}</b> to go`}</p>
      ${list.kept && html`<p class="sm-note sm-kept">${list.kept}</p>`}
      <div class="sm-body"><div class="sm-list"><${mapList.List} list=${list} tone=${tone} shown=${shown} toggle=${toggle}/></div>
      <${mapDiagram.Diagram} map=${map} part="review" tone=${tone} view=${view} onBox=${name => reveal(list, name)}/></div>`;
  };

  const Panel = ({map, view, back = "", onBack = () => {}, onClose = () => {}}) =>
    html`<div class="sm"><${stateMap.Head} back=${back} onBack=${onBack} onClose=${onClose}/>
      <div class="sm-sub">${map.repo} #${map.number} · by ${map.author}</div><${Review} map=${map} view=${view}/></div>`;

  const at = (day, hour, minute) => new Date(Date.UTC(2026, 9, day, hour, minute)).toISOString();
  const row = (state, label, kind, day, h, m, count, more = {}) => Object.assign({table: "reviewed", state, label, kind, first: at(day, h, m),
    last: at(day, h, m), count, by: "session", why: "", rounds: []}, more);
  const round = (day, h, m, kind, outcome) => ({at: at(day, h, m), kind, outcome});
  const review = (more, now) => Object.assign({ok: true, review: "api#127", repo: "api", number: 127, author: "Sam Lee", keptFrom: at(21, 15, 58),
    partial: false, taken: ["reviewed:>Queued", "reviewed:Queued>Reviewing now", "reviewed:Reviewing now>Author's turn",
      "reviewed:Author's turn>Queued", "reviewed:Author's turn>Approved", "reviewed:Queued>Reviewing now", "reviewed:Reviewing now>Approved"],
    done: [row("Queued", "Queued", "app", 21, 15, 58, 5, {by: "author"}),
      row("Reviewing now", "Reviewing now", "session", 22, 11, 36, 5, {rounds: [round(21, 15, 58, "full", "2 findings"), round(21, 16, 7, "recheck", "outcome not kept"),
        round(22, 11, 36, "recheck", "nothing new")]}), row("Author's turn", "Author's turn", "github", 21, 22, 5, 4)],
    now: now || {part: "reviewed", state: "Approved", label: "Approved", since: at(22, 11, 37), words: "the author merges", running: false},
    toGo: [{part: "reviewed", state: "Merged", label: "Merged", who: "the author, or auto-merge"}]}, more);
  const quiet = review({taken: ["reviewed:>Queued", "reviewed:Queued>Reviewing now", "reviewed:Reviewing now>Reviewed, nothing open"],
    done: [row("Queued", "Queued", "app", 21, 15, 58, 1, {by: "author"}), row("Reviewing now", "Reviewing now", "session", 21, 15, 58, 1,
      {rounds: [round(21, 15, 58, "full", "nothing new")]})],
    now: {part: "reviewed", state: "Reviewed, nothing open", label: "Reviewed, nothing open", since: at(21, 16, 4), words: "comments only", running: false},
    toGo: [{part: "reviewed", state: "Merged", label: "Merged", who: "the author, or auto-merge"}]});
  const view = {when: iso => iso.slice(11, 16)};
  return Object.assign(part("mapreview", {kind: "dialog", note: "The Stages popup of a PR you review.", draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "panel statemap-frame", states: {
    "a reviewed PR at Approved": {map: review(), view},
    "a Comments-only review in Quiet": {map: quiet, view}}}), {Panel});
})();
