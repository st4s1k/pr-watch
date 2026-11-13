// ---------- My PRs: one row per item of a card's fold, and the Settled fold ----------
// The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little structure",
// then "now looks better" to specs/mycard-owners-accepted.png (mockups/mycard-rival, mockups/full-card). One row each for
// the findings, the teammates' comments, the failing checks and a conflict (ui/mineitems/): its mark (◆ critical red,
// ◆ major amber, ○ minor, ☐ a comment, a grey ✕ a check not required, a red one a required one, a hollow red ◆ the
// conflict, a green ✓ a settled one; a finding's mark says its severity in words in its tooltip and aria-label, and on
// focus or a tap), its title, "new", at the end where it is, its clock or what settled it, and the caret that opens
// it. The Not ready fold (ui/readyfold/) draws the open ones with row(), its own right column in place of the state;
// settled() is the Review's last fold: "Settled · 12" (every row), closed, opening to a heading per kind and a row
// each. A row opens under itself (a click, or Enter on its caret) to the item in full (BODIES: ui/findings/ with the
// change handed for it, ui/teamcomments/, a handed change, ui/ci/, ui/rebase/; a settled finding: SETTLED_BODIES),
// kept as you left it; one that waits for your call starts open. Whether the card itself is open is prw's to say
// (ui/mineband/), and so is whether a row of the Not ready fold is (its toggle sends the press: data-mine-part). bind() the rows and folds. The page's esc, ICON and mineState; a view gives
// {when, seconds, span, local}, the page's own unless given (ownerUi.view()).
const mineGroups = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opened = new Map();                             // "api#195 f1" → open: your click, kept through a redraw
  const folds = new Set();                              // the folds you opened: "also api#195", "settled api#195"
  const BODIES = {                                      // what a row opens to, by its kind: the whole item
    finding: (pr, i) => findingsUi.one(pr, i.item) + asked(pr, i.item.id),
    comment: (pr, i, v) => teamUi.one(pr, i.item, v.when, ICON.robot, v),
    change: (pr, i, v) => handed(i.item, v),
    check: (pr, i, v) => ciUi.one(pr, i.item, v.when, ICON.robot),
    conflict: pr => rebaseUi.line(pr),
  };

  const why = text => /^https?:\/\//.test(text) ? `<a href="${esc(text)}" target="_blank" rel="noopener">${esc(text)}</a>` : esc(text);
  const handed = (h, v) => `${handedWhatUi.html(h.what)}<div class="meta">handed by ${esc(h.by)}, ${esc(v.when(h.at))}${
    h.why ? ` · ${why(h.why)}` : ""}${h.done ? ` · done: ${esc(h.done.did)}${h.done.pushed ? " · pushed" : ""}` : ""}</div>`;

  const asked = (pr, findingId) => mineItems.riders(pr, findingId).map(h =>   // a change handed for this finding
    `<div class="meta">Asked by ${esc(h.by)}, with this fix: ${esc(h.what)}</div>`).join("");
  const SEVERITY = {critical: "Critical: the review found a real fault", major: "Major: a fault to fix before merge",
    minor: "Minor: a small point, worth fixing"};
  const mark = i => {                                   // a finding's mark carries its severity in words (a tap on a phone focuses it)
    if (i.kind !== "finding" || i.word) return `<span class="momk ${i.word ? "ok" : i.mark}" aria-hidden="true">${i.glyph || ""}</span>`;
    const words = esc(SEVERITY[i.severity] || SEVERITY.minor);
    return `<span class="momk ${i.mark}" tabindex="0" role="img" aria-label="${words}" title="${words}" data-tip="${words}"></span>`;
  };

  // your call has no other place on the card: open at first
  const startsOpen = i => i.call;
  function row(pr, i, bodies, v, right) {               // its line, then what it opens to; right (HTML) takes the place of the state
    const id = `${keyOf(pr)} ${i.id}`, open = opened.has(id) ? opened.get(id) : startsOpen(i), body = bodies[i.kind];
    const title = (i.who ? `<span class="mowho">${esc(i.who)}:</span> ` : "") + `<span class="motitle">${esc(i.who ? i.words : i.title)}</span>`
      + (i.link ? ` <a class="molink" href="${esc(i.link.url)}" target="_blank" rel="noopener">${esc(i.link.text)}</a>` : "");
    const state = i.word || (i.clock || {}).text || i.where;
    return `<div class="moitem${i.word ? " settled" : ""}" data-moitem="${esc(id)}"><div class="morow">${mark(i)}`
      + `<span class="motext">${title}${i.fresh ? '<span class="monew">new</span>' : ""}${i.existing ? '<span class="monew">Already there</span>' : ""}</span>`
      + (right ?? `<span class="mostate${i.clock ? ` ${i.clock.tone}` : ""}">${ownerUi.ticking(esc(state), (i.clock || {}).since)}</span>`)
      + (body ? `<button type="button" class="moopen" aria-expanded="${open}" aria-label="${esc(`${i.ref} ${i.title}`)}">${caretUi.html(open)}</button>` : "<span></span>") + "</div>"   // nothing to open: an empty cell
      + `<div class="mobody"${open ? "" : " hidden"}>${body ? body(pr, i, v) : ""}</div></div>`;
  }
  const fold = (what, summary, inner, cls = "mofold") => `<details class="${cls}" data-mofold="${esc(what)}"${folds.has(what) ? " open" : ""}><summary>${
    summary}</summary>${inner}</details>`;   // summary: HTML
  const SETTLED = {                                     // a settled kind: [its heading, its heading for many]
    finding: ["Finding", "Findings"], comment: ["Comment", "Comments"],
    change: ["Change handed to the session", "Changes handed to the session"],
  };
  const SETTLED_BODIES = Object.assign({}, BODIES, {finding: (pr, i) => findingsUi.settled(pr, i.item)});
  function settled(pr, {view = ownerUi.view(), bodies = SETTLED_BODIES} = {}) {   // the Settled part's body; "" with nothing settled
    const done = mineItems.settled(pr), by = Object.fromEntries(Object.keys(SETTLED).map(kind => [kind, done.filter(i => i.kind === kind)]));
    const kinds = Object.keys(SETTLED).filter(kind => by[kind].length);
    if (!kinds.length) return "";
    return fold(`settled ${keyOf(pr)}`, `Settled<span class="mocount"> · ${done.length}</span>`, kinds.map(kind => `<div class="mosec">${
      SETTLED[kind][by[kind].length === 1 ? 0 : 1]}</div>${by[kind].map(i => row(pr, i, bodies, view)).join("")}`).join(""), "mofold mosettled");
  }

  function toggle(item) {                               // a row opens or folds; opened, a long fix is measured (foldUi)
    const body = item.querySelector(":scope > .mobody"), button = item.querySelector(":scope > .morow > .moopen"), open = body.hidden;
    if (!button) return;
    body.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
    button.firstElementChild.classList.toggle("on", open);
    opened.set(item.dataset.moitem, open);
    if (item.dataset.minePart) mineBand.fold(item.closest(".minecard").dataset.key, open, item.dataset.minePart);   // a row of the Not ready fold: prw keeps it
    if (open) foldUi.bind(body);
  }
  function bind(root) {                                 // a click on a row, not on a link or a control of its own, opens it
    root.querySelectorAll(".moitem").forEach(item => item.querySelector(":scope > .morow").onclick = e => {
      if (!e.target.closest("a, button:not(.moopen), [data-dd], .momk[tabindex]")) toggle(item);
    });
    root.querySelectorAll("details[data-mofold]").forEach(d => d.ontoggle = () => d.open ? folds.add(d.dataset.mofold) : folds.delete(d.dataset.mofold));
  }
  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the gallery's times
  const view = {when: () => "23:10", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const f = (id, severity, problem, file, line, more = {}) => Object.assign({id, severity, problem, file, line}, more);
  const tell = more => Object.assign({state: "telling", number: 195, ticket: "ABC-123", name: "API-12-api", session: "s1",
    told: {at: ago(49), what: "f1, f2, f3, f4", status: "delivered"}, claimed: {by: "session", at: ago(52)}, also: [],
    menu: [{session: "s2", name: "API-7-api", branch: "main"}]}, more);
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
  const clean = {repo: "api", number: 197, current: true, reviewDecision: "APPROVED", ci: {state: "green", passed: 10, failing: []}, thread: null,
    review: {findings: [f("f1", "major", "The retry never stops.", "src/retry.go", 9, {mark: "fixed"}),
      f("f2", "minor", "A name is unclear.", "src/name.rs", 3, {mark: "not relevant"})]}};
  const handing = {repo: "api", number: 107, current: true, ci: {state: "green", passed: 10, failing: []},   // the story's session handed it
    review: {findings: [f("f1", "minor", "A name is unclear.", "src/name.rs", 3, {mark: "not relevant"}),
      f("f2", "minor", "The lock's timer is never read.", "src/lock.py", 12, {ac: "9"})]},
    thread: {tell: tell({number: 107, name: "API-14-api", told: {at: ago(5), status: "delivered"}}), owners: {}},
    handed: [{id: "h1", what: "Drop the lock's timer: the lock waits with no timeout", why: "https://chat.example/p1", by: "API-10-api",
      finding: "f2", at: ago(5), done: null}, {id: "h2", what: "Name the lock's key after the order", why: "", by: "API-10-api", at: ago(40),
      done: {did: "renamed it", pushed: true}}]};
  function open(pr) {                                   // the gallery's open findings, each opened to its handed change (the page's globals findingsUi.one reads are not here)
    return mineItems.open(pr).filter(i => i.kind === "finding").map(i => {
      opened.set(`${keyOf(pr)} ${i.id}`, true);
      return row(pr, i, {finding: () => asked(pr, i.item.id)}, view);
    }).join("");
  }
  function draw(el, pr) {                               // in an opened card's Settled fold
    el.innerHTML = `<div class="band mine"><div class="card minecard open"><div class="mparts"><div class="mpart wide" data-part="settled"><div class="mpbody">${
      open(pr)}${settled(pr, {view, bodies: {change: BODIES.change}})}</div></div></div></div></div>`;
    bind(el);
  }
  return Object.assign(part("mineopen", {kind: "card", note: "A card's open items.", draw, frame: "panel mineopen-frame", states: {
    "one owner, stuck": one, "three owners": three, "clean and approved": clean, "a handed change": handing,
  }}), {row, fold, settled, bind, BODIES});
})();
