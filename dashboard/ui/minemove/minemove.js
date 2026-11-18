// ---------- My PRs: whose move it is, one sentence under an opened card's row ----------
// The maintainer (2026-10-10, on #195's card): "need to improve the visual on my pr cards, hard to read, a lot of
// text, little structure", then "now looks better" to ~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png (mockups/mycard-rival,
// extra.css: .rv-say, .rv-who). One sentence says whose move it is, the owner's name its link and menu (ui/telling/), the
// one action right after it: "API-12 ⌄ has not answered 4 findings for 49 min. Open terminal" (Stop telling and
// Tell again stay in the name's menu while another session can be switched to, else in the card's ⋯ menu); "Your move: the check test failed. ·
// API-12 is on the other 2"; with nobody's move, the state's words (ui/minesay/). It takes the place of the state
// sentence and the Session part (since 2026-10-22 the fold says it, and this sentence is no longer drawn). What that part also said (how the session got the PR, when it was told, why its
// message did not reach it, the others on the ticket behind a fold with words) heads the session's owner group in
// the session's row in the Not ready fold (ui/readyfold/), its hover.
// MOVES are tried in order and the first that holds speaks; a session's own state speaks through SESSION. Built from
// what the status already has: the session told (pr.thread.tell), each item's owner (pr.thread.owners, ui/owner/),
// your calls (ui/needsyou/), the checks (ui/ci/). The card no longer draws the sentence (2026-10-22: the Not ready fold,
// ui/readyfold/, says it): under() is the push of the fixes (ui/autofix/) and how a session claims a PR (ui/telling/)
// under the fold; why() says a move of yours as plain words, the tooltip of the fold's "You". The
// page's esc, openTerminal and mineState; a view: {when, seconds, span, local}, else ownerUi.view(). Words in a
// span: Preact put fewer after the action.
// row() is the closed row's word, colour and line, as the sentence says them (the maintainer, 2026-10-13: the
// accepted picture's #194 row "Your move · 1 failing check", "API-7 on 2 items" under it, where it said "2 findings"
// in red, "waits for API-7"): a session stuck red, "4 findings · stuck 49 min", "waits for API-12"; a move of yours
// amber, "Your move · " and what is yours, under it who is on the rest, else why. A session on it keeps the state's
// own (amber findings, "waits for API-12"), and so do the states whose word is their own (reviewing, behind, …).
// A move of yours while the first point PR Watch finds missing (ui/mineready/) is a session's: that point, blue (the
// maintainer, 2026-10-19, on #107: "Your move · 1 failing check" while its fix session worked on it).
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
  const who = c => ({pick: c.name, id: c.t && c.t.session});   // the session's name: its link, then its menu
  const what = list => count(list.length, list.every(([id]) => /^f\d/.test(id)) ? "finding" : "item");
  const longest = (c, list) => Math.max(...list.map(([, o]) => ownerUi.minutes(c.view, o.since)));
  const since = c => (on => on.length ? ` for ${c.view.span(c.view.seconds(on[0][1].since))}` : "")(c.of(["on it"]));
  const idle = c => !c.of(["on it"]).length && c.of(["idle"]).length;   // every item the session holds sits idle
  const idleWords = c => ({tone: "amber", words: [who(c), ` is idle on ${count(c.open, c.word)} for ${c.view.span(c.view.seconds(c.of(["idle"])[0][1].since))}.`]});
  const onOthers = (c, n) => !!c.t && n > 0 && (tellingUi.onIt(c.t) || c.t.state === "started");   // the session told is on the rest
  const busy = (c, n) => onOthers(c, n) ? [who(c), ` is on the other ${n === 1 ? "one" : n}`] : "";   // "API-12 is on the other 2": its link
  const busyRow = (c, n) => onOthers(c, n) ? `${c.name} on ${count(n, c.word)}` : "";   // the row's: "API-12 on 2 items"
  const nobodys = (c, check) => (o => !o || o.kind === "waits")(((c.pr.thread || {}).owners || {})[ownerUi.checkId(check)]);
  const checkYours = c => (c.pr.ci || {}).state === "red" && !!ciUi.first(c.pr) && nobodys(c, ciUi.first(c.pr)) && mineReady.yours(c.pr);   // a required one, nobody on it
  const yourChecks = c => ciUi.failing(c.pr).filter(check => check.required && nobodys(c, check)).length;

  // row: {what, line}, the closed row's words (row()); a move of yours says its open items unless it names its own
  const yourOpen = (c, line) => ({what: c.open ? count(c.open, c.word) : "", line});
  const own = c => [{pick: c.t.ticket ? `${c.t.ticket}'s session` : "this PR's session"}];
  const fixer = c => c.t.name ? [who(c)] : own(c);      // the session PR Watch told (the fix session), not an ended story's
  const untold = c => ({tone: "amber", yours: true, words: [who(c), ` did not get the findings: ${tellingUi.status(c.t)}.`],   // Tell again: its menu, or the card's ⋯
    act: ownerUi.started(c.t) && TERM,
    row: yourOpen(c, `${c.name} did not get the findings`)});
  const SESSION = {                                     // the session told (bin/devtell.py's state), with open items
    telling: c => tellingUi.untold(c.t) ? untold(c)
      : tellingUi.onIt(c.t) && idle(c) ? idleWords(c)
      : tellingUi.onIt(c.t) ? {tone: "blue", words: [who(c), ` is on ${count(c.open, c.word)}${since(c)}.`]}
      : c.t.told ? {tone: "blue", words: [who(c), ` was told ${count(c.open, c.word)} at ${c.view.when(c.t.told.at)}.`], timed: true}
      : {tone: "blue", words: [who(c), ` gets ${count(c.open, c.word)} next.`]},
    "no messaging": c => ({tone: "blue", words: [who(c), ` gets ${count(c.open, c.word)} at its next prompt on ${c.t.branch}.`]}),
    "not mine": c => ({tone: "amber", yours: true, words: [who(c), " says this PR is not its own."], row: yourOpen(c, `${c.name} says the PR is not its own`)}),
    stopped: c => ({tone: "amber", yours: true, words: ["you stopped telling ", who(c), "."], row: yourOpen(c, `you stopped telling ${c.name}`)}),
    none: c => ({tone: "amber", yours: true, words: [`${count(c.open, c.word)} ${c.open === 1 ? "waits" : "wait"} for `, {pick: "a session"}, "."],
      row: yourOpen(c, "pick a session")}),
    ended: c => ({tone: "amber", yours: true, words: [`${c.t.ended.name} ended: pick `, {pick: "the next session"},
      ownerUi.candidates(c.t).length ? "." : ` once you open one on ${tellingUi.about(c.t)}.`], row: yourOpen(c, `${c.t.ended.name} ended`)}),
    off: c => tellingUi.untold(c.t) ? untold(c)
      : {tone: "amber", yours: true, words: ["Auto-fix is off, so nothing goes to ", c.t.name ? who(c) : {pick: "a session"}, " by itself."],
        row: yourOpen(c, "Auto-fix is off")},
    starting: c => ({tone: "blue", words: ["Auto-fix is starting ", ...own(c), "."]}),
    started: c => tellingUi.untold(c.t) ? untold(c) : idle(c) ? idleWords(c) : c.t.because
      ? {tone: "blue", words: [{pick: "PR Watch's own session"}, ` fixes this: ${c.t.because}.`], act: TERM}
      : {tone: "blue", words: [...fixer(c), ...(c.t.ids || []).length ? [" is fixing ", {items: c.t.ids}] : [" is on it."]], act: TERM},
    "start failed": c => ({tone: "amber", yours: true, words: ["Auto-fix could not start ", ...own(c), `: ${c.t.why}.`],
      row: yourOpen(c, "Auto-fix could not start the session")}),
  };

  const stuckOwner = c => late(c, "stuck")[0][1].who;  // as its owner lines say it
  const named = c => !!c.t && !!c.t.name;
  const stuckName = c => named(c) ? c.name : stuckOwner(c);
  const stuckBy = c => ({pick: stuckName(c), id: named(c) ? c.t.session : stuckOwner(c)});   // the session stuck: its link, and its menu while one is told
  function stuckMove(c, kind, who, by) {                // red: who has not answered what, for how long; the row's "waits for" by
    const n = what(late(c, kind)), min = longest(c, late(c, kind));
    return {tone: "red", words: [who, ` has not answered ${n} for ${min} min.`], row: {what: ownerUi.stuckWord(n, min), line: `waits for ${by}`}};
  }
  const MOVES = [                                       // [holds(c), its sentence(c)]: the first that holds speaks
    [c => late(c, "stuck").length, c => Object.assign(stuckMove(c, "stuck", stuckBy(c), stuckName(c)), {act: c.t && ownerUi.started(c.t) && TERM})],
    [c => late(c, "review stuck").length, c => stuckMove(c, "review stuck", "The review", "the review")],
    [c => c.t && (c.of(["approval"]).length || (c.t.told || {}).status === "held"), c => ({tone: "amber", yours: true,
      words: [who(c), " waits for your approval in its window."], act: ownerUi.started(c.t) && TERM,
      row: {what: "an approval", line: `in ${c.name}'s window`}})],   // its call too: this first
    [c => c.t && c.t.state === "start failed", c => SESSION["start failed"](c)],   // the same
    [c => c.calls, c => ({yours: true, words: [`${count(c.calls, "item")} ${c.calls === 1 ? "needs" : "need"} your call.`],
      aside: busy(c, c.open - c.calls), row: {what: count(c.calls, "item"), line: busyRow(c, c.open - c.calls)}})],
    [checkYours, c => ({yours: true, words: [`the check ${ciUi.first(c.pr).name} failed.`], aside: busy(c, c.open),
      row: {what: count(yourChecks(c), "failing check"), line: busyRow(c, c.open) || `${ciUi.first(c.pr).name} failed`}})],
    [c => c.t && SESSION[c.t.state] && (c.open || STARTS.includes(c.t.state)), c => SESSION[c.t.state](c)],
  ];
  function move(pr, s, view = ownerUi.view()) {        // {tone, yours, words: [text | {pick} | {items}], act, aside, timed}
    const c = context(pr, view), found = MOVES.find(([holds]) => holds(c));
    return found ? found[1](c) : {words: [mineSay.opened(pr, s)]};   // nobody's move: the state's words, or the checklist's
  }
  const COUNTED = ["findings", "clean", "checks", "unreviewed"];   // the states whose word the move may say; the rest keep theirs
  function row(pr, s, view = ownerUi.view()) {         // the closed row's state, its line (HTML) as s.line; null: the state's own
    const said = COUNTED.includes(s.kind) && move(pr, s, view);
    const own = said && (said.yours || !said.row && (pr.ci || {}).state === "red") && mineReady.owned(pr);   // a session's, not "Your move"
    if (own) return Object.assign({}, s, {word: esc(own.say), colour: "blue", mark: "", line: ""});
    const r = said && said.row;                          // a red move or one of yours
    if (!r) return null;
    const word = said.yours ? ["Your move", r.what].filter(Boolean).join(" · ") : r.what;
    return Object.assign({}, s, {word: esc(word), colour: said.yours ? "amber" : "red", mark: "", line: esc(r.line)});
  }

  // The fix session's own words (pr.live, bin/sessionlive.py), first under the title while it lives: "<name> · <doing>",
  // then "waits for <on>: <waits>"; its Open terminal here. The maintainer (2026-10-20, #109): "what is it doing".
  const nowOf = pr => (pr.live || []).find(one => one.fix && (one.doing || one.waits)) || null;
  const nowWaits = one => !one.waits ? "" : one.on ? `waits for ${one.on}: ${one.waits}` : `waits for ${one.waits}`;

  const opened = new Set();                             // the folds of the others you opened: a redraw keeps them open
  const FIXING = " fixing";                             // the fold of what the session fixes: its key after the PR's
  const picked = w => typeof w !== "string" && "pick" in w;   // a word that is the session's name, its menu

  function Move({pr, s, view = ownerUi.view(), onTell = () => {}, onTerm = () => {}}) {
    const said = move(pr, s, view), t = (pr.thread || {}).tell || null, one = nowOf(pr), act = view.local && !one && said.act;
    const flip = itemWords.useFold(), items = (said.words.find(w => w.items) || {}).items;   // its rows go under the sentence
    const pick = t ? tellingUi.picker(t, view.local, onTell) : tellingUi.named;   // no session told: its link alone, no menu
    const part = w => typeof w === "string" ? w
      : w.items ? html`<${itemWords.Line} pr=${pr} ids=${w.items} k=${keyOf(pr) + FIXING} flip=${flip}/>`   // what it fixes, in words
      : html`<b class=${"mmwho" + (said.tone ? " " + said.tone : "")}>${pick({name: w.pick, id: w.id, title: t ? tellingUi.hover(t) : ""})}</b>`;
    const under = !!t && said.words.some(picked) && !(pr.mineFold || {}).told;   // else in its group
    const facts = under ? tellingUi.facts(t, view, said.timed) : [], also = under && tellingUi.also(t), key = keyOf(pr);
    const now = one && html`<div class="mmnow"><p class="mmdoing"><${sessionLink.link} id=${one.who} name=${one.name} words=${one.doing || nowWaits(one)}/>${view.local && html` <button
      type="button" class="linkbtn mmact" title=${TERM.title} onClick=${onTerm}>${TERM.label}</button>`}</p>${
      one.doing && one.waits && html`<p class="mmaside">${nowWaits(one)}</p>`}${
      one.watch && html`<p class="mmaside">${one.watch}</p>`}</div>`;
    const text = said.words.some(Boolean) || act || said.aside;   // nothing to say: the checklist above has said it
    return html`${now}${text && html`<p class="mmsay">${said.yours && html`<b class="mmyours">Your move:</b> `}<span>${said.words.map(part)}</span>${act && html` <button
      type="button" class="linkbtn mmact" title=${act.title} onClick=${onTerm}>${
      act.label}</button>`}${said.aside && html` <span class="mmaside">· ${said.aside.map(part)}</span>`}</p>`}${
      items && html`<${itemWords.Rows} pr=${pr} ids=${items} k=${keyOf(pr) + FIXING} flip=${flip}/>`}${
      facts.length > 0 && html`<div class="mmfacts">${facts.join(" · ")}</div>`}${
      also && html`<details class="mmalso" open=${opened.has(key)} onToggle=${e => e.currentTarget.open ? opened.add(key) : opened.delete(key)}><summary>${
        also.summary}</summary><div class="mmfacts">${also.text}</div></details>`}`;
  }

  const draw = (el, props) => render(html`<${Move} ...${props}/>`, el);
  const under = (pr, view = ownerUi.view()) => autofixUi.pushLine(pr) + (note => note ? `<div class="mmnote">${note}</div>` : "")(tellingUi.note(pr))
    + ownerUi.begin(pr, view);   // the push of the fixes, how a session claims the PR, starting one when none is on it
  function why(pr, s, view = ownerUi.view()) {         // a move of yours as plain words, the tooltip of "You" in the fold ("you stopped telling API-12."); else ""
    const said = move(pr, s, view);
    return said.yours ? said.words.map(w => typeof w === "string" ? w : w.pick || "").join("") : "";
  }
  const mount = (root, prs) => autofixUi.drawPush(root, prs);   // each opened card's Push step list, after the cards are drawn

  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the UI kit's times
  const view = {when: () => "23:10", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const finding = (id, more = {}) => Object.assign({id, severity: "major"}, more);
  const FINDINGS = {kind: "findings"};
  const card = (thread, more = {}, s = FINDINGS) => ({view, s, pr: Object.assign({repo: "api", number: 195, current: true,
    review: {findings: ["f1", "f2", "f3", "f4"].map(id => finding(id))}, calls: [], ci: null, thread}, more)});
  const SESSION_ID = "ABC-123-api-195-fix";             // a session's id is its name, as the server gives it (bin/devsession)
  const tell = more => Object.assign({state: "telling", number: 195, branch: "feature/ABC-123", ticket: "ABC-123",
    name: SESSION_ID, session: SESSION_ID, told: {at: ago(49), what: "f1, f2, f3, f4", status: "delivered"},
    claimed: {by: "session", at: ago(52)}, also: [], menu: [{session: "api-195-mine", name: "api-195-mine", branch: "main"}]}, more);
  const stuck = id => [id, {kind: "stuck", who: SESSION_ID, since: ago(49)}];
  const LONG = "Wrap the whole import in one transaction, so a row that fails leaves nothing half written behind. ";
  const SIX = [[701, "Rename the amount field to total"], [702, "Why a new clock here?"], [703, "This loop reads the file twice"],
    [704, "Use the shared retry helper"], [705, "A test for the empty month, please"], [706, LONG.repeat(4).slice(0, 299) + "."]];   // one of 300
  return Object.assign(part("minemove", {kind: "other", note: "Whose move it is, under an opened card.", draw, frame: "panel minemove-frame", states: {
    "one owner, stuck": card({tell: tell({state: "started"}), owners: Object.fromEntries(["f1", "f2", "f3", "f4"].map(stuck))}),
    "three owners": card({tell: tell(), owners: {f2: {kind: "on it", who: SESSION_ID, since: ago(3)}}},
      {review: {findings: [finding("f1", {mark: "done"}), finding("f2"), finding("f3")]},
        ci: {state: "red", failing: [{name: "build (ubuntu-latest)", required: true}]}}),   // your move: the check; a session on the rest
    "a review running": card(null, {review: null, current: false, background: {phase: "reviewing", startedAt: ago(4)}}, {kind: "reviewing"}),
    "clean and approved": card(null, {review: {findings: [finding("f1", {mark: "fixed"}), finding("f2", {mark: "not relevant"})]},
      reviewDecision: "APPROVED"}, {kind: "clean"}),
    "conflicts": card(null, {review: {findings: []}, behindMain: {branch: "main", conflicts: true}}, {kind: "behind"}),
    "on it": card({tell: tell(), owners: {f1: {kind: "on it", who: SESSION_ID, since: ago(3)}}}),
    "picked by PR Watch, told": card({tell: tell({claimed: null})}),
    "not delivered": card({tell: tell({told: {at: ago(5), what: "f1", status: "not delivered"}})}),
    "nobody claimed it": card({tell: tell({state: "none", name: null, session: null, told: null, waits: 4})}),
    "others on the ticket": card({tell: tell({also: [{session: "s3", name: "API-7-api"}, {session: "s4", name: "API-7-web"}]})}),
    "Auto-fix started it": card({tell: tell({state: "started", name: "ABC-123 · Auto-fix", ids: ["f1", "f2"], claimed: null})}),
    "fixing #195's six comments": card({tell: tell({state: "started", name: "ABC-123 · Fixing #195", ids: SIX.map(([n]) => `c${n}`),
      claimed: null})}, {fromReviewers: {threads: SIX.map(([n, text]) => ({id: `T${n}`, label: `c${n}`, by: "lena-park", name: "Lena Park",
        path: "src/db.py", line: 40 + n % 10, comments: [{id: n, by: "lena-park", text}]}))}}),
  }}), {row, under, why, mount, draw});
})();
