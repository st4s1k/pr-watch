/* The theme, set here before the page paints. Shared by the pages like common.js: the server inlines it into the
   <head> of each page with the COMMON_JS slot, so the names here are the page's too.
   pr-watch keeps the theme (<state_dir>/ui.json): the server puts it into UI_SAVED in every page it serves, so a page
   on a new port (after a restart), the panel, a tab and the phone agree. The browser's storage belongs to the port:
   it is only the copy for a page served without one. It can be off or throw (private windows, blocked site data):
   every read and write is wrapped, and the page works without it.
   The themes come in families: a family has a theme for each mode it has (Light, Dark), and Auto when it has both
   (its Light by day, its Dark by night, as macOS is set). <html data-theme> is the theme painted: an Auto's Light or
   Dark, set again when macOS switches. */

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
const THEME_ICON = {                                    // the header's button: a theme's own, else its family's
  auto: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="5.5"/><path d="M8 2.5v11a5.5 5.5 0 0 0 0-11z" fill="currentColor" stroke="none"/></svg>',
  light: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M3.4 12.6l1.1-1.1M11.5 4.5l1.1-1.1"/></svg>',
  dark: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M13.2 10.1A5.6 5.6 0 0 1 5.9 2.8a5.6 5.6 0 1 0 7.3 7.3z"/></svg>',
  github: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="4" cy="3.6" r="1.7"/><circle cx="4" cy="12.4" r="1.7"/><circle cx="12" cy="12.4" r="1.7"/><path d="M4 5.3v5.4M12 10.7V6.6a2 2 0 0 0-2-2H7.6"/><path d="M9.2 3l-1.6 1.6 1.6 1.6"/></svg>',
  ocean: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M1.5 6.2c1.6 0 1.6-1.7 3.25-1.7S6.4 6.2 8 6.2s1.6-1.7 3.25-1.7 1.65 1.7 3.25 1.7"/><path d="M1.5 11c1.6 0 1.6-1.7 3.25-1.7S6.4 11 8 11s1.6-1.7 3.25-1.7 1.65 1.7 3.25 1.7"/></svg>',
  cosmic: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M6.5 1.8c.5 2.9 1.4 3.8 4.3 4.3-2.9.5-3.8 1.4-4.3 4.3-.5-2.9-1.4-3.8-4.3-4.3 2.9-.5 3.8-1.4 4.3-4.3z"/><path d="M12 9.6c.25 1.4.7 1.85 2.1 2.1-1.4.25-1.85.7-2.1 2.1-.25-1.4-.7-1.85-2.1-2.1 1.4-.25 1.85-.7 2.1-2.1z"/></svg>',
  steampunk: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="7.6" r="5.6"/><path d="M8 2.7v.9M3.76 5.15l.78.45M12.24 5.15l-.78.45M8 7.6l2.4-2.4M8 13.2V15M6.3 15h3.4"/><circle cx="8" cy="7.6" r=".9" fill="currentColor" stroke="none"/></svg>',
  spring: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.6 2.4C7.6 2.4 3 4.9 3 9.8c0 1.5.5 2.8 1.3 3.8 5.7 0 9.3-3.9 9.3-11.2z"/><path d="M2.4 14.3c2.2-3.4 4.8-5.8 8.1-7.6"/></svg>',
  springnight: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.6 4.4C8.6 4.4 5 6.5 5 10.6c0 1.2.4 2.3 1.1 3.1 4.7 0 7.5-3.3 7.5-9.1z"/><path d="M4.4 14.3c1.8-2.8 3.9-4.8 6.6-6.3"/><path d="M4.2 1.6c.2 1.3.6 1.7 1.9 1.9-1.3.2-1.7.6-1.9 1.9-.2-1.3-.6-1.7-1.9-1.9 1.3-.2 1.7-.6 1.9-1.9z"/></svg>',
};

// ---------- the families: what each has, and what an Auto paints ----------
function themeById(id) { return THEMES.find(t => t.id === id); }
function themeKnown(id) { return !!themeById(id); }
function themeName(id) { return (themeById(id) || themeById("auto")).name; }
function themeIcon(id) { const theme = themeById(id) || themeById("auto"); return THEME_ICON[theme.id] || THEME_ICON[theme.family]; }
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
let themeSend = null;                                   // the page's way to keep a choice with pr-watch: id => promise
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
function setTheme(id) {                                 // the picker's choice: shown now, kept by pr-watch and this browser
  if (!themeKnown(id)) return false;
  applyTheme(id);
  themeKept = id; themePickedAt = Date.now();
  const sent = themeSend ? Promise.resolve().then(() => themeSend(id)).then(a => !!(a && a.ok), () => false)
    : Promise.resolve(false);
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
  if (UI_SAVED && !themeKept && local) { themeKept = local; Promise.resolve().then(() => send(local)).catch(() => {}); }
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
