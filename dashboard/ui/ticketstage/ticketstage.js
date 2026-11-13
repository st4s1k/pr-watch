// ---------- ticketstage: a My tickets row's grey stage line ----------
// The kept step's word and whose move it is ("Building · working", "Waits for a subtask · waits for ABC-2"), read from
// the row's `stage` (crates/features/tickets/src/stage.rs writes every word), and after it, once a state that waits for
// you stayed longer than Settings › Tickets "Remind after", "reminded 17:05" in amber. A row with no kept step has no
// line. The row's own words are the owner line's (ui/mytickets/); this one is the step's.
const ticketStage = (() => {
  const {html, render} = htmPreact;

  // s: the row's stage {text, reminded}, none: no line
  const line = s => s && s.text ? html`<div class="tkstage" title=${s.text}>${s.text}${s.reminded &&
    html` · <span class="tkreminded">${s.reminded}</span>`}</div>` : null;

  const draw = (el, {s}) => render(line(s), el);

  const stage = (text, reminded = "") => ({state: "x", word: text.split(" · ")[0], text, reminded});
  return Object.assign(part("ticketstage", {kind: "other", note: "A My tickets row's grey stage line.", draw, frame: "ticketstage-frame", states: {
    "building": {s: stage("Building · working")},
    "waits for a subtask": {s: stage("Waits for a subtask · waits for API-2")},
    "plan ready, reminded": {s: stage("Plan ready · yours", "reminded 17:05")},
    "no step kept": {s: null},
  }}), {line});
})();
