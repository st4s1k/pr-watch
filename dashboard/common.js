/* Shared by the pages: the server inlines it into the <head> of each page that has the COMMON_JS slot
   (index.html, setup.html, gallery.html), after theme.js (the theme). The page's own script comes after it, so the
   names here are the page's too. */

function esc(text) {                                    // text as HTML, also inside an attribute: every page's, the components'
  return String(text ?? "").replace(/[&<>"']/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"}[c]));
}
function textTo(el, text) {                             // a text written only when it changed: a clock's tick rewrites nothing else
  if (el.textContent !== text) el.textContent = text;
}
const EXT_ICON = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M9 3h4v4M13 3L7 9M11 10v3H3V5h3"/></svg>';   // a link out: the page's ICON.ext
const RULE_SWITCH_WORDS = /*{{RULE_SWITCH_WORDS}}*/{};   // a rule's switch: [on, off] words (bin/settings/), as served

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

// ---------- a time field's presets and words: the header's; config.json keeps seconds ----------
const HAND_ICON = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">'
  + '<path d="M6.5 7.5V3.8a1 1 0 0 0-2 0v6.7M8.5 7.5V2.8a1 1 0 0 0-2 0M10.5 7.5V3.8a1 1 0 0 0-2 0"/>'
  + '<path d="M10.5 8V5.8a1 1 0 0 1 2 0V10a4.5 4.5 0 0 1-4.5 4.5H7.6c-1.3 0-2.2-.5-3-1.3L2.4 11a1 1 0 0 1 1.4-1.4l.7.7"/></svg>';
