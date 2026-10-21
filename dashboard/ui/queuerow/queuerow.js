// ---------- a row of the Review queue: its mark (place, spinner, pause), the PR, why, and its own buttons ----------
// A running row has Pause; a paused one (bin/pausepass.py) "paused at 19:12 · goes on next, in its own session", with
// Resume and Stop; a queued one the drag handle and Move up / down. A card and the panel's row of a paused review say
// the same (Go first: Resume). The words follow the card's. planWait(): a queued pass's words while Claude's plan limit
// holds every start (bin/planlimit.py), the card's too: "waits: your plan's limit · goes on about 03:00"; or a Usage tab
// limit holds it (bin/reviews/usagehold.py): "Waits: week budget · Tue 23:30". planWait() says either; limited(q) says whether one does.
const queueRow = (() => {
  const PAUSE = '<svg class="pausemark" viewBox="0 0 10 12" aria-hidden="true"><rect width="3.5" height="12" rx="1"/>'
    + '<rect x="6.5" width="3.5" height="12" rx="1"/></svg>';   // two bars, a clear gap: a little smaller than the spinner
  const held = b => !!(b && (b.paused || b.pausing));
  const short = b => Object.keys(SHORT_PASSES).some(k => b[k]);   // a short pass: never paused
  const pausedWhy = b => b.pausing ? "pausing once its start or end step ends"
    : `paused at ${when(b.paused)} · goes on ${b.resume ? "first" : "next"}, in its own session`;
  const cardWord = b => b.pausing ? "Pausing after its step" : `Paused · goes on ${b.resume ? "first" : "next"}`;
  const planWait = q => q && q.planUntil ? `waits: your plan's limit · goes on about ${when(q.planUntil)}` : "";
  const usageWait = q => q && q.usageWait ? `Waits: ${q.usageWait.limit} · ${when(q.usageWait.until)}` : "";   // a Usage tab limit
  const holdWait = q => planWait(q) || usageWait(q);   // either holds every start of it: the card says which and when
  const WINDOW = {open: "waits: you have the review's window open", owes: "waits: the review owes your session an answer",
    asked: "waits: your session wrote to the review's window"};
  const limited = q => !!(q && (q.planUntil || q.usageWait));
  function why(pr, running) {                    // in the words the card uses
    const parts = [];
    if (running && held(pr.background)) parts.push(pausedWhy(pr.background));
    else if (running) {
      const b = pr.background, lock = pr.lock || b.progress || {};
      parts.push((SHORT_PASSES[Object.keys(SHORT_PASSES).find(k => b[k])] || {running: "Reviewing now"}).running);   // a private review's steps: from its self-start on
      if (lock.step || !b.begun) parts.push(lock.step ? `step ${lock.step} of ${lock.of}` : "starting");
      if (b.startedAt) parts.push(`since ${when(b.startedAt)}`);
    } else {
      const q = pr.queued;
      const kind = SHORT_PASSES[Object.keys(SHORT_PASSES).find(k => q[k])]; if (kind) parts.push(kind.queued);
      if (q.windowOpen) parts.push(WINDOW[q.windowOpen] || "waits for the review's window to close");
      if (q.folderBusy) parts.push(`after ${q.folderBusy.replace("#", " #")}: one at a time in its own folder`);
      if (limited(q)) parts.push(holdWait(q));
      else if (q.quietUntil) parts.push(q.pushes ? `waits until you stop pushing, until ${when(q.quietUntil)}` : `waits for its author until ${when(q.quietUntil)}`);
      else if (!q.place && !q.asked && (q.why === "hours" || !hoursOn())) parts.push(`starts at ${hoursStart()}`);
      if (!q.placed && (q.front || q.asked)) parts.push(q.front ? "you sent it to the front" : "Review now");   // placed: your order since
      if (q.retried && !q.front) parts.push("once more (stopped at its time limit)");
      if (q.waitingSince) parts.push(`waited ${span(secondsSince(q.waitingSince))}, goes first`);
      if (!parts.length) parts.push(pr.mine ? "new push" : fileNames(pr.reason || "new push"));
    }
    if (pr.mine || (pr.queued || {}).private) parts.push("private");
    return parts.join(" · ");
  }
  const resume = (pr, cls, label) => `<button class="${cls}" data-bg="${esc(`${pr.repo}#${pr.number}`)}" data-bg-act="review-resume"`
    + `${pr.mine ? " data-mine" : ""} title="It goes on first, in its own session: at once with a free worker, else it asks how">${label}</button>`;
  function acts(pr, cls = "linkbtn") {                  // a running row's Pause; a paused one's Resume and Stop
    const b = pr.background || {}, k = esc(`${pr.repo}#${pr.number}`), mine = pr.mine ? " data-mine" : "";
    if (b.phase !== "reviewing" || b.pausing || b.asking || short(b)) return "";   // asking: Esc would answer its question
    if (!b.paused) return `<button class="${cls}" data-bg="${k}" data-bg-act="review-pause"${mine} title="Pause it: Esc in its session, `
      + `which keeps its work; its worker takes the next PR, and it goes on next${pr.mine ? "" : ". Its lock stays on GitHub"}">Pause</button>`;
    return resume(pr, cls, "Resume")
      + `<button class="${cls} stop" data-bg="${k}" data-bg-act="review-stop"${mine} title="End this review now: its session closes${pr.mine ? "" : ", its claim and its lock come off"}">Stop</button>`;
  }
  function row(entry, i, ends = {}) {   // entry: lineEntries()'s {pr, running, n, next}
    const {pr, running, n} = entry;   // one row: its place (or the spinner, or the pause), the PR, why
    const k = `${pr.repo}#${pr.number}`, group = queueGroup(pr), move = !running && !pr.stub && !pr.shortRow;   // a short pass: not in your order
    const b = pr.background || {}, own = running ? acts(pr) : "";
    return `<${pr.stub ? "div" : "a"} class="item${running ? held(b) ? " paused" : " now" : ""}"${pr.stub ? "" : ` href="#${lineHash(pr)}" data-line="${i}" title="Its card"`}`
      + (move ? ` data-qkey="${esc(k)}" data-qgroup="${group}" draggable="false"` : "") + ">"
      + (move ? GRIP : "")
      + `<span class="pos">${running ? b.paused ? PAUSE : ICON.spinner : n}</span><div><div class="what">${esc(pr.repo)} #${pr.number}`
      + (pr.lines != null ? `<span class="lines"> · ${pr.lines} lines</span>` : "")
      + `</div><div class="when lwhy">${esc(why(pr, running))}</div>${queueFold.html(entry)}${running || pr.stub ? "" : heldPass.buttons(pr.queued, pr)}</div>`
      + (move ? `<span class="lmove">${moveButtons(k, ends[group] || [])}</span>` : "")
      + (own ? `<span class="lpause">${own}</span>` : "") + `</${pr.stub ? "div" : "a"}>`;
  }
  const panelMark = (b, step) => b.paused ? {html: PAUSE + "paused", colour: "amber"}   // the panel's row, at its right
    : {html: ICON.spinner + esc(b.pausing ? "pausing" : step), colour: "blue"};
  const cardGo = pr => (pr.background || {}).paused ? resume(pr, "linkbtn revnow", "Go first") : "";   // a paused card's
  const mineState = (b, n) => ({kind: "reviewing", word: `${PAUSE}${cardWord(b)}`, colour: "amber", rank: 2, needs: false,
    when: `${n} · ${pausedWhy(b)}`});              // a My PRs card of a paused private review
  return {held, acts, row, panelMark, cardGo, cardWord, mineState, planWait: holdWait, limited};
})();
