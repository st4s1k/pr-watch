// ---------- Telling: which Claude session pr-watch tells about a PR, and its name as the one place to switch ----------
// The PR's ticket's own session (bin/devtell.py), the same for every PR of it in the repo (bin/ticketsession.py). Its
// name is its own menu (the maintainer, 2026-10-10: "y" to the name being the dropdown): "Switch to:", all your running
// sessions, the ticket's first, then the repo's, then the rest, and Stop telling or Tell again last; its latest request
// in the name's hover. A switch sends the items stuck (ownerUi.stuckIds()) to the session picked at once. The card's
// sentence (ui/minemove/) puts the name in its words; this module gives the menu (picker()), the words about the
// session (how it got the PR, what came of its last message, the others on the ticket: facts(), also()) and the request
// a pick sends (tell()). Those words show in the session's owner group (ui/mineopen/), else under the sentence.
// Claimed when the session ran pr-watch-ctl.sh claim or you gave it on a card, and on it while its last message
// reached it; "picked by PR Watch" when PR Watch only proposes it. Others on the ticket get nothing (the maintainer, on
// round buttons that changed who got the findings with one click: "this is error prone"). The page's act and esc;
// ownerUi's candidates and stuckIds; ui/dropdown/'s props.
const tellingUi = (() => {
  const {html} = htmPreact;
  const STATUS = {held: t => `waiting for your approval in ${t.name}`, "not delivered": () => "not delivered",
    failed: t => `not sent: ${t.told.notice}`,         // what came of the last message
    "not reached": t => `${t.told.name || t.name} no longer runs`};
  const why = t => t.told && t.told.status === "not reached" && t.told.notice || "";   // its reason, in the hover
  const status = t => t.told && STATUS[t.told.status] ? STATUS[t.told.status](t) : "";
  const hover = one => one.asked ? `Last asked: "${one.asked}"` : "";
  const about = t => t.ticket || "this PR";
  const whose = t => t.ticket ? `every PR of ${t.ticket} in this repo` : "this PR";   // one per repo: bin/tiekey.py
  const CLAIMED = {session: (t, when) => `claimed #${t.number} at ${when(t.claimed.at)}`,
    card: (t, when) => `given #${t.number} at ${when(t.claimed.at)}`};
  const ours = t => !!(t.claimed && CLAIMED[t.claimed.by]);   // claimed by it, or given on a card
  const untold = t => !!(t && t.told) && /failed|not delivered|not reached/.test(t.told.status);   // its last message did not reach it (no session: no)
  const again = t => t.state === "stopped"           // or what its last message came to: Tell again sends it
    || ["telling", "started", "off"].includes(t.state) && untold(t);
  const onIt = t => ours(t) && !again(t) && !(t.told && t.told.status === "held");   // and its last message reached it
  const how = (t, when) => ours(t) ? CLAIMED[t.claimed.by](t, when) : "picked by PR Watch";
  const telling = t => t.state === "telling" || t.state === "started" && !!t.session;   // Stop telling stops it
  const names = list => list.length < 2 ? list[0] : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
  const others = t => (t.also || []).length && !["ended", "none"].includes(t.state)   // "API-7 is on this ticket too"
    ? `${names(t.also.map(one => one.name))} ${t.also.length === 1 ? "is" : "are"} on ${t.ticket ? "this ticket" : "this PR"} too` : "";
  function also(t) {                                    // the others' fold: {summary, text}, or null with none
    const said = others(t), n = said ? t.also.length : 0;
    return said ? {summary: `${n} other${n === 1 ? "" : "s"} on ${t.ticket ? "this ticket" : "this PR"} ${n === 1 ? "gets" : "get"} nothing`,
      text: `${said}: ${n === 1 ? "it is" : "they are"} told nothing about this PR.`} : null;
  }
  function facts(t, view, timed) {                      // how it got the PR, when it was told (unless said), why it did not get it
    return [["telling", "not mine", "no messaging"].includes(t.state) && t.name && how(t, view.when),
      !timed && t.told && !untold(t) && t.told.status !== "held" && `told ${view.when(t.told.at)}`, why(t)].filter(Boolean);
  }

  // a name as its menu (title: its hover); the phone: the words alone
  function picker(t, local, onTell) {
    return (words, title = "") => {
      if (!local) return words;
      const list = ownerUi.candidates(t), stop = telling(t) && !again(t);
      const picked = e => {
        const value = e.target.value;
        e.target.value = "";
        if (/^do:(stop|again|start)$/.test(value)) onTell(value.slice(3), t);
        else if (value) onTell("switch", list.find(one => one.session === value));
      };
      const moves = [...t.state === "ended" ? [{value: "do:start", label: "Start a new fix session", title: "PR Watch starts a session for this PR at its next check, in the PR's worktree with its staged work"}] : [],
        ...list.length ? [{value: "", label: "Switch to:", off: true}] : [],
        ...list.map(one => ({value: one.session, label: one.name, title: hover(one)})),
        ...list.length || t.state === "ended" ? [] : [{value: "", label: "No other Claude session of yours runs", off: true}],
        ...stop ? [{value: "do:stop", label: "Stop telling", title: "pr-watch tells this session nothing more about this PR, and says so to it"}] : [],
        ...again(t) ? [{value: "do:again", label: "Tell again", title: "pr-watch tells this session the open findings again, then each new message"}] : []];
      return html`<button type="button" class="ddbox plain tpick" value="" ...${dropdown.props(moves)}
        data-dd-menu="" data-tell-do="change" title=${title || undefined} aria-label=${`The session ${whose(t)} tells: ${
        t.name || "nobody yet"}`} onChange=${picked}>${words}</button>`;   // a menu: ui/dropdown/
    };
  }

  const note = pr => {                                  // how a session claims the PR, while nobody has
    const t = (pr.thread || {}).tell;
    return t && t.state === "none" && t.waits ? `<span class="waitnote">A session claims a PR with one command: <code>pr-watch-ctl.sh claim ${
      esc(pr.repo)} ${pr.number}</code>. With Auto-fix on and no claim in 10 min, PR Watch starts one.</span>` : "";
  };
  const tell = (pr, what, one) => act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session, name: one.name,
    ids: what === "switch" ? ownerUi.stuckIds(pr) : []});   // a switch: the items stuck go to it at once

  return {picker, note, tell, untold, onIt, status, hover, about, also, facts};
})();
