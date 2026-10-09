// ---------- A reviewing card's steps, live, as the lock on GitHub says them (bin/passcard.py) ----------
// Under "Reviewing · 3/6 Code": the six steps, each with its mark, name, what it does (a skipped one: why) and its state
// with its action count; under them the fold "What the review did · N actions" (step, what, why, ×). Once the pass
// ended, one line, "✓ Reviewed in 6 min · 6 steps · 61 actions" (a skipped step: "4 steps done, 2 skipped"); on a My
// PRs card with the review's facts after it (line()). Its "What it did" opens the steps and every row in a panel
// (ui/didpanel/, given to bind()). Its bar's segments too (Reviewing now's). Others' PRs and your private reviews
// alike. The page's esc, span and ICON.
const cardSteps = (() => {
  const shown = new Set();                              // "api#7 did": a fold you opened stays open through a redraw
  const MARK = {done: "✓", waiting: "·", skipped: "–"};      // working: the page's spinner (ICON), read when drawn
  const SEGMENT = {done: "done", working: "now", skipped: "skip"};
  const actions = n => `${n} action${n === 1 ? "" : "s"}`;
  const code = text => esc(text).replace(/`([^`]+)`/g, "<code>$1</code>");   // "read `src/app.py`", as on GitHub
  const words = s => s.actions != null && (s.state === "done" || s.state === "working") ? `${s.state} · ${actions(s.actions)}` : s.state;

  function parts(lock) {                                // each step's part: done, now, skip or "" (waiting); the stages' Review part too
    const steps = lock.steps || [], at = i => lock.step ? (i + 1 < lock.step ? "done" : i + 1 === lock.step ? "now" : "") : "";
    return Array.from({length: steps.length || lock.of || 6}, (_, i) => steps[i] ? SEGMENT[steps[i].state] || "" : at(i));
  }

  // a bar's segments, one per part: done green, the current one blue, skipped grey, waiting empty (ui/reviewrail/)
  const segments = list => list.map(kind => `<i class="${kind}"></i>`).join("");

  const says = s => s.state === "skipped" && s.why ? s.why : s.what || "";   // what a step does; a skipped one: why
  const mark = state => MARK[state] || "";
  const row = s => `<div class="cstep cs-${esc(s.state)}"><span class="csmark">${s.state === "working" ? ICON.spinner : mark(s.state)}</span>`
    + `<span class="csname">${esc(s.name)}</span><span class="cswhat">${esc(says(s))}</span>`
    + `<span class="csstate">${esc(words(s))}</span></div>`;

  function fold(key, summary, inner) {
    return `<details class="csfold" data-csfold="${esc(key)}"${shown.has(key) ? " open" : ""}><summary>${summary}</summary>${inner}</details>`;
  }

  function did(key, rows) {                             // the lock's "What the review did", one table
    if (!(rows || []).length) return "";
    const total = rows.reduce((n, r) => n + r[3], 0);
    return fold(`${key} did`, `What the review did · ${actions(total)}`, '<table class="csdid"><thead><tr><th>Step</th>'
      + "<th>What it did</th><th>Why</th><th>×</th></tr></thead><tbody>" + rows.map(([step, what, why, n]) =>
        `<tr><td>${esc(step)}</td><td>${code(what)}</td><td>${esc(why)}</td><td>${n}</td></tr>`).join("") + "</tbody></table>");
  }

  const list = (key, steps, rows) => `<div class="csteps">${steps.map(row).join("")}${did(key, rows)}</div>`;

  function running(key, lock) {                         // "" for a lock read from GitHub: a pass run by hand elsewhere
    const steps = (lock || {}).steps || [];
    return steps.length ? list(key, steps, lock.did) : "";
  }

  const ran = done => !!done && (done.steps || []).length > 0;
  const opens = {};                                     // "api#7": what its What it did opens, from its last draw

  // a finished pass's numbers: took (seconds, null when its start or end is not known), actions, done and skipped
  function numbers(done) {
    const took = Date.parse(done.endedAt) - Date.parse(done.startedAt), steps = done.steps || [];
    return {took: took >= 0 ? Math.round(took / 1000) : null, actions: steps.reduce((n, s) => n + (s.actions || 0), 0),
      done: steps.filter(s => s.state === "done").length, skipped: steps.filter(s => s.state === "skipped").length};
  }

  // "✓ Reviewed in 6 min · 6 steps · 61 actions", facts (HTML) after it, What it did at its right; result: the card's
  // {tone, words} for the panel's summary ("1 finding" amber), or null
  function oneLine(key, done, facts = "", result = null) {
    const f = numbers(done);
    opens[key] = {key, done, result};
    const words = [`Reviewed${f.took === null ? "" : " in " + span(f.took)}`, f.skipped ? done.title : `${done.steps.length} steps`,
      f.actions ? actions(f.actions) : ""].filter(Boolean).join(" · ");
    return `<div class="csdone"><span class="csok">✓</span><span class="csline">${esc(words)}${facts ? `<span class="csrest"> · ${facts}</span>` : ""}</span>`
      + `<button class="linkbtn" data-csdid="${esc(key)}" title="Every step and what it did, in a panel">What it did</button></div>`;
  }

  // done: {steps, title, did, startedAt, endedAt, head} of the PR's last pass here, or none: "" with none
  const finished = (key, done, result = null) => ran(done) ? oneLine(key, done, "", result) : "";

  // a My PRs card's Review part ends with it (ui/mineparts/): "✓ Reviewed in 6 min · 6 steps · at 4f1c2a0 · Opus ·
  // questions until 14:41"; facts: HTML after its words, notes: HTML on a line above it; "" with no finished pass here
  function line(key, done, facts = "", notes = "", result = null) {
    return ran(done) ? (notes ? `<div class="csnotes">${notes}</div>` : "") + oneLine(key, done, facts, result) : "";
  }

  function follow(prs, cards) {                         // the stream's reviewing cards ({lock}) onto My PRs' running
    let moved = false;                                  // ones (their background.progress): true when one moved
    const facts = lock => JSON.stringify(Object.assign({}, lock, {age: 0, state: ""}));   // its age ticks by itself
    for (const pr of prs) {
      const card = cards[`${pr.repo}#${pr.number}`], b = pr.background;
      if (!card || !b || b.phase !== "reviewing" || facts(card.lock) === facts(b.progress)) continue;
      b.progress = card.lock; moved = true;
    }
    return moved;
  }

  // a read draws the cards again: a fold stays as you left it; open(given): What it did's panel (ui/didpanel/), given
  // {key, done, result} of the card's last draw
  function bind(root, open) {
    root.querySelectorAll("details[data-csfold]").forEach(d => d.ontoggle = () =>
      d.open ? shown.add(d.dataset.csfold) : shown.delete(d.dataset.csfold));
    root.querySelectorAll("[data-csdid]").forEach(b => b.onclick = () => opens[b.dataset.csdid] && open(opens[b.dataset.csdid]));
  }

  return {parts, segments, running, finished, line, numbers, says, mark, actions, code, follow, bind};
})();
