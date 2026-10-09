// ---------- where the tour runs and how it starts: the page's chapters, and the menu-bar panel's in the app's panel ----------
// The maintainer (2026-10-09): "doesn't cover the whole app", then "go, queue them" to "Menu-bar panel: its own short
// walk, shown only in the desktop app". A chapter with where "panel" (ui/tourmenubar/) is walked only in the menu-bar
// icon's panel (/panel), the others only on the page. The app window's menu of chapters offers it too: picked there
// (or its Next), the app opens its panel at #tour/panel. A browser never offers it. The app's panel walks it once by
// itself, at its first open with its tiles shown; the first setup's way in (#tour/main) makes the next open walk it
// again. An address starts the tour (fromHash): #tour the menu of chapters (the app's menu), #tour/<id> a chapter.
// The page's PANEL, tourHas, tourReady, tourShown, startTour, tourFromSettings, topLayer, asleep, litOnPage, state,
// panelErrOpen and panelErrors; native.js' handlers and appHandler.
const tourPlace = (() => {
  const SEEN = "prwatch.panelTour";                     // the app's panel walked its chapter by itself
  const walks = chapter => (chapter.where === "panel") === PANEL;
  const stops = chapter => walks(chapter) ? chapter.stops.filter(tourHas) : [];   // its stops shown here
  const elsewhere = chapter => chapter.where === "panel" && !PANEL && !!appHandler();   // the app's window: its panel walks it
  const offered = chapter => stops(chapter).length > 0 || elsewhere(chapter);
  function begin(chapter) {                             // false: the app's panel walks it, not this page
    if (elsewhere(chapter)) { appHandler().postMessage("panel-tour"); return false; }
    if (PANEL && panelErrOpen) panelErrors(false);      // the panel's Errors view: its tiles back for the walk
    return true;
  }

  const seen = () => { try { return !!localStorage.getItem(SEEN); } catch (e) { return true; } };   // no storage: never by itself
  const keep = () => { try { localStorage.setItem(SEEN, "1"); return true; } catch (e) { return false; } };
  function forget() { try { localStorage.removeItem(SEEN); } catch (e) { /* storage off: nothing kept */ } }
  let waiting = 0;                                      // the first open's wait for the tiles: one at a time
  const stopWaiting = () => { clearInterval(waiting); waiting = 0; };
  function firstOpen() {                                // the app's panel shows: its chapter once, as soon as its tiles do
    if (waiting || !handlers().panel || seen()) return;
    waiting = setInterval(() => {
      if (asleep()) { stopWaiting(); return; }          // closed before: at its next open
      if (tourShown()) { stopWaiting(); keep(); return; }   // walked already: the window's menu sent it here
      if (!tourReady() || !litOnPage(document.querySelector("#panelBody .ptile")) || topLayer()) return;   // a question: after it
      stopWaiting();
      if (keep()) startTour("panel");
    }, 200);
  }

  function fromHash() {                                 // #tour: the app's menu; #tour/main: after the first setup
    const chapter = location.hash.split("/")[1];
    history.replaceState(null, "", location.pathname + location.search);
    if (chapter === "main") forget();
    if (document.getElementById("settings").classList.contains("open") && !document.getElementById("dialog").classList.contains("open")) {
      tourFromSettings(chapter); return;
    }
    let ticks = 0;                                      // once the PRs are drawn: a read of GitHub can take a while
    const wait = setInterval(() => {
      if (++ticks > 900) clearInterval(wait);           // 3 min: start with what is there, or not at all without a server
      if (state && (tourReady() || ticks > 900)) { clearInterval(wait); startTour(chapter); }
    }, 200);
  }

  return {stops, offered, begin, firstOpen, fromHash};
})();
