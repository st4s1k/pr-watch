/* Shared by the pages: the server inlines it into the <head> of each page that has the COMMON_JS slot
   (index.html, setup.html). The page's own script comes after it, so the names here are the page's too. */

// ---------- theme: set here, before the page paints ----------
// Browser storage can be off or throw (private windows, blocked site data): every read and write is wrapped, and
// the page works without it.
const THEMES = [                                        // picker order; a new theme names its group
  {id: "auto", name: "Auto", hint: "Light or Dark, as macOS is set", group: "default"},
  {id: "light", name: "Light", hint: "Light grey and white", group: "default"},
  {id: "dark", name: "Dark", hint: "Dark grey", group: "default"},
  {id: "ocean", name: "Ocean Breeze", hint: "Light sea blue", group: "colour"},
  {id: "cosmic", name: "Cosmic", hint: "Night sky, a hint of violet", group: "colour"},
  {id: "steampunk", name: "Steampunk", hint: "Steel, brass and copper", group: "colour"},
];
const THEME_GROUPS = [                                  // the picker's groups, in order, with their headings
  {id: "default", name: "Default"},
  {id: "colour", name: "Colour themes"},
];
const THEME_KEY = "prwatch.theme";
const THEME_ICON = {
  auto: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="5.5"/><path d="M8 2.5v11a5.5 5.5 0 0 0 0-11z" fill="currentColor" stroke="none"/></svg>',
  light: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M3.4 12.6l1.1-1.1M11.5 4.5l1.1-1.1"/></svg>',
  dark: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M13.2 10.1A5.6 5.6 0 0 1 5.9 2.8a5.6 5.6 0 1 0 7.3 7.3z"/></svg>',
  ocean: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M1.5 6.2c1.6 0 1.6-1.7 3.25-1.7S6.4 6.2 8 6.2s1.6-1.7 3.25-1.7 1.65 1.7 3.25 1.7"/><path d="M1.5 11c1.6 0 1.6-1.7 3.25-1.7S6.4 11 8 11s1.6-1.7 3.25-1.7 1.65 1.7 3.25 1.7"/></svg>',
  cosmic: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M6.5 1.8c.5 2.9 1.4 3.8 4.3 4.3-2.9.5-3.8 1.4-4.3 4.3-.5-2.9-1.4-3.8-4.3-4.3 2.9-.5 3.8-1.4 4.3-4.3z"/><path d="M12 9.6c.25 1.4.7 1.85 2.1 2.1-1.4.25-1.85.7-2.1 2.1-.25-1.4-.7-1.85-2.1-2.1 1.4-.25 1.85-.7 2.1-2.1z"/></svg>',
  steampunk: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="7.6" r="5.6"/><path d="M8 2.7v.9M3.76 5.15l.78.45M12.24 5.15l-.78.45M8 7.6l2.4-2.4M8 13.2V15M6.3 15h3.4"/><circle cx="8" cy="7.6" r=".9" fill="currentColor" stroke="none"/></svg>',
};

function themeKnown(id) { return THEMES.some(t => t.id === id); }
function themeFromUrl() {                               // ?theme=cosmic shows that theme without saving it
  try { const id = new URLSearchParams(location.search).get("theme"); return themeKnown(id) ? id : null; }
  catch (e) { return null; }
}
function themeSaved() {
  try { const id = localStorage.getItem(THEME_KEY); return themeKnown(id) ? id : "auto"; }
  catch (e) { return "auto"; }                          // storage off: Auto
}
function themeChoice() { return themeFromUrl() || themeSaved(); }
function applyTheme(id) {
  try { document.documentElement.setAttribute("data-theme", themeKnown(id) ? id : "auto"); } catch (e) { /* no DOM */ }
}
function setTheme(id) {                                 // the picker's choice: shown now, kept in this browser if it can
  if (!themeKnown(id)) return false;
  applyTheme(id);
  try {
    if (themeFromUrl()) {                               // the link's ?theme= no longer wins
      const url = new URL(location.href); url.searchParams.delete("theme");
      history.replaceState(history.state, "", url.pathname + url.search + url.hash);
    }
  } catch (e) { /* keep the URL */ }
  try { localStorage.setItem(THEME_KEY, id); return true; } catch (e) { return false; }
}
applyTheme(themeChoice());
try {                                                   // another tab picked a theme: follow it
  window.addEventListener("storage", e => { if (e.key === THEME_KEY && !themeFromUrl()) applyTheme(themeSaved()); });
} catch (e) { /* no window events */ }

// ---------- pages of a list (Recent) ----------
function pageSlice(items, page, per) {                  // {page (kept inside 1..pages), pages, items on that page}
  const pages = Math.max(1, Math.ceil(items.length / per));
  const at = Math.min(Math.max(1, Math.floor(Number(page)) || 1), pages);
  return {page: at, pages, items: items.slice((at - 1) * per, at * per)};
}
function pageNumbers(page, pages) {                     // [1, null, 4, 5, 6, null, 16]: null is a gap
  if (pages <= 7) return Array.from({length: pages}, (_, i) => i + 1);
  const from = Math.max(2, Math.min(page - 1, pages - 4)), to = Math.min(pages - 1, Math.max(page + 1, 5));
  const list = [1];
  if (from > 2) list.push(null);
  for (let n = from; n <= to; n++) list.push(n);
  if (to < pages - 1) list.push(null);
  list.push(pages);
  return list;
}

