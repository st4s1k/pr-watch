// ---------- My PRs' flow, under the summary line: Review, Fix, Push, Merge ----------
// What happens to your PR, left to right (the maintainer: "B: The flow", then "A" to the stepper): four equal columns,
// each a slim switch with its name centred under it, the switches on one level, joined by a line from one switch's
// edge to the next one's that glows green between two that are on, dashed grey otherwise. Push is greyed and cannot
// be turned while Fix is off; Merge does not depend on Push. A step's name shows its "?" words on hover and focus
// (ui/switchhelp/): no words under it. The boxes are mineSwitches' (data-switch: bound and flipped there, after
// mount). In a window under 300 px (the flow under 268 px) it stacks: one switch per row, the line between them
// vertical; every phone keeps the row. The page leaves <div data-mineflow>.
// My tickets' flow is the same stepper (tickets(): Plan, Build, Fully automatic, then the words "then My PRs: Review, Fix, Push,
// Merge" in a wider last column), drawn by the tab (ui/mytickets/) in a <div class="flowbox">: its switches are
// the tab's, each step's flip(on, its label) turns it (no data-switch: mineSwitches never binds them). Its last
// words name the first switch that is off, from Plan to Merge, where the flow stops: "· stops at Merge: off". The
// same switches are in Settings › Automation.
const mineFlow = (() => {
  const {html, render} = htmPreact;
  const stepOf = id => switchHelp.row(id).step || switchHelp.name(id);   // a flow shows a switch by its short step name
  const STEPS = [["mine-review", "mine_review"], ["auto-fix", "auto_fix"], ["auto-push", "auto_push"],
    ["auto-merge", "auto_merge"]].map(([action, help]) => ({action, help, name: stepOf(help)}));
  const TICKETS = [["plan", "ticket-plan", "ticket_plan"], ["build", "ticket-build", "ticket_build"],   // bin/tickets/flow.py
    ["full", "ticket-full", "ticket_full"]].map(([key, action, help]) => ({key, action, help, name: stepOf(help)}));
  const TICKETS_TAIL = "then My PRs: " + STEPS.map(s => s.name).join(", ");   // "then My PRs: Review, Fix, Push, Merge"
  const lit = s => s.on && !s.locked;
  const nameOf = action => (STEPS.find(s => s.action === action) || {}).name;
  const flipped = s => s.flip && (event => s.flip(event.currentTarget.checked, event.currentTarget.closest(".switch")));

  // steps: [{action, name, label, help, ids, on, locked, needs, flip}]; tail: words after the last step
  function Flow({steps, label = "What happens to your PRs", tail = ""}) {
    return html`<div class=${"mineflow" + (tail ? " tkflow" : "")} role="group" aria-label=${label}>${
      steps.map((s, at) => html`
      <div class=${"flowstep" + (lit(s) ? " on" : "") + (s.locked ? " locked" : "")}>
        <label class="switch" id=${s.ids && s.ids[0]} title=${s.locked ? `Turn ${nameOf(s.needs)} on first` : undefined}>
          <input type="checkbox" id=${s.ids && s.ids[1]} data-switch=${s.flip ? undefined : s.action}
            aria-label=${s.label} checked=${s.on} disabled=${s.locked} onChange=${flipped(s)}/><span
            class="track"></span><b ...${switchHelp.attrs(s.help)}>${s.name}</b>
        </label>
        ${at < steps.length - 1
          && html`<span class=${"flowlink" + (lit(s) && lit(steps[at + 1]) ? " on" : "")} aria-hidden="true"></span>`}
      </div>`)}${tail && html`<div class="flowtail">${tail}</div>`}</div>`;
  }

  const draw = (el, props) => render(html`<${Flow} ...${props}/>`, el);
  const steps = () => STEPS.map(s => Object.assign({}, s, mineSwitches.step(s.action)));
  const mount = root => root.querySelectorAll("[data-mineflow]").forEach(el => draw(el, {steps: steps()}));
  // My tickets' flow: on {plan, build, full} as the tab's answer says; onFlip(action, on, label) turns one
  // the first switch that is off, from Plan to Merge: where the flow stops (mineOn(action): a My PRs step is on)
  const stop = (on, mineOn) => (TICKETS.find(s => !(on || {})[s.key]) || STEPS.find(s => !mineOn(s.action)) || {}).name;
  const stopWords = (on, mineOn) => { const name = stop(on, mineOn); return name ? ` · stops at ${name}: off` : ""; };
  const tickets = (on, onFlip, mineOn = action => mineSwitches.step(action).on) => ({label: "What happens to your tickets",
    tail: TICKETS_TAIL + stopWords(on, mineOn), steps: TICKETS.map(s =>
    Object.assign({}, s, {label: switchHelp.name(s.help), on: !!(on || {})[s.key],
      flip: (now, control) => onFlip(s.action, now, control)}))});
  const ticketsSample = on => {                         // the tour's example, where the tab is not open
    const box = Object.assign(document.createElement("div"), {className: "flowbox"});
    draw(box, tickets(on, () => {}, () => true));
    return box;
  };

  const sample = (on, locked = []) => ({steps: STEPS.map(s => Object.assign({}, s, {label: switchHelp.name(s.help),
    on: on.includes(s.name), locked: locked.includes(s.name), needs: "auto-fix"}))});
  return Object.assign(part("mineflow", {kind: "bar", note: "My PRs' flow under the summary line.", draw, frame: "mineflow-frame", states: {
    "Review, Fix and Push on": sample(["Review", "Fix", "Push"]),
    "all on": sample(["Review", "Fix", "Push", "Merge"]),
    "Fix off: Push greyed, Merge on": sample(["Review", "Push", "Merge"], ["Push"]),
    "all off": sample([]),
    "My tickets: Plan on": tickets({plan: true}, () => {}, () => true),
    "My tickets: Plan and Build on": tickets({plan: true, build: true, full: true}, () => {}, () => true),
    "My tickets: Fully automatic off": tickets({plan: true, build: true}, () => {}, () => true),
    "My tickets: stops at Merge": tickets({plan: true, build: true}, () => {}, action => action !== "auto-merge"),
    "My tickets: all off": tickets({}, () => {}, () => true),
  }}), {Flow, mount, tickets, ticketsSample});
})();
