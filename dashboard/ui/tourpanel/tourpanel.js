// ---------- the tour's panels: a stop in a panel or a menu opens it, and the tour closes it before the next ----------
// The maintainer (2026-10-09): "doesn't cover the whole app", then "go, queue them" to "the tour opens each one, walks
// it, then closes it". A stop's panel (ui/tourchapters/: panel) is one of PANELS, opened and closed by the page's own
// functions, which only read; the tour presses nothing in it, and it is inert while the tour shows (index.html's
// syncLayers). A panel whose button is not shown has no stop. The page's openEveryMenu, closeEveryMenu, showWhatsNew,
// closeDialog, openThemeMenu, closeThemeMenu, openErrors, closeErrors, errorsOpen, errorsData, litOnPage and
// tourTargets; logSheet, activityTab and sessionSheet.
const tourPanel = (() => {
  const $ = id => document.getElementById(id);
  const whatsNewShown = () => $("dialog").classList.contains("open") && $("dlgTitle").textContent === "What's new";
  const logs = tab => ({opener: tab === "events" ? "logsBtn" : "activityBtn", open: () => logSheet.open(tab), close: () => logSheet.close(),
    shown: () => logSheet.shown() && logSheet.tab() === tab});
  // opener: its button's id; drawn: its parts are there before it opens (a menu), so a part its state hides has no
  // stop; ready: what it reads came in (until then its stop waits, ui/tourchapters/' examples too)
  const PANELS = {
    every: {opener: "everyBtn", drawn: true, open: () => openEveryMenu(true), close: () => closeEveryMenu(false), shown: () => !$("everyMenu").hidden},
    whatsnew: {opener: "versionBtn", open: () => showWhatsNew(), close: () => closeDialog(), shown: whatsNewShown},
    theme: {opener: "themeBtn", drawn: true, open: () => openThemeMenu(), close: () => closeThemeMenu(false), shown: () => !$("themeMenu").hidden},
    logs: Object.assign(logs("events"), {ready: () => logSheet.views().events.count() !== null}),
    activity: Object.assign(logs("activity"), {ready: () => activityTab.data() !== null}),
    sessions: {opener: "sessionsBtn", open: () => sessionSheet.open(), close: () => sessionSheet.close(), shown: () => sessionSheet.shown(),
      ready: () => sessionSheet.read()},
    did: {open: () => didPanel.sample(), close: () => didPanel.close(), shown: () => didPanel.shown()},   // no button: the panel's own demo
    errors: {opener: "errorsBtn", open: () => openErrors(), close: () => closeErrors(), shown: () => errorsOpen(), ready: () => errorsData !== null},
  };
  let opened = null;                                    // the panel the tour opened: its name

  function show(step) {                                 // the step's panel open, the one before closed; none: all closed
    const want = step && step.panel || null;
    if (opened && opened !== want && PANELS[opened].shown()) PANELS[opened].close();
    opened = want;
    if (want && !PANELS[want].shown()) PANELS[want].open();   // also once a tap closed it
  }
  function has(step) {                                  // its opener shown; in a menu, its parts drawn and not hidden
    const panel = PANELS[step.panel];
    return !!panel && (!panel.opener || litOnPage($(panel.opener))) && (!panel.drawn || [].concat(step.at)
      .every(sel => (el => !!el && getComputedStyle(el).display !== "none")(document.querySelector(sel))));
  }
  const ready = step => !(step && step.panel && PANELS[step.panel].ready) || PANELS[step.panel].ready();
  function reveal(step) {                               // its part out of the window (the reader cannot scroll it): in view
    const el = step.panel && tourTargets(step)[0], box = el && el.getBoundingClientRect();
    if (box && (box.top < 0 || box.bottom > innerHeight)) el.scrollIntoView({block: "nearest"});
  }

  return {show, has, ready, reveal};
})();
