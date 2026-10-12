// ---------- Undo last save: only what it changes back, then a red yes (dashboard/configundo.py) ----------
// GET /api/config/undo lists each key the undo changes, its value now and the one it goes back to, and which save it
// undoes. The dialog names each as Settings does (its section and label, the key small), values in their shown units
// (on/off, min/h, + and − for a list); Cancel is focused, Undo these changes is red. Nothing to undo: the button is
// greyed and its hover says why, never a dialog that lists nothing. The rollback carries the preview's mark: it
// applies exactly what was listed, or nothing once config.json moved since.
const configUndo = (() => {
  const ZERO = {check_interval: "Manual", after_hours_interval: "Manual"};   // a time of 0: what Settings calls it
  const WHOLE = {repos: "Repos", rules: "Rules", groups: "Groups"};   // the lists, which have no field of their own
  const REPO = {auto_review: "Auto review", folder: "Local folder", auto_rebase: "Auto-rebase check"};   // a repo's own, beyond the fields
  const empty = p => !p || !p.broken && !(p.changes || []).length;
  function named(key, {fields, sections, sectionOf, form}) {   // {section, label, kind, rule} as Settings shows the key
    const own = key.match(/^repos\.(.+)\.([^.]+)$/);   // a repo's own setting: "api · What a review may do"
    const at = own ? own[2] : key, field = fields.find(([k]) => k === at), id = own ? "repos" : field ? field[4] : sectionOf(key);
    const el = !field && !own && form && form.querySelector(`[data-key="${CSS.escape(key)}"]`), box = el && el.closest(".field");
    const label = own ? `${own[1]} · ${field ? field[1] : REPO[at] || at}` : field ? field[1] : WHOLE[key]
      || (box && box.querySelector(".name") ? box.querySelector(".name").textContent : key.replace(/^(rules|groups)\./, "").split(".").join(" · "));
    return {section: (sections.find(([s]) => s === id) || [, "Settings"])[1], label, kind: field ? field[2] : "", rule: at};
  }
  function choices(key, {rules, form}) {                // a dropdown's: as its list in the form says them now (an effort's Default follows its row's model), else its rule's
    const el = form && form.querySelector(`[data-dd][data-key="${CSS.escape(key)}"]`);
    return el ? dropdown.choices(el).map(c => [c.value, c.label]) : (rules[key] || {}).choices || [];
  }
  function shown(value, kind, key, page) {              // one value as Settings shows it, never raw JSON
    const {timeText} = page, choice = choices(key, page).find(([v]) => v === value);   // a dropdown's value: its words
    if (value === null || value === undefined || value === "") return "default";
    if (choice) return choice[1];
    if (typeof value === "boolean") return value ? "on" : "off";
    if (kind === "time" && typeof value === "number") return value ? timeText(value) : ZERO[key] || "off";
    if (Array.isArray(value)) return value.length === 1 ? "1 entry" : `${value.length} entries`;
    if (typeof value === "object") return "set";
    const text = String(value);
    return text.length > 40 ? text.slice(0, 39) + "…" : text;
  }
  function what({now, back}, kind, rule, page) {        // "1 min → 5 min"; a list of names: "+ web, − auth"
    const names = list => Array.isArray(list) && list.every(v => typeof v !== "object"), esc = page.esc;
    if (!names(now) || !names(back)) return `${esc(shown(now, kind, rule, page))} → ${esc(shown(back, kind, rule, page))}`;
    return [...back.filter(v => !now.includes(v)).map(v => "+ " + esc(v)), ...now.filter(v => !back.includes(v)).map(v => "− " + esc(v))]
      .join(", ") || "the same, in another order";
  }
  function list(p, page) {                              // the rows, in Settings' order of sections
    const {esc, sections} = page, order = id => sections.findIndex(([, name]) => name === id);
    if (p.broken) return `<ul class="undolist"><li><b>config.json</b>: does not read now → the version before the last save</li></ul>`;
    const rows = p.changes.map(change => Object.assign({change}, named(change.key, page)))
      .sort((a, b) => order(a.section) - order(b.section));
    return `<ul class="undolist">${rows.map(({change, section, label, kind, rule}) => `<li><b>${esc(section)} · ${esc(label)}</b>: `
      + `${what(change, kind, rule, page)} <code class="ukey">${esc(change.key)}</code></li>`).join("")}</ul>`;
  }
  async function refresh(button) {                     // Settings opened: greyed, with why, when there is nothing to undo
    let p = null;
    try { p = await api.get("/api/config/undo"); } catch (e) { p = null; }
    const none = empty(p);
    button.dataset.none = none ? "1" : "";
    button.disabled = none;
    button.title = none ? (p && (p.why || p.message)) || "Nothing to undo" : "Lists what the last save changed, then asks before putting it back";
  }
  // page: {ask, esc, when, toast, timeText, fields, sections, sectionOf, form, rules (each key's choices)}; true once it put the previous one back
  async function open(page) {
    const p = await api.get("/api/config/undo");
    if (empty(p)) { page.toast(p.why || p.message || "Nothing to undo", true); return false; }
    const choice = await page.ask({title: "Undo the last save?", focus: "cancel",
      sub: page.esc(`It undoes the save of ${page.when(p.at)}${p.by ? ", from " + p.by : ""}. Only these change:`), body: list(p, page),
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Undo these changes", value: "go", danger: true}]});
    if (choice !== "go") return false;
    const data = await api.post("/api/config/rollback", {mark: p.mark});
    page.toast(data.message || (data.ok ? "Restored" : "Could not restore"), !data.ok);
    return !!data.ok;
  }
  return {refresh, open};
})();
