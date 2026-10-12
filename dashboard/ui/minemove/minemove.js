// ---------- My PRs: whose move it is, one sentence under an opened card's row ----------
// The maintainer (2026-10-10, on #195's card): "need to improve the visual on my pr cards, hard to read, a lot of
// text, little structure", then "now looks better" to specs/mycard-owners-accepted.png (mockups/mycard-rival,
// extra.css: .rv-say, .rv-who). One sentence says whose move it is, the owner's name its menu (ui/telling/), the
// one action right after it: "API-12 ⌄ has not answered 4 findings for 49 min. Open terminal" (Stop telling and
// Tell again stay in the name's menu, as decided for the session's name); "Your move: the check test failed. ·
// API-12 is on the other 2"; with nobody's move, the state's words (ui/minesay/). It takes the place of the state
// sentence and the Session part. What that part also said (how the session got the PR, when it was told, why its
// message did not reach it, the others on the ticket behind a fold with words) heads the session's owner group in
// the Open part (ui/mineopen/), else sits muted under the sentence. picks(): the sentence carries the session's
// menu, so its group's name is plain.
// MOVES are tried in order and the first that holds speaks; a session's own state speaks through SESSION. Built from
// what the status already has: the session told (pr.thread.tell), each item's owner (pr.thread.owners, ui/owner/),
// your calls (ui/needsyou/), the checks (ui/ci/). The card leaves an empty .mmove, then the push of the fixes
// (ui/autofix/) and how a session claims a PR (ui/telling/) under it (slot()); mount() draws the sentence. The
// page's esc, openTerminal and mineState; a view gives {when, seconds, span, local}, the page's own unless given
// (ownerUi.view()). sessionTone() is the session's own state in the sentence's tone, for the strip (ui/minestrip/).
const mineMove = (() => {
  const {html, render} = htmPreact;
  const count = mineSay.count;
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const TERM = {label: "Open terminal", title: "Its window here: watch it work and answer its questions; Close leaves it running"};
  const STARTS = ["starting", "started", "start failed"];   // Auto-fix's own session: said with nothing open too
  const late = (c, kind) => c.of([kind]);               // the items stuck, [[id, owner]]

  function context(pr, view) {                          // c: what the moves read
    const t = (pr.thread || {}).tell || null, owners = Object.entries((pr.thread || {}).owners || {});
    return {pr, t, view, open: mineSay.open(pr), word: teamUi.open(pr).length ? "item" : "finding",
      calls: needsYouUi.count(pr), name: t ? mineSay.short(t.name, pr.repo) : "",
      of: kinds => owners.filter(([, o]) => kinds.includes(o.kind))};   // [[id, owner]] of these kinds
  }
  const who = c => ({pick: c.name});                    // the session's name, its menu
  const what = list => count(list.length, list.every(([id]) => /^f\d/.test(id)) ? "finding" : "item");
  const longest = (c, list) => Math.max(...list.map(([, o]) => ownerUi.minutes(c.view, o.since)));
  const since = c => (on => on.length ? ` for ${c.view.span(c.view.seconds(on[0][1].since))}` : "")(c.of(["on it"]));
  const busy = (c, n) => c.t && n > 0 && (tellingUi.onIt(c.t) || c.t.state === "started")   // "API-12 is on the other 2"
    ? `${c.name} is on the other ${n === 1 ? "one" : n}` : "";
  const checkYours = c => {                             // a required check fails and no session has it
    const first = ciUi.first(c.pr), o = first && ((c.pr.thread || {}).owners || {})[ownerUi.checkId(first)];
    return (c.pr.ci || {}).state === "red" && !!first && (!o || o.kind === "waits");
  };

  const own = c => c.t.ticket ? [{pick: c.t.ticket}, "'s session"] : [{pick: "this PR's session"}];
  const untold = c => ({tone: "amber", yours: true, words: [who(c), ` did not get the findings: ${tellingUi.status(c.t)}.`]});   // Tell again: its menu
  const SESSION = {                                     // the session told (bin/devtell.py's state), with open items
    telling: c => tellingUi.untold(c.t) ? untold(c)
      : tellingUi.onIt(c.t) ? {tone: "blue", words: [who(c), ` is on ${count(c.open, c.word)}${since(c)}.`]}
      : c.t.told ? {tone: "blue", words: [who(c), ` was told ${count(c.open, c.word)} at ${c.view.when(c.t.told.at)}.`], timed: true}
      : {tone: "blue", words: [who(c), ` gets ${count(c.open, c.word)} next.`]},
    "no messaging": c => ({tone: "blue", words: [who(c), ` gets ${count(c.open, c.word)} at its next prompt on ${c.t.branch}.`]}),
    "not mine": c => ({tone: "amber", yours: true, words: [who(c), " says this PR is not its own."]}),
    stopped: c => ({tone: "amber", yours: true, words: ["you stopped telling ", who(c), "."]}),
    none: c => ({tone: "amber", yours: true, words: [`${count(c.open, c.word)} ${c.open === 1 ? "waits" : "wait"} for `, {pick: "a session"}, "."]}),
    ended: c => ({tone: "amber", yours: true, words: [`${c.t.ended.name} ended: pick `, {pick: "the next session"},
      ownerUi.candidates(c.t).length ? "." : ` once you open one on ${tellingUi.about(c.t)}.`]}),
    off: c => tellingUi.untold(c.t) ? untold(c)
      : {tone: "amber", yours: true, words: ["Auto-fix is off, so nothing goes to ", c.t.name ? who(c) : {pick: "a session"}, " by itself."]},
    starting: c => ({tone: "blue", words: ["Auto-fix is starting ", ...own(c), "."]}),
    started: c => tellingUi.untold(c.t) ? untold(c) : c.t.because
      ? {tone: "blue", words: [{pick: "PR Watch's own session"}, ` fixes this: ${c.t.because}.`], act: TERM}
      : {tone: "blue", words: [...own(c), (c.t.ids || []).length ? ` is fixing ${c.t.ids.join(", ")}.` : " is on it."], act: TERM},
    "start failed": c => ({tone: "amber", yours: true, words: ["Auto-fix could not start ", ...own(c), `: ${c.t.why}.`]}),
  };

  const stuckBy = c => {                                // the session stuck: its name, its menu while one is told
    const said = late(c, "stuck")[0][1].who;           // as its owner lines say it
    return c.t ? {pick: c.t.name ? c.name : said} : said;
  };
  const MOVES = [                                       // [holds(c), its sentence(c)]: the first that holds speaks
    [c => late(c, "stuck").length, c => ({tone: "red", words: [stuckBy(c), ` has not answered ${what(late(c, "stuck"))} for ${
      longest(c, late(c, "stuck"))} min.`], act: c.t && ownerUi.started(c.t) && TERM})],
    [c => late(c, "review stuck").length, c => ({tone: "red", words: [`The review has not answered ${what(late(c, "review stuck"))} for ${
      longest(c, late(c, "review stuck"))} min.`]})],
    [c => c.t && (c.of(["approval"]).length || (c.t.told || {}).status === "held"), c => ({tone: "amber", yours: true,
      words: [who(c), " waits for your approval in its window."], act: ownerUi.started(c.t) && TERM})],   // its call too: this first
    [c => c.t && c.t.state === "start failed", c => SESSION["start failed"](c)],   // the same
    [c => c.calls, c => ({yours: true, words: [`${count(c.calls, "item")} ${c.calls === 1 ? "needs" : "need"} your call.`],
      aside: busy(c, c.open - c.calls)})],
    [checkYours, c => ({yours: true, words: [`the check ${ciUi.first(c.pr).name} failed.`], aside: busy(c, c.open)})],
    [c => c.t && SESSION[c.t.state] && (c.open || STARTS.includes(c.t.state)), c => SESSION[c.t.state](c)],
  ];
  function sessionTone(pr, view = ownerUi.view()) {     // "blue" while the session told is on the open items
    const c = context(pr, view);
    return c.t && SESSION[c.t.state] ? SESSION[c.t.state](c).tone : "";
  }
  function move(pr, s, view = ownerUi.view()) {        // {tone, yours, words: [text | {pick}], act, aside, timed}
    const c = context(pr, view), found = MOVES.find(([holds]) => holds(c));
    return found ? found[1](c) : {words: [mineSay.sentence(pr, s)]};   // nobody's move: the state's words
  }

  const opened = new Set();                             // the folds of the others you opened: a redraw keeps them open
  const picks = (pr, s, view = ownerUi.view()) =>       // the sentence carries the session's menu: its group's name is plain
    !!(pr.thread || {}).tell && move(pr, s, view).words.some(w => typeof w !== "string");

  function Move({pr, s, view = ownerUi.view(), onTell = () => {}, onTerm = () => {}}) {
    const said = move(pr, s, view), t = (pr.thread || {}).tell || null, act = view.local && said.act;
    const pick = t ? tellingUi.picker(t, view.local, onTell) : words => words;
    const part = w => typeof w === "string" ? w
      : html`<b class=${"mmwho" + (said.tone ? " " + said.tone : "")}>${pick(w.pick, t ? tellingUi.hover(t) : "")}</b>`;
    const under = !!t && said.words.some(w => typeof w !== "string") && !mineOwners.told(pr, view);   // else in its group
    const facts = under ? tellingUi.facts(t, view, said.timed) : [], also = under && tellingUi.also(t), key = keyOf(pr);
    return html`<p class="mmsay">${said.yours && html`<b class="mmyours">Your move:</b> `}${said.words.map(part)}${act && html` <button
      type="button" class="linkbtn mmact" title=${act.title} onClick=${onTerm}>${
      act.label}</button>`}${said.aside && html` <span class="mmaside">· ${said.aside}</span>`}</p>${
      facts.length > 0 && html`<div class="mmfacts">${facts.join(" · ")}</div>`}${
      also && html`<details class="mmalso" open=${opened.has(key)} onToggle=${e => e.currentTarget.open ? opened.add(key) : opened.delete(key)}><summary>${
        also.summary}</summary><div class="mmfacts">${also.text}</div></details>`}`;
  }

  const draw = (el, props) => render(html`<${Move} ...${props}/>`, el);
  const slot = pr => `<div class="mmove" data-move="${esc(keyOf(pr))}"></div>`   // the sentence, drawn by mount()
    + autofixUi.pushLine(pr) + (note => note ? `<div class="mmnote">${note}</div>` : "")(tellingUi.note(pr));
  function mount(root, prs, view = ownerUi.view()) {   // each opened card's sentence, after the cards are drawn
    root.querySelectorAll(".mmove[data-move]").forEach(el => {
      const pr = prs.find(p => keyOf(p) === el.dataset.move);
      if (pr) draw(el, {pr, s: mineState(pr), view, onTell: (what, one) => tellingUi.tell(pr, what, one),
        onTerm: () => openTerminal({dataset: {term: keyOf(pr), dev: "1"}, textContent: "Open terminal"})});
    });
  }

  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the gallery's times
  const view = {when: () => "23:10", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const finding = (id, more = {}) => Object.assign({id, severity: "major"}, more);
  const card = (thread, more = {}, s = {kind: "findings"}) => ({view, s, pr: Object.assign({repo: "api", number: 195, current: true,
    review: {findings: ["f1", "f2", "f3", "f4"].map(id => finding(id))}, calls: [], ci: null, thread}, more)});
  const tell = more => Object.assign({state: "telling", number: 195, branch: "feature/ABC-123", ticket: "ABC-123",
    name: "API-12-api", session: "s1", told: {at: ago(49), what: "f1, f2, f3, f4", status: "delivered"},
    claimed: {by: "session", at: ago(52)}, also: [], others: [{session: "s2", name: "API-7-api", branch: "main"}]}, more);
  const stuck = id => [id, {kind: "stuck", who: "API-12", since: ago(49)}];
  return Object.assign(part("minemove", {draw, frame: "panel minemove-frame", states: {
    "one owner, stuck": card({tell: tell({state: "started"}), owners: Object.fromEntries(["f1", "f2", "f3", "f4"].map(stuck))}),
    "three owners": card({tell: tell({name: "API-7-api"}), owners: {f2: {kind: "on it", who: "API-7", since: ago(3)}}},
      {review: {findings: [finding("f1", {mark: "done"}), finding("f2"), finding("f3")]},
        ci: {state: "red", failing: [{name: "build (ubuntu-latest)", required: true}]}}),   // your move: the check; a session on the rest
    "a review running": card(null, {review: null, current: false, background: {phase: "reviewing", startedAt: ago(4)}}, {kind: "reviewing"}),
    "clean and approved": card(null, {review: {findings: [finding("f1", {mark: "fixed"}), finding("f2", {mark: "not relevant"})]},
      reviewDecision: "APPROVED"}, {kind: "clean"}),
    "conflicts": card(null, {review: {findings: []}, behindMain: {branch: "main", conflicts: true}}, {kind: "behind"}),
    "on it": card({tell: tell(), owners: {f1: {kind: "on it", who: "API-12", since: ago(3)}}}),
    "picked by PR Watch, told": card({tell: tell({claimed: null})}),
    "not delivered": card({tell: tell({told: {at: ago(5), what: "f1", status: "not delivered"}})}),
    "nobody claimed it": card({tell: tell({state: "none", name: null, session: null, told: null, waits: 4})}),
    "others on the ticket": card({tell: tell({also: [{session: "s3", name: "API-7-api"}, {session: "s4", name: "API-7-web"}]})}),
    "Auto-fix started it": card({tell: tell({state: "started", name: "ABC-123 · Auto-fix", ids: ["f1", "f2"], claimed: null})}),
  }}), {sessionTone, picks, slot, mount, draw});
})();
