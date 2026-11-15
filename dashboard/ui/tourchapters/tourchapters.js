// ---------- the tour's chapters, in their order, each one a list of stops in the page's order ----------
// The maintainer (2026-10-09): "it jumps around", "those are explanation tooltips not manuals", then "go, queue them"
// to five chapters. A stop lights `at` (or `or` when none of `at` shows) and says a title of up to 4 words and one line
// of up to 15 (skills-prw/writing-std, screen text). Inside a chapter each stop is below the one before, or on its row to
// the right of it; a stop in a panel or a menu the tour opened counts in that one. panel: in a panel or a menu, opened at
// it (ui/tourpanel/); the Settings chapter is the gear's two stops (ui/toursettings/); example: what it draws while its part is empty (ui/tourexample/), put: where, when not first in
// its `in`; tile: the menu-bar panel's tile it picks while it shows (ui/tourtile/). A chapter's tab: the page's tab it
// walks, opened while it shows (ui/tourtab/); where "panel": walked in the menu-bar panel only (ui/tourplace/). The page walks them
// (index.html: startTour, tourExample); the examples use the page's cardOf, mineCard, quietRow, cardBar, ticketNeeded, ticketGroups,
// approveButton, locks, queueRow, lineEntries, timelineItem, autofixUi, mergedList, bandFold (ui/bandfold/), nextRound
// (ui/nextround/), logRow, activityTab, sessionSheet, errorRow and mineFlow (My tickets' flow, ui/mineflow/).

// An example is drawn by the page's own functions from this fixed PR, tagged Example, inert, its links taken out
const tourPr = () => ({repo: "payments", number: 123, title: "Add a retry to the payment call", lines: 42, url: "#",
  author: "alex-kim", authorName: "Alex Kim", turn: "me", reason: "new PR", head: "abc1234",
  activeAt: new Date(Date.now() - 7200e3).toISOString(), ci: {state: "red",
  failing: [{name: "test", required: true, url: "#"}, {name: "PR Size Labeler", required: false, url: "#"}]}});
