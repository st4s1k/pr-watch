// ---------- "Where it is": the panel a My PRs card's "Map ›" opens (specs/state-map.md, mockups/statemap) ----------
// Under the card's steps (ui/minestrip/) a link, data-map="<repo>#<n>", opens one popover, #stateMap, from GET /api/map
// (bin/tickets/statemap.py): the head with Close, the ticket · repo (a dropdown for the ticket's other PRs), one line
// (done · now · to go), then the list, Done, Now, To go (rows from ui/statemap/maprows.js). A tap on a done or now row
// opens its when, by and why under it. Now is amber while it waits and blue while a session or the app works on it
// (mineStrip.tone, the card's Merge step too). Esc, a click outside or Close shuts it; #my-prs/<repo>/<n>/map opens it
// once (ui/cardfocus/). Under 560 px it is the page's width. It is read when opened and when another PR is picked, never
// by a timer; a status read draws the card again, so bind() finds the link again. The page's api and floatMenu.
const stateMap = (() => {
  const {html, render, useState} = htmPreact;
  const PHONE = 560, WIDE = 1240;                        // px: the window up to which the panel is the page's width; its width above

  const Row = ({row, shown, toggle, mark}) => html`<button type="button" class="sm-row" aria-expanded=${!!shown[row.key]}
    onClick=${() => toggle(row.key)}>${mark}<span class="sm-name">${row.label}</span><span class="sm-words">${row.words}</span><span class="sm-t">${
    row.time || (row.since && `since ${row.since}`)}</span></button>${shown[row.key] && html`<div class="sm-why">${row.detail}</div>`}`;

  const sub = map => {
    const [repo] = map.pr.split("#");
    return [map.ticket && (map.story && map.story !== map.ticket ? `${map.ticket} · subtask of ${map.story}` : map.ticket), repo].filter(Boolean).join(" · ");
  };
  const Pick = ({map, onPick}) => html`<span class="sm-pickwrap"><select class="sm-pick" aria-label="Which PR" value=${map.pr}
    onChange=${e => onPick(e.target.value)}>${map.prs.map(key => html`<option value=${key} selected=${key === map.pr}>PR #${key.split("#")[1]}</option>`)}</select><span aria-hidden="true">⌄</span></span>`;

  // map: the answer of /api/map, or null (nothing kept, or failed: it says which); pr: the card's PR, for its open points
  function Panel({map, pr, view, failed = false, onPick = () => {}, onClose = () => {}}) {
    const [shown, setShown] = useState({});
    const toggle = key => setShown(was => Object.assign({}, was, {[key]: !was[key]}));
    const open = (list, name) => { const row = [...list.done, list.now].find(one => one && one.ids.includes(name)); if (row) setShown(was => Object.assign({}, was, {[row.key]: true})); };   // a click on a box
    const head = html`<div class="sm-head"><b>Where it is</b><button type="button" class="linkbtn sm-close" onClick=${onClose}>Close</button></div>`;
    if (!map) return html`<div class="sm" role="dialog" aria-label="Where it is">${head}<p class="sm-note">${failed ? "Could not read it: try again." : "Nothing kept yet: the next check keeps its state."}</p></div>`;
    const list = mapRows.rows(map, pr, view), {line, now} = list, tone = now && mineStrip.tone(now.running);
    const mark = html`<span class="sm-mark" aria-hidden="true">✓</span>`;
    return html`<div class="sm" role="dialog" aria-label="Where it is">${head}
      <div class="sm-sub">${sub(map)}${map.prs.length > 1 && html` · <${Pick} map=${map} onPick=${onPick}/>`}</div>
      <p class="sm-line">${now ? html`<b>${line.done}</b> done · now <b class=${"sm-nowname " + tone}>${line.now}</b>${line.words && `: ${line.words}`} · <b>${line.toGo}</b> to go`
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
      </div><${mapDiagram.Diagram} map=${map} tone=${tone || ""} view=${view} onBox=${name => open(list, name)}/></div>
    </div>`;
  }

  let el = null, link = null, prOf = () => null, asked = 0;   // the popover, its link, the card's PR of a key, the newest read
  const isOpen = () => !!el && !el.hidden;
  async function show(key, first = false) {
    const [repo, number] = key.split("#"), mine = ++asked;
    let answer;
    try { answer = await api.get("/api/map", {repo, number}); } catch (e) { answer = {failed: true}; }
    if (mine !== asked || !isOpen()) return;            // closed, or another read since
    draw(answer.ok ? answer : null, prOf(key), !!answer.failed);
    if (first) el.querySelector(".sm-close").focus();   // a keyboard reaches the panel; Esc and Close give the focus back
  }
  const draw = (map, pr, failed) => { render(html`<${Panel} map=${map} pr=${pr} failed=${failed} view=${ownerUi.view()} onPick=${show} onClose=${shut}/>`, el); place(); };
  function place() {                                    // under its link, above it when there is more room there, or the page's width on a phone
    const phone = innerWidth <= PHONE, width = phone ? innerWidth - 16 : Math.min(WIDE, innerWidth - 16), box = link.getBoundingClientRect();
    const {up, room, top} = floatMenu.side(el, link);
    Object.assign(el.style, {top: up ? "auto" : `${Math.round(top + 2)}px`, bottom: up ? `${Math.round(innerHeight - top)}px` : "auto",
      width: `${width}px`, maxHeight: `${Math.max(120, room)}px`,
      left: `${Math.round(phone ? 8 : Math.max(8, Math.min(box.right - width, innerWidth - width - 8)))}px`});
  }
  function open(button) {
    if (!el) { el = Object.assign(document.createElement("div"), {id: "stateMap", className: "statemap", hidden: true}); document.body.append(el); }
    link = button; el.hidden = false; link.setAttribute("aria-expanded", "true");
    render(null, el);                                   // nothing drawn before the answer
    place();
    show(link.dataset.map, true);
  }
  function close() {
    if (!isOpen()) return;
    el.hidden = true; asked++;
    link.setAttribute("aria-expanded", "false");
  }
  const shut = () => { const back = link; close(); back.focus(); };   // Close: the focus goes back to the link
  const toggle = button => isOpen() && link === button ? close() : open(button);

  // root: the page; prOf(key): the card's PR. Each [data-map] opens it; a panel open at a redraw follows its link, or closes
  function bind(root, find) {
    prOf = find;
    root.querySelectorAll("[data-map]").forEach(button => { button.onclick = () => toggle(button); });
    if (!isOpen()) return;
    const again = root.querySelector(`[data-map="${link.dataset.map}"]`);
    if (again) { link = again; again.setAttribute("aria-expanded", "true"); place(); } else close();
  }
  floatMenu.outside(e => { if (isOpen() && !el.contains(e.target) && !e.target.closest("[data-map]")) close(); });
  document.addEventListener("keydown", e => { if (isOpen() && e.key === "Escape") shut(); });

  return Object.assign(part("statemap", {draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "panel statemap-frame", states: mapRows.states}),
    {bind});
})();
