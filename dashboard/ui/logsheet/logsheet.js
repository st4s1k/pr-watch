// ---------- Logs: one sheet with the tabs Events, Activity and Errors ----------
// The maintainer: "events log needs a design overhaul btw, it shouldn't be a separate window, inconsistent with other
// logs". Events: what the watcher saw on GitHub (events.log); Activity: what pr-watch did under your name
// (ui/activity/); Errors: every error as it happened (errors-history.log). Every tab newest on top; Events and Errors
// take new lines on top as they come (ui/logfollow/), each row in Activity's style (ui/logrow/). The path line names
// the open tab's file. The Errors sheet stays apart, the tracker (one row per error): the tab row links to it with its
// open count. Opens from the header's Logs and Activity links, the panel's Logs row, the app's View > Logs (⌘L) and
// #logs/<tab> (#activity too).
const logSheet = (() => {
  const TABS = {events: "Events", activity: "Activity", errors: "Errors"};
  const TIPS = {events: "What the watcher saw on GitHub: new PRs, pushes, replies, resolved comments",
    activity: "What pr-watch did under your name: review passes, updates, settings changes",
    errors: "Every error as it happened, newest first"};
  const SEVERITY = {critical: ["red", "error"], error: ["red", "error"], warning: ["amber", "error"], info: ["blue", "dot"]};
  const SEVERITIES = Object.keys(SEVERITY).map(s => [s, s[0].toUpperCase() + s.slice(1)]);   // a Severity filter's choices
  const EVERY = 3000;                                   // a new line shows within 3 s
  const $ = id => document.getElementById(id);
  const words = id => $(id).value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const names = (entries, key) => [...new Set(entries.map(e => e[key]).filter(Boolean))].sort((a, b) => Number(a > b) - Number(a < b)).map(n => [n, n]);
  const filterBox = id => `<button type="button" class="ddbox" id="${id}"></button>`;   // ui/dropdown/'s, filled at mount
  let deps = null, views = {}, current = "events", back = null;
  const opened = new Set();                             // the errors whose detail is open: a new line keeps them open
  const shown = () => !!$("logsPanel") && $("logsPanel").classList.contains("open");
  const layer = () => shown() ? $("logsPanel") : null;

  function events(pane) {                               // events.log: Repo, a text filter
    const hay = e => [e.repo, e.number ? "#" + e.number : "", e.text].concat(e.details).join(" ").toLowerCase();
    return {name: "events", file: "events.log", pane, nothing: "Nothing logged yet. What the watcher sees on GitHub shows here.",
      bar: `<label>Repo ${filterBox("eventsRepo")}</label>
        <input type="search" id="eventsFilter" placeholder="Filter: a PR number, a person, a word" aria-label="Filter the events" autocomplete="off" spellcheck="false">`,
      fill: entries => dropdown.filter($("eventsRepo"), names(entries, "repo")),
      shows: e => (!$("eventsRepo").value || e.repo === $("eventsRepo").value) && words("eventsFilter").every(w => hay(e).includes(w)),
      row(e, time) {
        const [colour, icon] = deps.kinds[e.kind] || deps.kinds.other;
        return {icon: deps.icons[icon], colour, at: e.at, href: e.url, external: true, title: e.url ? "Open the PR on GitHub" : "",
          what: (e.repo ? e.repo + (e.number ? ` #${e.number}` : "") + ": " : "") + e.text,
          when: [time, deps.ago(e.at)].concat(e.details).filter(Boolean).join(" · ")};
      }};
  }
  function errors(pane) {                               // errors-history.log: Severity and Source, as the Errors sheet's
    return {name: "errors", file: "errors-history.log", pane, nothing: "No error yet. Each time something fails, it shows here as it happened.",
      bar: `<label>Severity ${filterBox("errorsSeverity")}</label><label>Source ${filterBox("errorsSource")}</label>`,
      fill: entries => dropdown.filter($("errorsSource"), names(entries, "source")),
      shows: e => (!$("errorsSeverity").value || e.severity === $("errorsSeverity").value)
        && (!$("errorsSource").value || e.source === $("errorsSource").value),
      row(e, time) {
        const [colour, icon] = SEVERITY[e.severity] || SEVERITY.error;
        return {icon: deps.icons[icon], colour, at: e.at, what: e.message || "",
          when: [time, deps.ago(e.at), e.severity, e.source, e.repo].filter(Boolean).join(" · "),
          more: e.detail ? `<details data-detail="${e.n}"${opened.has(String(e.n)) ? " open" : ""}><summary>Details</summary>`
            + `<pre>${esc(e.detail)}</pre></details>` : ""};
      }};
  }

  function changed() {                                  // the path line and the Events count follow what was read
    if (!shown()) return;
    $("logsPath").textContent = current === "activity" ? activityTab.path() : views[current].path();
    const count = views.events.count();
    $("logsEventsCount").textContent = count === null ? "" : count;
  }
  function pick(tab) {
    current = tab;
    Object.keys(TABS).forEach(name => {
      const on = name === tab, button = document.querySelector(`[data-logtab="${name}"]`);
      button.classList.toggle("on", on); button.setAttribute("aria-selected", on);
      $("logs-" + name).hidden = !on;
    });
    if (/^#logs(\/|$)/.test(location.hash)) history.replaceState(null, "", "#logs/" + tab);
    if (tab === "activity") void activityTab.load(); else views[tab].shown();
    changed();
  }
  function tick() {                                     // while it is open: the open log's new lines
    if (shown() && views[current]) views[current].follow();
  }
  function open(tab) {
    if (!shown()) back = deps.remember();
    $("logsPanel").classList.add("open"); deps.syncLayers();
    pick(TABS[tab] ? tab : current);
    $("logsTitle").focus();
  }
  function close() {
    if (!shown()) return false;
    $("logsPanel").classList.remove("open"); deps.syncLayers();
    if (fromHash(location.hash)) history.replaceState(null, "", location.pathname + location.search);
    deps.giveBack(back); back = null;
    return true;
  }
  function refresh() { if (shown() && current === "activity") void activityTab.load(); }   // the page read the server again
  function fromHash(hash) {                             // #logs, #logs/<tab>, #activity: the tab; else null
    const found = /^#logs(?:\/(\w+))?$/.exec(hash || "");
    return hash === "#activity" ? "activity" : found ? (TABS[found[1]] ? found[1] : "events") : null;
  }
  function errorsLink(summary) {                        // the Errors sheet, with its open count
    const open = (summary || {}).open || 0;
    $("logsErrorsLink").textContent = `Errors · ${open || "none"} open`;
  }

  // The sheet's frame after the page's, its links, the open errors from the store. given: the page's {remember,
  // giveBack, syncLayers, top (its top layer), toast, local (on the Mac itself), icons, kinds (Recent's icon per
  // event), ago, whenAgo, keepFocus, openRelease, openSettings, showWhatsNew, openErrors}
  function mount(given) {
    deps = given;
    const frame = document.createElement("div");
    frame.className = "modal"; frame.id = "logsPanel";
    frame.innerHTML = `<div class="sheet" role="dialog" aria-modal="true" aria-labelledby="logsTitle">
      <div class="errhead"><div><h2 id="logsTitle" tabindex="-1">Logs</h2><div class="path" id="logsPath"></div></div>
        <button id="logsClose">Close</button></div>
      <div class="ltabs links"><div role="tablist" aria-label="Logs">${Object.entries(TABS).map(([name, label]) =>
        `<button class="tab" role="tab" data-logtab="${name}" aria-controls="logs-${name}" title="${TIPS[name]}">${label}`
        + (name === "events" ? '<span class="n" id="logsEventsCount"></span>' : "") + "</button>").join("")}</div>
        <span class="spacer"></span><button class="linkbtn" id="logsErrorsLink" title="The Errors sheet: each error once, how often and when, Acknowledge, and the health check">Errors</button></div>
      ${Object.keys(TABS).map(name => `<div class="lpane" id="logs-${name}" role="tabpanel" aria-label="${TABS[name]}" hidden></div>`).join("")}</div>`;
    document.body.appendChild(frame);
    const follow = {toast: deps.toast, local: deps.local, changed};
    views = {events: logFollow.create(events($("logs-events")), follow), errors: logFollow.create(errors($("logs-errors")), follow)};
    dropdown.filter($("errorsSeverity"), SEVERITIES); ["eventsRepo", "errorsSource"].forEach(id => dropdown.filter($(id), []));
    activityTab.mount($("logs-activity"), {icons: deps.icons, whenAgo: deps.whenAgo, remember: deps.remember,
      keepFocus: deps.keepFocus, openRelease: deps.openRelease, openSettings: () => { close(); deps.openSettings(); }, showWhatsNew: deps.showWhatsNew, title: () => $("logsTitle"), changed});
    frame.addEventListener("toggle", e => {             // toggle does not bubble: caught on the way down
      if (e.target.dataset && e.target.dataset.detail) opened[e.target.open ? "add" : "delete"](e.target.dataset.detail);
    }, true);
    frame.addEventListener("click", e => { if (e.target === frame) close(); });
    document.addEventListener("keydown", e => {         // Escape closes it when it is on top; before the page's own keys
      if (e.key === "Escape" && !e.defaultPrevented && deps.top() === frame && close()) { e.preventDefault(); e.stopImmediatePropagation(); }
    });
    frame.querySelectorAll("[data-logtab]").forEach(b => b.onclick = () => { if (b.dataset.logtab !== current) pick(b.dataset.logtab); });
    $("logsClose").onclick = close;
    $("logsErrorsLink").onclick = () => { close(); deps.openErrors(); };
    if ($("logsBtn")) $("logsBtn").onclick = () => open("events");
    if ($("activityBtn")) $("activityBtn").onclick = () => open("activity");
    if ($("panelLogs")) $("panelLogs").href = api.url("/") + "#logs/events";   // the app opens the dashboard there
    store.subscribe("errors", errorsLink);
    whileShown(tick, EVERY);                            // native.js: nothing while the page is hidden
    const asked = fromHash(location.hash);
    if (asked) setTimeout(() => open(asked));           // once the page's script has run: open() uses its parts
  }
  return {mount, open, close, shown, layer, refresh, fromHash, tab: () => current, views: () => views, SEVERITIES};
})();
