// ---------- Telling: which Claude session pr-watch tells about a PR, and its name as the one place to switch ----------
// The PR's ticket's own session (bin/devtell.py), the same for every PR of it in the repo (bin/ticketsession.py). Its
// name is the session's link (ui/sessionlink/) with its menu in a small ⌄ beside it (the maintainer, 2026-10-10: "y" to
// the name being the dropdown; part 3 of the page watching a session): "Switch to:" and your own
// sessions in a clone of the PR's repo, the ticket's first (t.menu: devsession.switchable()), never one PR Watch
// started, then its moves (moves()); its latest request in the name's hover. With none to switch to the name is its link
// alone, no ⌄, and the moves are in the card's ⋯ menu (items(), bound by bind()). A pick asks first (switchTo()): what goes
// to it instead of whom; Send then sends the items owned (ownerUi.movable()) to the session picked at once. The card's
// sentence (ui/minemove/) puts the name in its words; this module gives the menu (picker()), the words about the
// session (how it got the PR, what came of its last message, the others on the ticket: facts(), also()) and the request
// a pick sends (tell()). Those words show in the hover of the session's name in the Not ready fold (ui/readyfold/).
// Claimed when the session ran pr-watch-ctl.sh claim or you gave it on a card, and on it while its last message
// reached it; "picked by PR Watch" when PR Watch only proposes it. Others on the ticket get nothing (the maintainer, on
// round buttons that changed who got the findings with one click: "this is error prone"). The page's act, ask and esc;
// itemWords' say; ownerUi's candidates and movable; ui/dropdown/'s props.
const tellingUi = (() => {
  const {html} = htmPreact;
  const STATUS = {held: t => `waiting for your approval in ${t.name}`, "not delivered": () => "not delivered",
    failed: t => `not sent: ${t.told.notice}`,         // what came of the last message
    "not reached": () => "it no longer runs"};
  const why = t => t.told && t.told.status === "not reached" && t.told.notice || "";   // its reason, in the hover
  const status = t => t.told && STATUS[t.told.status] ? STATUS[t.told.status](t) : "";
  const hover = one => one.asked ? `Last asked: "${one.asked}"` : "";
  const about = t => t.ticket || "this PR";
  const whose = t => t.ticket ? `every PR of ${t.ticket} in this repo` : "this PR";   // one per repo: bin/devsession/tiekey.py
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
  const leftovers = t => t.leftovers || [];             // the files an earlier session left in the PR's copy
  function facts(t, view, timed) {                      // how it got the PR, when it was told (unless said), why it did not get it
    return [["telling", "not mine", "no messaging"].includes(t.state) && t.name && how(t, view.when),
      leftovers(t).length && "Unsaved changes left from an earlier session",
      !timed && t.told && !untold(t) && t.told.status !== "held" && `told ${view.when(t.told.at)}`, why(t)].filter(Boolean);
  }

  const MOVES = {                                       // the moves a name's menu or the card's ⋯ menu holds: its words and hover
    start: {label: "Start a new fix session", title: "PR Watch starts a session for this PR at its next check, in the PR's worktree with its staged work"},
    stop: {label: "Stop telling", title: "pr-watch tells this session nothing more about this PR, and says so to it"},
    keep: {label: "Keep in a fix session", title: "Unsaved changes left from an earlier session move onto the PR's head, are staged, and a fix session starts there"},
    throw: {label: "Set aside", title: "Leftover changes of an earlier session are set aside in a git stash of the PR's copy until the PR merges, and the fix starts on a clean copy at the PR's head"},
    again: {label: "Tell again", title: "pr-watch tells this session the open findings again, then each new message"}};
  const moves = t => [leftovers(t).length && "keep", leftovers(t).length && "throw", t.state === "ended" && !leftovers(t).length && "start", telling(t) && !again(t) && "stop", again(t) && "again"].filter(Boolean);

  const named = ({name, words = "", id = ""}) => id ? html`<${sessionLink.link} id=${id} name=${name} words=${words}/>` : words ? `${name} · ${words}` : name;   // its link; no id: its words
  // a name as the session's link, then its menu as a small ⌄ beside it (title: the menu's hover); a name with no id
  // (a ticket's session, "a session") is plain words; the phone, and a name with nobody to switch to: no ⌄
  function picker(t, local, onTell) {
    return ({name, words = "", title = "", id = ""}) => {
      const list = ownerUi.candidates(t);
      const shown = named({name, words, id});
      if (!local || !list.length) return shown;
      const picked = e => {
        const value = e.target.value;
        e.target.value = "";
        if (/^do:(stop|again|start|keep|throw)$/.test(value)) onTell(value.slice(3), t);
        else if (value) onTell("switch", list.find(one => one.session === value));
      };
      const rows = [{value: "", label: "Switch to:", off: true},
        ...list.map(one => ({value: one.session, label: one.name, title: hover(one)})),
        ...moves(t).map(what => ({value: `do:${what}`, label: MOVES[what].label, title: MOVES[what].title}))];
      return html`${shown}<button type="button" class="ddbox plain tpick tcaret" value="" ...${dropdown.props(rows)}
        data-dd-menu="" data-tell-do="change" title=${title || undefined} aria-label=${`The session ${whose(t)} tells: ${
        t.name || "nobody yet"}`} onChange=${picked}></button>`;   // a menu: ui/dropdown/
    };
  }
  const tellOf = pr => (pr.thread || {}).tell || {};
  function items(pr, local) {                           // the card's ⋯ menu, on the Mac, with nobody to switch to: the moves
    const t = tellOf(pr);
    return local && t.state && !ownerUi.candidates(t).length ? moves(t).map(what => `<button class="linkbtn" data-tell-more="${what}"`
      + ` data-tell-pr="${esc(`${pr.repo}#${pr.number}`)}" title="${esc(MOVES[what].title)}">${MOVES[what].label}</button>`) : [];
  }
  function bind(root, prs) {                            // after the cards are drawn: each move in a ⋯ menu
    root.querySelectorAll("[data-tell-more]").forEach(button => button.onclick = () => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === button.dataset.tellPr), t = pr && tellOf(pr);
      if (pr) tell(pr, button.dataset.tellMore, {session: t.session, name: t.name});
    });
  }

  const note = pr => {                                  // how a session claims the PR, while nobody has
    const t = (pr.thread || {}).tell;
    return t && t.state === "none" && t.waits ? `<span class="waitnote">A session claims a PR with one command: <code>pr-watch-ctl.sh claim ${
      esc(pr.repo)} ${pr.number}</code>. With Auto-fix on and no claim in 10 min, PR Watch starts one.</span>` : "";
  };
  const send = (pr, what, one, ids = []) => act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session,
    name: one.name, ids});
  async function switchTo(pr, one) {                    // asks first: what goes to it, instead of whom, and for how long
    const t = tellOf(pr), ids = ownerUi.movable(pr), number = `#${pr.number}`;
    const from = t.name && !["none", "ended"].includes(t.state) ? ` instead of ${t.name}` : "";
    const choice = await ask({title: ids.length ? `Send ${number}'s ${itemWords.say(pr, ids).line} to ${one.name}${from}?` : `Give ${number} to ${one.name}${from}?`,
      sub: esc(t.ticket ? `Every PR of ${t.ticket} in ${pr.repo} goes to it from now on.` : `${number} goes to it from now on.`),
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Send", value: "send", primary: true}]});
    if (choice === "send") send(pr, "switch", one, ids);
  }
  async function setAside(pr, one) {                   // asks first: the files, and that a git stash keeps them until the PR merges
    const files = leftovers(tellOf(pr)), n = files.length;
    const choice = await ask({title: `Set aside ${n} leftover file${n === 1 ? "" : "s"} of ${pr.repo}#${pr.number} and start the fix on a clean copy?`,
      sub: "They are kept in a git stash until the PR merges.",
      body: `<ul class="mcommits">${files.map(file => `<li><code>${esc(file)}</code></li>`).join("")}</ul>`,
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Set aside", value: "set", danger: true}], focus: "cancel"});
    if (choice === "set") send(pr, "throw", one);
  }
  const tell = (pr, what, one) => what === "switch" ? switchTo(pr, one) : what === "throw" ? setAside(pr, one) : send(pr, what, one);

  return {picker, named, items, bind, note, tell, untold, onIt, status, hover, about, also, facts};
})();
