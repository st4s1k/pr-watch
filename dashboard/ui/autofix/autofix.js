// ---------- Auto-fix: Enable Auto-fix next to My PRs' title (auto_fix.on), and each PR's own Auto-fix on its card ----------
// Enable Auto-fix sends nothing by itself: on, each My PRs card with open findings (or its own on) gets its own
// Auto-fix switch (bin/autofix.py, off by default). A PR's Auto-fix on sends its open findings to the Claude session
// on its branch now, then each new wave by itself, to fix them, run the repo's tests and stage the change; off stops
// that, so you read a wave and mark what you do not want first. Beside it, while it is on, Push by itself
// (bin/pushfixes.py, on by default): once every finding is settled the session pushes exactly the change the review
// read, and pushLine() says so under the findings ("pushed 4a1b2c3 · fixes f1, f3", or why not); off, the fixes stay
// staged for your push. The heading leaves an empty span with data-autofix, a card's foot one from slot(). The page's
// state, act, esc and when.
const autofixUi = (() => {
  const {html, render} = htmPreact;

  const Switch = ({name, label, help, on, onFlip, data}) => html`<label class="switch small"><input type="checkbox"
    ...${data} aria-label=${label} checked=${on} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span><span>${
    name}<${switchHelp.Circle} id=${help}/></span></label>`;

  function AutoFix({on, onFlip, pr, said, push, onPush}) {   // pr: a card's ("api#199"), else the title's
    const fix = html`<${Switch} name=${pr ? "Auto-fix" : "Enable Auto-fix"} label=${pr ? `Auto-fix ${pr}` : "Enable Auto-fix"}
      help=${pr ? "pr_auto_fix" : "auto_fix"} on=${on} onFlip=${onFlip} data=${pr ? {"data-autofix-pr": pr} : {"data-autofix-switch": ""}}/>`;
    const pushes = pr && on && typeof push === "boolean" && html`<${Switch} name="Push by itself" label=${`Push by itself ${pr}`}
      help="pr_auto_push" on=${push} onFlip=${onPush} data=${{"data-autopush-pr": pr}}/>`;
    return html`<span class="fixrow">${fix}${pushes}</span>${said && html`<span class="fixsent">${said}</span>`}`;
  }

  const draw = (el, props) => render(html`<${AutoFix} ...${props}/>`, el);
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const slot = (pr, local, open) => local && pr.autoFix && (open || pr.autoFix.on) ? `<span class="fixslot" data-autofix-card="${esc(keyOf(pr))}"></span>` : "";
  const pushLine = pr => {                             // under the findings: the push made, or what held it
    const line = (pr.fixPush || {}).line;
    return line ? `<div class="pushline${line.needs ? " needs" : ""}">${esc(line.text)}</div>` : "";
  };
  const SENT = ["sent", "delivered"];                 // what came of the last message (bin/devtell.py): the telling
  const said = pr => {                                 // line says the rest (held, not sent, not delivered)
    const t = (pr.thread || {}).tell || {}, last = t.told;
    return pr.autoFix.on && last && SENT.includes(last.status) && last.what !== "stopped telling"
      ? `sent to ${t.name} at ${when(last.at)}` : "";
  };

  function mount(root) {                                // the title's and each card's; shown at once, the answer carries the state
    root.querySelectorAll("[data-autofix]").forEach(el => draw(el, {on: !!(state.autoFix || {}).on, onFlip: box => {
      const on = box.checked;
      act(on ? "auto-fix-on" : "auto-fix-off", box.closest(".switch"), {}, () => state.autoFix = {on});
    }}));
    root.querySelectorAll("[data-autofix-card]").forEach(el => {
      const pr = (state.myPrs || []).find(p => keyOf(p) === el.dataset.autofixCard);
      if (pr && pr.autoFix) draw(el, {on: pr.autoFix.on, pr: keyOf(pr), said: said(pr), push: (pr.fixPush || {}).on,
        onFlip: box => act("thread-autofix", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.autoFix = {on: box.checked}),
        onPush: box => act("thread-autopush", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.fixPush = Object.assign({}, pr.fixPush, {on: box.checked}))});
    });
  }

  const none = () => {};
  return Object.assign(part("autofix", {draw, frame: "autofix-frame", states: {
    off: {on: false, onFlip: none},
    on: {on: true, onFlip: none},
    "a PR's, off": {on: false, pr: "api#199", onFlip: none},
    "a PR's, on": {on: true, pr: "api#199", onFlip: none, said: "sent to API-12 at 12:41", push: true, onPush: none},
    "a PR's, on, staged only": {on: true, pr: "api#199", onFlip: none, push: false, onPush: none},
  }}), {mount, slot, pushLine});
})();
