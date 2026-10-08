// ---------- Telling: which Claude session pr-watch tells about a PR, one line on its My PRs card ----------
// "Telling API-12 · ABC-123 · told 00:22 · Stop telling" (bin/devtell.py): the PR's ticket's own session, the same
// for every PR of it (bin/ticketsession.py); its latest request in its name's hover. Another session on the ticket gets
// "API-7 is on this ticket too: it gets nothing", never a choice on the card: changing it is "Tell another session…",
// on every line, a menu of all your running sessions, the ticket's first (the maintainer, on two round buttons that
// changed who got the findings with one click: "this is error prone"). When the ticket's own ends, the line says so
// and asks which one is next. Shown while the PR's Auto-fix is on or something was told (dashboard/threadcard.py); the card leaves an empty
// .tellline with data-tell (slot()). With none on the ticket the line is not drawn: note() says next to Auto-fix what
// waits for one, and who is in the repo on another branch. With the PR's Auto-fix on, PR Watch starts one
// (bin/devstart.py): the line says "Auto-fix: started ABC-123's session · fixing f1, f2" with Open terminal (its window
// here), or in amber why it could not (also a "needs your call" on the card). The page's act, esc and openTerminal.
const tellingUi = (() => {
  const {html, render} = htmPreact;
  const STATUS = {held: t => ` · waiting for your approval in ${t.name}`, "not delivered": () => " · not delivered",
    failed: t => ` · not sent: ${t.told.notice}`};      // what came of the last message
  const told = (t, when) => `told ${when(t.told.at)}` + (STATUS[t.told.status] || (() => ""))(t);
  const hover = one => one.asked ? `Last asked: "${one.asked}"` : "";
  const who = one => html`<span class="tname" title=${hover(one)}>${one.name}</span>`;
  const about = t => t.ticket || "this PR";
  const choices = t => [...t.also || [], ...t.rest || []];   // the menu's: the ticket's other sessions, then the rest
  const LINE = {                                       // who pr-watch tells, in words
    off: (t, when) => html`Auto-fix off for this PR: nothing is sent by itself${t.told ? html` · ${who(t)}, by Send: ${told(t, when)}` : ""}`,
    telling: (t, when) => html`Telling ${who(t)}${t.ticket ? ` · ${t.ticket}` : ""}${t.told ? " · " + told(t, when) : ""}`,
    stopped: t => html`Not telling ${who(t)}: stopped on this card`,
    "no messaging": t => html`${who(t)} on ${t.branch} has no session messaging (an older Claude Code): it is told at its next prompt`,
    ended: t => `${t.ended.name}, the session on ${about(t)}, ended: nothing is told until ` + (choices(t).length
      ? "you pick the next one" : `you open one on ${about(t)} and pick it here`),
    starting: t => `Auto-fix: starting ${about(t)}'s session in its own worktree of ${t.branch}…`,
    started: (t, when) => `Auto-fix: started ${about(t)}'s session${t.ids && t.ids.length ? ` · fixing ${t.ids.join(", ")}`
      : ""}${t.told ? " · " + told(t, when) : ""}`,
    "start failed": t => `Auto-fix could not start ${about(t)}'s session: ${t.why}`,
  };
  const again = t => t.state === "stopped"           // or what its last message came to: Tell again sends it
    || ["telling", "started", "off"].includes(t.state) && t.told && /failed|not delivered/.test(t.told.status);
  const telling = t => t.state === "telling" || t.state === "started" && !!t.session;   // Stop telling stops it
  const names = list => list.length < 2 ? list[0] : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
  const tooLine = t => `${names(t.also.map(one => one.name))} ${t.also.length === 1 ? "is" : "are"} on ${
    t.ticket ? "this ticket" : "this PR"} too: ${t.also.length === 1 ? "it gets" : "they get"} nothing`;
  const opened = new Set();                            // the menus open, by PR: a page redraw keeps them open
  const button = (what, title, onClick, text) => html`<span class="dot" aria-hidden="true">·</span><button class="linkbtn"
    data-tell-do=${what} title=${title} onClick=${onClick}>${text}</button>`;

  const menu = (t, group, since, onTell, redraw) => {   // "Tell another session…": every running session of yours
    const open = opened.has(group), toggle = () => { open ? opened.delete(group) : opened.add(group); redraw(); };
    const pick = one => { opened.delete(group); redraw(); onTell("switch", one); };
    const rows = choices(t);
    return html`${button("menu", `Pick the session every PR of ${about(t)} tells from now on`, toggle, "Tell another session…")}
      ${open && html`<div class="tmenu" role="menu" aria-label="Your running Claude sessions"
        onKeyDown=${e => { if (e.key === "Escape") toggle(); }}>${rows.map(one => html`<button role="menuitem" class="tmenurow"
        key=${one.session} data-session=${one.session} title=${hover(one)} onClick=${() => pick(one)}><b>${one.name}</b><span
        class="tmenustate">${one.busy ? "busy" : "idle"}${one.since ? " " + since(one.since) : ""}</span></button>`)}${!rows.length
        && html`<span class="tmenunone">No other Claude session of yours runs</span>`}</div>`}`;
  };

  function Telling({tell: t, group, when, since = () => "", local, onTell = () => {}, onTerm = () => {}, redraw = () => {}}) {
    const others = !!(t.also && t.also.length);
    return html`<div class=${"tellwords " + t.state}>${LINE[t.state](t, when)}${local && t.state === "started"
      && button("term", "Its window here: watch it work and answer its questions; Close leaves it running", onTerm,
        "Open terminal")}${local && telling(t) && !again(t)
      && button("stop", "pr-watch tells this session nothing more about this PR, and says so to it", () => onTell("stop", t),
        "Stop telling")}${local && again(t) && button("again", "pr-watch tells this session the open findings again, then each new message",
        () => onTell("again", t), `Tell ${t.name} again`)}${local && menu(t, group, since, onTell, redraw)}</div>
      ${others && t.state !== "ended" && html`<div class="tellalso">${tooLine(t)}</div>`}`;
  }

  const draw = (el, {menuOpen, ...props}) => {          // menuOpen: the gallery's state with the menu open
    if (menuOpen) opened.add(props.group);
    render(html`<${Telling} ...${props} redraw=${() => draw(el, props)}/>`, el);
  };
  const slot = pr => {                                  // the card's empty line for mount(): none while nobody is on the ticket
    const t = (pr.thread || {}).tell;
    return t && t.state !== "none" ? `<div class="tellline" data-tell="${esc(pr.repo)}#${pr.number}"></div>` : "";
  };
  const onBranches = others => {                       // "API-7, API-9 on main; API-3 on develop"
    const by = new Map();
    others.forEach(one => by.set(one.branch, [...(by.get(one.branch) || []), one.name]));
    return [...by].map(([branch, names]) => `${names.join(", ")} on ${branch}`).join("; ");
  };
  const waits = (t, repo) => `${t.waits === 1 ? "The finding waits" : `The ${t.waits} findings wait`} for a session on ${
    t.ticket ? `${t.ticket} (its key in the session's branch or name)` : t.branch}; the first one you open there gets it.`
    + (t.others && t.others.length ? ` Other sessions in ${repo}: ${onBranches(t.others)}.` : "");
  const note = pr => {                                  // under the findings, in place of what starts the next review
    const t = (pr.thread || {}).tell;
    return t && t.state === "none" && t.waits ? `<span class="waitnote">${esc(waits(t, pr.repo))}</span>` : "";
  };
  const since = at => span(secondsSince(at));          // the page's: "25 min"
  const tell = (pr, what, one) => act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session, name: one.name});
  function mount(root, prs, {when, local}) {            // each card's line, after the cards are drawn
    root.querySelectorAll(".tellline[data-tell]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.tell);
      if (pr && pr.thread && pr.thread.tell) draw(el, {tell: pr.thread.tell, group: "tell-" + el.dataset.tell, when, since, local,
        onTell: (what, one) => tell(pr, what, one),
        onTerm: () => openTerminal({dataset: {term: el.dataset.tell, dev: "1"}, textContent: "Open terminal"})});
    });
  }

  const at = () => "22:32", none = () => {};
  const other = {session: "s2", name: "API-7", busy: false, since: "2026-10-06T22:05:00Z", asked: "amend the upload limit"};
  const line = (state, more = {}) => ({when: at, local: true, onTell: none, group: "tell-api#199", since: () => "25 min",
    tell: Object.assign({state, branch: "feature/ABC-123-retry", ticket: "ABC-123", name: "API-12", session: "s1", busy: true,
      asked: "fix the retry loop and rerun the tests", told: null, also: []}, more)});
  const delivered = {at: "2026-10-06T22:32:00Z", what: "f1, f2", status: "delivered"};
  return Object.assign(part("telling", {draw, frame: "panel tellline", states: {
    "telling the ticket's session": line("telling", {told: delivered}),
    "another on the ticket": line("telling", {told: delivered, also: [other]}),
    "tell another session…, open": Object.assign(line("telling", {told: delivered, also: [other,
      {session: "s3", name: "API-9", busy: true, since: null, asked: "write the release notes"}]}),
      {group: "tell-api#200", menuOpen: true}),
    "tell another session…, open, none other on the ticket": Object.assign(line("telling", {told: delivered, rest: [
      {session: "s4", name: "WEB-3", busy: false, since: "2026-10-06T21:50:00Z", asked: "tidy the login page"}]}),
      {group: "tell-api#201", menuOpen: true}),
    "no ticket: one session per PR": line("telling", {ticket: null, told: delivered}),
    "the ticket's session ended": line("ended", {ended: {name: "API-12", at: "2026-10-06T22:40:00Z"}, also: [other]}),
    "ended, none to pick, open": Object.assign(line("ended", {ended: {name: "API-12", at: "2026-10-06T22:40:00Z"}}),
      {group: "tell-api#202", menuOpen: true}),
    "auto-fix off, told by Send": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "delivered"}}),
    "held for approval": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "held"}}),
    "not delivered": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "not delivered"}}),
    "auto-fix off, its answer not sent": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "it loops", status: "failed",
      notice: "the messenger did not start"}}),
    "stopped": line("stopped"),
    "auto-fix starting the ticket's session": line("starting", {name: null, session: null, asked: null}),
    "auto-fix started it": line("started", {name: null, session: null, asked: null, ids: ["f1", "f2"]}),
    "auto-fix started it, told": line("started", {name: "ABC-123 · Auto-fix", ids: ["f1", "f2"], told: {at:
      "2026-10-06T22:32:00Z", what: "its first prompt: f1, f2", status: "prompt"}}),
    "auto-fix could not start it": line("start failed", {name: null, session: null, asked: null,
      why: "no clone of api here: gh: repository not found"}),
  }}), {mount, slot, note});
})();
