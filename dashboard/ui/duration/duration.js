// ---------- duration: "– h –– m", an interval that is not a preset; Enter saves it when it keeps its rule ----------
// The rule (setup.py RULES: least, off) shows in red under it while it does not; Escape drops what was typed. A value in
// force shows outlined; one that is not whole minutes keeps its exact seconds while its minutes are not retyped.
const duration = (() => {
  const {html, render, useState, useRef} = htmPreact;

  const split = seconds => seconds > 0 ? {h: String(Math.floor(seconds / 3600)), m: String(Math.round(seconds % 3600 / 6) / 10).padStart(2, "0")}
    : {h: "", m: ""};

  // label: what it sets ("During hours"); value: its seconds in force when no preset shows it, else 0; rule; onSave(seconds)
  function Duration({label, value, rule, onSave}) {
    const [typed, setShown] = useState(null), draft = useRef(null), lit = split(value), text = typed || lit;
    const setTyped = t => { draft.current = t; setShown(t); };   // the ref: Escape's drop is read at once
    const seconds = t => !/^\d*$/.test(t.h) || !/^\d*(\.\d+)?$/.test(t.m) ? "?"
      : Number(t.h || 0) * 3600 + (t.m === lit.m && value ? value % 3600 : Math.round(Number(t.m || 0) * 60));
    const problem = typed && (typed.h || typed.m) ? leastBroken(rule, String(seconds(typed))) : "";
    const save = () => {
      const t = draft.current;
      if (!t || (t.h || t.m) && leastBroken(rule, String(seconds(t)))) return;
      setTyped(null);
      if ((t.h || t.m) && seconds(t) !== value) onSave(seconds(t));
    };
    const field = (part, unit, name) => html`<input class=${"dur-" + part} inputmode="decimal" maxlength="4" autocomplete="off"
      placeholder=${part === "m" ? "––" : "–"} aria-label=${`${label}: every, ${name}`} value=${text[part]} aria-invalid=${String(!!problem)}
      onInput=${e => setTyped(Object.assign({}, text, {[part]: e.target.value.trim()}))}
      onKeyDown=${e => { if (e.key === "Enter") { e.preventDefault(); save(); } else if (e.key === "Escape") setTyped(null); }}/><u aria-hidden="true">${unit}</u>`;
    return html`<span class=${"dur" + (value && !typed ? " lit" : "") + (problem ? " bad" : "")}
        title=${value ? `In force: ${timeText(value)} between checks` : "Another interval: hours and minutes, Enter saves it"}>${field("h", "h", "hours")}${field("m", "m", "minutes")}</span>
      ${problem && html`<div class="dur-err" role="alert">${problem}</div>`}`;
  }

  const draw = (el, props) => render(html`<${Duration} onSave=${() => {}} ...${props}/>`, el);
  const rule = {least: 60, off: true, rule: "at least 1 min, or Manual"};
  return Object.assign(part("duration", {kind: "other", note: "An interval field, hours and minutes.", control: true,
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "panel dur-frame", states: {
    normal: {label: "After hours", value: 0, rule},
    "in force": {label: "During hours", value: 7200, rule},
    "not whole minutes": {label: "During hours", value: 45, rule},
  }}), {Duration});
})();
