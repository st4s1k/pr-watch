// ---------- "Where it is": the popup a My PRs card's "Map ›" opens (specs/state-map.md, mockups/statemap) ----------
// Under the card's steps (ui/minestrip/) a link, data-map="<repo>#<n>", opens #stateMap, a popup over the whole window in
// What it did's frame (ui/didpanel/: the page's .modal scrim, a centred .sheet with a margin on every side; the page under it
// inert and still, one of the page's layers): the head with Close, the ticket · repo (a dropdown for the ticket's other PRs),
// one line (done · now · to go), then the list, Done, Now, To go (rows from ui/statemap/maprows.js, the steps the card shows
// done included), the PR's diagram beside it (ui/statemap/mapdiagram.js), each scrolling on its own. Now is amber while it
// waits and blue while a session or the app works on it (mineStrip.tone, the card's Merge step too). A tap on a done or now
// row opens its when, by and why under it. Esc, a click on the scrim or Close shuts it, the focus back on Map ›;
// #my-prs/<repo>/<n>/map opens it once (ui/cardfocus/). It is read when opened and when another PR is picked, never by a
// timer; a status read draws the card again, so bind() finds the link again. The page's api.
const stateMap = (() => {
  const {html, render, useState} = htmPreact;

  const Row = ({row, shown, toggle, mark}) => html`<button type="button" class="sm-row" aria-expanded=${!!shown[row.key]}
    onClick=${() => toggle(row.key)}>${mark}<span class="sm-name">${row.label}</span><span class="sm-words">${row.words}</span><span class="sm-t">${
    row.time || (row.since && `since ${row.since}`)}</span></button>${shown[row.key] && html`<div class="sm-why">${row.detail}</div>`}`;

  const sub = map => {
    const [repo] = map.pr.split("#");
    return [map.ticket && (map.story && map.story !== map.ticket ? `${map.ticket} · subtask of ${map.story}` : map.ticket), repo].filter(Boolean).join(" · ");
  };
  const Pick = ({map, onPick}) => {                     // our own list (ui/dropdown/), never the system's
    const rows = map.prs.map(key => ({value: key, label: `PR #${key.split("#")[1]}`}));
    return html`<button type="button" class="ddbox plain sm-pick" value=${map.pr} ...${dropdown.props(rows)} aria-label="Which PR"
      onChange=${e => onPick(e.target.value)}>PR #${map.pr.split("#")[1]}</button>`;
  };

  // map: the answer of /api/map, or null (nothing kept, or failed: it says which); pr: the card's PR, for its open points
  function Panel({map, pr, view, failed = false, onPick = () => {}, onClose = () => {}}) {
    const [shown, setShown] = useState({});
    const toggle = key => setShown(was => Object.assign({}, was, {[key]: !was[key]}));
    const open = (list, name) => { const row = [...list.done, list.now].find(one => one && one.ids.includes(name)); if (row) setShown(was => Object.assign({}, was, {[row.key]: true})); };   // a click on a box
    const head = html`<div class="sm-head"><b>Where it is</b><button type="button" class="linkbtn sm-close" onClick=${onClose}>Close</button></div>`;
    if (!map) return html`<div class="sm">${head}<p class="sm-note">${failed ? "Could not read it: try again." : "Nothing kept yet: the next check keeps its state."}</p></div>`;
    const full = mapRows.withCard(map, pr, view), list = mapRows.rows(full, pr, view), {line, now} = list;
    const merged = !!full.now && full.now.state === "Merged", tone = now && (merged ? "merged" : mineStrip.tone(now.running));
    const mark = html`<span class="sm-mark" aria-hidden="true">✓</span>`;
    return html`<div class="sm">${head}
      <div class="sm-sub">${sub(map)}${map.prs.length > 1 && html` · <${Pick} map=${map} onPick=${onPick}/>`}</div>
      <p class="sm-line">${now && !merged ? html`<b>${line.done}</b> done · now <b class=${"sm-nowname " + tone}>${line.now}</b>${line.words && `: ${line.words}`} · <b>${line.toGo}</b> to go`
        : html`<b>${line.done}</b> done · merged`}</p>
      ${list.kept && html`<p class="sm-note sm-kept">${list.kept}</p>`}
      ${!map.ticket && html`<p class="sm-note">No PR Watch session: its steps are not kept</p>`}
      <div class="sm-body"><div class="sm-list">
      ${list.done.length > 0 && html`<h3 class="sm-h">Done · ${list.done.length}</h3><div class="sm-done">${
        list.done.map(row => html`<${Row} key=${row.key} row=${row} shown=${shown} toggle=${toggle} mark=${mark}/>`)}</div>`}
      ${now && html`<h3 class=${"sm-h " + tone}>Now</h3><div class=${"sm-now " + tone}><${Row} row=${now} shown=${shown} toggle=${toggle}
        mark=${html`<span class="sm-dot" aria-hidden="true"></span>`}/></div>`}
      ${list.toGo.length > 0 && html`<h3 class="sm-h">To go · ${list.toGo.length}</h3><div class="sm-go">${list.toGo.map(one =>
        html`<div class="sm-row sm-ahead"><span class="sm-ring" aria-hidden="true"></span><span class="sm-name">${one.label}</span><span class="sm-words">${one.who}</span></div>`)}</div>`}
      </div><${mapDiagram.Diagram} map=${full} tone=${tone || ""} view=${view} onBox=${name => open(list, name)}/></div>
    </div>`;
  }

  let deps = null, frame = null, sheet = null, link = null, prOf = () => null, asked = 0;   // the page's {syncLayers, top}, the popup and its sheet, the link, the card's PR of a key, the newest read
  const isOpen = () => !!frame && frame.classList.contains("open");
  const layer = () => isOpen() ? frame : null;
  async function show(key, first = false) {
    const [repo, number] = key.split("#"), mine = ++asked;
    let answer;
    try { answer = await api.get("/api/map", {repo, number}); } catch (e) { answer = {failed: true}; }
    if (mine !== asked || !isOpen()) return;            // closed, or another read since
    draw(answer.ok ? answer : null, prOf(key), !!answer.failed);
    if (first) sheet.querySelector(".sm-close").focus({preventScroll: true});   // a keyboard reaches the popup; Esc and Close give the focus back
  }
  const draw = (map, pr, failed) => render(html`<${Panel} map=${map} pr=${pr} failed=${failed} view=${ownerUi.view()} onPick=${show} onClose=${shut}/>`, sheet);
  function open(button) {
    link = button; link.setAttribute("aria-expanded", "true");
    frame.classList.add("open"); deps.syncLayers();
    render(null, sheet);                                // nothing drawn before the answer
    void show(link.dataset.map, true);
  }
  function close() {
    if (!isOpen()) return;
    frame.classList.remove("open"); asked++;
    link.setAttribute("aria-expanded", "false"); deps.syncLayers();
  }
  const shut = () => { const back = link; close(); back.focus({preventScroll: true}); };   // Close, Esc, the scrim: the focus goes back to the link

  // page: the page's {syncLayers, top (its top layer)}; the popup is built once, as What it did's is
  function mount(page) {
    deps = page;
    frame = Object.assign(document.createElement("div"), {id: "stateMap", className: "modal"});
    frame.innerHTML = '<div class="sheet didsheet mapsheet" role="dialog" aria-modal="true" aria-label="Where it is"></div>';
    sheet = frame.firstChild;
    document.body.appendChild(frame);
    frame.addEventListener("click", e => { if (e.target === frame) shut(); });
    document.addEventListener("keydown", e => {         // on top: Escape shuts it, before the page's keys
      if (e.defaultPrevented || e.key !== "Escape" || deps.top() !== frame) return;
      shut(); e.preventDefault(); e.stopImmediatePropagation();
    });
  }

  // root: the page; find(key): the card's PR. Each [data-map] opens it; a popup open at a redraw follows its link, or closes
  function bind(root, find) {
    prOf = find;
    root.querySelectorAll("[data-map]").forEach(button => { button.onclick = () => open(button); });
    if (!isOpen()) return;
    const again = root.querySelector(`[data-map="${link.dataset.map}"]`);
    if (again) { link = again; again.setAttribute("aria-expanded", "true"); } else close();
  }

  return Object.assign(part("statemap", {draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "panel statemap-frame", states: mapRows.states}),
    {mount, layer, bind});
})();
