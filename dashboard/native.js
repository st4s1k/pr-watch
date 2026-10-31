// ---------- native: the pages behave as a Mac app's, not as a web page in a window ----------
// Shared by every page after common.js. Nothing runs while the page is hidden (its timers wait for it to show); in the
// app's windows no web context menu (Reload, Inspect Element), the window's background follows the theme, and the
// menu bar's commands reach the page through one table (prwatchMenu).
function handlers() { return window.webkit && window.webkit.messageHandlers || {}; }   // the app's (a browser: none)
function appHandler() { return handlers().app; }       // the app's window
function inApp() { return !!(handlers().app || handlers().panel); }   // the app's window or its panel

const shownTimers = new Set();                         // {fn, ms, id}: each runs only while the page shows
function whileShown(fn, ms) {                          // setInterval that stops while the page is hidden
  const timer = {fn, ms, id: document.hidden ? 0 : setInterval(fn, ms)};
  shownTimers.add(timer);
  return () => { clearInterval(timer.id); shownTimers.delete(timer); };
}
document.addEventListener("visibilitychange", () => shownTimers.forEach(timer => {
  clearInterval(timer.id);
  timer.id = document.hidden ? 0 : setInterval(timer.fn, timer.ms);
}));

const OWN_MENU = "input, textarea, [contenteditable], a[href]";   // the system's menu stays: text to edit, a link
document.addEventListener("contextmenu", e => {
  if (!inApp() || e.target.closest(OWN_MENU) || String(getSelection())) return;   // selected text: Copy, Look Up
  e.preventDefault();
});

function focusSearch() {                               // the search field that shows (the Events filter)
  const field = [...document.querySelectorAll('input[type="search"]')]
    .find(el => el.getClientRects().length && !el.closest("[inert]"));
  if (field) { field.focus(); field.select(); }
  return !!field;
}
const MENU = {                                         // the app's menu bar: what each command does in the page
  find: () => focusSearch() || typeof openSettings === "function" && (openSettings(), true),   // no search here: Settings has one
  logs: () => typeof logSheet === "object" && (logSheet.open("events"), true),   // the Logs sheet (ui/logsheet/)
  updates: () => !!document.getElementById("checkUpd") && (document.getElementById("checkUpd").click(), true),
};
window.prwatchMenu = name => !!(MENU[name] && MENU[name]());   // false: nothing to do here (the app beeps)

function tellBackground() {                            // the app paints its window in the page's colour
  const handler = appHandler();
  if (handler) handler.postMessage({painted: getComputedStyle(document.body).backgroundColor});
}
addEventListener("load", tellBackground);            // not after a frame: a page off screen draws none
new MutationObserver(tellBackground).observe(document.documentElement, {attributes: true, attributeFilter: ["data-theme"]});
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", tellBackground);   // Auto follows macOS
