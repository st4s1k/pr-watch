/* The theme, set here before the page paints. Shared by the pages like common.js: the server inlines it into the
   <head> of each page with the COMMON_JS slot, so the names here are the page's too.
   pr-watch keeps the theme (<state_dir>/ui.json): the server puts it into UI_SAVED in every page it serves, so a page
   on a new port (after a restart), the panel, a tab and the phone agree. The browser's storage belongs to the port:
   it is only the copy for a page served without one. It can be off or throw (private windows, blocked site data):
   every read and write is wrapped, and the page works without it.
   The themes come in families: a family has a theme for each mode it has (Light, Dark), and Auto when it has both
   (its Light by day, its Dark by night, as macOS is set). <html data-theme> is the theme painted: an Auto's Light or
   Dark, set again when macOS switches.
   ui.json keeps the motion too (Reduce animations): <html data-motion="reduce"|"full">, below the theme. Not set, it
   is macOS's Reduce motion; a choice, On or Off, wins over macOS. */

const UI_SAVED = /*{{UI}}*/null;                        // {"theme": "cosmic"} from the server, or {} / null
const THEME_FAMILIES = [                                // the pickers' order; a new family is one more row
  {id: "plain", name: "Plain", hint: "no colour of its own"},
  {id: "github", name: "GitHub", hint: "GitHub's own colours"},
  {id: "spring", name: "Spring", hint: "Spring Boot green"},
  {id: "ocean", name: "Ocean Breeze", hint: "light blue"},
  {id: "cosmic", name: "Cosmic", hint: "calm night blue"},
  {id: "steampunk", name: "Steampunk", hint: "metals on gunmetal"},
];
const THEME_MODES = [{id: "light", name: "Light"}, {id: "dark", name: "Dark"}, {id: "auto", name: "Auto"}];
const THEMES = [                                        // every theme kept in ui.json: its family and mode (old ids stay)
  {id: "light", name: "Light", family: "plain", mode: "light"},
  {id: "dark", name: "Dark", family: "plain", mode: "dark"},
  {id: "auto", name: "Auto", family: "plain", mode: "auto"},
  {id: "githublight", name: "GitHub Light", family: "github", mode: "light"},
  {id: "githubdark", name: "GitHub Dark", family: "github", mode: "dark"},
  {id: "githubauto", name: "GitHub Auto", family: "github", mode: "auto"},
  {id: "spring", name: "Spring", family: "spring", mode: "light"},
  {id: "springnight", name: "Spring Night", family: "spring", mode: "dark"},
  {id: "springauto", name: "Spring Auto", family: "spring", mode: "auto"},
  {id: "ocean", name: "Ocean Breeze", family: "ocean", mode: "light"},
  {id: "cosmic", name: "Cosmic", family: "cosmic", mode: "dark"},
  {id: "steampunk", name: "Steampunk", family: "steampunk", mode: "dark"},
];
const THEME_KEY = "prwatch.theme";
const THEME_ICON = {                                    // the header's button: the theme's mode
  auto: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="5.5"/><path d="M8 2.5v11a5.5 5.5 0 0 0 0-11z" fill="currentColor" stroke="none"/></svg>',
  light: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M3.4 12.6l1.1-1.1M11.5 4.5l1.1-1.1"/></svg>',
  dark: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M13.2 10.1A5.6 5.6 0 0 1 5.9 2.8a5.6 5.6 0 1 0 7.3 7.3z"/></svg>',
};

// ---------- the families: what each has, and what an Auto paints ----------
function themeById(id) { return THEMES.find(t => t.id === id); }
function themeKnown(id) { return !!themeById(id); }
function themeName(id) { return (themeById(id) || themeById("auto")).name; }
function themeIcon(id) { const theme = themeById(id) || themeById("auto"); return THEME_ICON[theme.mode]; }
function themeFamilyOf(id) { const theme = themeById(id) || themeById("auto"); return THEME_FAMILIES.find(f => f.id === theme.family); }
function themeIn(family, mode) { const theme = THEMES.find(t => t.family === family && t.mode === mode); return theme ? theme.id : null; }
function themeModes(family) { return THEME_MODES.filter(m => themeIn(family, m.id)); }   // the modes it has, in order
function themeHow(id) {                                 // a theme in words: its name; an Auto what it shows
  const theme = themeById(id);                          // "Auto: Spring by day, Spring Night by night, as macOS"
  return !theme || theme.mode !== "auto" ? themeName(id)
    : `Auto: ${themeName(themeIn(theme.family, "light"))} by day, ${themeName(themeIn(theme.family, "dark"))} by night, as macOS`;
}
function themeDark() {                                  // macOS is set to Dark (the page follows it)
  try { return matchMedia("(prefers-color-scheme: dark)").matches; } catch (e) { return false; }
}
function themeShown(id) {                               // the theme painted: an Auto is its family's Light by day, Dark by night
  const theme = themeById(id) || themeById("auto");
  return theme.mode === "auto" ? themeIn(theme.family, themeDark() ? "dark" : "light") : theme.id;
}