const TOUR = (() => {
  const {fromHtml} = tourSample;
  const ago = seconds => new Date(Date.now() - seconds * 1e3).toISOString();
  const real = selector => [...document.querySelectorAll(selector)].some(el => !el.closest(".tourex"));
  function sampleCard() {                               // a Your turn card, with both of a card's buttons in its bar
    const card = fromHtml(cardOf(tourPr())), drawn = card.querySelector(".cardbar");
    const bar = fromHtml(cardBar.html("payments#123", {main: approveButton.html(Object.assign(tourPr(), {turn: "ready"}), locks) + '<button class="linkbtn revnow">Review now</button>'}));
    if (drawn) drawn.replaceWith(bar); else card.append(bar);
    return card;
  }
  function ticketRows() {                               // two rows of My tickets: one asks you, one is a story that works
    const box = document.createElement("div");   // My tickets' part loads with its tab: before it, a plain row
    if (typeof myTickets === "undefined") box.innerHTML = '<div class="tkrow"><span class="tkown">You: answer its question before the build.</span></div>';
    else myTickets.draw(box, myTickets.states["a ticket and a story"]);
    return box;
  }
  const yourTurn = {say: "your turn is empty right now.", in: "#prs .band.me", draw: () => sampleCard(),
    empty: () => !(document.querySelector("#prs .band.me > h2 .n") || {}).textContent};   // its count: also folded

  // the bar Next's round shows on its card (ui/nextround/): in Your turn, or in Ready when that band has PRs
  const roundBar = band => `#prs .band.${band} .cardbar.inround`;
  const buttons = {title: "The card's buttons.", text: "Next walks the PRs waiting for you. Skip passes one. Open on GitHub opens it."};
  // a band's stop: its heading and its first row lit; a band with no PR shows an example band, drawn with one row, in
  // its place among the bands (while the bands are drawn: not on My PRs, not at Next's end)
  const openedIn = (turn, more) => { const pr = reviewedPr(Object.assign({turn}, more)); return bandFold.sample(turn, prRow.opened(pr, cardOf(pr))); };   // an opened card in a band
  const reviewedPr = more => Object.assign(tourPr(), {ci: {state: "green"}, reviewDecision: "APPROVED", past: {head: "abc1234", at: ago(3600),   // a card with its review's result
    reviewed: {title: "4 steps done, 2 skipped", did: [], startedAt: ago(3780), endedAt: ago(3600), head: "abc1234",
      steps: STEPS.map(([name, what], i) => i < 4 ? {name, what, state: "done", actions: i + 3} : {name, what, state: "skipped", why: "nothing to post"})}}}, more);
  const band = (name, cls, title, text, say, row) => ({at: [`#prs .band${cls} > h2`, `#prs .band${cls} > :nth-child(2)`], title, text,
    example: {say, in: "#prs > .band.me", draw: () => { const pr = Object.assign(tourPr(), {turn: name}), card = row(pr);
      return bandFold.sample(name, bandFold.closed(name) ? prRow.line(pr, card) : card); },   // a waiting band's PR is a closed row
      put: el => bandFold.put($("prs"), el, name)}});
  const STEPS = [["Lock", "Holds the merge while the review runs"], ["Ticket", "Reads the story and its acceptance criteria"],
    ["Code", "Reads every changed file at the PR head"], ["Find", "Looks for problems and tries to disprove each one"],
    ["Comments", "Posts one comment per problem, on its line, with a fix"], ["Verdict", "Posts the verdict and takes the lock off"]];   // bin/reviews/steps.py
  const reviewStep = ([name, what], i) => ({name, what, state: ["done", "done", "working"][i] || "waiting", actions: [2, 3, 4][i] ?? null});
  // a lock read from GitHub comes with liveLock (bin/cardread.py): without it the card draws no stages' bar (ui/stageline/)
  const reviewing = pr => cardOf(Object.assign(pr, {ci: {state: "green"}, reason: "Reviewing", liveLock: true,
    lock: {step: 3, of: 6, name: "Code", changedAt: ago(40), actions: 9, steps: STEPS.map((step, i) => reviewStep(step, i))}}));

  // My PRs: one of yours, opened, as a private review left it: its sentence, a required check that runs, two findings
  // with who is on each and one settled, its steps (a private review skips three: bin/reviews/steps.py PRIVATE), its Auto-fix and
  // Review now; after your PRs
  const PRIVATE = {Lock: "a private review: no lock on GitHub", Comments: "a private review: its findings show on My PRs",
    Verdict: "a private review: no verdict on GitHub"};
  const privateStep = ([name, what], i) => PRIVATE[name] ? {name, what, state: "skipped", why: PRIVATE[name]} : {name, what, state: "done", actions: i + 2};
  const step = (name, state, fact, more) => Object.assign({name, state, fact, lead: fact, clock: "", since: "", link: null, hint: "", push: 0, person: false,
    life: "", doing: "", doingClock: "", doingSince: ""}, more);   // as prw says it (pr.mineSteps)
  const mineSteps = () => [step("Review", "done", `${when(ago(3600))} \u00b7 3 found`),
    step("Fix", "run", "1 of 3 \u00b7 on it 3 min", {lead: "1 of 3 \u00b7 on it ", clock: "3 min", since: ago(180), life: "active", doing: "running tests", doingSince: ago(120)}),
    step("Push", "wait", "after the fixes"), step("Merge", "wait", "after the push")];
  // body: false until part 9 draws the sample from prw: the page no longer writes a finding open (templates/mine_body.html)
  const foldRow = (id, severity, title, where, problem) => ({id, point: 1, kind: "finding", ref: id, mark: severity === "critical" ? "crit" : "minor", severity, glyph: "", title,
    who: "", words: "", link: null, fresh: false, existing: false, call: false, clock: null, tip: severity === "critical" ? "Critical: the review found a real fault" : "Minor: a small point, worth fixing",
    body: false, open: false, part: `row ${id}`, owner: {kind: "told", name: "PAY-12", id: "s-1", live: "", said: "PAY-12", title: `claimed #123 at ${when(ago(250))}`,
      ask: {id: `payments#123 ${id}`, head: `${title} \u00b7 ${where}`, words: problem}}});
  const plainRow = (id, kind, mark, title, ref, owner, more) => Object.assign({id, point: 0, kind, ref, mark, severity: "", glyph: "", title, who: "", words: "", link: null,
    fresh: false, existing: false, call: false, clock: null, tip: "", body: false, open: false, part: `row ${id}`, owner}, more);
  const mineFold = () => ({line: {state: "not", left: 4, checks: true}, told: true, heads: [], open: true,   // as prw says it (pr.mineFold)
    rows: [foldRow("f1", "critical", "The retry never stops", "retry.py:48", "The retry never stops."),
      foldRow("f2", "minor", "The timeout is not passed on", "client.py:12", "The timeout is not passed on to the call."),
      plainRow("running-test running", "running", "run", "test running", "checks", {kind: "plain", name: "GitHub", said: "GitHub"}, {point: 6, glyph: "spin"}),
      plainRow("approval-a teammate's approval", "approval", "wait", "an approval", "approval", {kind: "plain", name: "a teammate", said: "a teammate"}, {point: 10})],
    soft: {summary: "1 optional check failed \u00b7 8 passed", open: false,
      rows: [plainRow("check:lint", "check", "check-soft", "lint failed", "check", {kind: "soft"}, {body: true})]},
    green: "Comments, criteria, waits, questions, your call: clear"});
  const minePr = () => Object.assign(tourPr(), {current: true, autoFix: {on: false}, mineSteps: mineSteps(), mineFold: mineFold(),
    mineState: {kind: "findings", word: "2 findings \u00b7 1 critical", colour: "amber", rank: 0, needs: true, when: `#123 \u00b7 ${when(ago(3600))}`},   // as prw says it (pr.mineState)
    live: [{text: "Fixing #123 \u00b7 working \u00b7 1 run going \u00b7 4 min", title: "It set no line; this is what PR Watch reads", fix: true,
      busy: true, now: "running tests", nowSince: ago(120)}], ci: {state: "running", running: 1,
    passed: 8, failing: [{name: "lint", required: false}], runningChecks: [{name: "test", required: true, url: "#", since: ago(900)}]},   // its check that runs (ui/cirunning/) and one not required that failed (the optional fold)
    review: {head: "abc1234", reviewedAt: ago(3600), fixed: [], acs_from: "Acceptance criteria", acs_numbered: true,
      acs: [{ac: "1", says: "Retries three times.", verdict: "met", file: "src/payments/retry.py", line: 48, test: "retriesThreeTimes"},
        {ac: "2", says: "Never pays twice.", verdict: "met", file: "src/payments/client.py", line: 12}], findings: [
      {id: "f1", severity: "critical", file: "src/payments/retry.py", line: 48, problem: "The retry never stops.", fix: "for attempt in range(3):"},
      {id: "f2", file: "src/payments/client.py", line: 12, problem: "The timeout is not passed on to the call."},
      {id: "f3", severity: "minor", file: "src/payments/names.py", line: 3, problem: "A name is unclear.", mark: "fixed"}]},
    ready: (() => {                                    // its fold's rows (ui/readyfold/), as ready.py's line says them
      const missing = [{point: 1, kind: "findings", say: "2 findings \u00b7 PAY-12", owner: "PAY-12", n: 2},
        {point: 6, kind: "running", say: "test running", owner: "GitHub"}];
      const items = [...missing, {point: 10, kind: "approval", say: "a teammate's approval", short: "an approval", owner: "a teammate"}];
      return {ready: false, approval: false, missing, line: {state: "not", left: 4, checks: true, items}};
    })(),
    wait: {ticket: "PAY-12", mark: null},              // its ⋯ menu's Waits for someone… (ui/waitmark/)
    thread: {tell: {name: "PAY-12-payments", state: "telling", told: {status: "delivered", at: ago(240)}},
      owners: {f1: {kind: "on it", who: "PAY-12", since: ago(180)}, f2: {kind: "sent", who: "PAY-12", at: ago(240)}}},
    past: {session: "s-1", at: ago(3600), reviewed: {title: "3 steps done, 3 skipped", steps: STEPS.map((step, i) => privateStep(step, i)), did: [],
      startedAt: ago(3960), endedAt: ago(3600), head: "abc1234"}}});
  function mineSample(story) {                          // its Auto-fix and its sentence drawn here: the page draws only a PR of the status; story: its ticket's chat
    const pr = minePr(), card = fromHtml(mineCard.html(pr, undefined, undefined, story)), fix = card.querySelector(".fixslot");
    if (fix) autofixUi.draw(fix, {on: false, pr: "payments#123", onFlip: () => {}});
    mineMove.mount(card, [pr]); readyFold.fill(card, pr); readyFold.you(card, pr); readyFold.mount(card, [pr]); mineGroups.bind(card); readyFold.bind(card);
    return card;
  }
  const mineBand = "#prs .band.mine", cards = `:is(${mineBand}, ${mineBand} > .tgroup, ${mineBand} .tgprs-in)`;   // a card sits in the band, in its ticket's group (ui/ticketgroups/) or in a ticket card's PRs (ui/groupcard/)
  const openCard = `${cards} > .minecard.open:not(.minecard.open ~ .minecard.open)`;   // the first opened: one card
  const afterYours = el => { const into = document.querySelector(mineBand); into.insertBefore(el, into.querySelector(":scope > .clear, :scope > .mergedlist")); };
  const mine = (say, empty) => ({say, in: mineBand, draw: mineSample, put: afterYours, empty});
  // a ticket's group above your PRs (ui/ticketgroups/), drawn plain while My tickets' parts are not loaded yet
  const grouped = {say: "no PR of yours names a ticket right now.", in: mineBand, draw() {
    if (typeof ticketGroups === "undefined") return fromHtml('<section class="tgroup"><div class="tghead"><div class="tgtitle"><b>[PAY-12] Add a retry to the payment call</b><span class="tgcount">2 PRs</span></div></div></section>');
    return fromHtml(ticketGroups.html([{pr: Object.assign(tourPr(), {repo: "web", number: 45, ticket: "PAY-12"}), s: {word: "2 findings", colour: "amber", needs: true}},
      {pr: Object.assign(tourPr(), {ticket: "PAY-12"}), s: {word: "Waits for web #45 to merge", colour: "amber", needs: false}}],   // two repos, one after the other
      {"PAY-12": {key: "PAY-12", story: "PAY-12", title: "Add a retry to the payment call", url: "#", card: null, running: false}}, () => "", LOCAL_PAGE));
  }, put: el => { const into = document.querySelector(mineBand);
    into.insertBefore(el, into.querySelector(":scope > .minecard, :scope > .tgroup, :scope > .clear, :scope > .mergedlist")); }};
  const asked = {say: "no PR of yours is opened right now.", in: mineBand, empty: () => !real(openCard), put: afterYours, draw() {   // its Review opened, its ticket's chat button shown
    const loaded = typeof groupCard !== "undefined";    // My tickets' parts load with its tab: before it, a plain Chat button
    const card = mineSample(loaded ? {key: "PAY-12", running: true} : undefined);
    if (!loaded) card.querySelector(".cardbar .acts").insertAdjacentHTML("afterbegin", '<button type="button" class="cbchat">Chat</button>');
    card.querySelectorAll(".cbchat").forEach(button => { button.hidden = false; });
    mineParts.bind(card);
    card.querySelector(".mrtoggle").click();
    return card;
  }};
  const noneOpened = () => !real(openCard);             // a part your opened card lacks: no stop, never the example beside it
  const opened = mine("no PR of yours is opened right now.", noneOpened);

  // Panels and menus: a list with nothing in it shows one example row, first in it (its "nothing yet" line hidden)
  const firstIn = (list, row, say, draw) => ({say, in: list, draw, empty: () => !real(`${list} ${row}`),
    put: el => document.querySelector(list).prepend(el)});
  const event = firstIn("#eventsList", ".item", "nothing was logged yet.", () => logRow.html({icon: ICON[KIND.push[1]],
    colour: KIND.push[0], at: ago(300), what: "payments #123: new push", when: whenAgo(ago(300))}));
  const action = firstIn("#actList", ".item", "PR Watch did nothing yet.",
    () => activityTab.row({kind: "review", text: "payments #123: review pass, 2 findings", at: ago(900), url: "#"}));
  const error = firstIn("#errList", "> .eitem", "no error so far.", () => errorRow({id: "example", severity: "warning",
    source: "github", message: "GitHub did not answer in time.", count: 3, firstSeen: ago(7200), lastSeen: ago(600),
    fixHint: "Nothing to do: the next check asks again.", text: "timeout after 30 s"}));
  const session = {say: "no session ran yet.", in: "#sesList", empty: () => !real("#sesList .srow"),
    put: el => document.getElementById("sesList").before(el),   // outside the list the sheet draws
    draw() {                                            // its count line and one row, as the sheet draws them
      const box = document.createElement("div");
      sessionSheet.draw(box, {rows: [{repo: "payments", pr: 123, job: "review", model: "Opus", head: "abc1234", startedAt: ago(600),
        state: "running", actions: 9, units: 840000, tmux: "review-payments-123", can: {term: true, end: "review-stop", export: true}}],
        page: 1, pages: 1, live: 1, rogue: 0, when, local: LOCAL_PAGE});
      return box;
    }};

  return [
    {id: "main", name: "Main page", stops: [
      // the header, left to right
      {at: ".titlebox", title: "The title.", text: "Its name. Under it: whether reviews run by themselves, or what stops them."},
      {at: "#chip", title: "The status.", text: "The last check's result and age. The ring counts down; Manual shows a hand."},
      {at: "#chip", title: "Check steps.", text: "Click to see each repo's read and what the check did."},
      {at: "#runBtn", title: "Check now.", text: "It reads GitHub right away and draws fresh cards."},
      {at: "#everyBtn", title: "Time between checks.", text: "Pick 1 min to 1 h between checks, or manual. Its menu sets working hours."},
      {at: "#updBtn", title: "Update.", text: "It shows when an update needs you. It asks first, then installs and restarts."},
      {at: "#versionBtn", title: "What's new.", text: "The version you run. Click it to see what changed."},
      {at: "#coffeeBtn", title: "Support.", text: "How to thank the person who builds PR Watch."},
      {at: "#themeBtn", title: "Themes.", text: "A sun, moon or half moon shows the mode. Pick a family, then a mode."},
      {at: "#bellBtn", title: "Notifications.", text: "A Mac notification for each new PR event. Click the bell to turn them off."},
      {at: "#powerBtn", title: "Shut down.", text: "It stops every check, review and update, after it asks. Click again to power on."},
      // the tabs, and the links on their row (under them on a phone)
      {at: "#tabs", title: "The tabs.", text: "All shows every repo's PRs. A repo's tab shows its own. My PRs shows yours."},
      {at: '[data-tab=":tickets"]', title: "My tickets.", text: "By sprint. Start asks how far it goes; then work goes on in My PRs."},
      {at: "#logsBtn", title: "Logs.", text: "What the watcher saw, what PR Watch did and every error, in one sheet."},
      {at: "#checkUpd", title: "Check for updates.", text: "It looks for a new release now."},
      {at: "#activityBtn", title: "Activity.", text: "Everything PR Watch did under your name, newest first."},
      {at: "#sessionsBtn", title: "Sessions.", text: "Every session PR Watch started. A name opens its screen. A rogue one is red."},
      {at: "#errorsBtn", title: "Errors.", text: "Every problem PR Watch ran into, once each, with what to do."},
      {at: "#prs .tkflow", title: "My tickets' flow.", text: "Plan and Build run by themselves while on; Fully automatic fixes and pushes their PRs.",
        example: {say: "the flow at the top of My tickets.", in: "#prs", draw: () => mineFlow.ticketsSample({plan: true, build: true, full: true}),
          put: el => $("prs").prepend(el)}},                // above the bands, as the tab draws it
      {at: "#prs .tknew", title: "New ticket.", text: "Its chat drafts a ticket; Open › shows it beside the chat. Created on your press.",
        example: {say: "the New ticket button on My tickets.", in: "#prs", put: el => $("prs").prepend(el),
          draw: () => fromHtml('<div><button class="small primary tknew">New ticket</button></div>')}},
      {at: "#prs .tkneed", title: "A ticket is needed.", text: "A session asks for a ticket. Open one, chat about it, or say no.",
        example: {say: "a session's ask for a ticket.", in: "#prs", put: el => $("prs").prepend(el), draw: () => {
          const box = document.createElement("div");   // My tickets' part loads with its tab: before it, a plain line
          if (typeof ticketNeeded === "undefined") { box.className = "tkneed"; box.textContent = "A ticket is needed"; }
          else ticketNeeded.draw(box, ticketNeeded.sample());
          return box;
        }}},
      {at: "#prs .qband", title: "Questions for others.", text: "Copy each to who decides, then paste their answer back with its link.",
        example: {say: "a session's question for someone else.", in: "#prs", put: el => $("prs").prepend(el), draw: () => {
          const box = document.createElement("div");   // My tickets' part loads with its tab: before it, a plain line
          if (typeof questionsUi === "undefined") { box.className = "qband"; box.textContent = "Questions for others"; }
          else questionsUi.draw(box, {questions: questionsUi.states["blocks, open"].questions});   // both rows, closed
          return box;
        }}},
      {at: "#prs .tkrow", title: "A ticket.", text: "Click to open its card. Grey line: its step.",
        example: {say: "a ticket on My tickets.", in: "#prs", put: el => $("prs").prepend(el), draw: () => ticketRows()}},
      {at: "#prs .around", title: "Its questions.", text: "Accept its recommended answer or write your own. The round goes once all have an answer.",
        example: {say: "a round of questions on a ticket's card.", in: "#prs", put: el => $("prs").prepend(el), draw: () => {
          const box = document.createElement("div");   // My tickets' part loads with its tab: before it, a plain line
          if (typeof answerRound === "undefined") { box.className = "around"; box.textContent = "A round of questions"; }
          else answerRound.draw(box, answerRound.states["a round arrives"]);
          return box;
        }}},
      {at: "#ticketSide", title: "The ticket.", text: "Open a row to see its ticket, decisions and comments here, as in Jira."},
      {at: "#prs .tkown", title: "Who acts.", text: "You, in amber, when it waits for you. Else nothing for you now.",
        example: {say: "a ticket's owner line.", in: "#prs", put: el => $("prs").prepend(el), draw: () => ticketRows()}},
      {at: "#prs .tkmap", title: "Ticket stages.", text: "Stages shows each step this ticket passed, where it waits, and what comes next.",
        example: {say: "a ticket row's Stages button.", in: "#prs", put: el => $("prs").prepend(el), draw: () => {
          const box = document.createElement("div");   // My tickets' parts load with its tab: before it, a plain button
          box.className = "tkact";
          if (typeof stateMap === "undefined") box.innerHTML = '<button type="button" class="stages small tkmap">Stages</button>';
          else htmPreact.render(stateMap.link("API-212"), box);
          return box;
        }}},
      {at: "#prs .tksubs", title: "Subtasks.", text: "Each subtask, its status and who acts. Click one to see it.",
        example: {say: "a story's subtasks, in its card.", in: "#prs", put: el => $("prs").prepend(el), draw: () => {
          const box = document.createElement("div");   // My tickets' parts load with its tab: before it, a plain line
          box.className = "tkcard";
          if (typeof ticketSubs === "undefined") box.innerHTML = '<div class="tpart tksubs"><b>Subtasks \u00b7 5</b></div>';
          else ticketSubs.draw(box, ticketSubs.states.normal);
          return box;
        }}},
      // the PR column, top to bottom: each band, and in Your turn one card and its buttons
      {at: ["#prs .band.me > h2", "#prs .band.me > .tourex"], title: "Your turn.", example: yourTurn,
        text: "PRs waiting for you, newest first. Click a heading to fold its band."},
      {at: "#prs .band.me > .card", title: "A PR.", text: "Its number opens GitHub. The grey line under the title says why it is here.",
        example: {say: "a PR waiting for you.", in: yourTurn.in, empty: yourTurn.empty, draw: yourTurn.draw}},   // folded with PRs: skipped
      Object.assign({at: roundBar("me")}, buttons, {example: {say: "nothing waits for you right now.", in: yourTurn.in,
        empty: () => yourTurn.empty() && !real("#prs .cardbar.inround"), draw: () => nextRound.sample(fromHtml(cardOf(Object.assign(tourPr(), {turn: "ready"}))))}}),
      band("ready", ".ready", "Ready for your approval.", "A review found nothing open at its latest push. Approve sends your approval to GitHub.",
        "nothing waits for your approval.", pr => cardOf(Object.assign(pr, {ci: {state: "green"}, reason: "Reviewed at abc1234: nothing outstanding, ready for your approval"}))),
      Object.assign({at: roundBar("ready")}, buttons),
      band("reviewing", ".reviewing", "Reviewing now.", "Claude reviews these right now. Each card shows the review's steps as they go.",
        "no review runs right now.", reviewing),
      band("queued", ".queued", "Queued.", "Reviews the app starts next, in queue order. Go first sends one to the front.",
        "nothing is queued for review.", pr => cardOf(Object.assign(pr, {ci: {state: "green"}, reason: "Alex Kim pushed new commits",
          queued: {why: "auto", place: 2, at: ago(300)}}))),
      band("author", ".author", "Author's turn.", "PRs waiting for their author. Each PR is one line; click to open.",
        "no PR waits for its author.", pr => cardOf(Object.assign(pr, {reason: "Author must fix: test red"}))),
      // an opened card of others' PRs: Stages in its action row, then ends with its review's one line (ui/reviewline/): the result, its head, when, how long
      {at: "#prs .band.author .smrev", title: "Review stages.", text: "Stages shows where this review stands, who moves it, and what comes next.",
        example: {say: "no teammate's PR has a review map.", in: "#prs > .band.me", put: el => bandFold.put($("prs"), el, "author"),
          draw: () => openedIn("author", {reason: "Author must update the branch"})}},
      // a card whose review's findings stand dropped your approval at its head (ui/approve/): mostly in Author's turn
      {at: ["#prs .card .bgline.gone", "#prs .card .cardbar .approve.again"], title: "Approve again.",
        text: "A review with open findings dropped your approval. Approve again posts it back.",
        example: {say: "no review dropped your approval.", in: "#prs > .band.me", put: el => bandFold.put($("prs"), el, "author"),
          draw: () => bandFold.sample("author", cardOf(Object.assign(tourPr(), {turn: "author", ci: {state: "green"},
            reason: "your comment is open", approvalDropped: "abc1234"})))}},
      {at: "#prs .card.revcard .revline", title: "A review's result.", text: "How the last review ended, when, and how long. What it did shows each step.",
        example: {say: "no opened card shows a review.", in: "#prs > .band.me", put: el => bandFold.put($("prs"), el, "author"),
          draw: () => openedIn("author", {reason: "Author must update the branch"})}},
      band("done", ".quiet:not(.skipped)", "Quiet.", "Approved PRs, drafts, and comments-only reviews with nothing open.",
        "no PR is quiet right now.", pr => quietRow(Object.assign(pr, {reason: "Approved"}))),
      band("skipped", ".skipped", "Not reviewed.", "A rule leaves these out. Review now still runs Comments only.",
        "no rule leaves a PR out.", pr => cardOf(Object.assign(pr, {level: "none", levelWhy: "payments · Other team",
          reason: "Not reviewed (payments · Other team)"}))),
      {at: "#prs .mergedlist .mhead", title: "Merged today.", text: "PRs merged in the last day. × or Clear all takes them off this page.",
        example: {say: "nothing merged lately.", in: "#prs", draw: () => mergedList.sample()}},
      // the side column, top to bottom
      {at: "#lineBox", title: "The review queue.", text: "What runs and what waits. − and + set how many reviews run at once.",
        example: {say: "nothing is queued right now.", in: "#lineList .lgroup", empty: () => !lineEntries().length,
          draw: () => queueRow.row({pr: Object.assign(tourPr(), {stub: true, lock: {step: 2, of: 6},
            background: {phase: "reviewing", startedAt: ago(180)}}), running: true})}},
      {at: "#autoSw", title: "Automatic review.", text: "When on, Claude reviews new PRs and new pushes. Each repo has its own switch."},
      {at: "#repoList", title: "Repos.", text: "Each repo you watch and its open PRs. A team preset adds a team's repos."},
      {at: "#repoList .cidot", title: "Main's CI.", text: "Green passed, red failed, blue still runs. Click a dot for its checks."},
      {at: ["#pager", "#timeline"], title: "Recent.", text: "What happened lately on your PRs, newest first. ‹ and › turn its pages.",
        example: {say: "nothing happened lately.", in: "#timeline", empty: () => !$("timeline").querySelector(".item:not(.tourex) .what"),
          draw: () => timelineItem({kind: "push", text: "payments #123 · new push", at: ago(300),
            author: {login: "alex-kim", name: "Alex Kim"}})}},
    ]},
    {id: "mine", name: "My PRs", tab: ":mine", stops: [   // the page's MINE_TAB; a PR of yours, top to bottom
      {at: ['[data-tab=":mine"]', "#needsYou .needsyou"], title: "My PRs.", text: "Your PRs, reviewed privately. The tab's number counts those that need you."},
      {at: "#rebaseSw", title: "Auto-rebase.", text: "On, each check rebases your PRs that fell behind main. Off by default."},
      {at: "#prs .mineflow", title: "The flow.", text: "Review, Fix, Push, Merge: one switch each. Hover a name for what it does."},
      {at: `${mineBand} > .tgroup:first-of-type`, title: "Grouped by ticket.", text: "One PR, one card. A story keeps its subtasks' PRs together.", example: grouped},
      {at: `${openCard} > .top`, or: `${cards} > .minecard > .top`, title: "A PR of yours.",
        text: "Ready to merge, or how much is left. Click to open.", example: mine("you have no open PR right now.")},
      {at: `${openCard} > .mstrip`, title: "Where it stands.", text: "Green is done; a breathing dot is at work, a still one waits.",
        example: opened},
      {at: `${openCard} > .rfold > summary`, title: "Not ready.", text: "What is left; with only an approval left, Ready for review.", example: opened},
      {at: `${openCard} .rfgreen`, title: "All clear.", text: "Everything green, named once.", example: opened},
      {at: `${openCard} .rfsoft > summary`, title: "Optional checks.", text: "Checks not required that failed. They never block a merge.", example: opened},
      {at: `${openCard} .mrtoggle`, title: "Review.", text: "How many criteria are met. Click for each, with its file.", example: opened},
      {at: `${openCard} .acrow .askrow`, title: "Ask about it.", text: "Ask the ticket's session about this row. Your draft quotes it.", example: asked},
      {at: `${openCard} > .cardbar .fixslot`, title: "Auto-fix.", text: "On, its session fixes this PR. On by itself when fully automatic.",
        example: mine(opened.say, () => LOCAL_PAGE && noneOpened())},   // on the Mac only
      {at: `${openCard} .cbchat:not([hidden])`, or: `${openCard} > .cardbar`, title: "A ticket's chat.",
        text: "Opens the ticket's chat beside the card. A dot means new messages.", example: opened},
      {at: `${openCard} > .cardbar .revnow`, title: "Review now.", text: "A private review of this PR now. Nothing of it goes to GitHub.",
        example: opened},
      {at: `${openCard} .mmap`, title: "Stages.", text: "Stages shows each state this PR passed, where it waits, and what comes next.", example: opened},
      {at: `${openCard} > .cardbar .cbmorebtn`, title: "More actions.", text: "Copy all as prompt, Open terminal, Stop, and Waits for someone….",
        example: mine(opened.say, () => LOCAL_PAGE && noneOpened())},   // its Waits for someone…: on the Mac only
      {at: `${mineBand} > .mergedlist .mhead`, title: "Your merged PRs.", text: "Yours merged lately, newest first. × or Clear all takes them off this page.",
        example: {say: "nothing of yours merged lately.", in: mineBand, draw: () => mergedList.sample({byYou: true}),
          put: el => document.querySelector(mineBand).append(el)}},
    ]},
    {id: "panels", name: "Panels and menus", stops: [   // the header's, then the link row's: each opened, walked, closed
      {panel: "every", at: "#everyMenu .pm-hours", title: "Working hours.", text: "In them it checks at your pace. Outside them it checks slower, and reviews wait."},
      {panel: "every", at: ["#everyMenu .pm-head", "#everyMenu .pm-list"], title: "How often.", text: "Pick how often it reads GitHub, or type your own. Yours is lit."},
      {panel: "every", at: ["#pmAfter", "#pmAfter + .pm-list"], title: "After hours.", text: "How often it checks outside your hours. Reviews wait for them."},
      {panel: "whatsnew", at: ["#wnList .entry .etitle", "#wnList .entry .emeta"], or: "#wnList > *", title: "What's new.",
        text: "What changed in the version you run. Earlier releases shows more."},
      {panel: "whatsnew", at: "#dlgFoot .left", title: "Last update check.", text: "When it last looked for a new release, and whether updates install by themselves."},
      {panel: "theme", at: ["#themeMenu .tm-row .tsw", "#themeMenu .tm-row .tm-tx"], title: "Theme families.", text: "One row per family: its colours, its name and a short hint."},
      {panel: "theme", at: "#themeMenu .tm-row .tseg", title: "Light, Dark, Auto.", text: "A click switches the theme at once. Auto follows your Mac."},
      {at: "#bellBtn", title: "Notifications on or off.", text: "A Mac notification for each new PR event. A critical error always notifies."},
      {at: "#powerBtn", title: "Power.", text: "Shut down stops every check, review and update. The tour never presses it."},
      {panel: "logs", at: ["#logsPanel [role=tablist]", "#logsErrorsLink"], title: "Three logs.", text: "Events, Activity and Errors, newest on top. The link opens the Errors sheet."},
      {panel: "logs", at: "#logs-events .lbar", title: "Filter the events.", text: "Pick a repo, or type a PR number, a person or a word."},
      {panel: "logs", at: "#eventsList .item", title: "One event.", text: "What the watcher saw on GitHub, and when. A click opens the PR.", example: event},
      {at: "#checkUpd", title: "Check for updates.", text: "It looks for a new release now. The tour never presses it."},
      {panel: "activity", at: "#logs-activity .errbar", title: "Kind and repo.", text: "Show one kind of action, or one repo's."},
      {panel: "activity", at: "#actList .item", title: "One action.", text: "What PR Watch did under your name, and when. Newest first.", example: action},
      {panel: "sessions", at: "#sessionsPanel .scount", title: "Live sessions.", text: "How many run now. A rogue one, left without its review, is red.", example: session},
      {panel: "sessions", at: "#sessionsPanel .srow", title: "One session.", text: "Its PR, job and state. Open terminal shows its window; Export saves it.", example: session},
      {panel: "errors", at: "#errorsPanel .hhead", title: "Health.", text: "PR Watch checks itself, one line per part. Check again runs it now."},
      {panel: "errors", at: "#errorsPanel .errbar", title: "Severity and source.", text: "Show one kind of error. Acknowledge all marks every open one as seen."},
      {panel: "errors", at: "#errList > .eitem", title: "One error.", text: "Once each, with how often and what to do. Acknowledge says you saw it.", example: error},
      {panel: "did", at: "#didRun", title: "Earlier runs.", text: "Pick a run to see its steps. Amber ones found something."},
    ]},
    tourSettingsChapter,                                // the gear: Settings is a page of its own (ui/toursettings/)
    tourMenuBarChapter,                                 // the menu-bar panel, in the desktop app only (ui/tourmenubar/)
  ];
})();
