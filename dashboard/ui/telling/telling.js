// ---------- Telling: which Claude session pr-watch tells about a PR, one row on its My PRs card ----------
// "API-12 ⌄ is on it" (bin/devtell.py; mockups/card-structure): the PR's ticket's own session, the same for every PR
// of it (bin/ticketsession.py), its latest request in its name's hover. The name is its own menu (the maintainer,
// 2026-10-10: "y" to the name being the dropdown): "Switch to:", all your running sessions, the ticket's first, then
// the repo's, then the rest, and Stop telling or Tell again last; nobody told: "2 findings wait for a session ⌄".
// "is on it" when the session ran pr-watch-ctl.sh claim or you gave it on a card (how and when: its hover) and its
// last message reached it ("· claimed #199 at 14:52 · not delivered" when not), "· picked by PR Watch" when PR Watch
// only proposes it. Another session on the ticket gets "API-7 is on this ticket too: it gets nothing" (the
// maintainer, on round buttons that changed who got the findings with one click: "this is error prone"). A session
// that said not mine keeps its name here in amber; with none on the ticket, the moves also sit under the first item
// (ui/owner/). When the ticket's own ends, the line asks which one is next. Shown while the PR's Auto-fix is on or
// something was told (dashboard/threadcard.py); the card leaves an empty .tellline with data-tell (slot()). With
// Auto-fix on, PR Watch starts one after 10 min with no claim (bin/devstart.py): "Auto-fix: started ABC-123 ⌄'s
// session · fixing f1, f2" with Open terminal, or in amber why it could not; one that took the PR from yours, "PR
// Watch's own session ⌄ fixes this: <why>" (bin/takeover.py). The who row's values: mockups/session-protocol and
// mockups/card-structure (.mk-who). The page's act, esc and openTerminal; ownerUi's candidates and stuckIds.
const tellingUi = (() => {
  const {html, render} = htmPreact;
  const STATUS = {held: t => ` · waiting for your approval in ${t.name}`, "not delivered": () => " · not delivered",
    failed: t => ` · not sent: ${t.told.notice}`,       // what came of the last message
    "not reached": t => ` · ${t.told.name || t.name} no longer runs, so it was not told`};
  const why = t => t.told && t.told.status === "not reached" && t.told.notice || "";   // its reason, in the hover
  const told = (t, when) => `told ${when(t.told.at)}` + (STATUS[t.told.status] || (() => ""))(t);
  const status = t => t.told ? (STATUS[t.told.status] || (() => ""))(t) : "";
  const hover = one => one.asked ? `Last asked: "${one.asked}"` : "";
  const about = t => t.ticket || "this PR";
  const own = (t, p) => t.ticket ? html`${p(t.ticket, hover(t))}'s session` : p("this PR's session", hover(t));
  const LINE = {                                       // the states with no who row, in words; p: a name as its menu
    off: (t, when, p) => html`Auto-fix off for this PR: nothing is sent by itself · ${t.told
      ? html`${p(t.name, hover(t))}, by Send: ${told(t, when)}` : html`Send tells ${p(t.name || "a session", hover(t))}`}`,
    ended: (t, when, p) => html`${t.ended.name}, the session on ${about(t)}, ended: nothing is told until ${
      ownerUi.candidates(t).length ? "" : `you open one on ${about(t)}, then `}you pick ${p("a session")}`,
    starting: (t, when, p) => html`Auto-fix: starting ${own(t, p)} in its own worktree of ${t.branch}…`,
    started: (t, when, p) => html`${t.because ? html`${p("PR Watch's own session", hover(t))} fixes this: ${t.because}`
      : html`Auto-fix: started ${own(t, p)}`}${t.ids && t.ids.length ? ` · fixing ${t.ids.join(", ")}` : ""}${
      t.told ? " · " + told(t, when) : ""}`,
    "start failed": (t, when, p) => html`Auto-fix could not start ${own(t, p)}: ${t.why}`,
  };
  const CLAIMED = {session: (t, when) => `claimed #${t.number} at ${when(t.claimed.at)}`,
    card: (t, when) => `given #${t.number} at ${when(t.claimed.at)}`};
  const ours = t => !!(t.claimed && CLAIMED[t.claimed.by]);   // claimed by it, or given on a card
  const onIt = t => ours(t) && !again(t) && !(t.told && t.told.status === "held");   // and its last message reached it
  const how = (t, when) => ours(t) ? CLAIMED[t.claimed.by](t, when) : "picked by PR Watch";
  const META = {                                       // after the name in the who row; not mine: its items say it, in amber
    telling: (t, when) => (onIt(t) ? "is on it" : `· ${how(t, when)}`) + status(t),
    stopped: () => "· not told: stopped on this card",
    "no messaging": t => `· no session messaging (an older Claude Code): told at its next prompt on ${t.branch}`,
    "not mine": (t, when) => `· ${how(t, when)}`,
  };
  const metaTip = (t, when) => why(t) || (t.state === "telling" && onIt(t)   // "is on it": how and when, in its hover
    ? how(t, when).replace(/^./, c => c.toUpperCase()) : "");
  const untold = t => !!t.told && /failed|not delivered|not reached/.test(t.told.status);   // its last message did not reach it
  const again = t => t.state === "stopped"           // or what its last message came to: Tell again sends it
    || ["telling", "started", "off"].includes(t.state) && untold(t);
  const telling = t => t.state === "telling" || t.state === "started" && !!t.session;   // Stop telling stops it
  const names = list => list.length < 2 ? list[0] : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
  const tooLine = t => `${names(t.also.map(one => one.name))} ${t.also.length === 1 ? "is" : "are"} on ${
    t.ticket ? "this ticket" : "this PR"} too: ${t.also.length === 1 ? "it gets" : "they get"} nothing`;
  const button = (what, title, onClick, text) => html`<span class="dot" aria-hidden="true">·</span><button class="linkbtn"
    data-tell-do=${what} title=${title} onClick=${onClick}>${text}</button>`;

  // a name as its menu (title: its hover); the phone: the words alone
  function picker(t, local, onTell) {
    return (words, title = "") => {
      if (!local) return words;
      const list = ownerUi.candidates(t), stop = telling(t) && !again(t);
      const picked = e => {
        const value = e.target.value;
        e.target.value = "";
        if (value === "do:stop" || value === "do:again") onTell(value.slice(3), t);
        else if (value) onTell("switch", list.find(one => one.session === value));
      };
      const moves = [...list.length ? [{value: "", label: "Switch to:", off: true}] : [],
        ...list.map(one => ({value: one.session, label: one.name, title: hover(one)})),
        ...list.length ? [] : [{value: "", label: "No other Claude session of yours runs", off: true}],
        ...stop ? [{value: "do:stop", label: "Stop telling", title: "pr-watch tells this session nothing more about this PR, and says so to it"}] : [],
        ...again(t) ? [{value: "do:again", label: "Tell again", title: "pr-watch tells this session the open findings again, then each new message"}] : []];
      return html`<button type="button" class="ddbox plain tpick" value="" ...${dropdown.props(moves)}
        data-dd-menu="" data-tell-do="change" title=${title || undefined} aria-label=${`The session every PR of ${about(t)} tells: ${
        t.name || "nobody yet"}`} onChange=${picked}>${words}</button>`;   // a menu: ui/dropdown/
    };
  }
  const waiting = t => t.waits ? `${t.waits} finding${t.waits === 1 ? " waits" : "s wait"} for` : `#${t.number} waits for`;

  function Telling({tell: t, when, local, onTell = () => {}, onTerm = () => {}}) {
    const others = !!(t.also && t.also.length), p = picker(t, local, onTell);
    const row = t.state === "none" ? html`<div class="tellwho none"><span><b>${waiting(t)} ${p("a session")}</b></span></div>`
      : META[t.state] && html`<div class=${"tellwho " + t.state.replace(" ", "-")}><span><b>${p(t.name, hover(t))}</b> <span
        class="m" title=${metaTip(t, when)}>${META[t.state](t, when)}</span></span></div>`;
    return html`${row || html`<div class=${"tellwords " + t.state} title=${why(t)}>${LINE[t.state](t, when, p)}${
      local && t.state === "started"
      && button("term", "Its window here: watch it work and answer its questions; Close leaves it running", onTerm,
        "Open terminal")}</div>`}
      ${others && !["ended", "none"].includes(t.state) && html`<div class="tellalso">${tooLine(t)}</div>`}`;
  }

  const draw = (el, props) => render(html`<${Telling} ...${props}/>`, el);
  const slot = pr => {                                  // the card's empty line for mount()
    const t = (pr.thread || {}).tell;
    return t ? `<div class="tellline" data-tell="${esc(pr.repo)}#${pr.number}"></div>` : "";
  };
  const note = pr => {                                  // under the findings while nobody has claimed the PR
    const t = (pr.thread || {}).tell;
    return t && t.state === "none" && t.waits ? `<span class="waitnote">A session claims a PR with one command: <code>pr-watch-ctl.sh claim ${
      esc(pr.repo)} ${pr.number}</code>. With Auto-fix on and no claim in 10 min, PR Watch starts one.</span>` : "";
  };
  const tell = (pr, what, one) => act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session, name: one.name,
    ids: what === "switch" ? ownerUi.stuckIds(pr) : []});   // a switch: the items stuck go to it at once
  function mount(root, prs, {when, local}) {            // each card's line, after the cards are drawn
    root.querySelectorAll(".tellline[data-tell]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.tell);
      if (pr && pr.thread && pr.thread.tell) draw(el, {tell: pr.thread.tell, when, local,
        onTell: (what, one) => tell(pr, what, one),
        onTerm: () => openTerminal({dataset: {term: el.dataset.tell, dev: "1"}, textContent: "Open terminal"})});
    });
  }

  const at = () => "22:32", none = () => {};
  const other = {session: "s2", name: "API-7", busy: false, since: "2026-10-06T22:05:00Z", asked: "amend the upload limit"};
  const line = (state, more = {}) => ({when: at, local: true, onTell: none,
    tell: Object.assign({state, number: 199, branch: "feature/ABC-123-retry", ticket: "ABC-123", name: "API-12", session: "s1",
      busy: true, asked: "fix the retry loop and rerun the tests", told: null, also: [], claimed: null}, more)});
  const delivered = {at: "2026-10-06T22:32:00Z", what: "f1, f2", status: "delivered"};
  const claimed = {by: "session", at: "2026-10-06T22:30:00Z"};
  return Object.assign(part("telling", {draw, frame: "panel tellline", states: {
    "claimed by its session": line("telling", {told: delivered, claimed, name: "API-12-web"}),
    "picked by PR Watch": line("telling", {told: delivered}),
    "given on a card": line("telling", {told: delivered, claimed: {by: "card", at: "2026-10-06T22:30:00Z"}}),
    "another on the ticket": line("telling", {told: delivered, also: [other], claimed}),
    "its name's menu lists all your sessions": line("telling", {told: delivered, claimed, rest: [
      {session: "s4", name: "WEB-3", busy: false, since: "2026-10-06T21:50:00Z", asked: "tidy the login page"}]}),
    "said not mine": line("not mine", {refused: {name: "API-12", at: "2026-10-06T22:39:00Z", why: "#199 is API-7's PR"},
      others: [other]}),
    "nobody claimed it": line("none", {name: null, session: null, asked: null, waits: 2}),
    "no ticket: one session per PR": line("telling", {ticket: null, told: delivered}),
    "the ticket's session ended": line("ended", {ended: {name: "API-12", at: "2026-10-06T22:40:00Z"}, also: [other]}),
    "ended, none to pick": line("ended", {ended: {name: "API-12", at: "2026-10-06T22:40:00Z"}}),
    "auto-fix off, told by Send": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "delivered"}}),
    "held for approval": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "held"}}),
    "not delivered": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "not delivered"}}),
    "not reached: closed": line("telling", {name: "API-12-web", claimed, told: {at: "2026-10-06T22:32:00Z",
      what: "f1", status: "not reached", name: "API-12", notice: "the session is gone: no process of it runs"}}),
    "auto-fix off, its answer not sent": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "it loops", status: "failed",
      notice: "the messenger did not start"}}),
    "stopped": line("stopped"),
    "auto-fix starting the ticket's session": line("starting", {name: null, session: null, asked: null}),
    "auto-fix started it": line("started", {name: null, session: null, asked: null, ids: ["f1", "f2"]}),
    "auto-fix started it, told": line("started", {name: "ABC-123 · Auto-fix", ids: ["f1", "f2"], told: {at:
      "2026-10-06T22:32:00Z", what: "its first prompt: f1, f2", status: "prompt"}}),
    "auto-fix took it from your session": line("started", {name: "ABC-123 · Auto-fix", ids: ["f1", "c812"],
      because: "no session of yours answered in 10 min"}),
    "auto-fix could not start it": line("start failed", {name: null, session: null, asked: null,
      why: "no clone of api here: gh: repository not found"}),
  }}), {mount, slot, note, untold});
})();
