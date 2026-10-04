// ---------- Auto-fix: the switch next to My PRs' title (auto_fix.on, bin/channelhint.py) ----------
// What a Claude session of yours that joins its PR's channel does with the findings: off, it lists them and asks you
// before it changes anything; on, it fixes them in your checkout, runs the repo's tests and stages the change, never
// a commit or a push. The heading leaves an empty span with data-autofix. The page's state and act.
const autofixUi = (() => {
  const {html, render} = htmPreact;
  const TITLE = "What a Claude session of yours on the PR's branch does when it joins the channel its review opened. Off: it lists the findings and asks you before it changes anything. On: it fixes them in your checkout, runs the repo's tests and stages the change (git add); it never commits or pushes: both stay yours.";

  function AutoFix({on, onFlip}) {
    return html`<label class="switch small" title=${TITLE}><input type="checkbox" data-autofix-switch aria-label="Auto-fix"
      checked=${on} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span>Auto-fix</label>`;
  }

  const draw = (el, props) => render(html`<${AutoFix} ...${props}/>`, el);

  function mount(root) {                                // the slot next to My PRs' title; shown at once, the answer carries the state
    root.querySelectorAll("[data-autofix]").forEach(el => draw(el, {on: !!(state.autoFix || {}).on, onFlip: box => {
      const on = box.checked;
      act(on ? "auto-fix-on" : "auto-fix-off", box.closest(".switch"), {}, () => state.autoFix = {on});
    }}));
  }

  return Object.assign(part("autofix", {draw, frame: "autofix-frame", states: {
    off: {on: false, onFlip: () => {}},
    on: {on: true, onFlip: () => {}},
  }}), {mount});
})();
