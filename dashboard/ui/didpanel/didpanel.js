// ---------- What the review did: a finished review's steps and every row it recorded, in a panel over the page ----------
// The maintainer (2026-10-09), on a card's finished review that opened into six step lines and a table of 61 actions:
// "I still hate this"; then the card's one line with What it did (mockups/reviewdid, A) and this panel
// (mockups/whatitdid3, D): "I wanna be able to see all the steps if I need to, no more and N ... more". Its title, the
// PR, "review of <head> · <when> · <how long>" and Close; a summary line; then two panes. Left, every step, one entry
// each that never scrolls away, the picked one tinted with a blue edge. Right, the picked step's every row in the order
// they ran: its what, its why under it, ×N at the right; pr-watch's own bookkeeping faint, never hidden, nothing cut;
// this pane scrolls on its own. A click or ↑ ↓ picks a step; it opens on the first step with rows. Esc or Close closes
// it. As tall as the window allows; on a phone the steps sit above the rows. Opened by a card's What it did
// (cardSteps.bind()), a running review's too. The page's esc, when and span.
const didPanel = (() => {
  const BOOK = "bookkeeping";                           // bin/reviews/actions.py BOOK: the app's rows
  const $ = id => document.getElementById(id);
  let deps = null, given = null, picked = 0, back = null;
  let live = null, runs = [], at = "now", opened = 0, chosen = 0;   // the card's pass, the PR's runs, the one shown ("now" or an end), counts of opens and picks
  const shown = () => !!$("didPanel") && $("didPanel").classList.contains("open");
  const layer = () => shown() ? $("didPanel") : null;
  const steps = () => given.done.steps;
  const rowsOf = step => (given.done.did || []).filter(row => row[0] === step.name);

  const title = () => given.running ? "What the review is doing" : "What the review did";

  function sub() {                                      // "api #92 review of 9c5502d · yesterday 20:10 · 6 min", or the runs' pick
    const done = given.done, took = cardSteps.numbers(done).took, name = `<b>${esc(given.key.replace("#", " #"))}</b> `;
    if (runs.length || live.running) return name + picks();
    const rest = [done.head ? `review of ${done.head}` : "", done.endedAt ? when(done.endedAt) : "", took === null ? "" : span(took)].filter(Boolean);
    return name + esc(rest.join(" · "));
  }

  // the choices: "now · running" for a running pass, then each run, newest first, amber with findings
  const choices = () => (live.running ? [{value: "now", label: "now · running"}] : []).concat(runs.map(run => ({
    value: run.at, label: [when(run.at), run.head, run.outcome].filter(Boolean).join(" · "), tone: run.findings > 0 ? "amber" : undefined})));
  const amber = () => runs.some(run => run.at === at && run.findings > 0);
  function picks() {                                    // the box, and a native select for a phone (didpanel.css shows one)
    const list = choices();
    return dropdown.box(list, at, 'id="didRun" aria-label="Pick a run"', "plain" + (amber() ? " amber" : ""))
      + `<select id="didRunPhone" aria-label="Pick a run">${list.map(c => `<option value="${esc(c.value)}"${c.value === at ? " selected" : ""}>${esc(c.label)}</option>`).join("")}</select>`;
  }

  function summary() {                                  // 6 steps done · 61 actions · 1 finding (in its tone)
    const f = cardSteps.numbers(given.done), result = given.result;
    const number = (n, word, after = "") => `<span><b>${n}</b> ${word}${n === 1 ? "" : "s"}${after}</span>`;
    return number(f.done, "step", " done") + (f.skipped ? `<span><b>${f.skipped}</b> skipped</span>` : "") + number(f.actions, "action")
      + (result ? `<span class="didres ${esc(result.tone)}">${esc(result.words)}</span>` : "");
  }

  const entry = (step, i) => `<div class="didstep cs-${esc(step.state)}${i === picked ? " on" : ""}" role="option" aria-selected="${i === picked}"`
    + ` data-didstep="${i}"><span class="didmark">${step.state === "working" ? ICON.spinner : cardSteps.mark(step.state)}</span><b>${esc(step.name)}</b>`
    + `<span class="didn">${step.actions ?? ""}</span><span class="didwhat" title="${esc(cardSteps.says(step))}">${esc(cardSteps.says(step))}</span></div>`;

  const row = ([, what, why, count, kind]) => `<div class="didrow${kind === BOOK ? " bk" : ""}"><span><span class="didw">${cardSteps.code(what)}</span>`
    + (why ? `<span class="didy" title="${esc(why)}">${esc(why)}</span>` : "") + `</span><span class="didk">${count > 1 ? "×" + count : ""}</span></div>`;

  function rows() {                                     // the picked step's: its name and what it does, then every row
    const step = steps()[picked], listed = rowsOf(step);
    return `<div class="didrh"><b>${esc(step.name)}</b> · ${esc(cardSteps.says(step))}${step.actions != null ? ` · ${cardSteps.actions(step.actions)}` : ""}</div>`
      + (listed.length ? listed.map(row).join("") : `<div class="didnone">${step.state === "skipped" ? "Skipped: it did nothing here." : "Nothing recorded in this step."}</div>`);
  }

  function pick(i) {                                    // a step: its entry lit, its rows from the top
    picked = Math.max(0, Math.min(steps().length - 1, i));
    $("didSteps").querySelectorAll("[data-didstep]").forEach(e => {
      const on = Number(e.dataset.didstep) === picked;
      e.classList.toggle("on", on); e.setAttribute("aria-selected", on);
      if (on) e.scrollIntoView({block: "nearest"});
    });
    $("didRows").innerHTML = rows(); $("didRows").scrollTop = 0;
  }

  function draw() {                                     // the title, summary and step list of `given`; the picked step's rows
    $("didTitle").textContent = title();
    $("didSum").innerHTML = summary();
    $("didSteps").innerHTML = steps().map(entry).join("");
    if (!steps().length) { $("didRows").innerHTML = `<div class="didnone">No steps were kept for this run.</div>`; return; }
    $("didSteps").querySelectorAll("[data-didstep]").forEach(e => e.onclick = () => pick(Number(e.dataset.didstep)));
    pick(picked);
  }

  const firstPick = () => {                             // a running pass opens on its running step, else the first step with rows
    const now = steps().findIndex(step => step.state === "working");
    return now >= 0 ? now : Math.max(0, steps().findIndex(step => rowsOf(step).length));
  };
  const header = () => { $("didSub").innerHTML = sub(); };

  // given: {key "api#92", running (the pass has not ended), done (the pass's {steps, did, title, startedAt, endedAt,
  // head}), result: the card's {tone, words} or null}; kept: the PR's runs when the caller has them (the tour's), else read
  function open(info, kept) {
    if (!shown()) back = deps.remember();
    live = given = info; runs = []; at = "now"; opened += 1;
    picked = firstPick();
    $("didPanel").classList.add("open"); deps.syncLayers();
    header(); draw();
    $("didTitle").focus();
    if (kept) listed(kept); else load(info, opened).catch(() => {});
  }
  async function load(info, mine, stay = false) {      // the PR's runs; the panel may have closed or opened another by then
    const [repo, pr] = info.key.split("#"), answer = await api.get("/api/runs", {repo, pr});
    if (mine === opened && shown()) listed(answer.runs || [], stay);
  }
  // the pick shows once the PR has a run, or a pass runs now. stay: the pass shown ended, so the window keeps what it
  // shows (the run it was, else the one picked) instead of choosing again
  function listed(kept, stay = false) {
    runs = kept;
    const own = live.done.endedAt, held = r => runs.find(run => run.at === r);
    const target = live.running ? "now" : stay ? (held(at) || held(own) || runs[0] || {}).at
      : (runs.find(run => run.findings > 0) || runs[0] || {}).at;
    at = target || "now"; header();
    if (target && target !== "now" && given.done.endedAt !== target) void choose(target);   // not the run shown already
  }
  const syncPick = () => {                              // the box, its amber and the phone's select show `at`
    const box = $("didRun"), phone = $("didRunPhone");
    if (box) { if (box.value !== at) dropdown.set(box, at); box.classList.toggle("amber", amber()); }
    if (phone) phone.value = at;
  };
  async function choose(value) {                        // a run of the box: the whole window shows it
    const mine = opened, pick = chosen += 1;
    let next = live;
    if (value !== "now") {
      const [repo, pr] = live.key.split("#");
      const run = await api.get("/api/runs", {repo, pr, at: value}).then(answer => answer.run, () => null);
      if (mine !== opened || pick !== chosen || !shown()) return;   // closed, or a later pick owns the window
      if (!run) { syncPick(); return; }                 // not there (trimmed): the box goes back to what is shown
      next = {key: live.key, running: false, result: {tone: run.tone, words: run.outcome},
        done: {steps: run.steps, did: run.did, title: run.title, startedAt: run.startedAt, endedAt: run.endedAt, head: run.head}};
    }
    given = next; at = value;
    syncPick(); picked = firstPick(); draw();
  }
  // the open panel's own pass drawn again with new rows (a stream update, or the pass ending); the picked step kept.
  // While an earlier run is picked nothing is drawn; a pass that ended brings its run into the list, and the window
  // stays on the run it shows
  function refresh(info) {
    if (!shown() || !live || live.key !== info.key || live === info) return;
    const ended = live.running && !info.running;
    live = info;
    if (ended && at === "now") { given = info; picked = Math.min(picked, steps().length - 1); draw(); }
    if (ended) { load(info, opened, true).catch(() => {}); return; }
    if (at !== "now") return;
    const rows = $("didRows").scrollTop;
    given = info; picked = Math.min(picked, steps().length - 1);
    draw(); $("didRows").scrollTop = rows;
  }
  // the tour's demo (ui/tourpanel/): a running pass and three runs, none read from the server
  function sample() {
    const step = (name, state, actions) => ({name, what: "does its part", state, why: null, actions});
    const names = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"], now = Date.now();
    const ago = minutes => new Date(now - minutes * 60000).toISOString().replace(/\.\d+Z$/, "Z");
    open({key: "api#7", running: true, result: null, done: {steps: names.map((n, i) => step(n, i < 2 ? "done" : i === 2 ? "working" : "waiting", i < 3 ? 2 : null)),
      did: [["Code", "read `values.yaml`", "to see the new defaults", 2, "read"]]}},
      [{at: ago(30), head: "9c5502d", outcome: "2 findings", tone: "amber", findings: 2, kind: "full"},
       {at: ago(90), head: "41ac0e2", outcome: "nothing new", tone: "green", findings: 0, kind: "full"},
       {at: ago(150), head: "7971fdb", outcome: "1 finding", tone: "amber", findings: 1, kind: "full"}]);
  }
  function close() {
    if (!shown()) return false;
    $("didPanel").classList.remove("open"); deps.syncLayers();
    deps.giveBack(back); back = null; given = live = null; opened += 1;
    return true;
  }

  // page: the page's {remember, giveBack, syncLayers, top (its top layer)}
  function mount(page) {
    deps = page;
    const frame = document.createElement("div");
    frame.className = "modal"; frame.id = "didPanel";
    frame.innerHTML = `<div class="sheet didsheet" role="dialog" aria-modal="true" aria-labelledby="didTitle">
      <div class="didtop"><div><h2 id="didTitle" tabindex="-1">What the review did</h2><div class="didsub" id="didSub"></div></div>
        <button class="linkbtn" id="didClose">Close</button></div>
      <div class="didsum" id="didSum"></div>
      <div class="didpanes"><div class="didsteps" id="didSteps" role="listbox" aria-label="The review's steps"></div>
        <div class="didrows" id="didRows" tabindex="0" aria-label="What the picked step did"></div></div></div>`;
    document.body.appendChild(frame);
    frame.addEventListener("click", e => { if (e.target === frame) close(); });
    document.addEventListener("keydown", e => {         // on top: Escape closes it, ↑ ↓ pick a step; before the page's keys
      if (e.defaultPrevented || deps.top() !== frame) return;
      const by = {ArrowUp: -1, ArrowDown: 1}[e.key];
      if (e.key === "Escape") close(); else if (by) pick(picked + by); else return;
      e.preventDefault(); e.stopImmediatePropagation();
    });
    $("didClose").onclick = close;
    $("didSub").addEventListener("change", async e => {  // a pick: its run shown, the focus back on the title so ↑ ↓ pick steps
      if (!e.target.matches("#didRun, #didRunPhone")) return;
      await choose(e.target.value);
      if (shown()) $("didTitle").focus();
    });
  }
  return {mount, open, refresh, close, shown, layer, sample};
})();
