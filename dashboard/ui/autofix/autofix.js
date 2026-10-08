// ---------- Auto-fix: each PR's own Auto-fix on its My PRs card, while Fix (auto_fix.on) is on in the flow ----------
// Fix, in My PRs' flow (ui/mineflow/), sends nothing by itself: on, each My PRs card with open findings (or its own
// on) gets its own Auto-fix switch (bin/autofix.py, off by default). A PR's Auto-fix on sends its open findings to its ticket's Claude
// session now (bin/ticketsession.py), then each new wave by itself, to fix them, run the repo's tests and stage the change; off stops
// that, so you read a wave and mark what you do not want first. Beside it, while it is on, Auto-push
// (bin/pushfixes.py, on by default): once every finding is settled the session is told to push them in the PR's one
// commit, and pushLine() says the push in the card's status line ("pushed 4a1b2c3 · fixes f1, f3", or why not), as
// sent() says the last message ("sent to API-12 at 12:41"); off, the fixes stay
// staged for your push. Push, after Fix in the flow (auto_push.on, on by default, greyed while Fix is off): off,
// no card shows its Auto-push and the fixes stay staged; on again, each PR's is as it was left. A card's bar leaves
// an empty span from slot(). The page's state, act, esc and when.
const autofixUi = (() => {
  const {html, render} = htmPreact;

  const Switch = ({name, label, help, on, onFlip, data}) => html`<label class="switch small wordsfirst"><input type="checkbox"
    ...${data} aria-label=${label} checked=${on} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span><span>${
    name}<${switchHelp.Circle} id=${help}/></span></label>`;

  const FIX = {name: "Auto-fix", help: "pr_auto_fix", data: "data-autofix-pr"};
  const PUSH = {name: "Auto-push", help: "pr_auto_push", data: "data-autopush-pr"};
  const named = ({name, help, data}, pr) => ({name, label: `${name} ${pr}`, help, data: {[data]: pr}});   // pr: "api#199"

  function AutoFix({on, onFlip, pr, push, onPush}) {   // push: Auto-push's state, not a boolean: no switch
    const fix = html`<${Switch} ...${named(FIX, pr)} on=${on} onFlip=${onFlip}/>`;
    const pushes = on && typeof push === "boolean" && html`<${Switch} ...${named(PUSH, pr)} on=${push} onFlip=${onPush}/>`;
    return html`<span class="fixrow">${fix}${pushes}</span>`;
  }

  const draw = (el, props) => render(html`<${AutoFix} ...${props}/>`, el);
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const slot = (pr, local, open) => local && pr.autoFix && (open || pr.autoFix.on) ? `<span class="fixslot" data-autofix-card="${esc(keyOf(pr))}"></span>` : "";
  const pushLine = pr => {                             // under the findings: the push made, or what held it
    const line = (pr.fixPush || {}).line;
    return line ? `<div class="pushline${line.needs ? " needs" : ""}">${esc(line.text)}</div>` : "";
  };
  const SENT = ["sent", "delivered"];                 // what came of the last message (bin/devtell.py): the telling
  const sent = pr => {                                 // line says the rest (held, not sent, not delivered); in the card's
    const t = (pr.thread || {}).tell || {}, last = t.told;   // status line, so its buttons stay on one line
    return pr.autoFix && pr.autoFix.on && last && SENT.includes(last.status) && last.what !== "stopped telling"
      ? `<span class="fixsent">sent to ${esc(t.name)} at ${esc(when(last.at))}</span>` : "";
  };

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
    "a PR's, on": {on: true, pr: "api#199", onFlip: none, push: true, onPush: none},
    "a PR's, on, staged only": {on: true, pr: "api#199", onFlip: none, push: false, onPush: none},
  }}), {mount, slot, sent, pushLine});
})();
