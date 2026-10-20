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
  const shown = () => !!$("didPanel") && $("didPanel").classList.contains("open");
  const layer = () => shown() ? $("didPanel") : null;
  const steps = () => given.done.steps;
  const rowsOf = step => (given.done.did || []).filter(row => row[0] === step.name);

  const title = () => given.running ? "What the review is doing" : "What the review did";

  function sub() {                                      // "api #92 review of 9c5502d · yesterday 20:10 · 6 min"
    const done = given.done, took = cardSteps.numbers(done).took;
    const rest = [done.head ? `review of ${done.head}` : "", done.endedAt ? when(done.endedAt) : "", took === null ? "" : span(took)].filter(Boolean);
    return `<b>${esc(given.key.replace("#", " #"))}</b> ${esc(rest.join(" · "))}`;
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

  function draw() {                                     // the header, summary and step list of `given`; the picked step's rows
    $("didTitle").textContent = title();
    $("didSub").innerHTML = sub(); $("didSum").innerHTML = summary();
    $("didSteps").innerHTML = steps().map(entry).join("");
    $("didSteps").querySelectorAll("[data-didstep]").forEach(e => e.onclick = () => pick(Number(e.dataset.didstep)));
    pick(picked);
  }

  // given: {key "api#92", running (the pass has not ended), done (the pass's {steps, did, title, startedAt, endedAt,
  // head}), result: the card's {tone, words} or null}
  function open(info) {
    if (!shown()) back = deps.remember();
    given = info;
    const now = steps().findIndex(step => step.state === "working");   // a running pass opens on its running step
    picked = now >= 0 ? now : Math.max(0, steps().findIndex(step => rowsOf(step).length));
    $("didPanel").classList.add("open"); deps.syncLayers();
    draw();
    $("didTitle").focus();
  }
  // the open panel's own pass drawn again with new rows (a stream update, or the pass ending); the picked step kept
  function refresh(info) {
    if (!shown() || !given || given.key !== info.key || given === info) return;
    const rows = $("didRows").scrollTop;
    given = info; picked = Math.min(picked, steps().length - 1);
    draw(); $("didRows").scrollTop = rows;
  }
  function close() {
    if (!shown()) return false;
    $("didPanel").classList.remove("open"); deps.syncLayers();
    deps.giveBack(back); back = null; given = null;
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
  }
  return {mount, open, refresh, close, shown, layer};
})();
