// ---------- the page shell: the header row, the controls, the two columns and the tabs row ----------
// skeleton() is drawn once into #page, before the page's script looks anything up; the parts not yet moved into ui/ fill
// their elements by id, so the frame is never drawn again over them. Tabs is its one live part: the repo
// tabs, from the store's "tabs" slice. The same frame serves /panel, which shows its own pieces of it.
const pageShell = (() => {
  const {html, render} = htmPreact;
  const power = () => html`<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M8 1.8v6"/><path d="M4.6 4a5.2 5.2 0 1 0 6.8 0"/></svg>`;

  const header = title => html`<header>
    <div class="titlebox"><h1 id="title">${title}</h1><span class="owner" id="owner"></span></div>
    <div class="chip grey" id="chip" title="">
      <svg class="ring" id="ring" viewBox="0 0 22 22" aria-hidden="true"><circle class="bg" cx="11" cy="11" r="8"/>
        <circle class="fg" id="ringFg" cx="11" cy="11" r="8" stroke-dasharray="50.27" stroke-dashoffset="0"/></svg>
      <span class="hand" aria-hidden="true"></span><span class="text" id="chipText">…</span><span class="next" id="chipNext"></span>
      <div class="every" id="everyPick">
        <button id="everyBtn" aria-haspopup="true" aria-expanded="false" aria-controls="everyMenu"></button>
        <div class="menu" id="everyMenu" role="group" aria-label="Checking: working hours and how often" title="" hidden>
          <div class="msec" id="hoursHead">Working hours<${switchHelp.Circle} id="working_hours"/></div>
          <div class="hours" id="autoHours" role="group" aria-label="Working hours">
            <label class="switch small" id="hoursSw"><input type="checkbox" id="hoursOn" aria-label="Working hours"/><span class="track"></span></label>
            <span class="times" id="hoursTimes"><input id="hoursFrom" aria-label="Working hours from (24 h)" inputmode="numeric" maxlength="5" autocomplete="off" spellcheck=${false}/>
            <span aria-hidden="true">–</span>
            <input id="hoursTo" aria-label="Working hours to (24 h)" inputmode="numeric" maxlength="5" autocomplete="off" spellcheck=${false}/></span>
            <span class="state" id="hoursState"></span>
          </div>
          <div id="everyLists"></div>
        </div>
      </div>
    </div>
    <div class="hright">
      <span id="needsYou"></span>
      <button class="updbtn" id="updBtn"></button>
      <button class="version" id="versionBtn"></button>
      <button class="coffee" id="coffeeBtn" hidden></button>
      <div class="themepick">
        <button class="gear themebtn" id="themeBtn" aria-haspopup="menu" aria-expanded="false" aria-controls="themeMenu"></button>
        <div class="menu" id="themeMenu" role="menu" aria-label="Theme" hidden></div>
      </div>
      <button class="gear" id="gearBtn" title="Settings: everything in config.json" aria-label="Settings">⚙</button>
    </div>
  </header>`;

  const controls = () => html`<div class="controls" id="controls">
    <button id="runBtn" class="primary">Check now</button>
    <span class="sep"></span>
    <label class="switch" id="notifySw">
      <input type="checkbox" id="notify" aria-label="Notifications"/><span class="track"></span><span>Notifications<${switchHelp.Circle} id="notifications"/></span>
    </label>
    <span class="sep swsep"></span>
    <span class="auto">
      <label class="switch" id="autoSw">
        <input type="checkbox" id="autoReview" aria-label="Automatic review"/><span class="track"></span><span>Automatic review<${switchHelp.Circle}
          id="auto_review"/><span class="autocount" id="autoCount"></span></span>
      </label>
    </span>
    <span class="sep powsep"></span>
    <button id="powerBtn" class="power danger" aria-label="Shut down">${power()}</button>
  </div>`;

  // the strips and the banner under the controls, then the menu-bar panel's own pieces (hidden on the dashboard)
  const notices = () => html`
    <div class="strip off" id="offStrip"><span id="offText"></span><span class="spacer"></span><button id="stripPower" class="power on">${power()}<span>Power on</span></button></div>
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

  const tabRow = () => html`<div class="tabrow"><nav class="tabs" id="tabs" aria-label="Repos"></nav>
    <span class="links">
      <button class="linkbtn" id="eventsLog" data-logs="events" title="What the watcher saw on GitHub, in the Logs window">Events log</button>
      <button class="linkbtn" id="actionsLog" data-logs="actions" title="What pr-watch did under your name, in the Logs window">Actions log</button>
      <button class="linkbtn" id="checkUpd" title="Look for a new version of this tool now">Check for updates</button>
      <button class="linkbtn" id="activityBtn" title="Everything pr-watch did under your name: review passes, updates, settings">Activity</button>
      <button class="linkbtn" id="sessionsBtn" title="Every Claude session PR Watch started, live or ended, and any rogue one">Sessions</button>
      <button class="linkbtn" id="errorsBtn" title="Every error pr-watch ran into, once each, with how often and when, and its health">Errors</button>
    </span></div>`;

  // the two columns: the PRs, and the side (Review queue, Repos, Recent); the cover over both says why they are grey
  const columns = () => html`<div class="grid">
    <div class="cover" id="cover" hidden><div class="coverbox"><span class="spin" id="coverSpin" aria-hidden="true"></span><span id="coverLine" role="status"></span><span class="sub" id="coverSub"></span><button id="coverRetry" hidden title="Check now: the watcher reads GitHub again">Retry</button><button id="coverLog" hidden title="The dashboard's log, where it says why it stopped">Open the log</button><button id="coverReload" hidden title="Load the page again">Reload</button></div></div>
    <div class="prsbox"><section id="prs" aria-label="Open PRs"></section></div>
    <div class="side">
      <section id="lineBox"><h2>Review queue</h2><div class="panel rline" id="lineList"></div></section>
      <section><h2>Repos</h2><div class="panel repos" id="repoList"></div></section>
      <section><h2>Recent</h2><div class="panel"><nav class="pager" id="pager" aria-label="Recent pages" hidden></nav><div class="timeline" id="timeline"></div></div></section>
    </div>
  </div>`;

  const panelFoot = () => html`<div class="pmenu" id="panelFoot" role="group" aria-label="More">
    <div class="pgroup" id="panelSwitches"><label class="switch" id="panelRebaseSw"><input type="checkbox" data-switch="auto-rebase" aria-label="Auto-rebase my PRs"/><span class="track"></span><span>Auto-rebase my PRs<${switchHelp.Circle} id="auto_rebase"/></span></label><label class="switch" id="panelMineReviewSw"><input type="checkbox" data-switch="mine-review" aria-label="Auto-review my PRs"/><span class="track"></span><span>Auto-review my PRs<${switchHelp.Circle} id="mine_review"/></span></label></div>
    <div class="pgroup">
      <a class="mi" id="panelDash">Open the dashboard<kbd>⌘D</kbd></a>
      <button class="mi" id="panelLogs" data-logs="events" title="What the watcher saw and what pr-watch did, in the Logs window">Logs</button>
      <button class="mi" id="panelErrors" title="The open errors, with their fix, here in the panel">Errors</button>
      <a class="mi" id="panelSessions" title="Every Claude session PR Watch started, live or ended, and any rogue one, in the dashboard">Sessions</a>
      <a class="mi" id="panelSettings">Settings…<kbd>⌘,</kbd></a>
    </div>
    <div class="pgroup" id="panelQuitRow" hidden><button class="mi" id="panelQuit" title="Quit PR Watch: checks, reviews and updates stop until you open it again">Quit<kbd>⌘Q</kbd></button></div>
  </div>`;

  const skeleton = title => html`${header(title)}${controls()}${notices()}${tabRow()}${columns()}${panelFoot()}`;

  function Tabs({list, onChoose}) {                    // list: slice()'s tabs; onChoose(key)
    return list.map(t => html`<button class=${"tab" + (t.on ? " on" : "")} key=${t.key} data-tab=${t.key} title=${t.title}
      onClick=${() => onChoose(t.key)}>${t.label}${t.err && html`<span class="badge err" title="GitHub error">!</span>`}${
      t.mine > 0 && html`<span class="badge me" title="your turn">${t.mine}</span>`}${
      t.findings > 0 && html`<span class="badge" title="PRs with open findings">${t.findings}</span>`}</button>`);
  }

  // The tabs: All, each repo (the ones with an error first) and, but in the panel, My PRs. repos: the status's repos;
  // all: every PR of All; chosen: the open tab; mineTab: My PRs' key, or "" where it has none; findings: My PRs' badge
  const yours = prs => prs.filter(p => p.turn === "me").length;
  const slice = ({repos, all, chosen, mineTab, findings}) => [
    {key: "all", label: "All ", err: repos.some(r => r.error), mine: yours(all)},
    ...[...repos].sort((a, b) => (b.error ? 1 : 0) - (a.error ? 1 : 0))
      .map(r => ({key: r.name, label: r.name + " ", err: !!r.error, mine: yours(r.prs || [])})),
    ...mineTab ? [{key: mineTab, label: findings ? "My PRs " : "My PRs", findings,
      title: "Your own open PRs, and a private review of each: nothing of it goes to GitHub"}] : [],
  ].map(t => Object.assign({on: t.key === chosen, err: false, mine: 0, findings: 0, title: undefined}, t));

  const draw = (el, {list, onChoose = () => {}}) => render(html`<${Tabs} list=${list} onChoose=${onChoose}/>`, el);

  function mount(page, onChoose) {                     // the frame into page (the page's title in it), then the tabs
    render(skeleton(document.title), page);
    store.subscribe("tabs", list => draw(document.getElementById("tabs"), {list, onChoose}));
  }

  const repo = (name, more = {}) => Object.assign({name, prs: []}, more);
  const turn = n => Array.from({length: n}, () => ({turn: "me"}));
  const tabs = more => ({list: slice(Object.assign({repos: [repo("api", {prs: turn(2)}), repo("web")], all: turn(2), chosen: "all",
    mineTab: ":mine", findings: 0}, more))});
  return Object.assign(part("shell", {draw, frame: "tabs", states: {
    "ok": tabs({}),
    "a repo's tab": tabs({chosen: "web"}),
    "an error": tabs({repos: [repo("api"), repo("web", {error: "HTTP 502 from GitHub"})]}),
    "My PRs with findings": tabs({chosen: ":mine", findings: 3}),
    "the panel: no My PRs": tabs({mineTab: ""}),
    "many repos": tabs({repos: ["api", "web", "worker", "billing", "a-repository-with-a-very-long-name"].map(n => repo(n)), all: []}),
  }}), {slice, mount});
})();
