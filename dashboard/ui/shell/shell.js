// ---------- the page shell: the header row, and the two columns with the tab bar and the links over them ----------
// skeleton() is drawn once into #page, before the page's script looks anything up; the parts not yet moved into ui/ fill
// their elements by id, so the frame is never drawn again over them. Tabs is its one live part: the repo
// tabs, from the store's "tabs" slice. The same frame serves /panel, which shows its own pieces of it.
const pageShell = (() => {
  const {html, render} = htmPreact;
  const gear = () => html`<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="2.1"/><path d="M6.88 3.13L7.08 1.46L8.92 1.46L9.12 3.13L10.65 3.76L11.97 2.73L13.27 4.03L12.24 5.35L12.87 6.88L14.54 7.08L14.54 8.92L12.87 9.12L12.24 10.65L13.27 11.97L11.97 13.27L10.65 12.24L9.12 12.87L8.92 14.54L7.08 14.54L6.88 12.87L5.35 12.24L4.03 13.27L2.73 11.97L3.76 10.65L3.13 9.12L1.46 8.92L1.46 7.08L3.13 6.88L3.76 5.35L2.73 4.03L4.03 2.73L5.35 3.76z"/></svg>`;
  const power = () => html`<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M8 1.8v6"/><path d="M4.6 4a5.2 5.2 0 1 0 6.8 0"/></svg>`;

  // the header, one row (look A, mockups/redesign-rows): the title, the status (ring or hand, the state, "next in …";
  // shut down: a red dot and what is stopped), Check now and the interval, then at the right its buttons, Power last
  const header = title => html`<header>
    <div class="titlebox"><h1 id="title">${title}</h1><span class="owner" id="owner"></span></div>
    <div class="chip grey" id="chip" title="" role="button" tabindex="0" aria-haspopup="true" aria-expanded="false"
      onClick=${() => checkSteps.toggle()} onKeyDown=${e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); checkSteps.toggle(); } }}>
      <svg class="ring" id="ring" viewBox="0 0 22 22" aria-hidden="true"><circle class="bg" cx="11" cy="11" r="8"/>
        <circle class="fg" id="ringFg" cx="11" cy="11" r="8" stroke-dasharray="50.27" stroke-dashoffset="0"/></svg>
      <span class="offdot" aria-hidden="true"></span><span class="hand" aria-hidden="true"></span><span class="text" id="chipText">…</span><span
        class="next" id="chipNext"></span><span class="stops" id="chipStops"></span><span class="down" aria-hidden="true"></span>
    </div>
    ${controls()}
    <div class="hright">
      <span id="needsYou"></span>
      <button class="updbtn" id="updBtn"></button>
      <button class="version" id="versionBtn"></button>
      <button class="coffee" id="coffeeBtn" hidden></button>
      <div class="themepick">
        <button class="gear themebtn" id="themeBtn" aria-haspopup="menu" aria-expanded="false" aria-controls="themeMenu"></button>
        <div class="menu thememenu" id="themeMenu" role="menu" aria-label="Theme" hidden></div>
      </div>
      <span class="bellbox" id="bellBox"></span>
      <button class="gear" id="gearBtn" title="Settings: everything in config.json" aria-label="Settings">${gear()}</button>
      <span class="sep powsep"></span>
      <button id="powerBtn" class="power danger" aria-label="Shut down">${power()}</button>
    </div>
  </header>`;

  // Check now and the interval picker (its menu: ui/pickmenu), after the status. The panel takes them, and Power, into
  // its own tool row
  const controls = () => html`<div class="controls" id="controls">
    <button id="runBtn" class="primary">Check now</button>
    <div class="every" id="everyPick">
      <button id="everyBtn" aria-haspopup="true" aria-expanded="false" aria-controls="everyMenu"></button>
      <span id="everyWords">between checks</span>
      <div class="menu" id="everyMenu" role="group" aria-label="Checking: working hours and how often" title="" hidden></div>
    </div>
  </div>`;

  // the strips and the banner under the header, then the menu-bar panel's own pieces (hidden on the dashboard)
  const notices = () => html`
    <div class="strip" id="pauseNote"><span id="pauseNoteText"></span><span class="spacer"></span><button id="pauseNoteBack"></button><button id="pauseNoteOk">OK</button></div>
    <div class="banner" id="banner"></div>
    <div class="ptool" id="panelTool"></div>
    <div class="pstatus" id="panelStatus"></div>
    <div class="poffline">Nothing is checked, reviewed or updated until you power it on.</div>
    <div class="pbody" id="panelBody" aria-live="polite"></div>
    <div class="perrview" id="panelErrView" aria-label="Errors">
      <div class="perrhead"><button id="panelErrBack">‹ Back</button><b>Errors</b><span id="panelErrCount"></span></div>
      <div id="panelErrList"></div>
      <div class="perrfoot">All errors, also closed ones: <a id="panelErrAll">open the dashboard</a></div>
    </div>`;

  const links = () => html`<span class="links">
      <button class="linkbtn" id="logsBtn" title="What the watcher saw on GitHub, what pr-watch did under your name and every error as it happened, in one sheet">Logs</button>
      <button class="linkbtn" id="checkUpd" title="Look for a new version of this tool now">Check for updates</button>
      <button class="linkbtn" id="activityBtn" title="Everything pr-watch did under your name: review passes, updates, settings; the Logs sheet's Activity tab">Activity</button>
      <button class="linkbtn" id="sessionsBtn" title="Every Claude session PR Watch started, live or ended, and any rogue one">Sessions</button>
      <button class="linkbtn" id="errorsBtn" title="Every error pr-watch ran into, once each, with how often and when, and its health">Errors</button>
    </span>`;

  // Automatic review for all repos, on the Repos heading, in the column and the words of each repo's own switch (today's
  // count in its hover); the panel shows it as a row of its own
  const autoAll = () => html`<label class="switch small wordsfirst" id="autoSw">
      <input type="checkbox" id="autoReview" aria-label="Automatic review"/><span class="track"></span><span><span class="swname">Auto review</span><${switchHelp.Circle}
        id="auto_review"/></span>
    </label>`;

  // the repos' row over both columns, then the main column (My PRs · My tickets over the PRs) and the side column (the links over Review queue, Repos, Recent: each one
  // surface, its heading inside, Repos' count and Recent's pages on theirs); the cover over both bodies says why they are grey
  const columns = () => html`<div class="grid">
    <div class="reporow"><nav class="tabs" id="tabs" aria-label="Repos"></nav></div>
    <div class="tabrow"><nav class="tabs" id="ownTabs" aria-label="Yours"></nav></div>
    ${links()}
    <div class="cover" id="cover" hidden><div class="coverbox"><span class="spin" id="coverSpin" aria-hidden="true"></span><span id="coverLine" role="status"></span><span class="sub" id="coverSub"></span><button id="coverRetry" hidden title="Check now: the watcher reads GitHub again">Retry</button><button id="coverLog" hidden title="The dashboard's log, where it says why it stopped">Open the log</button><button id="coverReload" hidden title="Load the page again">Reload</button></div></div>
    <div class="sidegrip" id="sidegrip" role="separator" aria-orientation="vertical" aria-label="Side column width" tabindex="0" title="Drag to resize · double-click for 400 px" aria-valuenow="400" aria-valuemin="320" aria-valuemax="640"></div>
    <div class="prsbox"><section id="prs" aria-label="Open PRs"></section></div>
    <div class="side">
      <section class="sec" id="lineBox"><h2>Review queue</h2><div class="rline" id="lineList"></div></section>
      <section class="sec"><h2 class="reposhead"><span>Repos <span class="n" id="reposCount"></span></span>${autoAll()}</h2><div class="repos" id="repoList"></div></section>
      <section class="sec"><div class="sechead"><h2>Recent</h2><nav class="pager" id="pager" aria-label="Recent pages" hidden></nav></div><div class="timeline logrows" id="timeline"></div></section>
    </div>
  </div>`;

  const panelFoot = () => html`<div class="pmenu" id="panelFoot" role="group" aria-label="More">
    <div class="pgroup" id="panelSwitches"><label class="switch" id="notifySw"><input type="checkbox" id="notify" aria-label=${switchHelp.name("notifications")}/><span class="track"></span><span>${switchHelp.name("notifications")}<${switchHelp.Circle} id="notifications"/></span></label><label class="switch" id="panelRebaseSw"><input type="checkbox" data-switch="auto-rebase" aria-label=${switchHelp.name("auto_rebase")}/><span class="track"></span><span>${switchHelp.name("auto_rebase")}<${switchHelp.Circle} id="auto_rebase"/></span></label><label class="switch" id="panelMineReviewSw"><input type="checkbox" data-switch="mine-review" aria-label=${switchHelp.name("mine_review")}/><span class="track"></span><span>${switchHelp.name("mine_review")}<${switchHelp.Circle} id="mine_review"/></span></label></div>
    <div class="pgroup">
      <a class="mi" id="panelDash">Open the dashboard<kbd>⌘D</kbd></a>
      <a class="mi" id="panelLogs" title="What the watcher saw, what pr-watch did and every error as it happened, in the dashboard's Logs sheet">Logs</a>
      <button class="mi" id="panelErrors" title="The open errors, with their fix, here in the panel">Errors</button>
      <a class="mi" id="panelSessions" title="Every Claude session PR Watch started, live or ended, and any rogue one, in the dashboard">Sessions</a>
      <a class="mi" id="panelSettings">Settings…<kbd>⌘,</kbd></a>
    </div>
    <div class="pgroup" id="panelQuitRow" hidden><button class="mi" id="panelQuit" title="Quit PR Watch: checks, reviews and updates stop until you open it again">Quit<kbd>⌘Q</kbd></button></div>
  </div>`;

  const skeleton = title => html`${header(title)}${notices()}${columns()}${panelFoot()}`;

  function Tabs({list, onChoose}) {                    // list: slice()'s tabs; onChoose(key)
    return list.map(t => html`<button class=${"tab" + (t.on ? " on" : "")} key=${t.key} data-tab=${t.key} title=${t.title}
      onClick=${() => onChoose(t.key)}>${t.label}${t.err && html`<span class="badge err" title="GitHub error">!</span>`}${
      t.mine > 0 && html`<span class="badge me" title="your turn">${t.mine}</span>`}${
      t.findings > 0 && html`<span class="badge" title="PRs that need you">${t.findings}</span>`}</button>`);
  }

  // The tabs: All, each repo (the ones with an error first) and, but in the panel, My PRs and My tickets. repos: the
  // status's repos; all: every PR of All; chosen: the open tab; mineTab, ticketsTab: My PRs' and My tickets' keys, or ""
  // where they have none (ui/tickettab/); findings: My PRs' badge
  const yours = prs => prs.filter(p => p.turn === "me").length;
  const slice = ({repos, all, chosen, mineTab, ticketsTab = "", findings}) => [
    {key: "all", label: "All ", err: repos.some(r => r.error), mine: yours(all)},
    ...[...repos].sort((a, b) => (b.error ? 1 : 0) - (a.error ? 1 : 0))
      .map(r => ({key: r.name, label: r.name + " ", err: !!r.error, mine: yours(r.prs || [])})),
    ...mineTab ? [{key: mineTab, label: findings ? "My PRs " : "My PRs", findings,
      own: true, title: "Your own open PRs, and a private review of each: nothing of it goes to GitHub"}] : [],
    ...ticketsTab ? [{key: ticketsTab, label: "My tickets", own: true, title: "Your Jira tickets, one line each, by sprint"}] : [],
  ].map(t => Object.assign({on: t.key === chosen, err: false, mine: 0, findings: 0, title: undefined}, t));

  // the tabs of one row: own true, My PRs and My tickets; false, the repos (All and each); left out, all (the gallery)
  const draw = (el, {list, onChoose = () => {}, own}) =>
    render(html`<${Tabs} list=${own === undefined ? list : list.filter(t => !!t.own === own)} onChoose=${onChoose}/>`, el);

  function mount(page, onChoose) {                     // the frame into page (the page's title in it), then the tabs
    render(skeleton(document.title), page);
    store.subscribe("tabs", list => {
      draw(document.getElementById("tabs"), {list, onChoose, own: false});
      draw(document.getElementById("ownTabs"), {list, onChoose, own: true});
    });
  }

  // the status's words into the header: the state and its tail ("· again right after"), what comes next (a tail too
  // when nextIsTail: never a warning) and what is stopped. A tail is the first part to go when the header lacks room:
  // ui/headerfit/
  function status({text, tail, next, nextIsTail, stops}) {
    const tailOf = words => Object.assign(document.createElement("span"), {className: "tail", textContent: words});
    document.getElementById("chipText").replaceChildren(text, ...tail ? [tailOf(tail)] : []);
    const after = document.getElementById("chipNext");
    after.textContent = next;
    after.classList.toggle("tail", nextIsTail);
    document.getElementById("chipStops").textContent = stops;
  }

  const repo = (name, more = {}) => Object.assign({name, prs: []}, more);
  const turn = n => Array.from({length: n}, () => ({turn: "me"}));
  const tabs = more => ({list: slice(Object.assign({repos: [repo("api", {prs: turn(2)}), repo("web")], all: turn(2), chosen: "all",
    mineTab: ":mine", ticketsTab: ":tickets", findings: 0}, more))});
  return Object.assign(part("shell", {kind: "bar", note: "The page's header and tab bar.", draw, frame: "tabs", states: {
    "ok": tabs({}),
    "a repo's tab": tabs({chosen: "web"}),
    "an error": tabs({repos: [repo("api"), repo("web", {error: "HTTP 502 from GitHub"})]}),
    "My PRs with findings": tabs({chosen: ":mine", findings: 3}),
    "My tickets": tabs({chosen: ":tickets"}),
    "the panel: no My PRs, no My tickets": tabs({mineTab: "", ticketsTab: ""}),
    "many repos": tabs({repos: ["api", "web", "worker", "billing", "a-repository-with-a-very-long-name"].map(n => repo(n)), all: []}),
  }}), {slice, mount, status});
})();
