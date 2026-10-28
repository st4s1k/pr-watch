// ---------- Auto-fix: each PR's own Auto-fix on its My PRs card, while Fix (auto_fix.on) is on in the flow ----------
// Fix, in My PRs' flow (ui/mineflow/), sends nothing by itself: on, each My PRs card gets its own Auto-fix switch
// (bin/myprs/), always, with or without findings; off for a new PR unless its ticket was started Fully automatic
// (Start's dialog, ui/startdialog/). A PR's Auto-fix on sends its open findings to its ticket's Claude
// session now (bin/ticketsession.py), then each new wave by itself, to fix them, run the repo's tests and stage the change; off stops
// that, so you read a wave and mark what you do not want first. Beside it Auto-push (bin/pushfixes.py; off for a
// new PR unless its ticket is Fully automatic), greyed while the PR's Auto-fix is off: once every finding is settled
// and the session said its fixes are staged, PR Watch pushes them in the PR's one commit, and pushLine() says the push under the card's sentence
// ("pushed 4a1b2c3 · fixed “Rename the amount field” and 1 handed change ›", in words: ui/itemwords/, drawn by drawPush();
// or why not); off, the fixes stay staged for your push. Push, after Fix in the flow
// (auto_push.on, on by default, greyed while Fix is off): off,
// no card shows its Auto-push and the fixes stay staged; on again, each PR's is as it was left. A card's bar leaves
// an empty span from slot(). The page's state, act and esc.
const autofixUi = (() => {
  const {html, render} = htmPreact;

  const Switch = ({name, label, help, on, onFlip, data, disabled}) => html`<label class="switch small wordsfirst"><input type="checkbox"
    ...${data} aria-label=${label} checked=${on} disabled=${disabled} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span><span>${
    name}<${switchHelp.Circle} id=${help}/></span></label>`;

  const FIX = {help: "pr_auto_fix", data: "data-autofix-pr"};
  const PUSH = {help: "pr_auto_push", data: "data-autopush-pr"};
  const named = ({help, data}, pr) => {                // pr: "api#199"
    const name = switchHelp.name(help);
    return {name, label: `${name} ${pr}`, help, data: {[data]: pr}};
  };

  function AutoFix({on, onFlip, pr, push, onPush}) {   // push: Auto-push's state, not a boolean: no switch
    const fix = html`<${Switch} ...${named(FIX, pr)} on=${on} onFlip=${onFlip}/>`;
    const pushes = typeof push === "boolean" && html`<${Switch} ...${named(PUSH, pr)} on=${push} onFlip=${onPush} disabled=${!on}/>`;
    return html`<span class="fixrow">${fix}${pushes}</span>`;
  }

  const draw = (el, props) => render(html`<${AutoFix} ...${props}/>`, el);
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const slot = (pr, local) => local && pr.autoFix ? `<span class="fixslot" data-autofix-card="${esc(keyOf(pr))}"></span>` : "";
  const pushLine = pr => {                             // under the card's sentence: the push made, or what held it
    const line = (pr.fixPush || {}).line;
    if (!line) return "";
    return (line.ids || []).length ? `<div class="pushline" data-pushline="${esc(keyOf(pr))}"></div>`   // drawPush() fills it
      : `<div class="pushline${line.needs ? " needs" : ""}">${esc(line.text)}</div>`;
  };
  function drawPush(root, prs) {                        // each push line's "· fixed" and what, in words
    root.querySelectorAll("[data-pushline]").forEach(el => {
      const pr = prs.find(p => keyOf(p) === el.dataset.pushline), line = pr && (pr.fixPush || {}).line;
      if (line) render(html`${line.text} · fixed <${itemWords.Items} pr=${pr} ids=${line.ids} k=${keyOf(pr) + " pushed"}/>`, el);
    });
  }

  function mount(root) {                                // each card's
    const pushes = (state.autoPush || {}).on !== false;   // Push off: no card shows its Auto-push
    root.querySelectorAll("[data-autofix-card]").forEach(el => {
      const pr = (state.myPrs || []).find(p => keyOf(p) === el.dataset.autofixCard);
      if (pr && pr.autoFix) draw(el, {on: pr.autoFix.on, pr: keyOf(pr),
        push: pushes ? (pr.fixPush || {}).on : null,
        onFlip: box => act("thread-autofix", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.autoFix = {on: box.checked}),
        onPush: box => act("thread-autopush", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.fixPush = Object.assign({}, pr.fixPush, {on: box.checked}))});
    });
  }

  const none = () => {};
  return Object.assign(part("autofix", {draw, frame: "autofix-frame", states: {
    "a PR's, off": {on: false, pr: "api#199", onFlip: none},
    "a PR's, both off": {on: false, pr: "api#199", onFlip: none, push: false, onPush: none},
    "a PR's, on": {on: true, pr: "api#199", onFlip: none, push: true, onPush: none},
    "a PR's, on, staged only": {on: true, pr: "api#199", onFlip: none, push: false, onPush: none},
  }}), {mount, slot, pushLine, drawPush});
})();
