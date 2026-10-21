// ---------- My PRs: the Open part and the Settled fold, one row per item, the open ones grouped by who owns them ----------
// The maintainer, 2026-10-10, on #195's card: "need to improve the visual on my pr cards, hard to read, a lot of
// text, little structure", then "now looks better" to specs/mycard-owners-accepted.png (mockups/mycard-rival,
// extra.css: .rv-group, .rv-item), and to specs/mycard-full-accepted.png (mockups/full-card, extra.css: .sf-row,
// .sf-sec, .sf-fold, .fc-find): the card's two last-but-one parts. The findings, the teammates' comments, the failing
// checks and a conflict (ui/mineitems/), one row each: its mark (◆ critical red, ◆ major amber, ○ minor, ☐ a comment,
// a grey ✕ a check not required, a red one a required one, a hollow red ◆ the conflict, a green ✓ a settled one), its
// title (a comment: "lena: first words"), the severity word small and muted, "new", then at the end where it is, its
// clock when it has one, or what settled it, and the caret that opens it. open() is the Open part: "Open · 2 that
// block" (or "nothing that blocks"), the owners' groups (ui/mineowners/), each under its name and state with a coloured
// left edge: "API-12 · told 23:10 · no answer" (red), "API-7 ⌄ · on it 3 min" (blue), "You" (amber), then the checks
// not required as plain rows. The session told is a menu in its group (ui/telling/) unless the card's sentence already is
// (mineMove.picks(): one menu a card); its group also says how it got the PR and, behind a fold with words, the
// others on the ticket. settled() is the Settled part: one closed fold, "Settled · 1 finding, 3 comments, 8 changes",
// opening to a heading per kind and a row each. A row opens under itself (a click, or Enter on its caret: a button with
// aria-expanded) to the item in full (BODIES: ui/findings/: its text, owner, newest 3 replies, then where, Send to my
// session, its status menu and Copy as prompt, its fix behind a fold; ui/teamcomments/ the same, no Send; a handed
// change: what, who handed it and why, what the fix session did; ui/ci/, ui/rebase/; a settled finding: what it found,
// how it was settled, where, SETTLED_BODIES), kept as you left it; one that waits for your call starts open, as does one
// whose owner line holds Start a new one. Its name mineGroups: the page's mineOpen() says whether a card is open.
// mount() draws the session's menu after the cards are drawn, bind() the rows and folds. The page's esc, ICON, mineState
// and htmPreact; a view gives {when, seconds, span, local}, the page's own unless given (ownerUi.view()).
const mineGroups = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opened = new Map();                             // "api#195 f1" → open: your click, kept through a redraw
  const folds = new Set();                              // the folds you opened: "also api#195", "settled api#195"
  const BODIES = {                                      // what a row opens to, by its kind: the whole item
    finding: (pr, i) => findingsUi.one(pr, i.item),
    comment: (pr, i, v) => teamUi.one(pr, i.item, v.when, ICON.robot, v),
    change: (pr, i, v) => handed(i.item, v),
    check: (pr, i, v) => ciUi.one(pr, i.item, v.when, ICON.robot),
    conflict: pr => rebaseUi.line(pr),
  };

  const why = text => /^https?:\/\//.test(text) ? `<a href="${esc(text)}" target="_blank" rel="noopener">${esc(text)}</a>` : esc(text);
  const handed = (h, v) => `${handedWhatUi.html(h.what)}<div class="meta">handed by ${esc(h.by)}, ${esc(v.when(h.at))}${
    h.why ? ` · ${why(h.why)}` : ""}${h.done ? ` · done ${esc(v.when(h.done.at))}: ${esc(h.done.did)}${
    h.done.pushed ? ` · pushed ${esc(h.done.pushed.slice(0, 7))}` : ""}` : ""}</div>`;

  // your call, and Start a new one (ui/owner/: nobody claimed it), have no other place on the card: open at first
  const startsOpen = i => i.call || !!i.owner && i.owner.acts === "nobody";
  function row(pr, i, bodies, v) {                      // its line, then what it opens to
    const id = `${keyOf(pr)} ${i.id}`, open = opened.has(id) ? opened.get(id) : startsOpen(i), body = bodies[i.kind];
    const title = (i.who ? `<span class="mowho">${esc(i.who)}:</span> ` : "") + `<span class="motitle">${esc(i.who ? i.words : i.title)}</span>`;
    const state = i.word || (i.clock || {}).text || i.where;
    return `<div class="moitem${i.word ? " settled" : ""}" data-moitem="${esc(id)}"><div class="morow"><span class="momk ${i.word ? "ok" : i.mark}" aria-hidden="true"></span>`
      + `<span class="motext">${title}${i.severity ? `<span class="mosev">${esc(i.severity)}</span>` : ""}${i.fresh ? '<span class="monew">new</span>' : ""}</span>`
      + `<span class="mostate${i.clock ? ` ${i.clock.tone}` : ""}">${ownerUi.ticking(esc(state), (i.clock || {}).since)}</span>`
      + `<button type="button" class="moopen" aria-expanded="${open}" aria-label="${esc(`${i.ref} ${i.title}`)}">${caretUi.html(open)}</button></div>`
      + `<div class="mobody"${open ? "" : " hidden"}>${body ? body(pr, i, v) : ""}</div></div>`;
  }
  const fold = (what, summary, inner, cls = "mofold") => `<details class="${cls}" data-mofold="${esc(what)}"${folds.has(what) ? " open" : ""}><summary>${
    summary}</summary>${inner}</details>`;   // summary: HTML
  const TERM = `<button type="button" class="linkbtn mogterm" title="Its window here: watch it work and answer its questions; Close leaves it running">Open terminal</button>`;
  function group(pr, g, bodies, v) {                    // its name and state, Open terminal for a session PR Watch started, the others on the ticket, its rows
    const key = keyOf(pr), facts = g.facts.length ? ` <span class="mogfacts">· ${ownerUi.ticking(esc(g.facts.join(" · ")), g.since)}</span>` : "",
      term = g.told && v.local && ownerUi.started((pr.thread || {}).tell) ? ` ${TERM.replace("<button ", `<button data-open-term="${esc(key)}" `)}` : "";
    return `<div class="mogroup ${g.tone}" data-group="${esc(g.key)}"><div class="mogh"><b class="mmwho ${g.tone}"${g.told
      ? ` data-open-pick="${esc(key)}"` : ""}>${esc(g.who)}</b>${facts}${term}</div>${g.also ? fold(`also ${key}`, esc(g.also.summary),
      `<div class="mogfacts">${esc(g.also.text)}</div>`) : ""}${g.items.map(i => row(pr, i, bodies, v)).join("")}</div>`;
  }

  const SETTLED = {                                     // a settled kind: [its word in the count, its heading, its heading for many]
    finding: ["finding", "Finding", "Findings"], comment: ["comment", "Comment", "Comments"],
    change: ["change", "Change handed to the session", "Changes handed to the session"],
  };
  const SETTLED_BODIES = Object.assign({}, BODIES, {finding: (pr, i) => findingsUi.settled(pr, i.item)});
  const blocks = n => n ? (n === 1 ? "1 that blocks" : `${n} that block`) : "nothing that blocks";

  function open(pr, {view = ownerUi.view(), bodies = BODIES} = {}) {   // the Open part's body; "" with nothing open
    const groups = mineOwners.groups(pr, view), soft = mineOwners.notRequired(pr);
    if (!groups.length && !soft.length) return "";
    return `<div class="mohead">Open · ${blocks(mineItems.open(pr).filter(i => !i.soft).length)}</div>`
      + groups.map(g => group(pr, g, bodies, view)).join("") + soft.map(i => row(pr, i, bodies, view)).join("");
  }

  function settled(pr, {view = ownerUi.view(), bodies = SETTLED_BODIES} = {}) {   // the Settled part's body; "" with nothing settled
    const done = mineItems.settled(pr), by = Object.fromEntries(Object.keys(SETTLED).map(kind => [kind, done.filter(i => i.kind === kind)]));
    const kinds = Object.keys(SETTLED).filter(kind => by[kind].length);
    if (!kinds.length) return "";
    const counts = kinds.map(kind => `${by[kind].length} ${SETTLED[kind][0]}${by[kind].length === 1 ? "" : "s"}`).join(", ");
    return fold(`settled ${keyOf(pr)}`, `Settled<span class="mocount"> · ${counts}</span>`, kinds.map(kind => `<div class="mosec">${
      SETTLED[kind][by[kind].length === 1 ? 1 : 2]}</div>${by[kind].map(i => row(pr, i, bodies, view)).join("")}`).join(""), "mofold mosettled");
  }

  function toggle(item) {                               // a row opens or folds; opened, a long fix is measured (foldUi)
    const body = item.querySelector(":scope > .mobody"), button = item.querySelector(":scope > .morow > .moopen"), open = body.hidden;
    body.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
    button.firstElementChild.classList.toggle("on", open);
    opened.set(item.dataset.moitem, open);
    if (open) foldUi.bind(body);
  }
  function bind(root) {                                 // a click on a row, not on a link or a control of its own, opens it
    root.querySelectorAll(".moitem").forEach(item => item.querySelector(":scope > .morow").onclick = e => {
      if (!e.target.closest("a, button:not(.moopen), [data-dd]")) toggle(item);
    });
    root.querySelectorAll("details[data-mofold]").forEach(d => d.ontoggle = () => d.open ? folds.add(d.dataset.mofold) : folds.delete(d.dataset.mofold));
  }
  function mount(root, prs, view = ownerUi.view(), stateOf = mineState) {   // the session's menu in its group, unless the sentence has it
    root.querySelectorAll("[data-open-term]").forEach(el => el.onclick = () =>   // the fix session's window, as the sentence's
      openTerminal({dataset: {term: el.dataset.openTerm, dev: "1"}, textContent: "Open terminal"}));
    root.querySelectorAll("[data-open-pick]").forEach(el => {
      const pr = prs.find(p => keyOf(p) === el.dataset.openPick), t = pr && (pr.thread || {}).tell;
      if (!t || mineMove.picks(pr, stateOf(pr), view)) return;
      const words = el.textContent;
      el.textContent = "";
      htmPreact.render(tellingUi.picker(t, view.local, (what, one) => tellingUi.tell(pr, what, one))(words, tellingUi.hover(t)), el);
    });
  }

  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the gallery's times
  const view = {when: () => "23:10", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const f = (id, severity, problem, file, line, more = {}) => Object.assign({id, severity, problem, file, line}, more);
  const tell = more => Object.assign({state: "telling", number: 195, ticket: "ABC-123", name: "API-12-api", session: "s1",
    told: {at: ago(49), what: "f1, f2, f3, f4", status: "delivered"}, claimed: {by: "session", at: ago(52)}, also: [],
    others: [{session: "s2", name: "API-7-api", branch: "main"}]}, more);
  const stuck = since => ({kind: "stuck", who: "API-12", since: ago(since)});
  const one = {repo: "api", number: 195, current: true, ci: {state: "green", passed: 10, failing: []}, review: {previousHead: "4b7baf4",
    findings: [f("f1", "critical", "AC 3 is not met: an empty limit is still refused. More words.", "src/limits.ts", 25),
      f("f2", "critical", "AC 5 is partly met. A bad default skips the sport, but its log line lacks the code.", "src/order_handler.py", 57,
        {title: "AC 5 partly met: the log lacks its code"}),
      f("f3", "minor", "The text marks AC 3 as not in this PR but says nothing of AC 5.", null, null,
        {where: "description", since: "new", title: "The description says nothing of AC 5"}),
      f("f4", "minor", "Item 2 says the refusal names the limit. That holds only when one rule fails.", null, null,
        {where: "description", since: "new", title: "“The refusal names the limit” holds only sometimes"}),
      f("f5", "major", "The retry never stops.", "src/retry.go", 9, {mark: "fixed"}),
      f("f6", "minor", "A name is unclear.", "src/name.rs", 3, {mark: "not relevant"})]},
    thread: {tell: tell({state: "started", also: [{session: "s3", name: "API-7-api"}, {session: "s4", name: "API-9-api"}]}),
      owners: {f1: stuck(49), f2: stuck(49), f3: stuck(49), f4: stuck(22)}}};
  const three = {repo: "api", number: 194, current: true, ci: {state: "red", passed: 9, failing: [{name: "build (ubuntu-latest)", required: true,
      found: {verdict: "Flaky: fix the test's wait.", details: "- What failed: `TierUsageIT` timed out", failingTest: "TierUsageIT"}}]},
    review: {findings: [f("f1", "major", "Assignments that end today are dropped.", "src/tier_usage.py", 30, {mark: "fixed"}),
      f("f2", "major", "Assignments that start tomorrow are not counted: the window query stops at the end of today, so a tier's usage misses them.",
        "src/tier_usage.py", 41, {title: "Assignments that start tomorrow are not counted"})]},
    fromReviewers: {threads: [{id: "PRRT_1", label: "c14701", path: "src/usage_query.go", line: 88, by: "lena", url: "#",
      comments: [{by: "lena", text: "Why not reuse the existing window query?", at: ago(30)}]}], changesRequested: []},
    thread: {tell: tell({number: 194, name: "API-7-api", told: {at: ago(3), status: "delivered"}}),
      owners: {f2: {kind: "on it", who: "API-7", since: ago(3)}, c14701: {kind: "on it", who: "API-7", since: ago(3)}}}};
  const running = {repo: "api", number: 196, current: false, background: {phase: "reviewing", startedAt: ago(4)},   // its findings wait for it
    review: {findings: [f("f1", "major", "The retry never stops.", "src/retry.go", 9)]}, thread: null,
    fromReviewers: {threads: [{id: "PRRT_2", label: "c14702", path: "src/retry.go", line: 9, by: "lena", url: "#",
      comments: [{by: "lena", text: "Should this back off between tries?", at: ago(12)}]}], changesRequested: []}};
  const clean = {repo: "api", number: 197, current: true, reviewDecision: "APPROVED", ci: {state: "green", passed: 10, failing: []}, thread: null,
    review: {findings: [f("f1", "major", "The retry never stops.", "src/retry.go", 9, {mark: "fixed"}),
      f("f2", "minor", "A name is unclear.", "src/name.rs", 3, {mark: "not relevant"})]}};
  const conflict = {repo: "api", number: 12, current: true, behindMain: {branch: "main", conflicts: true, main: "abc1234"},
    conflict: {files: ["src/orders.ts", "src/limits.ts"]}, ci: {state: "red", passed: 4, failing: [{name: "lint", required: false}]},
    review: {findings: [f("f1", "major", "The timeout is not passed on.", "src/client.go", 12)]}, thread: null};
  const handing = {repo: "api", number: 107, current: true, ci: {state: "green", passed: 10, failing: []},   // the story's session handed it
    review: {findings: [f("f1", "minor", "A name is unclear.", "src/name.rs", 3, {mark: "not relevant"})]},
    thread: {tell: tell({number: 107, name: "API-14-api", told: {at: ago(5), status: "delivered"}}), owners: {}},
    handed: [{id: "h1", what: "Drop the lock's timer: the lock waits with no timeout", why: "https://chat.example/p1", by: "API-10-api",
      at: ago(5), done: null}, {id: "h2", what: "Name the lock's key after the order", why: "", by: "API-10-api", at: ago(40),
      done: {did: "renamed it", at: ago(30), pushed: "4a1b2c3d"}}]};
  const longPath = `application/src/main/java/com/example/retention/${"nested/".repeat(18)}RetentionJob.java`;   // 200 characters, no space
  const files = Array.from({length: 20}, (_, n) => n ? `src/main/java/com/example/part${n}/Part${n}Job.java` : longPath);
  const solving = Object.assign({}, handing, {number: 109, handed: [{id: "h7", by: "Solve", why: "Solve on its My PRs card", at: ago(5), done: null,
    what: `PR 109 conflicts with main after #107, #108 merged: rebase on main, fix the conflicts, run the tests, push with a lease. It conflicts in ${
      files.join(", ")}. Run exactly: git rebase --onto ddc1e2e0f5a1b2c3d4e5f60718293a4b5c6d7e8f bf90760a1b2c3d4e5f60718293a4b5c6d7e8f9a0`}]});
  function draw(el, pr) {                               // in an opened card's Open and Settled parts
    const parts = [["open", open], ["settled", settled]].map(([kind, body]) => [kind, body(pr, {view, bodies: {change: BODIES.change}})]).filter(([, body]) => body);
    el.innerHTML = `<div class="band mine"><div class="card minecard open"><div class="mparts">${parts.map(([kind, body]) =>
      `<div class="mpart wide" data-part="${kind}"><div class="mpbody">${body}</div></div>`).join("")}</div></div></div>`;
    bind(el); mount(el, [pr], view, () => ({kind: "findings"}));
  }
  return Object.assign(part("mineopen", {draw, frame: "panel mineopen-frame", states: {
    "one owner, stuck": one, "three owners": three, "a review running": running, "clean and approved": clean, "conflicts": conflict,
    "a handed change": handing, "a handed conflict": solving,
  }}), {open, settled, bind, mount});
})();