// ---------- Buy me a coffee: the maintainer's details from support.json (the server sends them, or null) ----------
const COFFEE_ICON = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2.5 6.5h8.5v3.2a3.3 3.3 0 0 1-3.3 3.3H5.8a3.3 3.3 0 0 1-3.3-3.3z"/><path d="M11 7.5h.9a1.7 1.7 0 0 1 0 3.4H11"/><path d="M5.3 1.8c-.6.8.6 1.4 0 2.4M8.2 1.8c-.6.8.6 1.4 0 2.4"/></svg>';
function coffeeBody(support, escape) {                  // the dialog's rows; escape is the page's esc()
  const rows = [["Method", support.method], ["Phone", support.phone]].filter(([, value]) => value);
  return `<dl class="coffee-details">${rows.map(([name, value]) => `<dt>${escape(name)}</dt><dd><span class="value"${name === "Phone" ? ' id="coffeePhone"' : ""}>${escape(value)}</span>${name === "Phone" ? '<button id="coffeeCopy" class="primary">Copy</button>' : ""}</dd>`).join("")}</dl>`
    + '<p class="meta">Thank you! Nothing is sent from this page: it only shows the details.</p>';
}
function coffeeCopy(support, done) {                    // copies the phone; done(ok): the page says how it went
  const fallback = () => {                              // no clipboard access: select it for ⌘C
    try {
      const range = document.createRange(); range.selectNodeContents(document.getElementById("coffeePhone"));
      const sel = getSelection(); sel.removeAllRanges(); sel.addRange(range);
    } catch (e) { /* nothing to select */ }
    done(false);
  };
  try { navigator.clipboard.writeText(support.phone).then(() => done(true), fallback); } catch (e) { fallback(); }
}

// ---------- team presets: the chooser and what Apply changes (Settings' button; the setup's "Your team" box uses teamChanged) ----------
function teamList(presets, escape, host, repos) {       // one row per team: its repos, how many you watch, Choose…
  const key = (h, repo) => `${String(h || "").toLowerCase()}/${String(repo || "").toLowerCase()}`;
  const watched = new Set((repos || []).map(r => key(r.host || host, r.repo)));
  return `<div class="teams">${presets.map((p, i) => {
    const mine = p.repos.filter(r => watched.has(key(r.host || p.host, r.repo))).length;   // a repo may name its own host
    const where = key(p.host, "") === key(host, "") ? "" : " on " + p.host;
    const note = !mine ? "" : mine === p.repos.length ? " · you watch them all" : ` · you watch ${mine}`;
    return `<div class="team"><div class="tx"><b>${escape(p.title)}</b><span class="hint">${p.repos.length} repo${p.repos.length === 1 ? "" : "s"}`
      + `${escape(where)}: ${escape(p.repos.map(r => r.name).join(", "))}${note}</span></div>`
      + `<button data-team="${i}" aria-label="Choose ${escape(p.title)}">Choose…</button></div>`;
  }).join("")}</div>`;
}
function teamChanged(changes) { return changes.added.length + changes.changed.length + changes.settings.length > 0; }
function teamChanges(changes, escape) {                 // the repos it adds (and why), the switches and settings it changes, what stays
  const list = (items, line) => `<ul class="plain">${items.map(line).join("")}</ul>`;
  const off = r => [r.blocker ? "" : "Stale-main guard off", r.auto_review ? "" : "automatic review off"].filter(Boolean);
  const parts = [];
  if (changes.added.length) parts.push(`<p class="teamhead">Adds ${changes.added.length} repo${changes.added.length === 1 ? "" : "s"}</p>`
    + list(changes.added, r => `<li><span class="tag">${escape(r.name)}</span><span><b>${escape(r.repo)}</b>`
      + `${escape([r.host ? "on " + r.host : ""].concat(off(r)).filter(Boolean).map(t => " · " + t).join(""))}<span class="why">${escape(r.evidence)}</span></span></li>`));
  if (changes.changed.length) parts.push('<p class="teamhead">Switches</p>'
    + list(changes.changed, r => `<li><span class="tag">${escape(r.name)}</span><span>${escape(r.what.join(" · "))}</span></li>`));
  if (changes.settings.length) parts.push('<p class="teamhead">Settings</p>'
    + list(changes.settings, s => `<li><b>${escape(s.what)}</b><span>${escape(s.from)} → ${escape(s.to)}</span></li>`));
  const stays = [changes.same.length ? `Already watched, no change: ${changes.same.join(", ")}.` : "",
                 changes.kept.length ? `Not in this preset, kept: ${changes.kept.join(", ")}.` : ""].filter(Boolean);
  return (parts.length ? parts.join("") : '<div class="warnbox good">Nothing to change: you watch its repos with these switches already.</div>')
    + (stays.length ? `<p class="meta">${escape(stays.join(" "))}</p>` : "");
}

// ---------- a repo's local folder: the setup's Extras step and Settings say it the same way ----------
const FOLDER_WHY = "Where the repo is on your Mac. Background reviews run there; without one, they run in a copy pr-watch keeps.";

// ---------- a new repo's short name: its name, made unique (the setup's list and Settings → Repos) ----------
function shortName(full, taken) {
  let base = full.split("/")[1].replace(/[^A-Za-z0-9_-]/g, "-"), name = base, i = 2;
  while (taken.has(name)) name = `${base}-${i++}`;
  return name;
}
