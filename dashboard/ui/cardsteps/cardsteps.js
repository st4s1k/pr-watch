// ---------- A reviewing card's steps, live, as the lock on GitHub says them (bin/passcard.py) ----------
// Under "Reviewing · 3/6 Code": the six steps, each with its mark, name, what it does (a skipped one: why) and its state
// with its action count; under them the fold "What the review did · N actions" (step, what, why, ×). Once the pass
// ended, the same folded to one line, "Reviewed · 4 steps done, 2 skipped"; on a My PRs card, "4 steps done, 2
// skipped" with the review's facts after it (line()). Its bar's segments too (Reviewing now's). Others' PRs and your
// private reviews alike. The page's esc and ICON.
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

  const row = s => `<div class="cstep cs-${esc(s.state)}"><span class="csmark">${s.state === "working" ? ICON.spinner : MARK[s.state] || ""}</span>`
    + `<span class="csname">${esc(s.name)}</span><span class="cswhat">${esc(s.state === "skipped" && s.why ? s.why : s.what)}</span>`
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
  function finished(key, done) {                        // done: {steps, title, did} of the PR's last pass here, or none
    return ran(done) ? fold(`${key} reviewed`, `Reviewed<span class="csrest"> · ${esc(done.title)}</span>`, list(key, done.steps, done.did)) : "";
  }

  // a My PRs card's Review part ends with it (ui/mineparts/): "› 6 steps done · at 4f1c2a0 · Opus · questions until
  // 14:41"; facts: HTML after the title, notes: HTML inside, above the steps; "" with no finished pass here
  function line(key, done, facts = "", notes = "") {
    return ran(done) ? fold(`${key} reviewed`, `<span>${esc(done.title)}${facts ? `<span class="csrest"> · ${facts}</span>` : ""}</span>`,
      (notes ? `<div class="csnotes">${notes}</div>` : "") + list(key, done.steps, done.did)) : "";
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

  function bind(root) {                                 // a read draws the cards again: a fold stays as you left it
    root.querySelectorAll("details[data-csfold]").forEach(d => d.ontoggle = () =>
      d.open ? shown.add(d.dataset.csfold) : shown.delete(d.dataset.csfold));
  }

  return {parts, segments, running, finished, line, follow, bind};
})();
