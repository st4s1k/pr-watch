// ---------- the panel's picker menu: Working hours on one row, then each list of intervals on one line, a duration last ----------
// The dashboard's own menu (index.html) has the same pieces in its own layout. A choice is a button with data-every
// (and data-after), so the page's one click handler on #everyMenu saves it; a time or a duration calls back here.
const pickMenu = (() => {
  const {html, render} = htmPreact;
  const short = seconds => !seconds ? "manual" : seconds % 3600 ? `${seconds / 60}m` : `${seconds / 3600}h`;   // "1m", "1h"

  // a time as the dashboard's fields take it (24 h text): a refused one, or Escape, puts back the one in force. Keyed by
  // its value, so a saved change draws it anew and a read meanwhile never replaces what is typed
  const timeField = (id, label, value, onSave) => html`<input class="pm-time" id=${id} key=${value} aria-label=${label} inputmode="numeric"
    maxlength="5" autocomplete="off" spellcheck="false" defaultValue=${value}
    onKeyDown=${e => { if (e.key === "Escape") e.target.value = value; }}
    onChange=${async e => {
      const had = document.activeElement === e.target, body = await onSave(e.target.value.trim());
      if (body && !body.ok) e.target.value = value;
      else if (body && had && document.activeElement !== e.target) document.getElementById(id).focus();   // Enter: the new one keeps it
    }}/>`;

  const hoursRow = (hours, onHours) => {
    const save = (more, switched) => onHours(Object.assign({from: hours.from, to: hours.to, on: hours.on}, more), switched);
    return html`<div class="pm-hours" role="group" aria-label="Working hours">
      <span id="pmHoursHead">Working hours</span>
      <label class="switch small" title=${hours.on ? "Working hours on: checks slow down and reviews wait outside these hours. Switch off to work always"
        : "Working hours off: always working, at any hour. Switch on to slow down and wait outside set hours"}>
        <input type="checkbox" id="pmHoursOn" aria-labelledby="pmHoursHead" checked=${hours.on} onChange=${e => save({on: e.target.checked}, true)}/><span class="track"></span></label>
      ${hours.on ? html`<span class="pm-times">
          ${timeField("pmFrom", "Working hours from (24 h)", hours.from, from => save({from}))}<span aria-hidden="true">–</span>
          ${timeField("pmTo", "Working hours to (24 h)", hours.to, to => save({to}))}</span>`
        : html`<span class="pm-off">off: the same at any hour</span>`}
    </div>`;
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
        : list("pmEvery", "Check every", every, false, rules.check, onDuration)}</div>`;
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
  return Object.assign(part("pickmenu", {draw, frame: "panel pm-frame", states: {
    "hours on": slice(on, true, 60, 3600, rules),
    "hours off": slice({on: false, from: "08:00", to: "19:00"}, false, 300, 3600, rules),
    "a duration in force": slice(on, true, 7200, 0, rules),
  }}), {slice, mount});
})();
