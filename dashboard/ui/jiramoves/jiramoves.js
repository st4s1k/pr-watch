// ---------- Settings › Tickets, "Jira moves": which Jira status each point of a ticket's work moves it to ----------
// Four rows under Your instructions: When (Work starts, Its PR opens, Its PR merges, A story's last subtask merges), a
// Jira status and How (By itself: PR Watch moves it; Ask me: the ticket's row asks first), each the app's own list
// (ui/dropdown/), never the system's select. The statuses are the project's own, read from Jira (GET
// /api/tickets/jiramoves; Read again asks Jira); "— (no move)" is first, and a status Jira no longer lists stays a
// choice while it is in force. Each list is a field of the form (data-key tickets.jira_moves.<point>.status or .how),
// so a pick is a change for Save, as every other setting; an old config's In Progress when it starts, off, shows
// "— (no move)" at Work starts until Save. Under the rows, "Statuses read from Jira, project API, at 20:48 · Read again".
// On a phone each row's two lists sit under its name. The box carries data-loaded once the answer came. Look:
// mockups/jira-moves, A, B and D. The server: bin/tickets/jiramoves.py, move.py. esc: common.js
const jiraMoves = (() => {
  const PATH = "/api/tickets/jiramoves", NONE = "—", NONE_LABEL = "— (no move)";
  const NAME = "Jira moves";
  const HELP = "When PR Watch's session on your ticket reaches each point, Jira moves to the status you pick. By itself: PR Watch moves it. Ask me: the ticket's row asks first. — : no move.";
  const ROWS = [["start", "Work starts", "the subtask, and its story while Open"], ["pr", "Its PR opens", ""],
    ["merge", "Its PR merges", ""], ["story", "A story's last subtask merges", ""]];
  const HOWS = dropdown.pairs([["auto", "By itself"], ["ask", "Ask me"]]);
  let answer = {names: [], projects: [], at: ""}, box = null, busy = false;

  const key = (point, part) => `tickets.jira_moves.${point}.${part}`;
  const value = (point, part) => {                      // the config as loaded, else the default; the old switch off: no move
    const tickets = (cfgLoaded && cfgLoaded.tickets) || {};
    if (part === "status" && point === "start" && !tickets.jira_moves && old()) return NONE;
    return inForce(cfgLoaded, key(point, part));
  };
  // the old switch In Progress when it starts, turned off: this part says it now (start: no move), so Save drops it
  const old = () => ((cfgLoaded && cfgLoaded.tickets) || {}).in_progress_at_start === false;
  const retire = () => old() ? `<input type="hidden" data-key="tickets.in_progress_at_start" value="">` : "";
  const statuses = now => {                             // the choices: no move, the project's, the one in force if gone
    const names = answer.names.includes(now) || now === NONE ? answer.names : [...answer.names, now];
    return [{value: NONE, label: NONE_LABEL}, ...dropdown.pairs(names.map(name => [name, name]))];
  };
  const boxFor = (point, part, list, label) =>
    dropdown.box(list, value(point, part), `data-key="${key(point, part)}" aria-label="${esc(label)}"`);

  function row([point, name, sub]) {
    return `<div class="jrow"><span class="jw name">${esc(name)}${sub ? `<span class="tdim">${esc(sub)}</span>` : ""}</span>`
      + boxFor(point, "status", statuses(value(point, "status")), `${name}: Jira status`)
      + boxFor(point, "how", HOWS, `${name}: How`) + `</div>`;
  }

  const clock = at => new Date(at).toLocaleTimeString([], {hour: "2-digit", minute: "2-digit", hour12: false});
  function note() {                                     // the line under the rows
    const read = answer.at ? `Statuses read from Jira, project ${esc(answer.projects.join(", "))}, at ${clock(answer.at)}`
      : "Statuses not read from Jira yet";
    return `${read} · <button type="button" class="linkbtn" data-jread${busy ? " disabled" : ""}>${busy ? "Reading…" : "Read again"}</button>`;
  }

  function draw() {                                     // once, with the form; a read after it only refills the lists
    if (!box || !box.isConnected) return;
    box.innerHTML = `<div class="name">${NAME}</div><div class="help">${esc(HELP)}</div>`
      + `<div class="jlist rtop"><div class="jhead"><span>When</span><span>Jira status</span><span>How</span></div>${ROWS.map(row).join("")}</div>`
      + `<div class="help" data-jnote>${note()}</div><div class="err" hidden></div>${retire()}`;   // the line Settings marks a list in
  }
  function refill() {                                   // the picks stay: each list's choices, the line under them
    ROWS.forEach(([point]) => {
      const control = box.querySelector(`[data-key="${key(point, "status")}"]`);
      if (control) dropdown.setChoices(control, statuses(control.value));
    });
    box.querySelector("[data-jnote]").innerHTML = note();
  }
  const took = got => { if (got && Array.isArray(got.names)) answer = got; };
  async function again(event) {                         // Read again: Jira asked now
    if (!event.target.closest("[data-jread]") || busy) return;
    busy = true; refill();
    took(await api.post(`${PATH}/read`, {}).catch(() => null));
    busy = false; refill();
  }

  // section: Settings › Tickets, drawn again with the form each time Settings opens or saves: the part goes under Your
  // instructions
  function mount(section) {
    if (!section) return;
    box = Object.assign(document.createElement("div"), {className: "field jmoves", id: "jiraMovesField"});
    box.addEventListener("click", again);
    const above = section.querySelector("#instrField") || section.querySelector(".secsub") || section.firstChild;
    above.after(box);
    busy = false; draw();
    const own = box;
    api.get(PATH).then(got => {
      took(got);
      if (own.isConnected) { refill(); own.dataset.loaded = "1"; }
    }).catch(() => { own.dataset.loaded = "1"; });
  }

  return {mount};
})();
