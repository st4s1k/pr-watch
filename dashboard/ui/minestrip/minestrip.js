// ---------- My PRs: where a PR of yours stands, Review → Fix → Push → Merge ----------
// The maintainer, 2026-10-10: "now looks better" (specs/mycard-owners-accepted.png; mockups/mycard-rival, extra.css:
// .rv-strip, .rv-stage). Under an opened card's title, equal columns on the card's own surface, as My PRs' flow
// (ui/mineflow/): a dot each, a line between two, the stage's name and one fact centred under its dot. Done: green and a
// solid line. Now: red when stuck, blue only while something runs on it (a session, the review, Auto-push), amber while
// it waits (on you, a teammate's approval, checks: tone() says which). Ahead: a hollow ring, a dashed line. A phone shows
// each fact as one word. Option built: a Built step first, done (the ticket's Read, Plan, Build, Test and PR: a PR is
// open). Each stage is a table, the first row that holds speaks: [holds(pr, …), state, its fact(pr, …)], built from the
// status: the review, the open items (ui/findings/, ui/teamcomments/) and their owners (ui/owner/), your calls
// (ui/needsyou/), the staged fixes, the checks, the approval, the branch and Merge's line (bin/automerge/). A step
// whose session works is "active" (its dot breathes, a muted line says what the session does: pr.live); one that waits
// on a person (Merge) is "waiting", a still hollow dot. life() says which, for the Map link (the maintainer,
// 2026-10-21: "I don't see anything moving, is it doing anything?"). The page's esc; a view gives {when, seconds, span}.
const mineStrip = (() => {
  const SAID = {done: "done", stuck: "stuck", run: "running", you: "yours", waits: "waits", wait: "ahead"};   // a state in one word: a screen reader's, a phone's fact
  const tone = running => running ? "run" : "waits";    // the one colour rule: blue while something runs on it, amber while it waits
  const first = (rows, ...args) => (row => [row[1], row[2](...args), row[3] && row[3](...args)])(rows.find(([holds]) => holds(...args)));   // [state, fact, more]: the row's 4th gives more of the step
  const running = pr => !!pr.background && pr.background.phase === "reviewing";

  const REVIEW = [
    [pr => running(pr) && queueRow.held(pr.background), "wait", () => "paused"],
    [running, "run", (pr, v) => pr.background.asking ? "may ask you" : `since ${v.when(pr.background.startedAt)}`],
    [pr => pr.review && pr.current, "done", (pr, v) => [v.when(pr.review.reviewedAt),   // no time: the count alone, no stray "·"
      (pr.review.findings || []).length ? `${pr.review.findings.length} found` : "nothing found"].filter(Boolean).join(" · ")],
    [pr => pr.queued, "wait", () => "queued"],
    [pr => pr.review, "wait", () => "new push"],
    [pr => pr.startsByItself, "wait", () => "starts by itself"],
    [() => true, "wait", () => "not yet"],
  ];

  const kind = (o, k) => o.find(one => one.kind === k);  // o: the owners of the open items, the checks left out
  const tellOf = pr => (pr.thread || {}).tell || {};
  const named = pr => (t => t.name ? `with ${mineSay.short(t.name, pr.repo)}` : "Auto-fix")(tellOf(pr));
  const session = pr => (t => t.name ? {link: {id: t.session, name: mineSay.short(t.name, pr.repo)}} : {})(tellOf(pr));   // its fact's name is drawn as the session's link
  const held = (pr, o) => kind(o, "holds");             // your own session holds the ticket: its round has every open item
  const hinted = pr => (t => t.name ? {hint: `${t.name} waits; it starts when your session lets go`} : {})(tellOf(pr));   // the fix session told, by its full name
  const FIX = [                                         // with something open: who has it, as the sentence says it
    [(pr, o) => o.some(one => ownerUi.STUCK.includes(one.kind)), "stuck", () => "stuck"],
    [pr => pr.state === "your_call" || needsYouUi.count(pr), "you", () => "your call"],
    [(pr, o) => kind(o, "on it"), "run", (pr, o, v) => `on it ${v.span(v.seconds(kind(o, "on it").since))}`],
    [(pr, o) => kind(o, "sent"), "run", (pr, o, v) => `told ${v.when(kind(o, "sent").at)}`],
    [held, "run", (pr, o) => `with ${held(pr, o).who}`, hinted],   // the maintainer, 2026-11-08: the full name, not the idle fix session's
    [(pr, o, v) => mineMove.sessionTone(pr, v) === "blue", "run", named, session],
    [pr => tellOf(pr).startsAt, "waits", (pr, o, v) => ownerUi.starts(tellOf(pr), v)],   // Auto-fix's 10 minutes run: the fix session is coming
    [() => true, "you", () => "yours"],
  ];
  function fix(pr, v) {                                 // the review's findings and the teammates' comments
    const all = pr.review.findings || [], left = findingsUi.left(pr), team = teamUi.open(pr).length, settled = all.length - left;
    if (!left && !team) return ["done", all.length ? `${settled} settled` : "nothing to fix"];
    const owners = Object.entries((pr.thread || {}).owners || {}).filter(([id]) => !ownerUi.isCheck(id)).map(([, o]) => o);
    const [state, fact, more] = first(FIX, pr, owners, v);
    return [state, `${settled} of ${all.length + team} · ${fact}`, Object.assign({since: (kind(owners, "on it") || {}).since}, more)];   // its clock ticks (ui/owner/)
  }

  function pushed(pr) {                                 // {push: how many} when PR Watch's push of this head fixed something: the step lists it (ui/itemwords/)
    const line = (pr.fixPush || {}).line || {}, n = (line.ids || []).length + (line.others || []).length;
    return line.sha && line.sha === pr.head && n ? {push: n} : {};
  }
  const PUSH = [                                        // the fixes made here and not pushed yet
    [pr => pr.unpushed, "run", (pr, v) => `rebased ${pr.unpushed.sha.slice(0, 7)} · push waits for the build${
      pr.unpushed.ends ? `, ≈ ${v.when(pr.unpushed.ends)}` : ""}`],
    [pr => !(pr.review.findings || []).some(f => f.mark === "fixed locally"), "done", pr => pr.head ? `pushed ${pr.head.slice(0, 7)}` : "nothing to push", pr => pushed(pr)],
    [pr => ((pr.fixPush || {}).line || {}).needs, "you", () => "held"],
    [pr => pr.autoFix && pr.autoFix.on && (pr.fixPush || {}).on, "run", () => "Auto-push"],
    [() => true, "you", () => "yours to push"],
  ];

  const ci = pr => (pr.ci || {}).state;
  const WAITS = [                                       // [holds(pr), its words, yours]: what Merge waits for, in order
    [pr => pr.behindMain && pr.behindMain.conflicts, "the conflict", true, false],
    [pr => ci(pr) === "red", "the check", true, false],
    [pr => ci(pr) === "running", "checks", false, false],
    [pr => pr.draft, "a draft", true, false],
    [pr => pr.reviewDecision === "CHANGES_REQUESTED", "changes asked", false, true],
    [pr => !["APPROVED", "CHANGES_REQUESTED"].includes(pr.reviewDecision), "an approval", false, true],
  ];                                                    // [holds(pr), its words, yours, a person's]: the last: a teammate's move
  const MERGE = {ready: ["run", "merges next"], held: ["you", "held"], refused: ["you", "refused"],   // Merge on, nothing
    blocked: ["you", "blocked"], base: ["you", "another base"], merged: ["done", "merged"]};   // else waits: its line's kind (ui/mergeline/)
  function merge(pr, now) {                             // now: every stage before it is done
    const open = mineReady.points(pr);                  // the card's open points (ui/mineready/): the first is Merge's label; waiting (Not ready) is amber
    if (open && open.length) return [!now ? "wait" : open.some(m => m.owner === "you") ? "you" : open.every(m => ["approval", "running"].includes(m.kind)) ? "wait" : tone(open[0].kind === "reviewing"), open[0].short];
    const waits = WAITS.filter(([holds]) => holds(pr)), fact = waits.map(w => w[1]).join(", ");
    if (!now) return ["wait", fact || "approved"];
    if (waits.length) return [waits.some(w => w[2]) ? "you" : tone(false), fact, {person: waits.every(w => w[3])}];
    if (!pr.merge) return ["you", "yours to merge"];
    return MERGE[pr.merge.kind] || [tone(false), pr.merge.text.replace(/^waits(: | for )/, "")];
  }

  const lineOf = (pr, st) => (pr.live || []).find(one => !!one.fix === (st.name === "Fix")) || {};   // the session's line: the fix session's, or the review's
  function life(pr, st) {                               // "active": its session works; "waiting": a person's move; else ""
    if (st.state === "run" && lineOf(pr, st).busy) return "active";
    return st.name === "Merge" && st.state === "waits" && st.person ? "waiting" : "";
  }
  function doing(pr, st) {                              // [what its session does now, since], an active step's: its call, else its own line
    const line = life(pr, st) === "active" ? lineOf(pr, st) : {};
    return line.now ? [line.now, line.nowSince] : [line.doing || "", ""];
  }

  function stages(pr, view = ownerUi.view()) {          // [{name, state, fact, since, person, life}], Review to Merge
    const reviewed = first(REVIEW, pr, view), done = s => s[0] === "done";
    const fixed = done(reviewed) ? fix(pr, view) : ["wait", "after the review"];
    const pushed = done(fixed) ? first(PUSH, pr, view) : ["wait", "after the fixes"];
    return [["Review", reviewed], ["Fix", fixed], ["Push", pushed], ["Merge", merge(pr, done(pushed))]]
      .map(([name, [state, fact, more]]) => Object.assign({name, state, fact}, more)).map(st => Object.assign(st, {life: life(pr, st)}));
  }
  const slot = (kind, key, tag = "span") => `<${tag} data-push${kind}="${key}"></${tag}>`;   // ui/autofix/ drawPush() fills it: the fixed button, the phone's word, the panel
  const factHtml = st => st.link ? esc(st.fact.slice(0, st.fact.lastIndexOf(st.link.name))) + sessionLink.text(st.link)   // "… · with " and the session's link
    : ownerUi.ticking(esc(st.fact), st.since);
  function stage(pr, st, view) {
    const [now, since] = doing(pr, st), time = since ? view.span(view.seconds(since)) : "", key = esc(`${pr.repo}#${pr.number}`);
    const said = `${st.name}: ${[SAID[st.state], st.fact].filter(Boolean).join(", ")}${st.push ? ` · fixed ${st.push}` : ""}${now ? `, ${now}${time && ` · ${time}`}` : ""}`;
    return `<div class="${["mstage", st.state, st.life].filter(Boolean).join(" ")}" role="listitem" aria-label="${esc(said)}"><span class="mdot" aria-hidden="true"></span><i class="mdrift" aria-hidden="true"></i><b>${
      st.name}</b><span class="mfact"${st.hint ? ` title="${esc(st.hint)}"` : ""}>${factHtml(st)}${st.push ? ` <span class="nb">· ${slot("fix", key)}</span>` : ""}</span>${now ? `<span class="mdoing" title="${esc(now)}">${esc(now)}${time && ` · ${ownerUi.clock(since, esc(time))}`}</span>` : ""}<span class="mword"${
      st.push ? `>${slot("word", key)}` : ` aria-hidden="true">${SAID[st.state]}`}</span></div>`;   // a push's word is its button: it stays out of aria-hidden
  }
  const BUILT = {name: "Built", state: "done", fact: ""};   // the ticket's Read, Plan, Build, Test, PR in one step: done once a PR is open
  const html = (pr, view = ownerUi.view(), {built} = {}) => (all => `<div class="mstrip${built ? " built" : ""}" role="list" aria-label="Where it stands">${
    all.map(st => stage(pr, st, view)).join("")}</div>${all.some(st => st.push) ? slot("panel", esc(`${pr.repo}#${pr.number}`), "div") : ""}`)(   // the push's fix list hangs under the strip
    [...(built ? [BUILT] : []), ...stages(pr, view)]);   // built: Built first

  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the gallery's times
  const view = {when: iso => iso ? "17:23" : "", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const found = (n, marks = []) => ({reviewedAt: ago(60), findings: Array.from({length: n}, (_, i) => ({id: `f${i + 1}`, mark: marks[i] || ""}))});
  const pr = more => ({pr: Object.assign({repo: "api", number: 195, current: true, review: found(4), calls: [], ci: {state: "green"},
    thread: null, reviewDecision: null}, more), view});
  const owners = (kind, ids) => ({owners: Object.fromEntries(ids.map(id => [id, {kind, since: ago(3), at: ago(3)}]))});
  return Object.assign(part("minestrip", {draw: (el, {pr, view}) => { el.innerHTML = html(pr, view); }, frame: "panel minestrip-frame", states: {
    "one owner, stuck": pr({thread: owners("stuck", ["f1", "f2", "f3", "f4"])}),
    "three owners": pr({review: found(2, ["done"]), thread: owners("on it", ["f2"]),
      ci: {state: "red", failing: [{name: "build", required: true}]}}),
    "a review running": pr({review: null, current: false, background: {phase: "reviewing", startedAt: ago(4)}}),
    "clean and approved": pr({review: found(2, ["fixed", "not relevant"]), reviewDecision: "APPROVED", merge: {kind: "ready", text: "merges when green"}}),
    "conflicts": pr({review: found(0), behindMain: {branch: "main", conflicts: true}}),
    "a fix session at work": pr({review: found(2, ["done"]), thread: owners("on it", ["f2"]),
      live: [{fix: true, busy: true, now: "running tests", nowSince: ago(2)}]}),
    "waits for an approval": pr({review: found(0), head: "4a1b2c3d9e"}),
    "told a session": pr({thread: {owners: {}, tell: {state: "telling", name: "ABC-123-api-195-fix", session: "ABC-123-api-195-fix",
      told: {at: ago(3), status: "delivered"}, also: [], menu: []}}}),
    "a fix session idle": pr({review: found(2, ["done"]), thread: owners("on it", ["f2"]),
      live: [{fix: true, busy: false, now: "", nowSince: ""}]}),
    "fixes staged, Auto-push on": pr({review: found(2, ["fixed locally", "not relevant"]), autoFix: {on: true}, fixPush: {on: true}}),
  }}), {stages, stage, html, tone});
})();
