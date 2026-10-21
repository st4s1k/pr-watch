// ---------- the cover: why the cards are grey, from the page's state and clock (drawn by renderCover) ----------
const cover = (() => {
  // The cards are what the watcher's check read: old only when it could read no repo (every card greyed "as of").
  // A check that runs never covers or greys them: the chip says Checking.
  function readFailed(state) {
    const repos = state.repos || [];
    return repos.length > 0 && repos.every(r => r.error);
  }

  // Retry pressed at `pressedAt`: {waiting} until an answer (the paused start's try or a check's end, stamps in
  // `answers`) comes, then {at: the answer's time}; after ANSWER_WAIT with none {at: the press}. null: not pressed.
  const ANSWER_WAIT = 30000;
  function pressedAnswer(pressedAt, now, answers) {
    if (!pressedAt) return null;
    const got = answers.map(a => a ? Date.parse(a) : 0).filter(t => t >= pressedAt - 1000).sort().pop();
    if (got) return {at: got};
    return now - pressedAt < ANSWER_WAIT ? {waiting: true} : {at: pressedAt};
  }

  // {line, sub, spin, retry, log}, or null: no cover. page: {now, down, downSince, lastOk, pressedAt, inApp, when, ago}
  function facts(state, page) {
    const {when, ago} = page;
    if (page.down) {  // the page lost its server: an update restarts it in seconds
      return page.now - page.downSince < 30000
        ? {line: "The dashboard is restarting…", sub: "page not updated since " + when(page.lastOk), spin: true}
        : {line: "The dashboard stopped", sub: "Open the app again: this page reconnects by itself.", log: page.inApp};
    }
    const busy = (state.update || {}).installing;  // the app is swapped, then it restarts by itself
    if (busy && busy.app) return {line: `Updating to ${busy.version}`, sub: "the app restarts by itself to finish", spin: true};
    if (state.loading || !readFailed(state)) return null;  // no cards yet: the empty band says it; a check that runs never covers
    const g = state.github || {}, w = state.watcher || {};
    const last = g.asOf ? `last read ${when(g.asOf)} (${ago(g.asOf)})` : "no cards read yet";
    const hosts = (g.hosts || []).join(", ") || "GitHub", kind = g.kind || "error";
    const line = kind === "offline" ? `Can't reach ${hosts} · VPN or network?` : kind === "auth" ? `gh is not logged in for ${hosts}`
      : kind === "down" ? `${hosts} is down` : kind === "rate" ? `GitHub's rate limit used up · goes on once it resets`
      : kind === "repo" ? "Repo not found or no access" : "The check could not read GitHub";
    if (w.checking) return {line, sub: "checking again now · " + last, spin: true};
    const pressed = pressedAnswer(page.pressedAt, page.now, [g.triedAt, w.lastEnd]);
    if (pressed) return Object.assign({line}, pressed.waiting ? {sub: "Checking…", spin: true}
      : {sub: "still can't reach it · " + when(pressed.at), retry: true});
    return {line, sub: (Number(w.interval) === 0 ? "press Check now" : "checked again at the next check") + " · " + last, retry: true};
  }

  return {readFailed, facts};
})();
