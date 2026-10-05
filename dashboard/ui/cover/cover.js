// ---------- the cover: why the cards are grey, from the page's state and clock (drawn by renderCover) ----------
const cover = (() => {
  // page: {now, shownAt (ms), stale (s)}. "checking": old cards, but a read runs or the page showed under 30 s ago
  // (sharp, the chip says Checking…); "old": neither ("data from"); "stuck": no read for `stale` s while it shows
  function freshness(state, page) {
    const read = Date.parse(state.fetchedAt), limit = page.stale * 1000;  // no read yet (NaN): current
    if (!(page.now - read > limit)) return "current";
    if (page.now - Math.max(read, page.shownAt) > limit) return "stuck";
    return state.reading || page.now - page.shownAt < 30000 ? "checking" : "old";
  }

  // {line, sub, spin, retry, log}, or null: no cover. page: freshness's and {down, downSince, lastOk, inApp, when, ago}
  function facts(state, page) {
    const {when, ago} = page;
    if (page.down) {  // the page lost its server: an update restarts it in seconds
      return page.now - page.downSince < 30000
        ? {line: "The dashboard is restarting…", sub: "page not updated since " + when(page.lastOk), spin: true}
        : {line: "The dashboard stopped", sub: "Open the app again: this page reconnects by itself.", log: page.inApp};
    }
    const busy = (state.update || {}).installing;  // the app is swapped, then it restarts by itself
    if (busy && busy.app) return {line: `Updating to ${busy.version}`, sub: "the app restarts by itself to finish", spin: true};
    if (state.loading) return null;  // no cards yet: the empty band says it (renderPrs)
    const repos = state.repos || [], g = state.github;
    const failed = !!state.error || (repos.length > 0 && repos.every(r => r.error));  // every card greyed "as of"
    if (!failed && freshness(state, page) !== "stuck") return null;
    const last = failed && g ? g.asOf : state.fetchedAt;  // the last read that brought cards
    const lastRead = last ? `last read ${when(last)} (${ago(last)})` : "no cards read yet";
    if (!failed) return {line: "Waiting for GitHub", sub: lastRead, retry: true};
    const hosts = (g && g.hosts || []).join(", ") || "GitHub", kind = g ? g.kind : "error";
    const line = kind === "offline" ? `Can't reach ${hosts} · VPN or network?` : kind === "auth" ? `gh is not logged in for ${hosts}`
      : kind === "down" ? `${hosts} is down` : kind === "rate" ? `GitHub's rate limit used up · goes on once it resets`
      : kind === "repo" ? "Repo not found or no access" : "Reading GitHub failed";
    if (state.reading) return {line, sub: "trying again now · " + lastRead, spin: true};
    const next = state.readAt ? Math.round((Date.parse(state.readAt) + (state.readEvery || 20) * 1000 - page.now) / 1000) : 0;
    return {line, sub: (next > 0 ? `trying again in ${next} s` : "trying again in a moment") + " · " + lastRead, retry: true};
  }

  return {freshness, facts};
})();
