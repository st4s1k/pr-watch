/* Shared by the pages: the server inlines it into the <head> of each page that has the COMMON_JS slot
   (index.html, setup.html, logs.html, gallery.html). The page's own script comes after it, so the names here are the
   page's too. */

function esc(text) {                                    // text as HTML, also inside an attribute: every page's, the components'
  return String(text ?? "").replace(/[&<>"']/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"}[c]));
}
function byline(pr) {                                  // "#215 by Lena Kim" under a PR's title (cards, Quiet rows), the login on hover
  return `<div class="byline"${pr.author ? ` title="${esc(pr.author)}"` : ""}>#${pr.number}${pr.author ? " by " + esc(pr.authorName || pr.author) : ""}</div>`;
}
const RULE_SWITCH_WORDS = /*{{RULE_SWITCH_WORDS}}*/{};   // a rule's switch: [on, off] words (bin/prsettings.py), as served

// ---------- theme: set here, before the page paints ----------
// pr-watch keeps the theme (<state_dir>/ui.json): the server puts it into UI_SAVED in every page it serves, so a page
// on a new port (after a restart), the panel, a tab and the phone agree. The browser's storage belongs to the port:
// it is only the copy for a page served without one. It can be off or throw (private windows, blocked site data):
// every read and write is wrapped, and the page works without it.
const UI_SAVED = /*{{UI}}*/null;                        // {"theme": "cosmic"} from the server, or {} / null
const THEMES = [                                        // picker order; a new theme names its group
  {id: "auto", name: "Auto", hint: "Light or Dark, as macOS is set", group: "default"},
  {id: "light", name: "Light", hint: "Light grey and white", group: "default"},
  {id: "dark", name: "Dark", hint: "Dark grey", group: "default"},
  {id: "ocean", name: "Ocean Breeze", hint: "Light sea blue", group: "colour"},
  {id: "cosmic", name: "Cosmic", hint: "Night sky, a hint of violet", group: "colour"},
  {id: "steampunk", name: "Steampunk", hint: "Steel, brass and copper", group: "colour"},
  {id: "spring", name: "Spring", hint: "Fresh green on white", group: "colour"},
  {id: "springnight", name: "Spring Night", hint: "Fresh green on night grey", group: "colour"},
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
  spring: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.6 2.4C7.6 2.4 3 4.9 3 9.8c0 1.5.5 2.8 1.3 3.8 5.7 0 9.3-3.9 9.3-11.2z"/><path d="M2.4 14.3c2.2-3.4 4.8-5.8 8.1-7.6"/></svg>',
  springnight: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.6 4.4C8.6 4.4 5 6.5 5 10.6c0 1.2.4 2.3 1.1 3.1 4.7 0 7.5-3.3 7.5-9.1z"/><path d="M4.4 14.3c1.8-2.8 3.9-4.8 6.6-6.3"/><path d="M4.2 1.6c.2 1.3.6 1.7 1.9 1.9-1.3.2-1.7.6-1.9 1.9-.2-1.3-.6-1.7-1.9-1.9 1.3-.2 1.7-.6 1.9-1.9z"/></svg>',
};

