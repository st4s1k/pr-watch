// ---------- a time field: its presets in a box of ours (ui/dropdown/), then "or" a number in min or h; config.json keeps
// seconds (Settings' Check PRs every, Outside the hours, Look for updates every, Merged PRs stay for and Wait for the
// smallest, the setup page's interval, the preset editor's). A value no preset has: the box says Other, which its list
// shows only then. The field keeps its seconds in data-value: a number, "" (empty: its default) or "?" (not a number).
// TIME_PRESETS, timeShown, esc: common.js ----------
const timeField = (() => {
  const UNITS = [{value: "60", label: "min"}, {value: "3600", label: "h"}];
  const OTHER = {value: "other", label: "Other"};

  // the presets as choices: Not set first when an empty field has no default, Other last while it is in force
  function presets(kind, fallback, other) {
    return (fallback == null ? [{value: "", label: "Not set", title: "Not set: yours stays"}] : [])
      .concat(TIME_PRESETS[kind].map(([s, label, title]) => ({value: String(s), label, title})), other ? [OTHER] : []);
  }
  // the box's value for the seconds in force (lit; null: none): their preset, else Other, else Not set
  const picked = (kind, lit) => lit == null ? "" : TIME_PRESETS[kind].some(([s]) => s === lit) ? String(lit) : OTHER.value;

  // o: {id, key (Settings' data-key), kind (TIME_PRESETS': "check", "after", "update", "wait", "merged"), value (seconds;
  // "" or null: empty; "?": not a number), fallback (the seconds an empty field means; null: none), label, described
  // (aria-describedby of its number)}
  function markup(o) {
    const value = o.value === "" || o.value == null ? "" : o.value === "?" ? "?" : Number(o.value), fallback = o.fallback ?? null;
    const now = picked(o.kind, value === "" ? fallback : value);
    const shown = value !== "" && now === OTHER.value && Number.isFinite(value) ? timeShown(value) : null;
    const named = (part, label) => `id="${o.id}_${part}" aria-label="${esc(label)}"`;
    return `<div class="timefield" id="${o.id}"${o.key ? ` data-key="${o.key}"` : ""} data-kind="${o.kind}" data-value="${esc(String(value))}" data-fallback="${fallback ?? ""}">`
      + dropdown.box(presets(o.kind, fallback, now === OTHER.value), now, named("p", o.label), "tpick") + '<span class="or">or</span>'
      + `<input type="number" class="tnum" id="${o.id}_n" min="0" step="any" aria-label="${esc(o.label)}, a number"`
      + `${o.described ? ` aria-describedby="${o.described}"` : ""} value="${shown ? shown.number : ""}"${shown && !shown.exact ? ` title="${value} seconds"` : ""}>`
      + dropdown.box(UNITS, shown && shown.unit === 3600 ? "3600" : "60", named("u", o.label + ", unit"), "tunit") + "</div>";
  }

  function seconds(field) {                             // the field's seconds: a number, "" (empty: its default) or "?" (not a number)
    const value = field.dataset.value;
    return value === "" || value === "?" ? value : Number(value);
  }

  function light(field) {                               // the preset box on the value in force
    const value = seconds(field), fallback = field.dataset.fallback === "" ? null : Number(field.dataset.fallback);
    const now = picked(field.dataset.kind, value === "" ? fallback : value), box = field.querySelector(".tpick");
    dropdown.setChoices(box, presets(field.dataset.kind, fallback, now === OTHER.value));
    dropdown.set(box, now);
  }

  document.addEventListener("input", e => {             // a preset, the number or its unit; captured, so the page reads the new seconds
    const field = e.target.closest && e.target.closest(".timefield");
    if (!field || e.target === field) return;
    const number = field.querySelector(".tnum"), text = number.value.trim();
    if (e.target.classList.contains("tpick")) {         // a preset: its seconds, the number emptied, back to min
      field.dataset.value = e.target.value; number.value = ""; number.removeAttribute("title");
      dropdown.set(field.querySelector(".tunit"), "60");
      return light(field);
    }
    if (e.target !== number && text === "" && !number.validity.badInput) return;   // a unit with no number: the preset stays
    number.removeAttribute("title");
    field.dataset.value = number.validity.badInput ? "?" : text === "" ? ""
      : String(Math.round(Number(text) * Number(field.querySelector(".tunit").value)));
    light(field);
  }, true);

  const draw = (el, o) => { el.innerHTML = markup(Object.assign({label: "Check PRs every"}, o)); };
  return Object.assign(part("timefield", {draw, frame: "tf-frame", states: {
    "a preset in force": {id: "gtfPreset", kind: "check", value: 300, fallback: null},
    "another value: Other, in the unit that makes it whole": {id: "gtfOther", kind: "check", value: 7200, fallback: null},
    "empty: its default lit": {id: "gtfDefault", kind: "update", value: "", fallback: 21600, label: "Look for updates every"},
    "empty, no default: Not set": {id: "gtfUnset", kind: "check", value: "", fallback: null},
  }}), {markup, seconds});
})();
