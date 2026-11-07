// ---------- A reviewing card's steps, live, as the lock says them (bin/reviews/passcard.py) ----------
// Under the review's bar: the six steps, each with its mark, name, what it does (a skipped one: why) and its state (a
// done one with its action count, the running one "working"); "What it did" opens them in the panel (ui/didpanel/) as
// for a finished pass and keeps it current: in the card's control row (didRunning()), or under a My PRs card's steps. Once the pass ended, one line, "✓ Reviewed in 6 min · 6 steps · 61 actions" (a skipped step: "4 steps done, 2 skipped"); on a My
// PRs card with the review's facts after it (line()); on an opened card of others' PRs the review line (ui/reviewline/)
// takes its numbers (brief()) and its link (didLink()). Your private reviews alike. The page's
// esc, span and ICON.
const cardSteps = (() => {
  const MARK = {done: "✓", waiting: "·", skipped: "–"};      // working: the page's spinner (ICON), read when drawn
  const PART = {done: "done", working: "now", skipped: "skip"};
  const actions = n => `${n} action${n === 1 ? "" : "s"}`;
  const code = text => esc(text).replace(/`([^`]+)`/g, "<code>$1</code>");   // "read `src/app.py`", as on GitHub
  const words = s => s.actions != null && s.state === "done" ? `${s.state} · ${actions(s.actions)}` : s.state;   // working: no count

  function parts(lock) {                                // each step's part: done, now, skip or "" (waiting); the bar's sections (ui/reviewrail/) count them
    const steps = lock.steps || [], at = i => lock.step ? (i + 1 < lock.step ? "done" : i + 1 === lock.step ? "now" : "") : "";
    return Array.from({length: steps.length || lock.of || 6}, (_, i) => steps[i] ? PART[steps[i].state] || "" : at(i));
  }

  const says = s => s.state === "skipped" && s.why ? s.why : s.what || "";   // what a step does; a skipped one: why
  const mark = state => MARK[state] || "";
  const row = s => `<div class="cstep cs-${esc(s.state)}"><span class="csmark">${s.state === "working" ? ICON.spinner : mark(s.state)}</span>`
    + `<span class="csname">${esc(s.name)}</span><span class="cswhat">${esc(says(s))}</span>`
    + `<span class="csstate">${esc(words(s))}</span></div>`;

  const BOOK = "pr-watch bookkeeping";                  // bin/reviews/actions.py's words for the app's own rows
  const opens = {};                                     // "api#7": what its What it did opens, from its last draw

  // the running lock's rows [step, what, why, ×] for the panel: the app's bookkeeping marked, as a finished pass's are
  const panelRows = rows => (rows || []).map(row => row.length > 4 ? row : [...row, row[1].startsWith(BOOK) ? "bookkeeping" : ""]);

  const askDid = (key, title, label = "What it did") => `<button class="linkbtn" data-csdid="${esc(key)}" title="${esc(title)}">${label}</button>`;

  // the running pass's What it did: the panel's own link, where the card puts it (its control row)
  const didRunning = key => askDid(key, "Every step and what it did so far, in a panel");

  // link: What it did under the steps (a My PRs card); false: the card's control row has it (didRunning())
  function running(key, lock, link = true) {            // "" for a lock read from GitHub: a pass run by hand elsewhere
    const steps = (lock || {}).steps || [];
    if (!steps.length) return "";
    opens[key] = {key, running: true, result: null, done: {steps, did: panelRows(lock.did), title: ""}};
    return `<div class="csteps">${steps.map(row).join("")}${link ? `<div class="csmore">${didRunning(key)}</div>` : ""}</div>`;
  }

  const ran = done => !!done && (done.steps || []).length > 0;

  // a finished pass's numbers: took (seconds, null when its start or end is not known), actions, done and skipped
  function numbers(done) {
    const took = Date.parse(done.endedAt) - Date.parse(done.startedAt), steps = done.steps || [];
    return {took: took >= 0 ? Math.round(took / 1000) : null, actions: steps.reduce((n, s) => n + (s.actions || 0), 0),
      done: steps.filter(s => s.state === "done").length, skipped: steps.filter(s => s.state === "skipped").length};
  }

  // "✓ Reviewed in 6 min · 6 steps · 61 actions", facts (HTML) after it, What it did at its right; result: the card's
  // {tone, words} for the panel's summary ("1 finding" amber), or null; link false: without What it did (the card has it elsewhere)
  function oneLine(key, done, facts = "", result = null, link = true) {
    const f = numbers(done);
    opens[key] = {key, running: false, done, result};
    const words = [`Reviewed${f.took === null ? "" : " in " + span(f.took)}`, f.skipped ? done.title : `${done.steps.length} steps`,
      f.actions ? actions(f.actions) : ""].filter(Boolean).join(" · ");
    return `<div class="csdone"><span class="csok">✓</span><span class="csline">${esc(words)}${facts ? `<span class="csrest"> · ${facts}</span>` : ""}</span>`
      + `${link ? askDid(key, "Every step and what it did, in a panel") : ""}</div>`;
  }

  // "3 min, 4 steps, 26 actions" of a finished pass, for the review line of an opened card of others' PRs
  // (ui/reviewline/); steps done, the skipped ones not counted
  function brief(done) {
    if (!ran(done)) return "";
    const f = numbers(done);
    return [f.took === null ? "" : span(f.took), f.done ? `${f.done} step${f.done === 1 ? "" : "s"}` : "", f.actions ? actions(f.actions) : ""].filter(Boolean).join(", ");
  }

  // "What it did ›" for that review line's row of links: opens the same panel as oneLine's; "" with no finished pass here
  function didLink(key, done, result = null) {
    if (!ran(done)) return "";
    opens[key] = {key, running: false, done, result};
    return askDid(key, "Every step and what it did, in a panel", "What it did ›");
  }

  // done: {steps, title, did, startedAt, endedAt, head} of the PR's last pass here, or none: "" with none
  const finished = (key, done, result = null) => ran(done) ? oneLine(key, done, "", result) : "";

  // a My PRs card's Review part ends with it (ui/mineparts/): "✓ Reviewed in 6 min · 6 steps · at 4f1c2a0 · Opus ·
  // questions until 14:41"; facts: HTML after its words, notes: HTML on a line above it; "" with no finished pass here
  function line(key, done, facts = "", notes = "", result = null, link = true) {
    return ran(done) ? (notes ? `<div class="csnotes">${notes}</div>` : "") + oneLine(key, done, facts, result, link) : "";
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

  // a read draws the cards again; open(given): What it did's panel (ui/didpanel/), given {key, running, done, result} of
  // the card's last draw; refresh(given): the open panel's same pass, drawn again with the new rows
  function bind(root, open, refresh) {
    root.querySelectorAll("[data-csdid]").forEach(b => {
      const given = opens[b.dataset.csdid];
      b.onclick = () => given && open(given);
      if (given) refresh(given);
    });
  }

  return {parts, running, didRunning, finished, line, brief, didLink, numbers, says, mark, actions, code, follow, bind};
})();
