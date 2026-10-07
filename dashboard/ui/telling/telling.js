// ---------- Telling: which Claude session on a PR's branch pr-watch tells, one line on its My PRs card ----------
// "Telling API-12 (busy) · told 22:32 · Stop telling" (bin/devtell.py): a picker when several sessions are on the
// branch, Stop telling and Tell again. Shown while the PR's Auto-fix is on or something was told
// (dashboard/threadcard.py); the card leaves an empty .tellline with data-tell (slot()). With none on the branch the
// line is not drawn: note() says next to Auto-fix what waits for one, and who is in the repo on another branch (the
// maintainer, on "No Claude session on <branch>" beside sessions busy elsewhere: "why is nothing happening"). The
// page's act and esc.
const tellingUi = (() => {
  const {html, render} = htmPreact;
  const STATUS = {held: t => ` · waiting for your approval in ${t.name}`, "not delivered": () => " · not delivered",
    failed: t => ` · not sent: ${t.told.notice}`};      // what came of the last message
  const told = (t, when) => `told ${when(t.told.at)}` + (STATUS[t.told.status] || (() => ""))(t);
  const LINE = {                                       // who pr-watch tells, in words
    off: (t, when) => "Auto-fix off for this PR: nothing is sent by itself" + (t.told ? ` · ${t.name}, by Send: ${told(t, when)}` : ""),
    telling: (t, when) => `Telling ${t.name} (${t.busy ? "busy" : "idle"})` + (t.told ? " · " + told(t, when) : ""),
    stopped: t => `Not telling ${t.name}: stopped on this card`,
    "no messaging": t => `${t.name} on ${t.branch} has no session messaging (an older Claude Code): it is told at its next prompt`,
  };
  const again = t => t.state === "stopped"           // or what its last message came to: Tell again sends it
    || ["telling", "off"].includes(t.state) && t.told && /failed|not delivered/.test(t.told.status);
  const picker = (t, group, since, onTell) => html`<div class="tpick" role="radiogroup" aria-label=${`Claude sessions on ${t.branch}`}>
    ${t.sessions.map(one => html`<label class=${"tpickrow" + (one.session === t.session ? " on" : "")}><input type="radio"
      name=${group} checked=${one.session === t.session} onChange=${() => onTell("pick", one)}/><span><b>${one.name}</b>
      <span class="tpickstate">${one.busy ? "busy" : "idle"}${one.since ? " " + since(one.since) : ""}</span>
      ${one.asked && html`<i>"${one.asked}"</i>`}</span></label>`)}</div>`;

  function Telling({tell: t, group, when, since = () => "", local, onTell = () => {}}) {
    return html`<div class=${"tellwords " + t.state}>${LINE[t.state](t, when)}${local && t.state === "telling" && !again(t) && html`<span
      class="dot" aria-hidden="true">·</span><button class="linkbtn" data-tell-do="stop" onClick=${() => onTell("stop", t)}
      title="pr-watch tells this session nothing more about this PR, and says so to it">Stop telling</button>`}${local && again(t) && html`<span
      class="dot" aria-hidden="true">·</span><button class="linkbtn" data-tell-do="again" onClick=${() => onTell("again", t)}
      title="pr-watch tells this session the open findings again, then each new message">Tell ${t.name} again</button>`}</div>
      ${local && t.sessions && picker(t, group, since, onTell)}`;
  }

  const draw = (el, props) => render(html`<${Telling} ...${props}/>`, el);
  const slot = pr => {                                  // the card's empty line for mount(): none while nobody is on the branch
    const t = (pr.thread || {}).tell;
    return t && t.state !== "none" ? `<div class="tellline" data-tell="${esc(pr.repo)}#${pr.number}"></div>` : "";
  };
  const onBranches = others => {                       // "API-7, API-9 on main; API-3 on develop"
    const by = new Map();
    others.forEach(one => by.set(one.branch, [...(by.get(one.branch) || []), one.name]));
    return [...by].map(([branch, names]) => `${names.join(", ")} on ${branch}`).join("; ");
  };
  const waits = (t, repo) => `${t.waits === 1 ? "The finding waits" : `The ${t.waits} findings wait`} for a session on ${
    t.branch}; the first one you open there gets it.` + (t.others && t.others.length ? ` Other sessions in ${repo}: ${onBranches(t.others)}.` : "");
  const note = pr => {                                  // next to Auto-fix, in place of what starts the next review
    const t = (pr.thread || {}).tell;
    return t && t.state === "none" && t.waits ? `<span class="waitnote">${esc(waits(t, pr.repo))}</span>` : "";
  };
  const since = at => span(secondsSince(at));          // the page's: "25 min"
  const tell = (pr, what, one) => act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session, name: one.name});
  function mount(root, prs, {when, local}) {            // each card's line, after the cards are drawn
    root.querySelectorAll(".tellline[data-tell]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.tell);
      if (pr && pr.thread && pr.thread.tell) draw(el, {tell: pr.thread.tell, group: "tell-" + el.dataset.tell, when, since, local,
                                                       onTell: (what, one) => tell(pr, what, one)});
    });
  }

  const at = () => "22:32", none = () => {};
  const line = (state, more = {}) => ({when: at, local: true, onTell: none, group: "tell-api#199",
    tell: Object.assign({state, branch: "feature/retry", name: "API-12", session: "s1", busy: true, told: null}, more)});
  return Object.assign(part("telling", {draw, frame: "panel tellline", states: {
    "telling your session": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1, f2", status: "delivered"}}),
    "several on the branch": Object.assign(line("telling", {sessions: [
      {session: "s1", name: "API-12", busy: true, since: null, asked: "fix the retry loop and rerun the tests"},
      {session: "s2", name: "API-7", busy: false, since: "2026-10-06T22:05:00Z", asked: "amend the upload limit"}]}),
      {since: () => "25 min"}),
    "auto-fix off, told by Send": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "delivered"}}),
    "held for approval": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "held"}}),
    "not delivered": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "not delivered"}}),
    "auto-fix off, its answer not sent": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "it loops", status: "failed",
      notice: "the messenger did not start"}}),
    "stopped": line("stopped"),
  }}), {mount, slot, note});
})();
