// ---------- My PRs' flow, under the summary line: Review, Fix, Push, Merge ----------
// What happens to your PR, left to right (the maintainer: "B: The flow"): each step a slim switch with its name and a
// few words under it, joined by a line that glows green between two that are on, dashed grey otherwise. Push is
// greyed and cannot be turned while Fix is off; Merge does not depend on Push. A step's name shows its "?" words on
// hover and focus (ui/switchhelp/). The boxes are mineSwitches' (data-switch: bound and flipped there, after mount).
// Narrow (a phone, the gallery) the flow stacks: one switch per row, the line between them vertical. The page leaves
// <div data-mineflow>.
const mineFlow = (() => {
  const {html, render} = htmPreact;
  const STEPS = [{action: "mine-review", name: "Review", words: "each push, privately"},
    {action: "auto-fix", name: "Fix", words: "your session fixes"},
    {action: "auto-push", name: "Push", words: "once all is settled"},
    {action: "auto-merge", name: "Merge", words: "approved and green"}];
  const lit = s => s.on && !s.locked;
  const nameOf = action => (STEPS.find(s => s.action === action) || {}).name;

  function Flow({steps}) {                              // [{action, name, words, label, help, ids, on, locked, needs}]
    return html`<div class="mineflow" role="group" aria-label="What happens to your PRs">${steps.map((s, at) => html`
      ${at > 0 && html`<span class=${"flowlink" + (lit(steps[at - 1]) && lit(s) ? " on" : "")} aria-hidden="true"></span>`}
      <label class=${"switch slim flowstep" + (lit(s) ? " on" : "") + (s.locked ? " locked" : "")} id=${s.ids && s.ids[0]}
        title=${s.locked ? `Turn ${nameOf(s.needs)} on first` : undefined}>
        <input type="checkbox" id=${s.ids && s.ids[1]} data-switch=${s.action} aria-label=${s.label} checked=${s.on}
          disabled=${s.locked}/><span class="track"></span>
        <span class="flowwords"><b ...${switchHelp.attrs(s.help)}>${s.name}</b><small>${s.words}</small></span>
      </label>`)}</div>`;
  }

  const draw = (el, props) => render(html`<${Flow} ...${props}/>`, el);
  const steps = () => STEPS.map(s => Object.assign({}, s, mineSwitches.step(s.action)));
  const mount = root => root.querySelectorAll("[data-mineflow]").forEach(el => draw(el, {steps: steps()}));

  const sample = (on, locked = []) => ({steps: STEPS.map((s, at) => Object.assign({}, s, {label: s.name,
    help: ["mine_review", "auto_fix", "auto_push", "auto_merge"][at], on: on.includes(s.name), locked: locked.includes(s.name),
    needs: "auto-fix"}))});
  return Object.assign(part("mineflow", {draw, frame: "mineflow-frame", states: {
    "Review, Fix and Push on": sample(["Review", "Fix", "Push"]),
    "all on": sample(["Review", "Fix", "Push", "Merge"]),
    "Fix off: Push greyed, Merge on": sample(["Review", "Push", "Merge"], ["Push"]),
    "all off": sample([]),
  }}), {mount});
})();
