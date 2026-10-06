// ---------- Telling: which Claude session on a PR's branch pr-watch tells, one line on its My PRs card ----------
// "Telling API-12 (busy) · told 22:32 · Stop telling" (bin/devtell.py): a picker when several sessions are on the
// branch, Stop telling and Tell again. Shown while the PR's Auto-fix is on or something was told
// (dashboard/threadcard.py); the card leaves an empty .tellline with data-tell. The page's act.
const tellingUi = (() => {
  const {html, render} = htmPreact;
  const STATUS = {held: t => ` · waiting for your approval in ${t.name}`, "not delivered": () => " · not delivered",
    failed: t => ` · not sent: ${t.told.notice}`};      // what came of the last message
  const told = (t, when) => `told ${when(t.told.at)}` + (STATUS[t.told.status] || (() => ""))(t);
  const LINE = {                                       // who pr-watch tells, in words
    off: (t, when) => "Auto-fix off for this PR: nothing is sent by itself" + (t.told ? ` · ${t.name}, by Send: ${told(t, when)}` : ""),
    none: t => `No Claude session on ${t.branch}: the next one you open there is told at its first prompt`,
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
    "no session on the branch": line("none", {name: undefined}),
    "auto-fix off, told by Send": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "delivered"}}),
    "held for approval": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "held"}}),
    "not delivered": line("telling", {told: {at: "2026-10-06T22:32:00Z", what: "f1", status: "not delivered"}}),
    "auto-fix off, its answer not sent": line("off", {told: {at: "2026-10-06T22:32:00Z", what: "it loops", status: "failed",
      notice: "the messenger did not start"}}),
    "stopped": line("stopped"),
  }}), {mount});
})();
