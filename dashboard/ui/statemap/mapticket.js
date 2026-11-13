// ---------- "Stages" for a ticket: the popup a My tickets row's "Stages" opens (specs/state-map.md, ui/statemap/) ----------
// The maintainer, 2026-10-22: "also a ticket map can be with states for the ticket, this way it is compact and not
// overwhelming". The same popup as a PR's (ui/statemap/statemap.js draws its frame and asks GET /api/map?ticket=<KEY>); its
// list and diagram are the ticket's steps only, Reading to Done (bin/tickets/statemap.py). A ticket: "<KEY> · <title>", the
// line "N done · now <step> · N to go", the list (ui/statemap/maplist.js) and the steps' diagram lit as a PR's; its PR open
// row lists the ticket's PRs, each a link that opens that PR's map in the same popup (‹ comes back). A story: a row per
// subtask, its key, title and step, a tap opens that subtask's map; the diagram shows each subtask's key under the step it
// is in. A part of My tickets' plugin: fetched with ui/ticketcard/ (dashboard/pages.py's LATER).
const mapTicket = (() => {
  const {html, render} = htmPreact;

  const withPrs = (list, map, onOpen) => {              // the PR open row's detail lists the ticket's PRs, each a link to its map
    const prs = row => row && row.ids.includes("step:pr") && map.prs.length
      ? Object.assign({}, row, {detail: html`${row.detail}${map.prs.map(one => html`<div><button type="button" class="linkbtn sm-pr"
          onClick=${() => onOpen(one.pr)}>${one.pr.replace("#", " #")}</button> · ${one.label}</div>`)}`}) : row;
    return Object.assign({}, list, {done: list.done.map(prs), now: prs(list.now)});
  };

  const Ticket = ({map, view, onOpen}) => {
    const {shown, toggle, reveal} = mapList.useShown();
    const list = withPrs(mapRows.rows(map, null, view), map, onOpen), {line, now} = list;
    const ended = map.now.state === "Done", tone = ended ? "merged" : mineStrip.tone(now.running);
    return html`
      <p class="sm-line">${ended ? html`<b>${line.done}</b> done · Done`
        : html`<b>${line.done}</b> done · now <b class=${"sm-nowname " + tone}>${line.now}</b>${line.words && `: ${line.words}`} · <b>${line.toGo}</b> to go`}</p>
      <div class="sm-body"><div class="sm-list"><${mapList.List} list=${list} tone=${tone} shown=${shown} toggle=${toggle}/></div>
      <${mapDiagram.Diagram} map=${map} part="step" tone=${tone} view=${view} onBox=${name => reveal(list, name)}/></div>`;
  };

  const subMark = one => one.state === "Done" ? html`<span class="sm-mark" aria-hidden="true">✓</span>`   // the legend's: done, now, to go
    : html`<span class=${one.state ? (one.running ? "sm-dot run" : "sm-dot waits") : "sm-ring"} aria-hidden="true"></span>`;

  const Subtask = ({one, view, onOpen}) => html`<button type="button" class="sm-row" onClick=${() => onOpen(stateMap.ticketKey(one.key))}>${
    subMark(one)}<span class="sm-name">${one.key} · ${one.title}</span><span class="sm-t" aria-hidden="true">›</span><span
    class="sm-words">${one.since ? `${one.label} since ${view.when(one.since)}` : one.label}</span></button>`;

  const Story = ({map, view, onOpen}) => {
    const started = map.subtasks.filter(one => one.state).length;
    return html`
      <p class="sm-line"><b>${map.subtasks.length}</b> subtasks · <b>${started}</b> started</p>
      <div class="sm-body"><div class="sm-list"><h3 class="sm-h">Subtasks · ${map.subtasks.length}</h3><div class="sm-go">${
        map.subtasks.map(one => html`<${Subtask} key=${one.key} one=${one} view=${view} onOpen=${onOpen}/>`)}</div></div>
      <${mapDiagram.Diagram} map=${map} part="step" view=${view} onBox=${() => {}}/></div>`;
  };

  // map: the answer of /api/map?ticket= (a ticket's, or a story's with "subtasks"); back: what the map before it is called;
  // onOpen(key): a PR's key ("<repo>#<n>") or a subtask's ("ticket:<KEY>"), opened in this popup
  const Panel = ({map, view, back = "", onOpen = () => {}, onBack = () => {}, onClose = () => {}}) => {
    const key = map.story || map.ticket;
    return html`<div class="sm"><${stateMap.Head} back=${back} onBack=${onBack} onClose=${onClose}/>
      <div class="sm-sub">${[key, map.title].filter(Boolean).join(" · ")}</div>
      ${map.subtasks ? html`<${Story} map=${map} view=${view} onOpen=${onOpen}/>` : html`<${Ticket} map=${map} view=${view} onOpen=${onOpen}/>`}
    </div>`;
  };

  const at = (hour, minute) => new Date(Date.UTC(2026, 9, 22, hour, minute)).toISOString();
  const row = (state, label, h, m, why = "") => ({table: "step", state, label, kind: "session", first: at(h, m), last: at(h, m), count: 1, by: "session", why});
  const ahead = (state, label, who) => ({part: "step", state, label, who});
  const ticket = more => Object.assign({ok: true, ticket: "API-212", title: "Payouts: send the money back", keptFrom: at(7, 0),
    done: [row("read", "Reading", 7, 0), row("plan", "Planning", 7, 10), row("planned", "Plan ready", 7, 40, "written")],
    taken: ["step:>read", "step:read>plan", "step:plan>planned", "step:planned>build"],
    now: {part: "step", state: "build", label: "Building", since: at(8, 0), words: "Build it", running: true},
    toGo: [ahead("test", "Testing", "build session"), ahead("pr", "PR open", "its PR's sessions"), ahead("finishing", "Finishing", "build session · delivery"),
      ahead("done", "Done", "session ends after 30 min")],
    prs: [{pr: "api#120", state: "Waits for GitHub", label: "Waits for GitHub"}]}, more);
  const sub = (key, title, state, label, h, running = false) => ({key, title, state, label, since: state ? at(h, 0) : null, running});
  const draw = (target, props) => render(html`<${Panel} ...${props}/>`, target);
  return Object.assign(part("mapticket", {kind: "dialog", note: "The Stages popup of a ticket.", draw, frame: "panel statemap-frame", states: {
    "a ticket at Building": {map: ticket(), view: {when: () => "08:00"}},
    "a ticket at Done": {map: ticket({done: ["Reading", "Planning", "Plan ready", "Building", "Testing"].map((word, i) => row(word, word, 4, i)), taken: [],
      now: {part: "step", state: "Done", label: "Done", since: at(4, 5), words: "", running: false}, toGo: [], prs: []}), view: {when: () => "04:05"}},
    "a story with three subtasks": {map: {ok: true, story: "API-212", title: "Payouts for voided bets", subtasks: [
      sub("API-213", "Find the voided bets", "plan", "Planning", 7, true), sub("API-214", "Send the money back", "build", "Building", 8),
      sub("API-215", "Tell the customer", "pr", "PR open", 9), sub("API-216", "Answer the bank", null, "not started", 0),
      sub("API-217", "Log the refund", "Done", "Done", 6)]}, view: {when: () => "09:12"}},
    "a story with four delivered subtasks": {map: {ok: true, story: "API-312", title: "Retention: prune orphaned results", subtasks: [
      sub("API-313", "Find the orphans", "Done", "Done", 4), sub("API-314", "Prune them in the job", "Done", "Done", 4),
      sub("API-315", "Log what was pruned", "Done", "Done", 4), sub("API-316", "Tell the owner", "Done", "Done", 4),
      sub("API-317", "Check the next run", "Building", "Building", 8)]}, view: {when: () => "04:05"}},
  }}), {Panel});
})();
