// ---------- How it works: a skill's steps, read from its own file, in a panel over the setup page ----------
// The maintainer (2026-10-13): "I hope there is also a way to display in detail what it does, the algorithm of the
// skill" (mockups/skill-howto). Opened by "How it works ›" on each skill row of Setup › Extras. Its title, "N steps and M
// rules that apply throughout · from SKILL.md of your installed copy" and Close; then two panes as "What the review
// did" (ui/didpanel/): left every numbered step with its gist, then "Throughout" with the other sections, never
// scrolling away; right the picked section's text from its markdown (ui/skillhow/markdown.js), with Open SKILL.md,
// Open TEAM.md and "Edited by you: N lines in step k" under it. A click or ↑ ↓ picks; Esc or Close closes it.
// The server reads the file (bin/skills/skillsteps.py): the installed copy, else the release's.
const skillHow = (() => {
  const $ = id => document.getElementById(id);
  let deps = null, data = null, picked = 0, back = null, shown = false;
  const plain = text => text.replace(/`/g, "");        // a title's code marks are not shown
  const parts = () => data.steps.map(s => ({...s, label: `${s.n} ${plain(s.title.split(" — ")[0])}`, head: `${s.n} · ${plain(s.title)}`}))
    .concat(data.throughout.map(s => ({...s, label: plain(s.title), head: plain(s.title), gist: ""})));
  const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  const from = () => data.name === "ticketboard" ? "from the README of the board"
    : data.source === "installed" ? "from SKILL.md of your installed copy" : "from SKILL.md of the release";

  function sub() {
    const rules = data.throughout.length;
    return esc(data.steps.length ? `${plural(data.steps.length, "step")} and ${plural(rules, "rule")} that apply throughout · ${from()}`
      : `${plural(rules, "rule")} that apply throughout · ${from()}`);
  }

  function entry(part, i) {
    const first = i === data.steps.length && data.throughout.length ? `<div class="skhwhere">Throughout</div>` : "";
    return `${first}<div class="skhstep${i === picked ? " on" : ""}" role="option" aria-selected="${i === picked}" data-skhstep="${i}">`
      + `<b>${esc(part.label)}</b>${part.gist ? `<span class="skhwhat" title="${esc(part.gist)}">${esc(part.gist)}</span>` : ""}</div>`;
  }

  function foot() {
    const edit = data.edited, where = edit ? (edit.step ? `in step ${edit.step}` : "outside the steps") : "";
    return `<div class="skhfoot"><button class="linkbtn" data-skhopen="SKILL.md">Open ${data.name === "ticketboard" ? "README.md" : "SKILL.md"}</button>`
      + (data.paths.team !== null && data.name === "ticket-workflow" ? `<button class="linkbtn" data-skhopen="TEAM.md">Open TEAM.md</button>` : "")
      + (edit ? `<span>Edited by you: ${plural(edit.lines, "line")} ${where}</span>` : "") + `</div>`;
  }

  function read() {
    const part = parts()[picked];
    $("skhRead").innerHTML = part ? `<div class="skhtext"><h3>${esc(part.head)}</h3>${skillMarkdown.html(part.text)}</div>${foot()}`
      : `<div class="skhnone">Nothing to show for this skill.</div>${foot()}`;
    $("skhRead").scrollTop = 0;
    $("skhRead").querySelectorAll("[data-skhopen]").forEach(b => b.onclick = () => reveal(b.dataset.skhopen));
  }

  async function reveal(file) {                         // SKILL.md or TEAM.md in Finder
    const r = await deps.post("/api/setup/reveal-skill", {name: data.name, file});
    deps.toast(r.message || (r.ok ? "Shown in Finder" : "Not opened"), !r.ok);
  }

  function pick(i) {
    const count = parts().length;
    picked = Math.max(0, Math.min(count - 1, i));
    $("skhSteps").querySelectorAll("[data-skhstep]").forEach(e => {
      const on = Number(e.dataset.skhstep) === picked;
      e.classList.toggle("on", on); e.setAttribute("aria-selected", on);
      if (on) e.scrollIntoView({block: "nearest"});
    });
    read();
  }

  function draw() {
    $("skhTitle").textContent = `${data.name} · How it works`;
    $("skhSub").innerHTML = sub();
    $("skhSteps").innerHTML = parts().map(entry).join("");
    $("skhSteps").querySelectorAll("[data-skhstep]").forEach(e => e.onclick = () => pick(Number(e.dataset.skhstep)));
    pick(0);
  }

  async function open(name) {
    const found = await deps.get("/api/setup/skill?name=" + encodeURIComponent(name));
    if (!found || !found.name) { deps.toast("No text found for " + name, true); return; }
    data = found; picked = 0;
    if (!shown) back = document.activeElement;
    shown = true;
    $("skhPanel").classList.add("open"); $("page").inert = true;
    $("skhPanel").querySelector(".skhsheet").classList.remove("pic");
    draw(); $("skhTitle").focus();
  }

  async function picture(title, src) {                  // a picture over the page, in the same layer (the board's preview)
    data = null;
    if (!shown) back = document.activeElement;
    shown = true;
    $("skhPanel").classList.add("open"); $("page").inert = true;
    $("skhPanel").querySelector(".skhsheet").classList.add("pic");
    $("skhTitle").textContent = title; $("skhSub").textContent = "";
    $("skhSteps").innerHTML = ""; $("skhRead").innerHTML = `<div class="skhpic"><img src="${esc(src)}" alt="${esc(title)}"></div>`;
    $("skhTitle").focus();
  }

  function close() {
    if (!shown) return false;
    shown = false;
    $("skhPanel").classList.remove("open"); $("page").inert = false;
    if (back && document.contains(back)) back.focus();
    back = null; data = null;
    return true;
  }

  // page: the page's {get, post, toast}
  function mount(page) {
    deps = page;
    const frame = document.createElement("div");
    frame.id = "skhPanel";
    frame.innerHTML = `<div class="skhsheet" role="dialog" aria-modal="true" aria-labelledby="skhTitle">
      <div class="skhtop"><div><h2 id="skhTitle" tabindex="-1">How it works</h2><div class="skhsub" id="skhSub"></div></div>
        <button class="linkbtn" id="skhClose">Close</button></div>
      <div class="skhpanes"><div class="skhsteps" id="skhSteps" role="listbox" aria-label="The steps"></div>
        <div class="skhread" id="skhRead" tabindex="0" aria-label="The picked step"></div></div></div>`;
    document.body.appendChild(frame);
    frame.addEventListener("click", e => { if (e.target === frame) close(); });
    document.addEventListener("keydown", e => {         // first, before the page's own Escape (it leaves the setup)
      if (!shown || e.isComposing) return;
      const by = {ArrowUp: -1, ArrowDown: 1}[e.key];
      if (e.key === "Escape") close(); else if (by && data && !e.target.closest("button, a, select")) pick(picked + by); else return;
      e.preventDefault(); e.stopImmediatePropagation();
    }, true);
    $("skhClose").onclick = close;
  }
  return {mount, open, picture, close, shown: () => shown};
})();
