// ---------- Auto-fix: Enable Auto-fix next to My PRs' title (auto_fix.on), and each PR's own Auto-fix on its card ----------
// Enable Auto-fix sends nothing by itself: on, each My PRs card with open findings (or its own on) gets its own
// Auto-fix switch (bin/autofix.py, off by default). A PR's Auto-fix on sends its open findings to its ticket's Claude
// session now (bin/ticketsession.py), then each new wave by itself, to fix them, run the repo's tests and stage the change; off stops
// that, so you read a wave and mark what you do not want first. Beside it, while it is on, Auto-push
// (bin/pushfixes.py, on by default): once every finding is settled the session pushes exactly the change the review
// read, and pushLine() says so under the findings ("pushed 4a1b2c3 · fixes f1, f3", or why not); off, the fixes stay
// staged for your push. Beside Enable Auto-fix while it is on, Enable Auto-push (auto_push.on, on by default): off,
// no card shows its Auto-push and the fixes stay staged; on again, each PR's is as it was left. The heading leaves an
// empty span with data-autofix, a card's foot one from slot(). The page's state, act, esc and when.
const autofixUi = (() => {
  const {html, render} = htmPreact;

  const Switch = ({name, label, help, on, onFlip, data}) => html`<label class="switch small"><input type="checkbox"
    ...${data} aria-label=${label} checked=${on} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span><span>${
    name}<${switchHelp.Circle} id=${help}/></span></label>`;

  const FIX = {name: "Auto-fix", help: ["auto_fix", "pr_auto_fix"], data: ["data-autofix-switch", "data-autofix-pr"]};
  const PUSH = {name: "Auto-push", help: ["auto_push", "pr_auto_push"], data: ["data-autopush-switch", "data-autopush-pr"]};
  const named = ({name, help, data}, pr) => pr      // a card's switch (pr: "api#199"), else the title's Enable one
    ? {name, label: `${name} ${pr}`, help: help[1], data: {[data[1]]: pr}}
    : {name: `Enable ${name}`, label: `Enable ${name}`, help: help[0], data: {[data[0]]: ""}};

  function AutoFix({on, onFlip, pr, said, push, onPush}) {   // push: Auto-push's state, not a boolean: no switch
    const fix = html`<${Switch} ...${named(FIX, pr)} on=${on} onFlip=${onFlip}/>`;
    const pushes = on && typeof push === "boolean" && html`<${Switch} ...${named(PUSH, pr)} on=${push} onFlip=${onPush}/>`;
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

  const flip = (action, key) => box => {               // a title's switch: shown at once, the answer carries the state
    const on = box.checked;
    act(`${action}-${on ? "on" : "off"}`, box.closest(".switch"), {}, () => state[key] = {on});
  };

  function mount(root) {                                // the title's and each card's
    const pushes = (state.autoPush || {}).on !== false;   // Enable Auto-push: off, no card shows its Auto-push
    root.querySelectorAll("[data-autofix]").forEach(el => draw(el, {on: !!(state.autoFix || {}).on, push: pushes,
      onFlip: flip("auto-fix", "autoFix"), onPush: flip("auto-push", "autoPush")}));
    root.querySelectorAll("[data-autofix-card]").forEach(el => {
      const pr = (state.myPrs || []).find(p => keyOf(p) === el.dataset.autofixCard);
      if (pr && pr.autoFix) draw(el, {on: pr.autoFix.on, pr: keyOf(pr), said: said(pr),
        push: pushes ? (pr.fixPush || {}).on : null,
        onFlip: box => act("thread-autofix", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.autoFix = {on: box.checked}),
        onPush: box => act("thread-autopush", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
          () => pr.fixPush = Object.assign({}, pr.fixPush, {on: box.checked}))});
    });
  }

  const none = () => {};
  return Object.assign(part("autofix", {draw, frame: "autofix-frame", states: {
    off: {on: false, onFlip: none},
    on: {on: true, onFlip: none, push: true, onPush: none},
    "on, Auto-push off": {on: true, onFlip: none, push: false, onPush: none},
    "a PR's, off": {on: false, pr: "api#199", onFlip: none},
    "a PR's, on": {on: true, pr: "api#199", onFlip: none, said: "sent to API-12 at 12:41", push: true, onPush: none},
    "a PR's, on, staged only": {on: true, pr: "api#199", onFlip: none, push: false, onPush: none},
  }}), {mount, slot, pushLine});
})();
