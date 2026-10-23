// ---------- Settings › Tickets, "Your instructions": your own rules and skills on top of PR Watch's skill ----------
// A plain list (no pills): where (Every repo, or one repo), kind (File, Skill, Text), the value, Edit and ×; then Add
// a file, Add a skill, Add text, and the guard's line under it. The server keeps it (bin/tickets/instructions.py,
// GET /api/tickets/instructions); each change acts at once (POST …/add, …/edit, …/remove), as Phone's switch does,
// so it is never a change for Save. Edit and an Add open the editor in the row's place: where (ui/dropdown/), then
// the path, the skill or the text (a text also says who reads it: every session, or the story's session only); Save or
// Enter keeps it (a text: ⌘Enter), Cancel or Escape drops it, and one
// refused says why under it, as a × refused says it under the list. A file, skill or text that is gone is red on its
// row, its why on hover: a start would stop on it; a repo no longer watched is grey, and an edit keeps it. On the
// phone the list only shows: its changes answer on the Mac only. The box carries data-loaded once the list came. The
// maintainer, 2026-10-09: "that new flow should accept extensions, like prompts / skills … I could connect my ticket
// workflow skill to it, or select a MD file on my mac with rules". Look: specs/mytickets-design.png
// (mockups/mytickets2, Settings › Tickets). esc: common.js
const instructionsList = (() => {
  const PATH = "/api/tickets/instructions";
  const KINDS = {file: "File", skill: "Skill", text: "Text"}, ADD = {file: "Add a file", skill: "Add a skill", text: "Add text"};
  const HELP = "PR Watch's own skill (pr-implement) always runs. These come on top and win over it, the repo's own after every repo's, so the repo's win.";
  const GUARD = "Never, whatever these say: merge, push to main or another branch, work in your checkout. A guard refuses those commands.";
  const MAC = "Change them on the Mac itself.", OFF = "No longer watched: it applies to no start.";
  const EVERY = "Every repo", FILE_HINT = "~/Notes/coding-rules.md";
  const REACH = [["", "Every session reads it"], ["story", "Only the story's session"]];   // a text's reach (instructions.py)
  let answer = {items: [], repos: [], skills: []}, editing = null, error = "", box = null, busy = false, local = true;
  let sent = 0;                                          // the changes sent: a load asked before one is dropped
  // editing: {id (null: a new one), kind, where, value, reach (a text's: "" or "story")}

  const firstLine = text => (String(text || "").split("\n").find(line => line.trim()) || "").trim();
  const shown = item => item.kind === "skill" ? `${item.value}, loaded at the start` : item.kind === "text" ? firstLine(item.text) : item.value;
  const mark = edit => edit.id === null ? "new " + edit.kind : String(edit.id);   // which editor is drawn

  function line(item) {
    if (editing && editing.id === item.id) return editor();
    const gone = item.gone ? " gone" : "", hover = item.gone || (item.kind === "text" ? item.text : item.value);
    const off = item.watched === false;
    return `<div class="irow" data-id="${item.id}"><span class="iw${off ? " off" : ""}"${off ? ` title="${OFF}"` : ""}>${esc(item.where || EVERY)}</span>`
      + `<span class="ik">${KINDS[item.kind]}${item.reach === "story" ? " · story's session only" : ""}</span><span class="iv${gone}" title="${esc(hover)}">${esc(shown(item))}</span>`
      + (local ? `<button type="button" class="linkbtn" data-iedit="${item.id}">Edit</button>`
        + `<button type="button" class="linkbtn danger" data-iremove="${item.id}" aria-label="Remove ${esc(shown(item))}">×</button>` : "")
      + `</div>`;
  }

  function valueField() {                               // the path, the skill (ui/dropdown/) or the text, as editing's kind
    const value = editing.value || "", label = `aria-label="${KINDS[editing.kind]}"`;
    if (editing.kind === "text") return `<textarea class="itext" data-ifield="value" rows="3" ${label}>${esc(value)}</textarea>`;
    if (editing.kind === "file") return `<input type="text" data-ifield="value" value="${esc(value)}" placeholder="${FILE_HINT}" ${label}>`;
    if (!answer.skills.length) return `<span class="ik">No skill installed in ~/.claude/skills</span>`;
    return dropdown.box(dropdown.pairs(answer.skills.map(name => [name, name])), value, `data-ifield="value" ${label}`);
  }

  function editor() {                                   // a repo no longer watched stays a choice: an edit keeps it
    const places = [["", EVERY], ...answer.repos.map(name => [name, name])];
    if (editing.where && !answer.repos.includes(editing.where)) places.push([editing.where, `${editing.where} · not watched`]);
    return `<div class="iedit${editing.kind === "text" ? " long" : ""}" data-for="${esc(mark(editing))}">`
      + dropdown.box(dropdown.pairs(places), editing.where || "", `data-ifield="where" aria-label="Where"`)
      + valueField()
      + `<button type="button" class="small primary" data-isave${busy ? " disabled" : ""}>Save</button>`
      + `<button type="button" class="linkbtn" data-icancel>Cancel</button>`
      + (editing.kind === "text" ? `<div class="ireach">${dropdown.box(dropdown.pairs(REACH), editing.reach || "", `data-ifield="reach" aria-label="Who reads it"`)}</div>` : "")
      + (error ? `<div class="err">${esc(error)}</div>` : "") + `</div>`;
  }

  function keep() {                                     // what is typed in the editor drawn, kept through a redraw
    const drawn = editing && box.querySelector(".iedit");
    if (!drawn || drawn.dataset.for !== mark(editing)) return;
    const field = name => drawn.querySelector(`[data-ifield="${name}"]`);
    editing.where = field("where").value;
    if (field("value")) editing.value = field("value").value;
    if (field("reach")) editing.reach = field("reach").value;
  }

  function draw() {
    if (!box || !box.isConnected) return;
    keep();
    const adding = editing && editing.id === null ? editor() : "";
    const tail = local ? `<div class="iadd">${Object.entries(ADD).map(([kind, words]) => `<button type="button" class="small" data-iadd="${kind}">${words}</button>`).join("")}</div>`
      : `<div class="help">${MAC}</div>`;
    box.innerHTML = `<span class="name">Your instructions</span><div class="help">${HELP}</div>`
      + `<div class="ilist">${answer.items.map(line).join("")}${adding}${!editing && error ? `<div class="err">${esc(error)}</div>` : ""}${tail}</div>`
      + `<div class="help">${GUARD}</div>`;
    const first = editing && box.querySelector(".iedit [data-ifield='value']");
    if (first) first.focus();
  }

  const took = got => { if (got && Array.isArray(got.items)) answer = got; };
  async function send(which, body) {                    // a change: the list as it is after it; refused: why, in the editor
    sent += 1; busy = true; draw();
    const got = await api.post(`${PATH}/${which}`, body).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    busy = false; took(got);
    if (got.ok) { editing = null; error = ""; } else error = got.message || (editing ? "Not saved" : "Not removed");
    draw();
  }

  function save() {
    keep();
    const {id, kind, where, value, reach} = editing, own = kind === "text" ? {reach: reach || ""} : {};
    void send(id === null ? "add" : "edit", id === null ? {kind, where, value, ...own} : {id, where, value, ...own});
  }

  function open(kind, item) {                           // the editor, for a new one of kind or for item
    editing = item ? {id: item.id, kind: item.kind, where: item.where, value: item.kind === "text" ? item.text : item.value,
      reach: item.reach || ""} : {id: null, kind, where: "", value: "", reach: ""};
    error = ""; draw();
  }

  const drop = () => { editing = null; error = ""; draw(); };
  function clicked(event) {
    const on = name => event.target.closest(`[data-${name}]`), byId = id => answer.items.find(item => String(item.id) === id);
    if (busy) return;
    if (on("iedit") || on("iremove") || on("iadd")) error = "";
    if (on("iedit")) open("", byId(on("iedit").dataset.iedit));
    else if (on("iremove")) void send("remove", {id: Number(on("iremove").dataset.iremove)});
    else if (on("iadd")) open(on("iadd").dataset.iadd);
    else if (on("isave")) save();
    else if (on("icancel")) drop();
  }

  // Enter keeps (a text: ⌘Enter; a button: its own press), Escape drops; never the form's Save or the sheet's close. A
  // key an open list takes never comes here (ui/dropdown/dropopen.js takes it first)
  function keyed(event) {
    if (!editing || !event.target.closest(".iedit") || event.isComposing) return;
    const text = event.target.tagName === "TEXTAREA";
    if (event.key === "Enter" && event.target.tagName !== "BUTTON" && (!text || event.metaKey)) {
      event.preventDefault(); event.stopPropagation();
      if (!busy) save();
    } else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); drop(); }
  }

  // section: Settings › Tickets, drawn again with the form each time Settings opens or saves: the list goes at its
  // top, under its line, and is asked for again; onMac: the page runs on the Mac, where the list changes
  function mount(section, onMac = true) {
    if (!section) return;
    box = Object.assign(document.createElement("div"), {className: "field instr", id: "instrField"});
    box.addEventListener("click", clicked);
    box.addEventListener("keydown", keyed);
    (section.querySelector(".secsub") || section.firstChild).after(box);
    local = onMac; editing = null; error = ""; draw();
    const asked = sent, own = box;
    api.get(PATH).then(got => {
      if (asked === sent) took(got);                    // a change sent meanwhile answered a newer list
      own.dataset.loaded = "1"; draw();
    }).catch(() => {});
  }

  return {mount};
})();
