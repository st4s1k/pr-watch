// ---------- Settings › Tickets, "Start in my session": the skill your own session on a ticket starts with ----------
// One row at the section's end, after its two numbers, in their look: its name, a box to pick in (ui/dropdown/:
// None, then each skill installed in ~/.claude/skills but pr-implement), and its line. With a skill picked, each
// row of My tickets gets ⋯ › Start in my session (ui/ticketmenu/): your own session on the ticket, with "Use the
// <skill> skill: let's work on <KEY>", you drive it. The server keeps it (bin/tickets/mysession.py, "mine" in GET
// /api/tickets/instructions); a pick acts at once (POST …/mine), as Your instructions do, so it is never a change for
// Save, and one refused says why under it. A skill no longer installed shows red, "· gone". On the phone it only
// shows: it changes on the Mac only. The box carries data-loaded once the answer came. Look: specs/mytickets-design.png
// (mockups/mytickets2, Settings › Tickets' last row). esc: common.js
const mySessionPick = (() => {
  const PATH = "/api/tickets/instructions", NAME = "Start in my session", ID = "f_mysession";
  const HELP = "The row's ⋯ menu on My tickets then opens your own session with it on that ticket; you drive it. "
    + "It has your settings and permissions, in your folder of the repo. PR Watch keeps off the ticket.";
  const MAC = "Change it on the Mac itself.";
  let mine = {skill: "", gone: ""}, skills = [], box = null, local = true, error = "", busy = false;
  let sent = 0;                                          // the picks sent: a load asked before one is dropped

  function field() {                                    // the box, or on the phone the skill as words
    if (!local) return `<span>${esc(mine.skill || "None")}</span>`;
    const choices = [["", "None"], ...skills.map(name => [name, name])];
    if (mine.skill && !skills.includes(mine.skill)) choices.push([mine.skill, `${mine.skill} · gone`]);
    return dropdown.box(dropdown.pairs(choices), mine.skill, `id="${ID}" aria-describedby="e_${ID}"${busy ? " disabled" : ""}`);
  }

  function draw() {
    if (!box || !box.isConnected) return;
    const said = error || (mine.gone ? mine.gone[0].toUpperCase() + mine.gone.slice(1) : "");   // refused, or gone
    box.innerHTML = `<label class="name" for="${ID}">${NAME}</label><div>${field()}</div>`
      + `<div class="err" id="e_${ID}"${said ? "" : " hidden"}>${esc(said)}</div>`
      + `<div class="help">${helpHtml(HELP)}</div>${local ? "" : `<div class="help">${MAC}</div>`}`;
  }

  const took = got => {
    if (!got || !got.mine) return;
    mine = got.mine; skills = Array.isArray(got.skills) ? got.skills : skills;
  };
  async function pick(event) {                          // a skill picked: kept at once; refused, the box goes back
    if (!event.target.closest(`#${ID}`) || busy) return;
    const skill = event.target.value;
    if (skill === mine.skill) return;
    sent += 1; busy = true; error = ""; draw();
    const got = await api.post(`${PATH}/mine`, {skill}).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    busy = false; took(got);
    if (!got.ok) error = got.message || "Not saved";
    draw();
    const control = box && box.isConnected && box.querySelector(`#${ID}`);
    if (control) control.focus({preventScroll: true});  // drawn again: the keys stay on it
  }

  // section: Settings › Tickets, drawn again with the form each time Settings opens or saves: the row goes at its end;
  // onMac: the page runs on the Mac, where it changes
  function mount(section, onMac = true) {
    if (!section) return;
    box = Object.assign(document.createElement("div"), {className: "field", id: "mySessionField"});
    box.addEventListener("pick", pick);
    section.append(box);
    local = onMac; error = ""; busy = false; draw();
    const own = box, asked = sent;
    api.get(PATH).then(got => {
      if (asked === sent) took(got);                    // a pick sent meanwhile answered a newer one
      own.dataset.loaded = "1"; draw();
    }).catch(() => {});
  }

  return {mount};
})();
