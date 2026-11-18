// ---------- the start guard: a page that cannot start says so ----------
// Its own script, before every other one, so an error there cannot stop it. After the start it still
// reports each error to Errors, with no line. Until the page has its first data
// (pageStarted(), from render()): an error, or no data 10 s after the page first shows, puts the line over the grey cards
// ("The page could not start: …", with Reload; in the menu-bar panel its red banner), leaves one record in Errors and
// tells the app's window, which loads the page once more and then says it itself.
(() => {
  const WAIT = 10000;                                  // ms of showing with no first data
  const PANEL = location.pathname === "/panel";
  const BENIGN = /^ResizeObserver loop/;              // the browser's own notice, no failure
  let started = false, said = "", timer = 0;

  function appWindow() { return window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.app; }
  function token() {
    const given = new URLSearchParams(location.search).get("t");
    try { return given || sessionStorage.getItem("pr-watch-token") || ""; } catch (e) { return given || ""; }
  }
  function element(tag, text, props) { return Object.assign(document.createElement(tag), {textContent: text}, props); }
  function reload() { location.reload(); }

  function show(line) {                                // the cover's box, or the panel's banner
    if (!document.getElementById("cover")) {            // the page's frame never drew (ui/shell): the line alone, on top
      const box = element("div", line + " ", {className: "banner show", id: "startFailed"});
      box.append(element("button", "Reload", {id: "startReload", onclick: reload}));
      document.body.prepend(box);
      return;
    }
    if (PANEL) {
      const banner = document.getElementById("banner");
      banner.className = "banner show";
      banner.replaceChildren(element("span", line + " "), element("button", "Reload", {id: "startReload", onclick: reload}));
      return;
    }
    document.getElementById("cover").hidden = false;
    document.body.classList.add("covered");
    for (const id of ["coverSpin", "coverRetry", "coverLog"]) document.getElementById(id).hidden = true;
    document.getElementById("coverLine").textContent = line;
    document.getElementById("coverSub").textContent = "Reload loads it again; the error is in Errors.";
    const button = document.getElementById("coverReload");
    button.hidden = false;
    button.onclick = reload;
  }
  function hide() {
    if (!document.getElementById("cover")) return;
    if (PANEL) { const banner = document.getElementById("banner"); if (banner.querySelector("#startReload")) banner.className = "banner"; return; }
    const button = document.getElementById("coverReload");   // the cover itself: the page's own (renderCover) from now on
    if (button) button.hidden = true;
  }

  function report(message, stack, late) {                    // one record in Errors per distinct message (the server counts repeats)
    fetch("/api/page-error?t=" + encodeURIComponent(token()), {method: "POST", headers: {"Content-Type": "application/json"},
      body: JSON.stringify({message, stack: stack || "", late: !!late, page: PANEL ? "panel" : "dashboard"})}).catch(() => {});
  }
  function fail(message, stack) {                      // before the start: said once, the first cause is the one that matters
    if (started) return report(message || "no message", stack, true);   // after it: reported, no cover, no Reload
    if (said) return;
    said = message || "no message";
    const line = "The page could not start: " + said;
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", () => started || show(line));
    else show(line);
    const handler = appWindow();
    if (handler) handler.postMessage({pageFailed: said});
    report(said, stack);
  }

  addEventListener("error", e => {
    if (!BENIGN.test(e.message || "")) fail(e.message, e.error && e.error.stack);
  });
  addEventListener("unhandledrejection", e => {
    const reason = e.reason;
    if (reason && reason.name === "AbortError") return;   // a fetch aborted on purpose (terminal closed, page reloading): no failure
    fail(reason && reason.message || String(reason), reason && reason.stack);
  });
  function arm() {                                     // the 10 s count only while the page shows (a hidden one reads later)
    if (started || said || timer || document.hidden) return;
    timer = setTimeout(() => fail("no data " + WAIT / 1000 + " s after opening"), WAIT);
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && timer) { clearTimeout(timer); timer = 0; }
    arm();
  });
  arm();

  window.pageFailed = () => !!said && !started;        // its line is up: the page's cover leaves it there
  window.pageStarted = () => {                         // the first data is on the page: the guard is done
    if (started) return;
    started = true;
    clearTimeout(timer);
    hide();
    const handler = appWindow();
    if (handler) handler.postMessage("page-started");
  };
})();