function themeKnown(id) { return THEMES.some(t => t.id === id); }
function themeFromUrl() {                               // ?theme=cosmic shows that theme without saving it
  try { const id = new URLSearchParams(location.search).get("theme"); return themeKnown(id) ? id : null; }
  catch (e) { return null; }
}
let themeKept = UI_SAVED && themeKnown(UI_SAVED.theme) ? UI_SAVED.theme : null;   // pr-watch's, as last read
let themeSend = null;                                   // the page's way to keep a choice with pr-watch: id => promise
let themePickedAt = 0;                                  // a choice seen here: an answer asked before it does not undo it
function themeLocal() {
  try { const id = localStorage.getItem(THEME_KEY); return themeKnown(id) ? id : null; }
  catch (e) { return null; }                            // storage off
}
function themeSaved() { return themeKept || themeLocal() || "auto"; }
function themeChoice() { return themeFromUrl() || themeSaved(); }
function applyTheme(id) {
  try { document.documentElement.setAttribute("data-theme", themeKnown(id) ? id : "auto"); } catch (e) { /* no DOM */ }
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
try {                                                   // another tab picked a theme: follow it
  window.addEventListener("storage", e => {
    if (e.key !== THEME_KEY || !themeKnown(e.newValue)) return;
    themeKept = e.newValue; themePickedAt = Date.now();
    if (!themeFromUrl()) applyTheme(e.newValue);
  });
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
  const off = r => [r.auto_review ? "" : "automatic review off"].filter(Boolean);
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

// ---------- a time field: presets like the header's, then "or" a number in min or h; config.json keeps seconds ----------
// (Settings' Check PRs every, Outside the hours, Look for updates every and Merged PRs stay for, the setup's interval, the preset editor's)
const HAND_ICON = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">'
  + '<path d="M6.5 7.5V3.8a1 1 0 0 0-2 0v6.7M8.5 7.5V2.8a1 1 0 0 0-2 0M10.5 7.5V3.8a1 1 0 0 0-2 0"/>'
  + '<path d="M10.5 8V5.8a1 1 0 0 1 2 0V10a4.5 4.5 0 0 1-4.5 4.5H7.6c-1.3 0-2.2-.5-3-1.3L2.4 11a1 1 0 0 1 1.4-1.4l.7.7"/></svg>';
const TIME_PRESETS = {                                  // [seconds, name in the dropdown, tooltip]
  check: [[0, "Manual", "Manual: checks only when you press Check now"], [60, "1 min", "Every minute"], [300, "5 min", "Every 5 minutes"],
          [900, "15 min", "Every 15 minutes"], [1800, "30 min", "Every 30 minutes"], [3600, "1 h", "Every hour"]],
  after: [[0, "Manual", "Manual: after hours only Check now checks"], [60, "1 min", "Every minute"], [300, "5 min", "Every 5 minutes"],
          [900, "15 min", "Every 15 minutes"], [1800, "30 min", "Every 30 minutes"], [3600, "1 h", "Every hour"]],
  wait: [[0, "Off", "Off: always smallest first"], [300, "5 min", "After 5 minutes"], [900, "15 min", "After 15 minutes"],
         [1800, "30 min", "After 30 minutes"], [3600, "1 h", "After an hour"]],
  update: [[0, "Off", "Off: no look by itself; Check for updates still works"], [300, "5 min", "Every 5 minutes"], [1800, "30 min", "Every 30 minutes"],
           [3600, "1 h", "Every hour"], [21600, "6 h", "Every 6 hours"], [86400, "1 day", "Once a day"]],
  merged: [[0, "Off", "Off: a PR leaves the page the moment it merges"], [3600, "1 h", "For an hour"], [21600, "6 h", "For 6 hours"],
           [43200, "12 h", "For 12 hours"], [86400, "1 day", "For a day"], [259200, "3 days", "For 3 days"], [604800, "1 week", "For a week"]],
};
function leastBroken(rule, text) {                      // a number field's rule (setup.py RULES' least / off / most) it breaks, or ""
  const number = Number(text);
  return Number.isInteger(number) && (number >= rule.least || (rule.off && number === 0))
    && (rule.most === undefined || number <= rule.most) ? "" : rule.rule;
}
function timeShown(seconds) {                           // {number, unit}: whole hours in h, else min to 0.1 (exact: no rounding)
  if (seconds >= 3600 && seconds % 3600 === 0) return {number: seconds / 3600, unit: 3600, exact: true};
  const minutes = Math.round(seconds / 6) / 10;
  return {number: minutes, unit: 60, exact: minutes * 60 === seconds};
}
function timeText(seconds) {                            // 30 s, 1.5 min, 5 min, 2 h, 1 day
  if (seconds > 0 && seconds % 86400 === 0) return `${seconds / 86400} day${seconds === 86400 ? "" : "s"}`;
  if (seconds > 0 && seconds < 60) return `${seconds} s`;
  const t = timeShown(seconds);
  return `${t.number} ${t.unit === 3600 ? "h" : "min"}`;
}
// o: {id, key (Settings' data-key), kind ("check" / "after" / "update" / "wait" / "merged"), value (seconds; "" or null: empty), fallback (the seconds
// an empty field means, chosen; null: none), label, escape, described (aria-describedby of its number)}
// A compact dropdown of the presets (no pill row), "or", a number and its unit; another value: the dropdown says Other
function timeField(o) {
  const escape = o.escape, value = o.value === "" || o.value == null ? "" : o.value === "?" ? "?" : Number(o.value);   // "?": not a number
  const presets = TIME_PRESETS[o.kind], lit = value === "" ? o.fallback : value;
  const at = presets.findIndex(([s]) => s === lit);
  const shown = value !== "" && at < 0 && Number.isFinite(value) ? timeShown(value) : null;
  const options = (o.fallback == null ? [["", "Not set", "Not set: yours stays"]] : []).concat(presets)
    .map(([s, name, title]) => `<option value="${s}" title="${escape(title)}"${s === lit || (s === "" && lit == null && !shown) ? " selected" : ""}>${escape(name)}</option>`).join("")
    + `<option value="other" hidden disabled${at < 0 && (shown || value === "?") ? " selected" : ""}>Other</option>`;
  return `<div class="timefield" id="${o.id}"${o.key ? ` data-key="${o.key}"` : ""} data-value="${escape(String(value))}" data-fallback="${o.fallback ?? ""}">`
    + `<select class="tpick" id="${o.id}_p" aria-label="${escape(o.label)}">${options}</select><span class="or">or</span>`
    + `<input type="number" class="tnum" id="${o.id}_n" min="0" step="any" aria-label="${escape(o.label)}, a number"`
    + `${o.described ? ` aria-describedby="${o.described}"` : ""} value="${shown ? shown.number : ""}"${shown && !shown.exact ? ` title="${value} seconds"` : ""}>`
    + `<select class="tunit" id="${o.id}_u" aria-label="${escape(o.label)}, unit"><option value="60">min</option>`
    + `<option value="3600"${shown && shown.unit === 3600 ? " selected" : ""}>h</option></select></div>`;
}
function timeSeconds(box) {                             // the field's seconds: a number, "" (empty: its default) or "?" (not a number)
  const value = box.dataset.value;
  return value === "" || value === "?" ? value : Number(value);
}
function timeLight(box) {                               // the dropdown on the value in force (no preset: Other; nothing: Not set)
  const value = timeSeconds(box), lit = value === "" ? (box.dataset.fallback === "" ? null : Number(box.dataset.fallback)) : value;
  const pick = box.querySelector(".tpick"), match = [...pick.options].find(op => op.value !== "" && op.value !== "other" && Number(op.value) === lit);
  pick.value = match ? match.value : lit == null ? "" : "other";
}
try {
  document.addEventListener("input", e => {             // a preset, the number or its unit; captured, so the page reads the new seconds
    const box = e.target.closest && e.target.closest(".timefield");
    if (!box || e.target === box) return;
    const number = box.querySelector(".tnum"), text = number.value.trim();
    if (e.target.classList.contains("tpick")) {         // a preset: its seconds, the number emptied
      if (e.target.value === "other") { timeLight(box); return; }
      box.dataset.value = e.target.value; number.value = ""; number.removeAttribute("title");
      box.querySelector(".tunit").value = "60";
      timeLight(box); return;
    }
    if (e.target !== number && text === "" && !number.validity.badInput) return;   // a unit with no number: the preset stays
    number.removeAttribute("title");
    box.dataset.value = number.validity.badInput ? "?" : text === "" ? ""
      : String(Math.round(Number(text) * Number(box.querySelector(".tunit").value)));
    timeLight(box);
  }, true);
} catch (e) { /* no DOM */ }

// ---------- Uninstall PR Watch…: one dialog, from Settings (the app's menu opens it there) and the setup page ----------
// Uses the page's ask(), post() and esc(): what it stops and removes, then Keep my settings. `button` says "Uninstalling…" while it runs; busy(true) as it starts, busy(false) when it failed,
// busy("done") before the result: the page stops its own reads from the start, for good once it is done.
// The server stops once it answered. In the app, the page then tells it: the app removes its login item, moves itself
// to the Trash (Keep my settings unticked: its own settings go too) and quits; in a browser the page says it is done.
async function uninstallPrWatch(button, busy = () => {}) {
  const label = button.textContent;
  const running = text => { button.disabled = !!text; button.textContent = text || label; };
  const rows = list => `<ul class="plain">${list.join("")}</ul>`;
  const body = "<p>Stops everything of PR Watch that runs: the watcher, the review sessions (a running pass is stopped and "
    + "its lock comes off the PR), the dashboard and the app. Then removes the watcher, the skill links, the session hook "
    + "and the login item. Your ticket notes and review records stay.</p>"
    + `<div class="pick"><label><input type="checkbox" id="dlgKeep" checked><span>Keep my settings <span class="meta">your `
    + "settings, your own team presets and review marks stay, so a reinstall picks up where it left off. Unticked: "
    + "everything PR Watch wrote goes (its settings, its state folder, its logs).</span></span></label></div>";
  const choice = await ask({title: "Uninstall PR Watch?", sub: "Nothing of it keeps running.", body,
    buttons: [{label: "Cancel", value: "cancel"}, {label: "Uninstall", value: "go", danger: true}], focus: "cancel"});
  if (choice !== "go") return false;
  const keep = document.getElementById("dlgKeep").checked;
  const app = appHandler();
  busy(true); running("Uninstalling…");
  if (app) app.postMessage("uninstall-start");           // the app no longer starts the dashboard again
  let r;
  try { r = await post("/api/setup/uninstall", {keep, inApp: !!app}); } catch (e) { r = {ok: false, lines: [String(e)]}; }
  const lines = rows((r.lines || []).map(line => `<li>${esc(line)}</li>`));
  if (!r.ok) {
    if (app) app.postMessage("uninstall-failed");
    busy(false); running("");
    await ask({title: "Uninstall failed", sub: "PR Watch is still installed.", body: lines,
      buttons: [{label: "Close", value: "close", primary: true}], focus: "close"});
    return false;
  }
  const left = r.left || [];
  busy("done");
  if (app) app.postMessage(keep ? "uninstalled-keep" : "uninstalled-all");   // the login item goes now; a quit trashes it
  await ask({title: "PR Watch is uninstalled", sub: left.length ? "Still running:" : "Nothing of PR Watch is running any more.",
    body: (left.length ? `<div class="warnbox bad">${rows(left.map(line => `<li>${esc(line)}</li>`))}</div>` : "")
      + `<details><summary>What it did</summary>${lines}</details>`,
    buttons: [{label: app ? "Quit PR Watch" : "Close", value: "close", primary: true}], focus: "close"});
  if (app) app.postMessage("uninstall-quit");
  else document.body.innerHTML = '<main style="max-width:32em;margin:12vh auto;padding:0 20px"><h1>PR Watch is uninstalled</h1>'
    + `<p>${left.length ? "Still running: " + esc(left.join("; ")) : "Nothing of it is running any more."} You can close this tab.</p></main>`;
  return true;
}
