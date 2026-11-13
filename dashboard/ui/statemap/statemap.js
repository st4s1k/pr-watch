// ---------- "Stages": the popup a My PRs card's "Stages" opens (specs/state-map.md, mockups/statemap) ----------
// Under the card's steps (ui/minestrip/) a link, data-map="<repo>#<n>", opens #stateMap, a popup over the whole window in
// What it did's frame (ui/didpanel/: the page's .modal scrim, a centred .sheet with a margin on every side; the page under it
// inert and still, one of the page's layers): the head with Close, the ticket · repo (a dropdown for the ticket's other PRs),
// one line (done · now · to go), then the list, Done, Now, To go (rows from ui/statemap/maprows.js, the steps the card shows
// done included), the PR's diagram beside it (ui/statemap/mapdiagram.js), each scrolling on its own. Now is amber while it
// waits and blue while a session or the app works on it (mineStrip.tone, the card's Merge step too). A tap on a done or now
// row opens its when, by and why under it. Esc, a click on the scrim or Close shuts it, the focus back on Stages;
// #my-prs/<repo>/<n>/map opens it once (ui/cardfocus/). It is read when opened and when another PR is picked, never by a
// timer; a status read draws the card again, so bind() finds the link again. A My tickets row's link(key), "Stages", shows the
// ticket's own map instead (ui/statemap/mapticket.js); a PR or subtask opened from it has "‹ <where it came from>" in the head.
// A teammate's PR you review has "Stages" too (reviewLink, data-map="review:<repo>#<n>", bindReview): GET /api/map/review, ui/statemap/mapreview.js.
// The page's api.
const stateMap = (() => {
  const {html, render} = htmPreact;

  // back: what the map before it is called ("ABC-1", "api #7"), "" for the first; onBack, onClose: its two buttons
  const Head = ({back, onBack, onClose}) => html`<div class="sm-head"><span class="sm-lead">${back && html`<button type="button" class="linkbtn sm-back"
    onClick=${onBack}>‹ ${back}</button>`}<b>Stages</b></span><button type="button" class="linkbtn sm-close" onClick=${onClose}>Close</button></div>`;

  const sub = map => {
    const [repo] = map.pr.split("#");
    return [map.ticket && (map.story && map.story !== map.ticket ? `${map.ticket} · subtask of ${map.story}` : map.ticket), repo].filter(Boolean).join(" · ");
  };
  const Pick = ({map, onPick}) => {                     // our own list (ui/dropdown/), never the system's
    const rows = map.prs.map(row => ({value: row.pr, label: `PR #${row.pr.split("#")[1]}`}));
    return html`<button type="button" class="ddbox plain sm-pick" value=${map.pr} ...${dropdown.props(rows)} aria-label="Which PR"
      onChange=${e => onPick(e.target.value)}>PR #${map.pr.split("#")[1]}</button>`;
  };

  // map: the answer of /api/map, or null (nothing kept, or failed: it says which); pr: the card's PR, for its open points
  function Panel({map, pr, view, failed = false, back = "", onPick = () => {}, onOpen = () => {}, onBack = () => {}, onClose = () => {}}) {
    const {shown, toggle, reveal} = mapList.useShown();
    const head = html`<${Head} back=${back} onBack=${onBack} onClose=${onClose}/>`;
    if (map && map.review) return html`<${mapReview.Panel} map=${map} view=${view} back=${back} onBack=${onBack} onClose=${onClose}/>`;
    if (map && !map.pr && typeof mapTicket !== "undefined") return html`<${mapTicket.Panel} map=${map} view=${view} back=${back} onOpen=${onOpen} onBack=${onBack} onClose=${onClose}/>`;
    if (!map) return html`<div class="sm">${head}<p class="sm-note">${failed ? "Could not read it: try again." : "Nothing kept yet: the next check keeps its state."}</p></div>`;
    const full = mapRows.withCard(map, pr), list = mapRows.rows(full, pr, view), {line, now} = list;
    const merged = !!full.now && full.now.state === "Merged", tone = now && (merged ? "merged" : mineStrip.tone(now.running));
    return html`<div class="sm">${head}
      <div class="sm-sub">${sub(map)}${map.prs.length > 1 && html` · <${Pick} map=${map} onPick=${onPick}/>`}</div>
      <p class="sm-line">${now && !merged ? html`<b>${line.done}</b> done · now <b class=${"sm-nowname " + tone}>${line.now}</b>${line.words && `: ${line.words}`} · <b>${line.toGo}</b> to go`
        : html`<b>${line.done}</b> done · merged`}</p>
      ${list.kept && html`<p class="sm-note sm-kept">${list.kept}</p>`}
      ${!map.ticket && html`<p class="sm-note">No PR Watch session: its steps are not kept</p>`}
      <div class="sm-body"><div class="sm-list"><${mapList.List} list=${list} tone=${tone} shown=${shown} toggle=${toggle}/>
      </div><${mapDiagram.Diagram} map=${full} tone=${tone || ""} view=${view} onBox=${name => reveal(list, name)}/></div>
    </div>`;
  }

  let deps = null, frame = null, sheet = null, link = null, prOf = null, asked = 0, shownKey = "", trail = [];   // the page's {syncLayers, top}, the popup and its sheet, the link, the card's PR of a key, the newest read, the map shown and the ones it came from
  const isOpen = () => !!frame && frame.classList.contains("open");
  const layer = () => isOpen() ? frame : null;
  const TICKET = "ticket:", REVIEW = "review:";         // a key of a ticket's map, or of a teammate's PR's; any other is a PR's, "<repo>#<n>"
  const kind = key => key.startsWith(TICKET) ? "ticket" : key.startsWith(REVIEW) ? "review" : "pr";
  const named = key => key.replace(/^(ticket|review):/, "").replace("#", " #");
  async function show(key, first = false) {
    const [repo, number] = key.replace(REVIEW, "").split("#"), mine = ++asked, own = kind(key);
    let answer;
    const pickFocused = document.activeElement && document.activeElement.classList.contains("sm-pick");   // the remount below would drop it
    shownKey = key;
    try {
      await later("mapzoom");
      if (own === "review") await later("reviewmap");
      answer = await api.get(own === "review" ? "/api/map/review" : "/api/map", own === "ticket" ? {ticket: key.slice(TICKET.length)} : {repo, number});
    } catch (e) { answer = {failed: true}; }
    if (mine !== asked || !isOpen()) return;            // closed, or another read since
    draw(answer.ok ? answer : null, own === "pr" && prOf ? prOf(key) : null, !!answer.failed);
    if (pickFocused) { const pick = sheet.querySelector(".sm-pick"); if (pick) pick.focus({preventScroll: true}); }
    if (first) sheet.querySelector(".sm-close").focus({preventScroll: true});   // a keyboard reaches the popup; Esc and Close give the focus back
  }
  const go = key => { trail.push(shownKey); void show(key); };   // a PR or a subtask opened from a map: ‹ comes back to this one
  const back = () => void show(trail.pop());
  const draw = (map, pr, failed) => render(html`<${Panel} key=${shownKey} map=${map} pr=${pr} failed=${failed} view=${ownerUi.view()} back=${trail.length ? named(trail[trail.length - 1]) : ""}
    onPick=${show} onOpen=${go} onBack=${back} onClose=${shut}/>`, sheet);
  function open(button) {
    trail = [];
    link = button; link.setAttribute("aria-expanded", "true");
    frame.classList.add("open"); deps.syncLayers();
    render(null, sheet);                                // nothing drawn before the answer
    void show(link.dataset.map, true);
  }
  function close() {
    if (!isOpen()) return;
    frame.classList.remove("open"); asked++; trail = [];
    link.setAttribute("aria-expanded", "false"); deps.syncLayers();
  }
  const shut = () => { const back = link; close(); back.focus({preventScroll: true}); };   // Close, Esc, the scrim: the focus goes back to the link

  // page: the page's {syncLayers, top (its top layer)}; the popup is built once, as What it did's is
  function mount(page) {
    deps = page;
    frame = Object.assign(document.createElement("div"), {id: "stateMap", className: "modal"});
    frame.innerHTML = '<div class="sheet didsheet mapsheet" role="dialog" aria-modal="true" aria-label="Stages"></div>';
    sheet = frame.firstChild;
    document.body.appendChild(frame);
    frame.addEventListener("click", e => { if (e.target === frame) shut(); });
    document.addEventListener("keydown", e => {         // on top: Escape shuts it, before the page's keys
      if (e.defaultPrevented || e.key !== "Escape" || deps.top() !== frame) return;
      shut(); e.preventDefault(); e.stopImmediatePropagation();
    });
  }

  // root: the page; own: the kind of link the page draws ("pr": My PRs', "review": the bands'). Each [data-map] of it opens its
  // map; a popup open at a redraw follows its link, or closes; the other kinds of map are not this page's to follow
  function wire(root, own) {
    root.querySelectorAll("[data-map]").forEach(button => { if (kind(button.dataset.map) === own) button.onclick = () => open(button); });
    if (!isOpen() || kind(link.dataset.map) !== own) return;
    const again = root.querySelector(`[data-map="${link.dataset.map}"]`);
    if (again) { link = again; again.setAttribute("aria-expanded", "true"); } else close();
  }
  const bind = (root, find) => { prOf = find; wire(root, "pr"); };   // find(key): the card's PR
  const bindReview = root => wire(root, "review");
  const stagesButton = (cls, map) => `<button type="button" class="stages small ${cls}" data-map="${esc(map)}" aria-haspopup="dialog" aria-expanded="false">Stages</button>`;
  const prLink = pr => stagesButton("mmap", `${pr.repo}#${pr.number}`);   // the end of a My PRs card's action row
  const reviewLink = pr => stagesButton("smrev", `${REVIEW}${pr.repo}#${pr.number}`);

  // "Stages" on a My tickets row and in a subtask's detail: the button to the map of ticket `key` (ui/mytickets/, ui/ticketsubs/)
  const ticketKey = key => TICKET + key;
  const mapLink = key => html`<button type="button" class="stages small tkmap" data-map=${ticketKey(key)} aria-haspopup="dialog" aria-expanded="false"
    onClick=${e => open(e.currentTarget)}>Stages</button>`;

  return Object.assign(part("statemap", {kind: "dialog", note: "The Stages popup of a PR.", draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "panel statemap-frame"}),
    {mount, layer, bind, bindReview, prLink, reviewLink, link: mapLink, ticketKey, Head});
})();