// the icons of the pages and the parts; the gallery's too
const ICON = {
  robot: '<svg class="robot" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-label="AI"><rect x="3" y="5" width="10" height="8" rx="2"/><path d="M8 5V2.5"/><circle cx="8" cy="2" r=".8"/><circle cx="6" cy="9" r=".9" fill="currentColor"/><circle cx="10" cy="9" r=".9" fill="currentColor"/><path d="M1.5 8.5v2M14.5 8.5v2"/></svg>',
  push: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="8" cy="8" r="3"/><path d="M1 8h4M11 8h4"/></svg>',
  reply: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M2 3h12v8H6l-3 3v-3H2z"/></svg>',
  lock: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5 7V5a3 3 0 0 1 6 0v2"/></svg>',
  unlock: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5 7V5a3 3 0 0 1 5.8-1"/></svg>',
  plus: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M8 3v10M3 8h10"/></svg>',
  main: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M4 2v12M4 5c5 0 8 2 8 6"/><circle cx="12" cy="12" r="1.6"/></svg>',
  error: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M8 3v6M8 12v.5"/></svg>',
  eye: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M1 8s2.5-5 7-5 7 5 7 5-2.5 5-7 5-7-5-7-5z"/><circle cx="8" cy="8" r="2"/></svg>',
  check: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 8.5l3 3 7-7"/></svg>',
  cross: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4l8 8M12 4l-8 8"/></svg>',
  spinner: '<svg class="spin" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M8 2a6 6 0 1 0 6 6"/></svg>',
  dot: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="3" fill="currentColor"/></svg>',
  update: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M8 2v8M4.5 6.5L8 10l3.5-3.5M2.5 12.5v1h11v-1"/></svg>',
  ext: EXT_ICON,                                       // a link out
  gear: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><circle cx="8" cy="8" r="2.1"/>'
    + '<path d="M6.88 3.13L7.08 1.46L8.92 1.46L9.12 3.13L10.65 3.76L11.97 2.73L13.27 4.03L12.24 5.35L12.87 6.88L14.54 7.08L14.54 8.92L12.87 9.12L12.24 10.65L13.27 11.97L11.97 13.27L10.65 12.24L9.12 12.87L8.92 14.54L7.08 14.54L6.88 12.87L5.35 12.24L4.03 13.27L2.73 11.97L3.76 10.65L3.13 9.12L1.46 8.92L1.46 7.08L3.13 6.88L3.76 5.35L2.73 4.03L4.03 2.73L5.35 3.76z"/></svg>',
  hand: HAND_ICON,                                    // Manual (common.js: the time fields show it too)
};
// a pill: a link out with a url, else plain; the page's rows and the gallery's
function pill(kind, label, icon, url, title) {
  const inner = `${ICON[icon] || ""}${esc(label)}${url ? ICON.ext : ""}`;
  return url ? `<a class="pill ${kind}" href="${esc(url)}" target="_blank" rel="noopener" title="${esc(title || "Open on GitHub")}">${inner}</a>`
             : `<span class="pill ${kind}" title="${esc(title || "")}">${inner}</span>`;
}
const TIME_PRESETS = {                                  // [seconds, name in the dropdown, tooltip]
  check: [[0, "Manual", "Manual: checks only when you press Check now"], [60, "1 min", "1 min between checks"], [300, "5 min", "5 min between checks"],
          [900, "15 min", "15 min between checks"], [1800, "30 min", "30 min between checks"], [3600, "1 h", "1 h between checks"]],
  after: [[0, "Manual", "Manual: after hours only Check now checks"], [60, "1 min", "1 min between checks"], [300, "5 min", "5 min between checks"],
          [900, "15 min", "15 min between checks"], [1800, "30 min", "30 min between checks"], [3600, "1 h", "1 h between checks"]],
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
function span(s) {                                      // 48 min, 3 h, 2 d, 18 w: weeks the largest (months vary);
  if (s < 60) return s + " s";                          // rounded, never "60 min", "24 h" or "7 d" (as prwatch.span())
  if (Math.round(s / 60) < 60) return Math.round(s / 60) + " min";
  if (Math.round(s / 3600) < 24) return Math.round(s / 3600) + " h";
  if (Math.round(s / 86400) < 7) return Math.round(s / 86400) + " d";
  return Math.round(s / 604800) + " w";
}
function countdown(s) {                                 // 42 s in the last minute, then 59 min, 1 h 5 min (whole minutes, up)
  if (s < 60) return s + " s";
  const m = Math.ceil(s / 60), h = Math.floor(m / 60);
  return h ? `${h} h` + (m % 60 ? ` ${m % 60} min` : "") : `${m} min`;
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

// ---------- Uninstall PR Watch…: one dialog, from Settings (the app's menu opens it there) and the setup page ----------
// Uses the page's ask(), post() and esc(): what it stops and removes, then Keep my settings. `button` says "Uninstalling…" while it runs; busy(true) as it starts, busy(false) when it failed,
// busy("done") before the result: the page stops its own reads from the start, for good once it is done.
// The server stops once it answered. In the app, the page then tells it: the app removes its login item, moves itself
// to the Trash (Keep my settings unticked: its own settings go too) and quits; in a browser the page says it is done.
async function uninstallPrWatch(button, busy = () => {}) {
  const label = button.textContent;
  const running = text => { button.disabled = !!text; button.textContent = text || label; };
  const rows = list => `<ul class="plain">${list.map(line => `<li>${esc(line)}</li>`).join("")}</ul>`, app = appHandler();
  const body = rows(["The watcher, the review sessions and the dashboard stop.",
    "The watcher, the skill links, the session hook and the login item are removed.",
    ...(app ? ["The app moves to the Trash and quits."] : []),
    "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
    "Your ticket notes and review records stay."])
    + `<div class="pick"><label><input type="checkbox" id="dlgKeep" checked><span>Keep my settings <span class="meta">your `
    + "settings, your own team presets, review marks and logs stay in the state folder, so a reinstall picks up where "
    + "it left off. Unticked: those go too.</span></span></label></div>";
  const choice = await ask({title: "Uninstall PR Watch?", sub: "What happens: nothing of it keeps running.", body,
    buttons: [{label: "Cancel", value: "cancel"}, {label: "Uninstall", value: "go", danger: true}], focus: "cancel"});
  if (choice !== "go") return false;
  const keep = document.getElementById("dlgKeep").checked;
  busy(true); running("Uninstalling…");
  if (app) app.postMessage("uninstall-start");           // the app no longer starts the dashboard again
  let r;
  try { r = await post("/api/setup/uninstall", {keep, inApp: !!app}); } catch (e) { r = {ok: false, lines: [String(e)]}; }
  const lines = rows(r.lines || []);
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
    body: (left.length ? `<div class="warnbox bad">${rows(left)}</div>` : "")
      + `<details><summary>What it did</summary>${lines}</details>`,
    buttons: [{label: app ? "Quit PR Watch" : "Close", value: "close", primary: true}], focus: "close"});
  if (app) app.postMessage("uninstall-quit");
  else document.body.innerHTML = '<main style="max-width:32em;margin:12vh auto;padding:0 20px"><h1>PR Watch is uninstalled</h1>'
    + `<p>${left.length ? "Still running: " + esc(left.join("; ")) : "Nothing of it is running any more."} You can close this tab.</p></main>`;
  return true;
}
