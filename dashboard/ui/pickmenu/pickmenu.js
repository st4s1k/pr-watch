// ---------- the picker's menu: Working hours on one row, then each list of intervals on one line, a duration last ----------
// The dashboard's header and the menu-bar panel show the same menu, each in its own size. A choice is a button
// with data-every (and data-after), so the page's one click handler on #everyMenu saves it; a time or a duration calls
// back here.
const pickMenu = (() => {
  const {html, render} = htmPreact;
  const short = seconds => !seconds ? "manual" : seconds % 3600 ? `${seconds / 60}m` : `${seconds / 3600}h`;   // "1m", "1h"

  // a time field's hour or minutes, where the caret is: a click picks one, typed digits replace it, ↑ ↓ step it (24 h
  // text, not a native time field: that one shows AM / PM where the Mac's clock is 12 h)
  const caretPart = input => input.selectionStart > 2 ? [3, 5] : [0, 2];   // not part(): that one registers the component
  const pick = input => { if (/^\d{2}:\d{2}$/.test(input.value)) input.setSelectionRange(...caretPart(input)); };
  function step(input, by) {                           // false: not a time to step
    const time = /^(\d{1,2}):(\d{2})$/.exec(input.value.trim());
    if (!time) return false;
    const [from, to] = caretPart(input), hour = from === 0, two = n => String(n).padStart(2, "0");
    input.value = `${two((Number(time[1]) + (hour ? by : 0) + 24) % 24)}:${two((Number(time[2]) + (hour ? 0 : by) + 60) % 60)}`;
    input.setSelectionRange(from, to);
    return true;
  }
  const stepped = new WeakSet();                       // stepped with ↑ ↓: saved on Enter or on leaving, as typed ones are
  const commit = input => { if (stepped.delete(input)) input.dispatchEvent(new Event("change", {bubbles: true})); };
  function keys(e, value) {
    if (e.key === "Escape") { stepped.delete(e.target); e.target.value = value; }
    else if ((e.key === "ArrowUp" || e.key === "ArrowDown") && step(e.target, e.key === "ArrowUp" ? 1 : -1)) { e.preventDefault(); stepped.add(e.target); }
    else if (e.key === "Enter") commit(e.target);
  }

  // a time as the fields take it (24 h text): a refused one, or Escape, puts back the one in force. Keyed by its value,
  // so a saved change draws it anew and a read meanwhile never replaces what is typed
  const clockField = (id, label, value, onSave) => html`<input class="pm-time" id=${id} key=${value} aria-label=${label} inputmode="numeric"
    maxlength="5" autocomplete="off" spellcheck="false" defaultValue=${value}
    onClick=${e => pick(e.target)} onKeyDown=${e => keys(e, value)} onBlur=${e => commit(e.target)}
    onChange=${async e => {
      stepped.delete(e.target);
      const had = document.activeElement === e.target, body = await onSave(e.target.value.trim());
      if (body && !body.ok) e.target.value = value;
      else if (body && had && document.activeElement !== e.target) document.getElementById(id).focus();   // Enter: the new one keeps it
    }}/>`;

  const hoursRow = (hours, onHours) => {
    const save = (more, switched) => onHours(Object.assign({from: hours.from, to: hours.to, on: hours.on}, more), switched);
    return html`<div class="pm-hours" role="group" aria-label="Working hours">
      <span>Working hours<${switchHelp.Circle} id="working_hours"/></span>
      <label class="switch small">
        <input type="checkbox" id="pmHoursOn" aria-label="Working hours" checked=${hours.on} onChange=${e => save({on: e.target.checked}, true)}/><span class="track"></span></label>
      ${hours.on ? html`<span class="pm-times">
          ${clockField("pmFrom", "Working hours from (24 h)", hours.from, from => save({from}))}<span aria-hidden="true">–</span>
          ${clockField("pmTo", "Working hours to (24 h)", hours.to, to => save({to}))}</span>` : null}
    </div>${hours.on ? null : html`<div class="pm-off">off: the same at any hour</div>`}`;
  };

  // one list: its choices on one line (the one in force lit; none lit: the first takes Tab), then the duration
  const list = (id, head, value, after, rule, onDuration) => {
    const presets = TIME_PRESETS[after ? "after" : "check"], lit = presets.some(([s]) => s === value), tab = s => s === value || !lit && !s ? 0 : -1;
    return html`<div class="pm-head" id=${id}>${head}</div>
      <div class="pm-list"><span role="menu" aria-labelledby=${id}>${presets.map(([s, , title]) => html`<button role="menuitem" key=${s}
        tabindex=${tab(s)} data-every=${s} data-after=${after ? "1" : undefined} class=${s === value ? "sel" : undefined}
        aria-current=${s === value ? "true" : undefined} title=${title}>${short(s)}</button>`)}</span>
      <${duration.Duration} label=${head} value=${lit ? 0 : value} rule=${rule} onSave=${seconds => onDuration(seconds, after)}/></div>`;
  };

  // hours {on, from, to}; split: during and after hours apart (hours on and not all day); every, after: the seconds in force
  function PickMenu({hours, split, every, after, rules, onHours, onDuration}) {
    return html`<div class="pm">${hoursRow(hours, onHours)}<div class="pm-sep"></div>
      ${split ? [list("pmDuring", "During hours", every, false, rules.check, onDuration), list("pmAfter", "After hours", after, true, rules.after, onDuration)]
        : list("pmEvery", "Time between checks", every, false, rules.check, onDuration)}</div>`;
  }

  const slice = (hours, split, every, after, rules) => ({hours: {on: hours.on !== false, from: hours.from || "", to: hours.to || ""},
    split, every, after, rules});
  const draw = (el, props) => render(html`<${PickMenu} onHours=${() => {}} onDuration=${() => {}} ...${props}/>`, el);

  function mount(el, onHours, onDuration) {             // the store's "pickmenu" slice into el, from now on
    el.textContent = "";
    store.subscribe("pickmenu", props => draw(el, Object.assign({onHours, onDuration}, props)));
  }

  const rules = {check: {least: 30, off: true, rule: "at least 30 seconds, or Manual"}, after: {least: 60, off: true, rule: "at least 1 min, or Manual"}};
  const on = {on: true, from: "08:00", to: "19:00"};
  return Object.assign(part("pickmenu", {kind: "menu", note: "The header's working-hours menu.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "panel pm-frame", states: {
    normal: {...slice(on, true, 60, 3600, rules)},
    "hours off": slice({on: false, from: "08:00", to: "19:00"}, false, 300, 3600, rules),
    "a duration in force": slice(on, true, 7200, 0, rules),
  }}), {slice, mount});
})();
