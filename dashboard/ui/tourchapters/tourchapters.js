// ---------- the tour's chapters, in their order, each one a list of stops in the page's order ----------
// The maintainer (2026-10-09): "it jumps around", "those are explanation tooltips not manuals", then "go, queue them"
// to five chapters. A stop lights `at` (or `or` when none of `at` shows) and says a title of up to 4 words and one line
// of up to 15 (skills/writing-std, screen text). Inside a chapter each stop is below the one before, or on its row to
// the right of it; a stop in a panel or a menu the tour opened counts in that one. settings: a Settings stop, opened at
// that section (phone: shown on a phone only); menu: in the interval's menu, opened at it; example: what it draws
// while its part is empty (ui/tourexample/), put: where, when not first in its `in`. A chapter's tab: the page's tab
// it walks, opened while it shows (ui/tourtab/). The page walks them (index.html: startTour, tourExample); the
// examples use the page's cardOf, mineCard, quietRow, cardBar, approveButton, locks, queueRow, lineEntries,
// timelineItem, autofixUi, mergedList, bandFold (ui/bandfold/) and nextRound (ui/nextround/).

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
  const yourTurn = {say: "your turn is empty right now.", in: "#prs .band.me", draw: () => sampleCard(),
    empty: () => !(document.querySelector("#prs .band.me > h2 .n") || {}).textContent};   // its count: also folded

  // the bar Next's round shows on its card (ui/nextround/): in Your turn, or in Ready when that band has PRs
  const roundBar = band => `#prs .band.${band} .cardbar.inround`;
  const buttons = {title: "The card's buttons.", text: "Next walks the PRs waiting for you. Skip passes one. Open on GitHub opens it."};
  // a band's stop: its heading and its first row lit; a band with no PR shows an example band, drawn with one row, in
  // its place among the bands (while the bands are drawn: not on My PRs, not at Next's end)
  const band = (name, cls, title, text, say, row) => ({at: [`#prs .band${cls} > h2`, `#prs .band${cls} > :nth-child(2)`], title, text,
    example: {say, in: "#prs > .band.me", draw: () => bandFold.sample(name, row(Object.assign(tourPr(), {turn: name}))),
      put: el => bandFold.put($("prs"), el, name)}});
  const STEPS = [["Lock", "Holds the merge while the review runs"], ["Ticket", "Reads the story and its acceptance criteria"],
    ["Code", "Reads every changed file at the PR head"], ["Find", "Looks for problems and tries to disprove each one"],
    ["Comments", "Posts one comment per problem, on its line, with a fix"], ["Verdict", "Posts the verdict and takes the lock off"]];   // bin/reviewsteps.py's six
  const reviewStep = ([name, what], i) => ({name, what, state: ["done", "done", "working"][i] || "waiting", actions: [2, 3, 4][i] ?? null});
  const reviewing = pr => cardOf(Object.assign(pr, {ci: {state: "green"}, reason: "Reviewing · step 3 of 6 · Code",
    lock: {step: 3, of: 6, name: "Code", changedAt: ago(40), actions: 9, steps: STEPS.map(reviewStep)}}));

  // My PRs: one of yours, opened, as a private review left it: its sentence, two findings with who is on each, its
  // steps (a private review skips three: bin/reviewsteps.py's PRIVATE), its Auto-fix and Review now; after your PRs
  const PRIVATE = {Lock: "a private review: no lock on GitHub", Comments: "a private review: its findings show on My PRs",
    Verdict: "a private review: no verdict on GitHub"};
  const privateStep = ([name, what], i) => PRIVATE[name] ? {name, what, state: "skipped", why: PRIVATE[name]} : {name, what, state: "done", actions: i + 2};
  const minePr = () => Object.assign(tourPr(), {current: true, ci: {state: "green"}, autoFix: {on: false},
    review: {head: "abc1234", reviewedAt: ago(3600), fixed: [], findings: [
      {id: "f1", severity: "critical", file: "src/payments/retry.py", line: 48, problem: "The retry never stops.", fix: "for attempt in range(3):"},
      {id: "f2", file: "src/payments/client.py", line: 12, problem: "The timeout is not passed on to the call."}]},
    thread: {tell: {name: "PAY-12-payments", state: "telling", told: {status: "delivered", at: ago(240)}},
      owners: {f1: {kind: "on it", who: "PAY-12", since: ago(180)}, f2: {kind: "sent", who: "PAY-12", at: ago(240)}}},
    past: {session: "s-1", at: ago(3600), reviewed: {title: "3 steps done, 3 skipped", steps: STEPS.map(privateStep), did: []}}});
  function mineSample() {                               // its Auto-fix drawn here: the page draws only a PR of the status
    const card = fromHtml(mineCard(minePr())), fix = card.querySelector(".fixslot");
    if (fix) autofixUi.draw(fix, {on: false, pr: "payments#123", onFlip: () => {}});
    return card;
  }
  const mineBand = "#prs .band.mine", openCard = `${mineBand} > .minecard.open:not(.minecard.open ~ .minecard.open)`;   // the first opened: one card
  const afterYours = el => { const into = document.querySelector(mineBand); into.insertBefore(el, into.querySelector(":scope > .clear, :scope > .mergedlist")); };
  const mine = (say, empty) => ({say, in: mineBand, draw: mineSample, put: afterYours, empty});
  const noneOpened = () => !real(openCard);             // a part your opened card lacks: no stop, never the example beside it
  const opened = mine("no PR of yours is opened right now.", noneOpened);

  return [
    {id: "main", name: "Main page", stops: [
      // the header, left to right
      {at: ".titlebox", title: "The title.", text: "Its name. Under it: whether reviews run by themselves, or what stops them."},
      {at: "#chip", title: "The status.", text: "It turns green after each check of GitHub. The ring counts down to the next."},
      {at: "#runBtn", title: "Check now.", text: "It reads GitHub right away and draws fresh cards."},
      {at: "#everyBtn", title: "How often it checks.", text: "Pick every minute up to every hour, or manual. Its menu also sets working hours."},
      {at: "#pulseLink", title: "Pulse page.", text: "A live, view-only page for a second screen."},
      {at: "#updBtn", title: "Update.", text: "A new release shows this button. It asks first, then installs and restarts."},
      {at: "#versionBtn", title: "What's new.", text: "The version you run. Click it to see what changed."},
      {at: "#coffeeBtn", title: "Support.", text: "How to thank the person who builds PR Watch."},
      {at: "#themeBtn", title: "Themes.", text: "Pick a theme family and Light, Dark or Auto. Auto follows your Mac."},
      {at: "#bellBtn", title: "Notifications.", text: "A Mac notification for each new PR event. Click the bell to turn them off."},
      {at: "#powerBtn", title: "Shut down.", text: "It stops every check, review and update, after it asks. Click again to power on."},
      // the tabs, and the links on their row (under them on a phone)
      {at: "#tabs", title: "The tabs.", text: "All shows every repo's PRs. A repo's tab shows its own. My PRs shows yours."},
      {at: "#logsBtn", title: "Logs.", text: "What the watcher saw, what PR Watch did and every error, in one sheet."},
      {at: "#checkUpd", title: "Check for updates.", text: "It looks for a new release now."},
      {at: "#activityBtn", title: "Activity.", text: "Everything PR Watch did under your name, newest first."},
      {at: "#sessionsBtn", title: "Sessions.", text: "Every Claude session PR Watch started. A rogue one is red, and End closes it."},
      {at: "#errorsBtn", title: "Errors.", text: "Every problem PR Watch ran into, once each, with what to do."},
      // the PR column, top to bottom: each band, and in Your turn one card and its buttons
      {at: ["#prs .band.me > h2", "#prs .band.me > .tourex"], title: "Your turn.", example: yourTurn,
        text: "PRs waiting for you, newest first. Click a heading to fold its band."},
      {at: "#prs .band.me > .card", title: "A PR.", text: "Its title opens GitHub. The right side says why it is here.",
        example: {say: "a PR waiting for you.", in: yourTurn.in, empty: yourTurn.empty, draw: yourTurn.draw}},   // folded with PRs: skipped
      Object.assign({at: roundBar("me")}, buttons, {example: {say: "nothing waits for you right now.", in: yourTurn.in,
        empty: () => yourTurn.empty() && !real("#prs .cardbar.inround"), draw: () => nextRound.sample(fromHtml(cardOf(Object.assign(tourPr(), {turn: "ready"}))))}}),
      band("ready", ".ready", "Ready for your approval.", "A review found nothing open at its latest push. Approve sends your approval to GitHub.",
        "nothing waits for your approval.", pr => cardOf(Object.assign(pr, {ci: {state: "green"}, reason: "Reviewed at abc1234: nothing outstanding, ready for your approval"}))),
      Object.assign({at: roundBar("ready")}, buttons),
      band("reviewing", ".reviewing", "Reviewing now.", "Claude reviews these right now. Each card shows the review's steps as they go.",
        "no review runs right now.", reviewing),
      band("author", ".author", "Author's turn.", "PRs waiting for their author. A long band shows one line per PR.",
        "no PR waits for its author.", pr => cardOf(Object.assign(pr, {reason: "Author must fix: test red"}))),
      band("done", ".quiet:not(.skipped)", "Quiet.", "Approved PRs and drafts. Nothing to do here, so it starts folded.",
        "no PR is quiet right now.", pr => quietRow(Object.assign(pr, {reason: "Approved"}))),
      band("skipped", ".skipped", "Not reviewed.", "A rule in ⚙ Settings leaves these PRs out of reviews.",
        "no rule leaves a PR out.", pr => quietRow(Object.assign(pr, {reason: "Not reviewed (payments · Other team)"}))),
      {at: "#prs .mergedlist .mhead", title: "Merged today.", text: "PRs merged in the last day, newest first. × takes one off this page.",
        example: {say: "nothing merged lately.", in: "#prs", draw: () => mergedList.sample()}},
      // the side column, top to bottom
      {at: "#lineBox", title: "The review queue.", text: "What runs and what waits. − and + set how many reviews run at once.",
        example: {say: "nothing is queued right now.", in: "#lineList .lgroup", empty: () => !lineEntries().length,
          draw: () => queueRow.row({pr: Object.assign(tourPr(), {stub: true, lock: {step: 2, of: 6},
            background: {phase: "reviewing", startedAt: ago(180)}}), running: true})}},
      {at: "#autoSw", title: "Automatic review.", text: "When on, Claude reviews new PRs and new pushes. Each repo has its own switch."},
      {at: "#repoList", title: "Repos.", text: "Each repo you watch and its open PRs. A team preset adds a team's repos."},
      {at: ["#pager", "#timeline"], title: "Recent.", text: "What happened lately on your PRs, newest first. ‹ and › turn its pages.",
        example: {say: "nothing happened lately.", in: "#timeline", empty: () => !$("timeline").querySelector(".item:not(.tourex) .what"),
          draw: () => timelineItem({kind: "push", text: "payments #123 · new push", at: ago(300),
            author: {login: "alex-kim", name: "Alex Kim"}})}},
    ]},
    {id: "mine", name: "My PRs", tab: ":mine", stops: [   // the page's MINE_TAB; a PR of yours, top to bottom
      {at: ['[data-tab=":mine"]', "#needsYou .needsyou"], title: "My PRs.", text: "Your PRs, reviewed privately. The tab's number counts those with open findings."},
      {at: "#rebaseSw", title: "Auto-rebase.", text: "On, each check rebases your PRs that fell behind main. Off by default."},
      {at: "#prs .mineflow", title: "The flow.", text: "Review, Fix, Push and Merge, left to right. Each step is a switch."},
      {at: [`${openCard} > .top`, `${openCard} > .msay`], or: `${mineBand} > .minecard > .top`, title: "A PR of yours.",
        text: "Its state, then who owns each open item. A click opens or folds it.", example: mine("you have no open PR right now.")},
      {at: [`${openCard} > .findings > .fopen`, `${openCard} > .findings > .finding`], title: "Its findings.",
        text: "One line per problem. Under each, who is on it or what it waits for.", example: opened},
      {at: `${openCard} > :is(.csfold, .csteps)`, title: "Its steps.", text: "What the review did, step by step. Open the fold to see each one.",
        example: opened},
      {at: `${openCard} > .cardbar .fixslot`, title: "Auto-fix.", text: "On, your session fixes this PR's findings by itself. Off by default.",
        example: mine(opened.say, () => LOCAL_PAGE && noneOpened())},   // on the Mac only
      {at: `${openCard} > .cardbar .revnow`, title: "Review now.", text: "A private review of this PR now. Nothing of it goes to GitHub.",
        example: opened},
      {at: `${mineBand} > .mergedlist .mhead`, title: "Your merged PRs.", text: "Yours merged lately, newest first. × takes one off this page.",
        example: {say: "nothing of yours merged lately.", in: mineBand, draw: () => mergedList.sample({byYou: true}),
          put: el => document.querySelector(mineBand).append(el)}},
    ]},
    {id: "panels", name: "Panels and menus", stops: [
      {at: "#everyMenu .pm-hours", menu: true, title: "Working hours.", text: "In them it checks at your pace. Outside them it checks slower, and reviews wait."},
    ]},
    {id: "settings", name: "Settings", stops: [
      {at: "#gearBtn", title: "Settings.", text: "Repos, rules, reviews and more. Next opens it, and the tour saves nothing."},
      // open at these stops only, at their section; closed again when the tour leaves them
      {settings: "list", phone: true, at: ['#cfgNav [data-sec="general"]', '#cfgNav [data-sec="checking"]'], title: "The sections.", text: "Tap a section to open it. ‹ Settings goes back to the list."},
      {settings: "general", at: ".field:has(#f_me)", title: "General.", text: "Your name, the theme, your GitHub login and how long merged PRs stay."},
      {settings: "checking", at: ".field:has(#f_check_interval)", title: "Checking.", text: "How often it reads GitHub, your working hours and when it notifies you."},
      {settings: "reviews", at: ".field:has(#f_auto_approve)", title: "Reviews.", text: "What a review does by itself, its model, and how much it may use."},
      {settings: "mine", at: ".field:has(#f_auto_merge_method)", title: "My PRs.", text: "How Merge merges your PRs into main. It squashes by default."},
      {settings: "repos", at: "#rulesField", title: "Repos & rules.", text: "The repos you watch, and the rules that decide each PR's review."},
      {settings: "jira", at: ".field:has(#f_reference_repos)", title: "Jira & references.", text: "Where reviews read tickets, and the repos they read for decisions."},
      {settings: "updates", at: ".field:has(#f_auto_update)", title: "Updates.", text: "Whether new releases install by themselves or wait for the Update button."},
      {settings: "claude", at: ".field:has(#f_session_list)", title: "Claude Code.", text: "What a Claude session you open yourself gets from PR Watch."},
      {settings: "phone", at: "#phoneField", title: "Phone.", text: "Your PRs and their buttons on your phone, on the same Wi-Fi."},
      {settings: "advanced", at: ".field:has(#f_state_dir)", title: "Advanced.", text: "The state folder, the watcher's name and the update branch. You rarely need these."},
      {settings: "search", at: "#cfgSearch", title: "Search.", text: "Type to find a setting by its name or its help. Escape clears it."},
      {settings: "save", at: "#cfgActions", title: "Save.", text: "Save shows here after a change. The tour saved nothing."},
      {settings: "foot", at: "#cfgFoot", title: "Tour, setup, Uninstall.", text: "This tour, the guided setup again, and Uninstall, which asks first."},
    ]},
    {id: "panel", name: "Menu-bar panel", stops: []},   // its walk comes in its own item; a chapter with no stop is not offered
  ];
})();
