// ---------- Auto-fix: Enable Auto-fix next to My PRs' title (auto_fix.on), and each PR's own Auto-fix on its card ----------
// Enable Auto-fix sends nothing by itself: on, each My PRs card with open findings (or its own on) gets its own
// Auto-fix switch (bin/autofix.py, off by default). A PR's Auto-fix on sends its open findings to the Claude session
// on its branch now, then each new wave by itself, to fix them, run the repo's tests and stage the change, never a
// commit or a push; off stops that, so you read a wave and mark what you do not want first. The heading leaves an
// empty span with data-autofix, a card's foot one from slot(). The page's state, act, esc and when.
const autofixUi = (() => {
  const {html, render} = htmPreact;

  function AutoFix({on, onFlip, pr, said}) {           // pr: a card's ("api#199"), else the title's
    return html`<label class="switch small"><input type="checkbox"
      data-autofix-switch=${pr ? undefined : ""} data-autofix-pr=${pr} aria-label=${pr ? `Auto-fix ${pr}` : "Enable Auto-fix"}
      checked=${on} onChange=${e => onFlip(e.currentTarget)}/><span class="track"></span><span>${pr ? "Auto-fix" : "Enable Auto-fix"}<${
      switchHelp.Circle} id=${pr ? "pr_auto_fix" : "auto_fix"}/></span></label>${said
      && html`<span class="fixsent">${said}</span>`}`;
  }

  const draw = (el, props) => render(html`<${AutoFix} ...${props}/>`, el);
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const slot = (pr, local, open) => local && pr.autoFix && (open || pr.autoFix.on) ? `<span class="fixslot" data-autofix-card="${esc(keyOf(pr))}"></span>` : "";
  const SENT = ["sent", "delivered"];                 // what came of the last message (bin/devtell.py): the channel box
  const said = pr => {                                 // says the rest (held, not sent, not delivered)
    const t = (pr.channel || {}).tell || {}, last = t.told;
    return pr.autoFix.on && last && SENT.includes(last.status) && last.what !== "stopped telling"
      ? `sent to ${t.name} at ${when(last.at)} (${last.what})` : "";
  };

  function mount(root) {                                // the title's and each card's; shown at once, the answer carries the state
    root.querySelectorAll("[data-autofix]").forEach(el => draw(el, {on: !!(state.autoFix || {}).on, onFlip: box => {
      const on = box.checked;
      act(on ? "auto-fix-on" : "auto-fix-off", box.closest(".switch"), {}, () => state.autoFix = {on});
    }}));
    root.querySelectorAll("[data-autofix-card]").forEach(el => {
      const pr = (state.myPrs || []).find(p => keyOf(p) === el.dataset.autofixCard);
      if (pr && pr.autoFix) draw(el, {on: pr.autoFix.on, pr: keyOf(pr), said: said(pr), onFlip: box =>
        act("channel-autofix", box.closest(".switch"), {repo: pr.repo, pr: pr.number, on: box.checked},
            () => pr.autoFix = {on: box.checked})});
    });
  }

  const none = () => {};
  return Object.assign(part("autofix", {draw, frame: "autofix-frame", states: {
    off: {on: false, onFlip: none},
    on: {on: true, onFlip: none},
    "a PR's, off": {on: false, pr: "api#199", onFlip: none},
    "a PR's, on": {on: true, pr: "api#199", onFlip: none, said: "sent to API-12 at 12:41 (f1, f3)"},
  }}), {mount, slot});
})();