// ---------- the choice: kept by pr-watch, shown before the page paints ----------
function themeFromUrl() {                               // ?theme=cosmic shows that theme without saving it
  try { const id = new URLSearchParams(location.search).get("theme"); return themeKnown(id) ? id : null; }
  catch (e) { return null; }
}
let themeKept = UI_SAVED && themeKnown(UI_SAVED.theme) ? UI_SAVED.theme : null;   // pr-watch's, as last read
let themeSend = null;                                   // the page's way to keep a choice with pr-watch: keys => promise
let themePickedAt = 0;                                  // a choice seen here: an answer asked before it does not undo it
let themeApplied = "auto";                              // the theme the page is in (an Auto: painted by macOS's mode)
function themeLocal() {
  try { const id = localStorage.getItem(THEME_KEY); return themeKnown(id) ? id : null; }
  catch (e) { return null; }                            // storage off
}
function themeSaved() { return themeKept || themeLocal() || "auto"; }
function themeChoice() { return themeFromUrl() || themeSaved(); }
function applyTheme(id) {
  themeApplied = themeKnown(id) ? id : "auto";
  try { document.documentElement.setAttribute("data-theme", themeShown(themeApplied)); } catch (e) { /* no DOM */ }
}
function themeKeep(keys) {                              // pr-watch keeps what the page picked ({theme} or {motion}): true once kept
  return themeSend ? Promise.resolve().then(() => themeSend(keys)).then(a => !!(a && a.ok), () => false) : Promise.resolve(false);
}
function setTheme(id) {                                 // the picker's choice: shown now, kept by pr-watch and this browser
  if (!themeKnown(id)) return false;
  applyTheme(id);
  themeKept = id; themePickedAt = Date.now();
  const sent = themeKeep({theme: id});
  try {
    if (themeFromUrl()) {                               // the link's ?theme= no longer wins
      const url = new URL(location.href); url.searchParams.delete("theme");
      history.replaceState(history.state, "", url.pathname + url.search + url.hash);
    }
  } catch (e) { /* keep the URL */ }
  try { localStorage.setItem(THEME_KEY, id); } catch (e) { /* pr-watch keeps it */ }
  return sent;                                          // true once pr-watch kept it
}
function themeFollow(ui, asked) {                       // an answer of the server asked at `asked`: a theme chosen in another page
  const id = ui && themeKnown(ui.theme) ? ui.theme : null;
  if (!id || id === themeKept || !(asked > themePickedAt)) return false;
  themeKept = id;
  try { localStorage.setItem(THEME_KEY, id); } catch (e) { /* the copy only */ }
  if (!themeFromUrl()) applyTheme(id);
  return true;
}
function themeStart(send) {                             // the page can post now: a theme kept only in this browser
  themeSend = send;                                     // (from before pr-watch kept it) moves to pr-watch, once
  const local = themeLocal();
  if (UI_SAVED && !themeKept && local) { themeKept = local; Promise.resolve().then(() => send({theme: local})).catch(() => {}); }
  else if (themeKept) { try { localStorage.setItem(THEME_KEY, themeKept); } catch (e) { /* the copy only */ } }
}
applyTheme(themeChoice());
try {                                                   // macOS switched between Light and Dark: an Auto follows
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => applyTheme(themeApplied));
} catch (e) { /* no media queries */ }
try {                                                   // another tab picked a theme: follow it
  window.addEventListener("storage", e => {
    if (e.key !== THEME_KEY || !themeKnown(e.newValue)) return;
    themeKept = e.newValue; themePickedAt = Date.now();
    if (!themeFromUrl()) applyTheme(e.newValue);
  });
} catch (e) { /* no window events */ }

// ---------- the motion: Reduce animations, macOS's until the user sets it ----------
const MOTION_MAC = "(prefers-reduced-motion: reduce)";
const motionOf = ui => ui && /^(reduce|full)$/.test(ui.motion) ? ui.motion : null;   // the kept motion of a ui.json, if it has one
let motionKept = motionOf(UI_SAVED);                    // pr-watch's, as last read
let motionPickedAt = 0;                                 // a choice seen here: an answer asked before it does not undo it
function motionMac() {
  try { return matchMedia(MOTION_MAC).matches; } catch (e) { return false; }
}
function motionReduced() { return motionKept ? motionKept === "reduce" : motionMac(); }
function applyMotion() {                                // common.css stills everything under data-motion="reduce"
  try {
    document.documentElement.setAttribute("data-motion", motionReduced() ? "reduce" : "full");
    document.dispatchEvent(new Event("motionchange"));  // the Settings switch draws itself again
  } catch (e) { /* no DOM */ }
}
function setMotion(reduce) {                            // the switch: shown now, kept by pr-watch; true once kept
  motionKept = reduce ? "reduce" : "full"; motionPickedAt = Date.now();
  applyMotion();
  return themeKeep({motion: motionKept});
}
function motionFollow(ui, asked) {                      // an answer of the server asked at `asked`: a choice made in another page
  const kept = motionOf(ui);
  if (!kept || kept === motionKept || !(asked > motionPickedAt)) return false;
  motionKept = kept; applyMotion();
  return true;
}
applyMotion();
try { matchMedia(MOTION_MAC).addEventListener("change", applyMotion); } catch (e) { /* no media queries */ }
