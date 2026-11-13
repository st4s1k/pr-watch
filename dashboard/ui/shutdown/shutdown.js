// ---------- Shut down, said the same way everywhere: the status line's words and the question's rows ----------
// Shut down stops the checks, the start of new reviews, updates, auto-rebase and notifications (critical ones too:
// nothing checks); a review let finish goes on, queued ones start on Power on; the dashboard, Logs, Errors and Settings
// keep working. running: the keys ("api#212") of the reviews that run; queued: how many wait.
const shutDownWords = (() => {
  const STOPS = ["checks", "reviews", "updates", "auto-rebase", "notifications"], KEEPS = ["dashboard", "logs", "errors", "settings"];
  const prName = key => key.replace("#", " #");

  // from the page's status and its PRs: the reviews that run (let finish once shut down) and how many PRs wait in the
  // queue, theirs and yours
  function facts(status, prs) {
    const running = (status.background || {}).running || [], key = p => `${p.repo}#${p.number}`;
    return {running, queued: prs.concat(status.myPrs || []).filter(p => p.queued && !running.includes(key(p))).length};
  }

  // after "Shut down since 00:54": what is stopped, then a review let finish and the queue, only when there are any
  const status = (running, queued) => ["no checks", "no reviews", "no updates", ...running.map(key => prName(key) + " finishing"),
    ...queued ? [`${queued} queued`] : []].join(" · ");

  // the question's rows, labels in one column and values in the other. choose: the dashboard's finish / stop radios
  // (finish checked) after the running PRs; the panel has its own rows for that choice
  function rows({running, queued, choose}) {
    const row = (label, value) => `<dt>${label}</dt><dd>${value}</dd>`;
    const pick = (value, on) => `<label><input type="radio" name="dlgReview" value="${value}"${on ? " checked" : ""}><span>${value}</span></label>`;
    return `<dl class="offrows">${row("Stops", STOPS.join(" · "))}${row("Keeps", KEEPS.join(" · "))}`
      + (queued ? row("Queued", `${queued}, start on Power on`) : "")
      + (running.length ? row("Running", `<span>${esc(running.map(prName).join(", "))}</span>`
        + (choose ? `<span class="offpick">${pick("finish", true)}${pick("stop", false)}</span>` : "")) : "")
      + `</dl><p class="offafter">Stays off after a restart.</p>`;
  }

  const draw = (el, props) => { el.innerHTML = rows(props); };
  return Object.assign(part("shutdown", {kind: "other", note: "Shut down, said the same way everywhere.", draw, frame: "panel offrows-frame", states: {
    "nothing runs": {running: [], queued: 0, choose: true},
    "a review runs, 3 queued": {running: ["api#212"], queued: 3, choose: true},
    "the panel: two run": {running: ["api#212", "web#80"], queued: 0, choose: false},
  }}), {facts, status, rows});
})();
