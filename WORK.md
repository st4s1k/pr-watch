# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item; `../pr-watch-test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, outside the repo (they name this Mac's paths): `~/Workspace/pr-watch-tools/`, each one in its README:
   the build workflow for one queue item (build, one reviewer (Opus), fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

The rebase comment says only what the PR's readers need.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Tests never write a file a running app reads in place: one way to change the clock, flaky.json and the fixtures, held by a guard.** *(S · bug)*
   The maintainer, 2026-10-05: "are the flaky tests actually fixed or do they always spawn new bugs that starve the queue? ... if it is a perpetual loop of spawning bugs, what's the point", then "yes do all three" to: fix the causes by family, not one flaky test at a time. Since 2026-10-03, 28 different tests failed in full runs, most of them passing alone; each one fixed so far stayed fixed, but new ones kept coming, about 3 a day at about 8 M units each. Three of today's fixes had one cause: a test rewrote a file in place (truncate, then write) while the app's loop read it, and a read between the two found it empty or half (471b116: a fixture written without the fake gh's lock; 9673fa8: the clock file read empty). Those commits named the same flaw elsewhere: clock files written in place in test_pages.py (2057, 2086, 2192, 5234), test_server.py (428, 1841, 2695), test_watcher.py (867); fixtures/flaky.json in test_faults.py:121, test_errors.py:494, test_server.py:444, test_watcher.py:241 and 258; and any copy left in test_sessions.py. Now every such write goes through tests/sandbox.py's set_clock(), box.flaky() and change_fixture() (written whole, under the fake gh's lock where it reads them), and a guard test in tests/test_architecture.py fails on any other write of a clock file (PR_WATCH_NOW and the like), flaky.json or a fixture JSON in tests/ (open(..., "w"), write_text, json.dump to them), naming file and line. Every test keeps its assertions. DECISIONS, "A flaky test is a bug", gains: from 2026-10-05 until this item and "The test suite sets up once per class" are both on main, a new flaky test is only named in flaky.log and not queued (the runner's queue-add.py parks it); after that, it is queued as before; with the maintainer's words above. Tests: the guard (fails on a planted in-place write); the moved tests pass alone and in the full run. Also in WORK.md ("Resume here", Usage) and DECISIONS (the queue runner's usage gate): "15 points ahead" becomes "15 % ahead" (the maintainer, 2026-10-05: "6 ahead is unclear in what units, let it say 6% if it is percent").
2. **The test suite sets up once per class, not once per three tests: one install copied, one Chrome with a private window per test.** *(M · polish)* No visible change. The maintainer: "why are the fixes and tests so slow", then "ok" to this, after "how it won't compromise the quality of the product". Seen 2026-10-04: a full run is 1034 tests in about 20 min on a quiet Mac (WORK.md says 2), 36 to 143 min next to a build; the last five full runs failed, mostly "Chrome did not answer in time" at load 50 to 70. Each part of a class (3 tests) runs install.sh in a fresh sandbox and starts a server (test_pages: 44 times), and each page test starts a Chrome of its own (about 140). Now: (1) install.sh runs once per class into a template; each part gets a copy of it (cp -c, an APFS clone) with every path in it moved to its own folder; a guard test fails when any file or link of a copy points outside its own folder; if that cannot be made clean, this step is dropped and the item ships (2) alone. test_install still installs from scratch. (2) tests/browser.py starts one Chrome per part, each test in a browser context of its own (CDP Target.createBrowserContext: its own cookies, storage and cache, as a new Chrome); a test shows that storage set in one context is not seen in the next. The rule stays: a test never relies on what an earlier test changed. Every test keeps its assertions; none is removed or skipped. WORK.md's "about 2 min" becomes the measured time. (3) The budget (DECISIONS "The suite has a budget, held by counts"): tests/run.sh counts a full run's installs, server starts and Chrome starts and prints them; a ratchet in tests/architecture.json lets them only go down (the first numbers are this item's). Tests: the guard and the context test above; the ratchet; the suite's time before and after, at TEST_JOBS=4, in the commit message. Ahead of the move-outs, ahead of its size (the maintainer's "ok"): every later item's tests run on it.
   Moved to the top with the in-place writes item (the maintainer, 2026-10-05, on flaky tests that "spawn new bugs that starve the queue": "yes do all three"): with them both on main, new flaky tests are queued again.
3. **The rebase comment says only what the PR's readers need.** *(S · bug)* The maintainer: "Auto-rebase by
   pr-watch, for the PR's author. is a redundant line, no need for it", then "just a message about the rebase and if
   anything else important as well, but not the apps status and stuff". bin/rebasewords.py comment() keeps: what
   the branch was rebased onto and why ("Rebased on main 1a2b3c4 after #72 merged"), the new head and the old one,
   and in plain words whether the changes themselves moved ("The changes are the same; only the base moved." or
   "The rebase changed the patches in <files>: worth a second look."), and a check only when one ran and failed or
   passed ("`mvn -q verify` passed after the rebase"). Out: the footer line, "No check command set for this repo.",
   tool names in brackets ("git range-diff"). The same for Rebase now. Moved up as a bug (2026-10-05): it posts on GitHub; the maintainer, seeing the footer again: "I thought we discussed not adding this kind of things". Docs and pictures that show the comment follow.
   Tests: the body has no footer, no line about pr-watch's settings, and names the files when the patches changed.
4. **A rebase by pr-watch moves the PRs of yours built on the rebased one, so it never leaves them in conflict.** *(S · bug)*
   The maintainer, on orders #150 red "Conflicts with feature/API-4268": "why is this not rebased yet?", then "yes
   queue it as bug". Seen 2026-10-05: Auto-rebase rebased #149 (feature/API-4268) on main at 12:40 after #151 merged,
   head c49c5d7 -> 472b1ff; #150 (feature/API-4270, base feature/API-4268, one commit of its own, 40cba4d) still sat on
   c49c5d7, so its copies of #149's old commits clashed with the rebased ones. Auto-rebase and Rebase now leave a PR
   whose base is not main alone (bin/rebase.py), so the card had no button and nothing followed; `git rebase --onto
   origin/feature/API-4268 c49c5d7` applied clean. Now: when pr-watch's own rebase (Auto-rebase or Rebase now) pushes
   a PR of yours from old head O to new head N, each open PR of yours whose base is that branch and which contains O is
   rebased in the same turn with `git rebase --onto N O` (its own commits only) and pushed with
   --force-with-lease=<branch>:<the head it read>; then the PRs built on that one, in order. Same rules as Auto-rebase:
   same repo, not a fork, no private review running, its own skips (conflicts, someone else's commits, your unpushed or
   uncommitted work in its checkout, a push meanwhile: red on the card, one warning in Errors); patches unchanged keep
   its private review (carried over); one PR comment ("Rebased on feature/API-4268 472b1ff after #149 was rebased on
   main"). Only while Auto-rebase is on, or as part of the Rebase now you pressed (its question names the PRs that
   follow). A PR already left behind this way (base rebased by pr-watch, the old head on record in rebase/<repo>.json,
   the PR still on it) is moved at the next check. Tests: a rebase of A moves B (stacked on A) onto A's new head and
   pushes once, B's review carried; a conflict in B skips B only, red, A stays pushed; a stack A -> B -> C moves both in
   order; a PR on a base someone else rebased is left alone; the record moves a PR left behind before this change.
5. **Another reviewer's approval is not news, and a pass that finds nothing new still leaves Your turn.** *(S · bug)* Seen
   2026-10-05 on auth #215 (Comments only): the first pass marked head 8580264 clean at 14:12; at 14:17 riley-scott
   approved (no text); the watcher's reason_of() counted it as "new replies or reviews from riley-scott" and started a
   second pass at 14:18; that pass saw the same head and nothing new and ended with `end-pass --no-mark`, so the mark
   stayed at 14:12. The card then sat in Your turn with "riley-scott replied · 12 min" and Review now, waiting on
   nothing; a press would run a third pass that finds nothing again. Now: (1) an approval by someone else with no text
   and no inline comments is not news: no event, no pass, not "replied" on the card (a review with text or comments,
   or a change request, still is). (2) A pass that ran to its end records its mark, also when it found nothing new
   (the mark's time moves; findings unchanged); `--no-mark` stays only for an early stop, and end-pass refuses it
   after a finished pass's steps. Tests (fake gh, injectable clock): a silent approval by another reviewer queues
   nothing and the card stays where it was; a pass at the same head with nothing new moves the mark and the card
   leaves Your turn.
6. **A push the channel's review reads counts as that head's review.** *(S · behaviour)* Left out of "A channel never
   leaves a side waiting on nobody": the item asked that the session answering on a PR's channel record its reading
   of a pushed head as that head's private review (fixed, new and open findings, as a pass's end does), and that the
   queued pass for that head leave the queue ("already read in channel <name>"). Not built: the channel's session
   and a queued private review of the same head would share the PR's self-start and findings files (one deletes the
   other's draft). Needs its own start file per session, and the queue to drop a pass whose head the channel's
   session recorded. Today the session reads the push (gh pr diff) and marks findings; the next private review posts
   its result into the channel.
7. **One reader of GitHub: the page shows what the check read.** *(M · behaviour)* The maintainer: "what is reading
   github and how it differs from check? isn't check reading github pr states?", then "ok" to one reader. Today two
   readers read the same PRs: the watcher's check (every interval, page open or not; it decides: notifications,
   queued reviews, Auto-rebase, conflicts) and the dashboard's own read (every 20 s while a page listens; it draws
   the cards). That doubles the GitHub calls, gives two moments of truth (the page saw a new PR of yours 2.5 min
   before the check; "Review now" showed for a review already on its way) and two words ("check" on the chip,
   "Reading GitHub…" on the grey cover). Now: the check reads everything the cards need (checks' pills, locks,
   threads, behind main, My PRs) once, writes the cards to the state folder whole, and the page draws them the
   moment the check ends (the event stream says so); the dashboard reads GitHub only for what a press needs at once
   (Approve's head, Rebase now's facts). Check now refreshes everything. The cover says "Checking…" / "Checking… slow"
   as the chip does, never "Reading GitHub"; "data from" is the check's time. Manual: the cards are as of the last
   Check now, and the page says so. The dashboard's own path that queues your PR's review on sight goes: the check
   is the one place that decides. DECISIONS: the 20 s read in "Push, not poll" and "Grey cards always say why" follow.
   Tests: with a page open and the watcher stopped, no gh call comes from the dashboard; a check's end redraws the
   cards through the stream; the cover's words come from the check's state.
   Ahead of its size (the maintainer, 2026-10-05, on the grey "Reading GitHub…" cover each time the window comes
   back: "yes move 33 up"): first after the bugs.
8. **The first private review goes through the ticket criterion by criterion, critical first.** *(S · behaviour)* The
   maintainer: "convergence is preferable, but I would hope all the critical issues related to the ticket would be
   caught in the first review run". Today private mode reads the ticket only when its files are already in
   tickets_dir (never fetched) and skips the skill's §8, so the "Ticket vs PR" table (each AC: met / partly / missed /
   out of scope) is never made, and nothing makes the first pass cover every AC before details (a PR of the
   maintainer's: an AC's max-age setting gap came on the 4th pass). Now the first private review of a PR: gets the
   ticket and its parent (the jira-ticket skill's fetch, its exact command on the allowed list; no ticket key in the
   branch or title: says so on the card); writes the AC table into the findings file, each row with where in the
   code and the test it is met, shown on the card folded under the findings ("AC 6 of 7 met · 1 partly"); every AC
   partly or missed is a finding marked critical; then wrong logic or flow, data loss, races, security (critical); a
   log line's format or a metric's name, type and labels that differ from what the ticket asks for (critical: they
   must match character for character); a description that misstates the code, the tests or the merge risk
   (minor). Style, formatting, naming and wording are not findings at all (the pr-review skill's "What to raise",
   2026-10-03: "only logic and flow stuff ... log format matches the ticket requested format, as well as metrics, but
   other namings/wordings, not as critical"); DECISIONS gets that rule. Each finding carries critical or minor; the
   card lists critical first and its word counts them ("2 findings · 1 critical"). Rechecks keep the table up to date for the ACs the change touches. Tests: the first pass's
   prompt asks for the table and severities; a findings file with the table shows it on the card; a missed AC is a
   critical finding.
9. **After the first private review, a pass on your PR is a recheck, as on others' PRs: it converges.** *(S · behaviour)*
   The maintainer: "how come in github it is easy to reach the nothing outstanding stage from the pr
   watch, but for my prs after I fix something it always finds something else to fix". Others' PRs: after the first
   pass, the pr-review skill rechecks (what changed since its last pass, and whether its comments were answered; a
   resolved thread is never raised again). Your PRs: selfreview.PROMPT runs "one pass" of the skill every time, so
   each push gets a fresh full review that finds what the last one did not look at (2026-10-01..03: one PR
   2 → 3 → 2 → 0 → 2 new → 0 → 2 new; another 1 → 0 → 2 new → 2 new → 1 new → 0; a third 1 → 0 → 1 new → 0 → 2 new).
   Now a private review with an earlier review of the PR is a recheck: self-start prints the reviewed head and the
   range since it (git diff and range-diff), the prompt says to check the earlier findings (fixed, still open, or
   no longer true) and the changed lines; a new finding outside the changed lines only for a real defect (wrong
   behaviour, data loss, security), never style or wording; findings marked Not relevant or Done are never raised
   again. The first review of a PR stays a full one. Not too narrow (the maintainer: "I wonder if recheck rule is too
   limiting, hiding issues"): the recheck reads the changed lines and the code they call and that calls them (a fix
   that breaks its neighbour is found); a real defect is raised wherever it is; only style and wording stay limited
   to changed lines. Two ways back to a full review: "Full review" on the card (Review now runs a full pass, its
   findings checked against the ones settled: a Not relevant one stays settled), and by itself when the PR changed
   a lot since its last full review (40 % of its lines or more). The card says "recheck since 3b57126". Tests: a second pass's
   prompt names the range and the recheck rule; a first pass's does not; self-start prints the range.
10. **Review now on every PR card, always: a press runs a full review, on others' PRs and on yours.** *(M · feature)*
    The maintainer: "I want a review button everywhere, so that I could manually trigger a full review, for others'
    and mine PRs, on the PR card". Today Review now shows only when something is new since the last pass and refuses
    otherwise ("Review now follows the rules of an event", DECISIONS). Now every PR card (each repo's tab, All, My PRs,
    and the panel's rows) has Review now whenever no review of it runs or waits (then it shows Queued or Stop as
    today), also on a PR reviewed at its head with nothing new. A press is a full review: the whole PR and the ticket,
    as a first review (with the ticket-first item: the AC table again); automatic passes stay rechecks. On others' PRs
    the full pass keeps the skill's rules for earlier comments (a resolved thread is never raised again, its old
    comments kept honest); on yours, findings already marked Done or Not relevant stay settled. It goes ahead of what
    only came in, as Review now does; the daily limit counts it, and a limit that stops it says so on the card at
    once. DECISIONS: "Review now follows the rules of an event" becomes "Review now is always there and runs a full
    review", with the maintainer's words; the tour and docs follow. Tests: a card reviewed at its head with nothing new
    shows Review now; pressing it queues a pass marked full; the pass's prompt is the full one, not the recheck; My PRs
    and others' cards both.
11. **A queued review starts at once while its queue has a free worker; Go first shows only when every worker is busy.** *(S · behaviour)*
    Seen 2026-10-05: with 4 My PRs workers free, a private review showed "Queued" with Go first until the check ended
    (billing #73: queued 16:35:45, started 16:35:51); on others' PRs the wait was longer (billing #57: seen
    16:13:08, started 16:13:48, while the check read the other repos). Today a pass the check queues starts only at
    the end of the whole cycle (background.py: "a cycle's, or Review now's"). The maintainer: "my prs new review shows
    Go first, while a new worker hasn't picked up the job yet, even though there were free workers", then "what's the
    point of go first if it automatically picked up and there's little time it is visible". Now: queuing a pass (the
    check's event, the dashboard's read of your PR, an edit's short pass, a channel's) starts it at once when its
    queue (PR reviews or My PRs) has a free worker, through the same start step and start.lock as Review now, with the
    same checks just before it starts (switches, working hours, limits, the wait for an author working through your
    comments, a head already reviewed); one that must wait stays queued as today. Go first (card, queue row, panel)
    shows only while every worker of that queue is busy; with a free one the row says "starting". Tests (fake gh,
    injectable clock): with a free worker a queued pass starts before the check's cycle ends; with every worker busy
    it waits and shows Go first; a pass held by the author's wait stays queued without Go first's start.
12. **A finding about the PR description alone never holds the approval.** *(S · behaviour)* Seen 2026-10-05 on
    billing #56: the pass at a99af51 found the code right (both earlier threads fixed and resolved); its one ask was
    the description (it did not mention the new migration V20261005_0000), and it ended with `end-pass --verdict
    request`: a change request on the PR for a description edit. The maintainer: "the reviewer session didn't approve
    cause of the PR description, it's not that critical should be a blocker". Now on others' PRs: a finding whose
    `where` is the description or the title is said in the triage note and the review record, and holds nothing:
    with nothing else outstanding the pass ends with the verdict it gives when nothing is outstanding (approve with
    Approve by itself on, else "ready for approval"), and the note's first line says "one ask on the description".
    end-pass reads the record and refuses `--verdict request` (exit 4, the rule said) when every open finding is about
    the description or the title. Your own PRs: unchanged (nothing is approved there). The pr-review skill's verdict
    section and "What to raise" say it; DECISIONS gets the rule with the maintainer's words. Tests: a record whose
    only open finding is on the description: end-pass refuses request, accepts approve (Approve by itself on) and
    comment (off); the triage note keeps the ask; a code finding next to it still allows request.
13. **A reviewing card shows the review's steps and what it did, live, as the GitHub status does.** *(S · feature)* The
    maintainer: "it's also weird that I don't see the review steps in the UI except some colored pills", then "yep" to
    the mockup (`~/Workspace/pr-watch-tools/specs/cardsteps-accepted.png`, right). Today the card has "Reviewing · 2/6
    Ticket", the six-segment bar and an action count; the steps table and "What the review did" exist only in the
    GitHub status. Now under that line the card lists the six steps, each with its mark (✓ done, a spinner on the
    current one, · waiting, – skipped), its name, what it does in a few words (a skipped one says why, e.g. "no ticket
    named in the branch, title or description") and its state with the action count ("done · 3 actions", "working · 4
    actions"); under them a fold "What the review did · N actions" with the same rows as GitHub's table (step, what,
    why, ×). Built from the pass's own status file and steps.json (as the card's step already is, no GitHub read), for
    others' PRs and for your private reviews alike (they have no status on GitHub). When the review ends the list folds
    to one line, "Reviewed · 4 steps done, 2 skipped", opened by a click. A bar segment for a skipped step is grey. The
    tour's reviewing-card stop names the list. Tests: a running pass's card shows six rows with the current one
    spinning and counts that match steps.json; a private review's card shows them too; the finished card folds to its
    one line; a skipped step shows its reason.
14. **PR cards newest first, in every band, not by repo.** *(S · feature)* The maintainer: "sort pr cards by recency,
    newest on top, not by tab order". Today renderPrs() keeps the server's order (repo by repo, the tabs' order) in
    Reviewing now, Ready for your approval, Author's turn, Quiet and Not reviewed, and sorts Your turn smallest first.
    Now every band, on All and on each repo's tab, lists its cards by their last activity, newest on top: the latest
    of a push, a comment or review, a resolve, a title or description edit, a check that turned red, opening the PR
    (GitHub's updatedAt as the fallback); the card's time shows that moment. My PRs keeps "what needs you first"
    (its colour groups) and orders each group the same way. The review queue keeps its own order (it is what starts
    next, not what changed). Tests: two repos' PRs in one band interleave by last activity; a push moves a card to the
    top of its band; My PRs' groups stay, newest first inside each.
15. **Model and effort per kind of review, in Settings; a trial of Sonnet for your PRs' rechecks.** *(S · feature)* The
    maintainer, worried about usage: "I am worried about using Sonnet 5.5 does it use less tokens? what are the
    risks?", then "yes and I want it configurable in settings" to: Sonnet only where a miss is cheap and visible,
    Opus everywhere else, measured for a week. Today Settings → Reviews has one `auto_review.model` and one
    `auto_review.effort` for every background session. Now one row per kind, each a model (Claude Code's default,
    Opus, Sonnet) and an effort (default, low … max) dropdown, in Settings → Reviews under "Model per review": full
    review of others' PRs, their recheck, your first private review, your private recheck, description-only pass,
    conflict pass, failing-test pass, channel session; `auto_review.models.<kind>` = {model, effort}, the old single
    key still read as the default for every kind. Defaults: Opus everywhere, except your private recheck = Sonnet (the
    trial; one line under the row says so and links the week's numbers). Each session's model shows on its card and
    in the Sessions sheet with its usage; Activity gets a weekly line per kind and model: passes, findings per pass,
    later findings that a recheck missed, and the share of the 5-hour window each used, so the trial can be judged.
    Builds of pr-watch itself are not part of this (they stay Opus). Tests: a recheck of your PR starts with --model
    sonnet and the others with opus by default; changing a row changes the next session's flags; the old single key
    still applies where no row is set.
16. **Sessions and channels: every session PR Watch starts and every open channel, live or ended, and any rogue one.** *(M · feature)* The
    maintainer: "I want to keep track / log of all sessions, to see if there are any rogue ones active and which ones
    have been closed and what was their job and so on". A Sessions sheet (a tab of the Logs sheet when that item
    ships, else beside Activity; the panel gets a count): one row per Claude session PR Watch started (a review pass,
    a private review, a conflict pass, a recheck, a reopened session, a channel's review side), live first. Each row:
    its PR, its job, its head, started, ended and why ("finished: 2 findings", "replaced by a newer review", "channel
    closed", "Stop", "time limit", "died: exit 1"), its state now (running, idle and open for questions until 18:27,
    holding channel billing-73, ended), its actions count and its use of your Claude usage (units from its own
    session file, as usage.py counts them), with Open terminal, End session and Export where they apply. History in
    `<state_dir>/sessions.log`, one line per start and end (the records today are dropped when a window closes), kept
    for 4 weeks. Rogue, checked every check: a tmux window on PR Watch's server or a Claude process started with a
    PR Watch prompt that no record holds, a record whose window is gone, a window older than its time limit plus its
    time open for questions; each is a red row with End it, and one warning in Errors. PR Watch's own tmux server and
    the timer show as such (ps shows the server as "tmux new-session -s pr-watch-billing-72", the name of the first
    window it ever made: not a session). Tests: a start and an end write sessions.log; a window with no record shows
    as rogue and End it closes it; a record without a window shows as ended with "its window is gone".
    A Channels tab beside it (the maintainer: "yeah" to it, after "now about channels, sessions, workers, jobs, are
    all in the UI or queued to be manageable from the UI?": a channel showed only on its own card, and four were open
    that afternoon with no list of them): one row per open channel, its PR, both sides' presence (busy, idle, gone,
    from the channel presence item), the last message and its time, unanswered messages in amber, and Close (as the
    card's). Closed channels of the last 4 weeks below, with why they closed. Moved up from its place by size: it is
    where the maintainer checks nothing runs that should not.
17. **Your own rebase that changes no patch keeps the private review, as Auto-rebase's does.** *(S · behaviour)* Seen
    2026-10-03 17:44: the maintainer's session rebased billing #73 onto #72's new head (03bd572), head 6bc7a0c ->
    b538b40, right after a clean review of 6bc7a0c; the push queued and started a full private review of the same
    patches (and its start ended the review session still open for questions). Today only Auto-rebase's own push
    carries the review over (git range-diff, patches unchanged). Any push to a PR of yours does the same check first:
    patches unchanged -> the review moves to the new head (findings and marks kept, lines moved, "carried over" on
    the card), no pass, one actions.log line; changed patches -> a push as always. The maintainer's ask: "I wish to
    automate what can be automated". Tests: a hand rebase with unchanged patches queues nothing and the card says
    carried over; a rebase that also changes a patch queues a pass.
18. **A PR of yours built on another open PR shows grey "Base moved" when that PR moves, red only on a conflict.** *(S · feature)*
    Asked 2026-10-04: a PR stacked on another open PR, when its base PR moves: red "needs you", or quiet grey "base
    moved"? The maintainer, 2026-10-05: "ok" to grey, red only when the move makes a conflict (rebasing on every push
    of the base PR is churn; the rebase that counts comes when the base merges, and Auto-rebase does that one). Today
    mineState() in index.html makes any behindMain red, "Behind feature/x", rank 1, needs you, opened; also when its
    base is another open PR (behindMain.pr set) and nothing conflicts. Now a PR whose base is another open PR, behind it
    with no conflict: grey, the word "Base moved", folded with the quiet ones (not "needs you"), its line under the card
    muted not red: "Base moved: 1 commit of feature/x (#72) is not in this branch", Copy as prompt kept. Conflicts with
    that base: red "Conflicts" as today. Behind main: red as today. DECISIONS gets the rule with the maintainer's words;
    the My PRs doc and the gallery's states follow. Tests: behind its base PR with no conflict gives grey "Base moved"
    and a folded card; with a conflict red "Conflicts"; behind main still red "Behind main".
19. **My PRs gets its own Auto review switch, next to Auto-rebase.** *(S · feature)* The maintainer: "need an autoreview
    toggle near auto rebase for my prs". A switch "Auto review" next to the My PRs title, beside Auto-rebase, and a row
    "Auto-review my PRs" in the menu-bar panel next to "Auto-rebase my PRs" (`auto_review.mine.on`, on unless off, so
    today's behaviour stays). Off: no private review starts by itself (a new PR, a push, an edit of the title or
    description); the ones queued leave the queue at once, a running one goes on; Review now on a My PRs card still
    runs. The global Automatic review switch still stops all automatic review, yours too. The start step reads it
    just before a private review starts, as it does the repo switches; each flip is a settings.log line. Settings →
    Reviews shows it; DECISIONS: "Your own PRs get a private review" says "with automatic review on and My PRs' Auto
    review on"; the tour and docs (My PRs, the panel) follow. Tests: off, a new own PR and a push queue nothing and
    the queued one leaves; Review now still runs; on again, the next push is reviewed.
20. **Up to 8 workers per review queue; above 4 the question says what each one costs.** *(S · feature)* The
    maintainer: "also why is max workers 4?" (no reason was written down: the builder chose 1 to 4 in the spec on
    2026-10-02 as a cautious cap), then "want that" to: up to 8, and above 4 the raise question also says roughly what
    each extra worker costs. `auto_review.at_once.prs` and `.mine`: 1 to 8 (setup.RULES; the ring's ▲ greys at 8
    with "8 at most"; Settings → Reviews' help says the same). The raise question reads as an action (the maintainer: "question should sound like 'Add an extra worker'"):
    title "Add another PR-review worker?" (or "My PRs worker"), the line "5 reviews would run at the same time, each
    using your Claude usage.", buttons Cancel (focused) and "Add a worker". Look, accepted ("lgtm"): `~/Workspace/pr-watch-tools/specs/
    workers8-accepted.png` (1 and 2). Raising past 4 always asks, also inside the quiet time
    of the usual raise question, and adds one line from the queue's own history: "Each review here used about N % of
    a 5-hour window and M MB on this Mac" (the average of its last 10 passes: usage from their session files as
    usage.py counts them, memory from the session's peak; "not known yet" with fewer than 3). The workers ring keeps
    one arc per worker up to 8. The queue-preempt dialog's "Add a worker" follows the same cap. DECISIONS: "Each review
    queue ... 1 to 4" becomes 1 to 8, with the maintainer's words. Tests: 8 accepted, 9 refused with the rule; a raise
    from 4 to 5 asks even in the quiet time and shows the cost line; the ring draws 8 arcs.
21. **Move-out: the health chip and the interval menu become a component.** *(S · polish)* No visible change. ui/chip/, out of index.html's "header" and "the interval". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (2).
22. **Move-out: Recent becomes a component.** *(S · polish)* No visible change. ui/recent/: the timeline and its pages. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (6).
23. **Move-out: the grey cover becomes a component.** *(S · polish)* No visible change. ui/cover/: why the cards are grey. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (7).
24. **Move-out: toasts and dialogs become components.** *(S · polish)* No visible change. ui/toast/ and ui/dialog/; ask() keeps its name. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (8).
25. **Move-out: the terminal sheet becomes a component.** *(S · polish)* No visible change. ui/terminal/; xterm.js still loads only when a terminal opens. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (9).
26. **Move-out: the Settings sheet's frame becomes a component.** *(S · polish)* No visible change. ui/settings/: the sheet, sidebar, search and Save bar. Parent of the Settings sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (11).
27. **Move-out: Updates and What's new become a component.** *(S · polish)* No visible change. ui/updates/. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (13).
28. **Move-out: the Errors sheet becomes a component.** *(S · polish)* No visible change. ui/errors/, with the Health lines. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (14).
29. **Move-out: the tour becomes a component.** *(S · polish)* No visible change. ui/tour/: TOUR and its walker. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (15).
30. **Move-out: bin/clock.py, the one place that reads the time.** *(S · polish)* No visible change. Out of prwatch.py: now, parse_stamp, clock, the day and span words; the ages in server.py go through it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (17).
31. **Move-out: bin/health.py.** *(S · polish)* No visible change. Out of prwatch.py's and server.py's health sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (20).
32. **Conditional GitHub reads: an unchanged answer is a 304.** *(M · behaviour)* The rest of "Push, not poll" (the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat"): the watcher's and the dashboard's REST reads of GitHub (a PR's reviews, the repo, main's head) send If-None-Match with the ETag of the last answer, through prwatch.gh (the one place that starts gh), kept per address in the state folder; a 304 reuses the kept answer and is not counted against the API limit. GraphQL has no ETag: unchanged. The fake gh learns ETags. Spec: `~/Workspace/pr-watch-tools/specs/pushnotpoll.md` (the ETag bullet).
33. **A rule's "as above" says what it follows and the value it gets.** *(S · polish)* The maintainer, on the rule
    "auth · dotnet · Comments only · conflicts: as above": "what does as above mean". It means the rule leaves that
    setting to the more general level (the repo's rule, else Settings → Reviews), but nothing above it on the screen
    says so or shows the value. Every inheriting choice in a rule (conflicts, approval, and any later one) reads
    "<what>: default (<its value now>)" (the maintainer: "how about default (on)"), e.g. "conflicts: default (on)",
    "approve: default (manual)", recomputed as the other levels change; the hover names where the default comes from
    ("Settings → Reviews → Suggest how to resolve conflicts with main", or "the auth rule"). DECISIONS: "The approval is said in two words" keeps auto
    approve / manual approve, its "as above" becomes this. Tests: a rule with conflicts inherited shows the global
    value; changing the global changes the rule's text; an author rule under a repo rule names the repo rule.
34. **Move-out: dashboard/setup_api.py.** *(S · polish)* No visible change. Out of server.py's "setup wizard". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (24).
35. **Auto-rebase has one switch, not one per repo.** *(S · polish)* The maintainer, after v1.64.0: "no need for
    autorebase per repo", "just my prs autorebase that's it, cause I can rebase only my prs, at least I have the right
    only for that" (it never touched others' PRs; a switch per repo read as if it might). Take out each repo's Auto-rebase switch (Repos next to Auto review, Settings → Repos & rules,
    `repos[].auto_rebase`): the switch next to the My PRs title (and the panel's "Auto-rebase my PRs" row) alone turns
    it on or off for every repo; a `repos[].auto_rebase` an earlier version wrote is ignored and dropped on Save, and
    bin/switches.py keeps only what the other switches still need. Rebase now and Rebase all behind stay. DECISIONS:
    replace "Each repo has its own Auto-rebase switch" with this rule and the maintainer's words; the tour, the docs
    (Repos, Settings → Repos & rules, My PRs) and their pictures follow. Tests: no Auto-rebase switch in Repos or in
    Settings; a config with `repos[].auto_rebase.on: false` is rebased when the global switch is on, and the key is
    gone after a Save.
36. **Move-out: bin/reopen.py.** *(S · polish)* No visible change. Out of background.py: a closed session, opened again. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (27).
37. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
38. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

39. **A failing test check gets a short pass that investigates and suggests a fix.** *(M · feature)* The maintainer: "if
    tests fail, comment with an investigation result and fix suggestion". Like the conflict pass (finding it is code,
    the session is short): when the check finds a required test check red at a PR's head (others' PRs and yours), it
    queues one short session per (head, check), after the full reviews in its queue. The session reads the failing
    job's log (`gh run view <run> --log-failed`, its exact spelling on the allowed list, also for private reviews,
    which today "cannot open the job log"), compares the job's attempts first (red then green on the same commit = a
    flaky test, said as such, the PR innocent; the pr-review skill's rule), then the failing test and the code it
    runs, then main's recent runs of the same workflow (the same failure there = not the PR) and, when the log lacks the
    detail, the job's artifacts (trivy's CVEs are only in its report artifact), and writes, per failing check, one visible line (the check, required or not, the verdict: the PR, flaky or infra, and what to do) with the rest in a fold (<details>, the maintainer: "details in a spoiler plz", then "a space below the spoiler plz ... inside the spoiler": then "I need a space between the spoiler title and content": a <br> right after each fold's summary line, none at its end; "also a red cross before the title": each check's line starts with ❌, as GitHub marks a failed check; then "make the title the spoiler instead of Details and add a space after the red cross": each check is one fold whose summary is its line, <summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — the verdict</summary>, no separate "Details"): what failed (the test, the assertion, the first error line), why (the PR's change, a flaky test,
    or infra: runner, network, a service), and a suggested fix as a small snippet (the author decides). Others' PRs: it goes into
    the triage note, not a comment of its own (the maintainer: "can we include the failing checks in triage, does it
    make sense?", then "yes"): the pass edits the current triage note in place (an edit notifies nobody) and adds or
    updates its "Failing checks" section, one fold per check; a check that turns green leaves the section, and the
    section goes when none is left; with no triage note yet (no review ran, or the author is not reviewed) it posts
    one comment of its own in the same shape, folded into the triage note when the next one is written. Never a
    change request or a lock. Your PRs: on the card under the red check's pill, with Copy as prompt and Send to channel, nothing on
    GitHub. Counted toward the daily limit; Not reviewed authors and repos get nothing; a setting "Investigate failing
    tests", on by default, global and per repo or author in rules. The triage note names it ("test X fails: see the
    comment"). Example to build to, accepted ("lgtm", as posted on accounts #159): `~/Workspace/pr-watch-tools/specs/pr159-test-investigation.md` (accounts #159, 2026-10-04: a
    Kafka test container segfault at launch, infra, re-run; trivy findings from main's poms; about 4 min and 25 calls).
    A failing check that is not required (trivy in audit mode) gets the same reading, said as "does not block the merge".
    Tests: a red required check queues one pass per head; a green rerun deletes the comment; a flaky red
    (attempt 2 green) says flaky and suggests no code change; a private one writes to the card only.
40. **Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.** *(M · feature)* The maintainer: "I want
    to see merged branches in Quiet section, with an expiration period configurable in settings, default 1d, but also
    with a delete button", "and in my prs as well, want to see merged PRs", "not branches", "I see it as violet/purple
    shade like github", then "I want a separate Delete remote branch button in the card title, when it's merged,
    with a confirmation dialog"; Delete removes the card only, nothing on GitHub (asked: "Remove the card"). Today a PR leaves
    the page the moment it merges. Now: a PR the dashboard would have shown as a card (the same repos, authors and
    rules as the open ones) that merged within `merged_keep` (Settings → General, "Merged PRs stay for"; default 1 d;
    a time field with presets and a number in min or h as every other, config.json in seconds; 0: never shown) shows
    folded in Quiet ("Quiet · approved, drafts, merged"), and your own in My PRs as a last group "Merged", folded, after
    the others. Its card: GitHub's merged purple on its edge and in a word "Merged" on its first line, "merged 14:41 by
    <login>", the title opens it on GitHub; no Review now, no queue, no channel. A × on it ("Remove: takes it off this
    page; nothing changes on GitHub") removes it at once; the removed ones are kept in the state folder so a restart
    does not bring them back. The colour is one token per theme in ui/tokens.css (`--merged`; GitHub: #8250df light,
    #a371f7 dark), tuned to the gallery's contrast checks in every theme. The read: one GitHub search per read of the
    page for the watched repos' PRs merged since now − merged_keep, through prwatch.gh; none with merged_keep 0. Merged
    PRs never start a pass and never notify. setup.RULES gets the rule; the tour's Quiet and My PRs stops, the docs
    (PR cards, My PRs, Settings → General) and the gallery's states follow; DECISIONS gets the rule with the
    maintainer's words. Tests (injectable clock, fake gh): a PR merged 2 h ago shows in Quiet with the word Merged; one
    merged 2 d ago does not, and does with merged_keep 3 d; your own merged PR shows in My PRs' Merged group; × removes
    it and it stays gone after a restart, with no gh call that writes; merged_keep 0 reads nothing.
    Delete remote branch: a button on the merged card's title line (both places), red as every destructive button,
    only while the PR's head branch still exists on GitHub and lives in the same repo (not a fork). It asks first, in
    the Shut down dialog's layout: "Delete <branch> on GitHub?", what it does (the remote branch only; your local
    branch and the PR stay), commits on it that were pushed after the merge (named, the button then says so), and any
    open PR whose base it is (GitHub closes those: the button is not offered then, its hover says which PR); Cancel
    has the focus, Delete branch is red. Done: the card says "branch deleted" and the button goes; a branch deleted
    elsewhere shows the same. One prwatch.gh call (the refs API), never retried after it reached GitHub; a refusal
    (no right, protected branch) is one line on the card and one Errors record. Only on the Mac, never from the phone.
    Tests add: the button shows only for a merged PR whose branch exists in the repo; Cancel deletes nothing; Delete
    makes one DELETE call to that ref and the card says "branch deleted"; a branch that is another open PR's base gets
    no button; a fork's branch gets none.
41. **Connect a session: pick from a list the Claude session that joins a PR's channel.** *(M · feature)* The maintainer:
    "I wish you could connect both sessions in pr watch by selecting the other session (human redable) list". The channel
    box on a My PRs card lists the Claude Code sessions open on this Mac (from ~/.claude/sessions, never PR Watch's own or
    headless ones): name, repo and branch, busy or idle, the first line of its latest request; this PR's branch first and
    picked, then the repo's others, other repos folded. Connect tells that session to join by its session id, at its next
    prompt, whatever its branch (the hook says it to no other session); Connect another, Disconnect, the join line by
    hand stays. First step, with the maintainer watching: whether Claude Code's session messaging delivers at once without
    an approval; if so Connect also rings that way ("joins now"). Only on the Mac. Look, accepted ("lgtm, accepted"):
    `~/Workspace/pr-watch-tools/specs/connect-session-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/connect-session.md`.
42. **Buy me a coffee keeps its words while the header has room.** *(S · polish)* The maintainer: "why is buy me a
    coffee button small? doesn't it have enough space?" (a window about 1000 px wide, half the header row empty, the
    button a bare cup). index.html shrinks it to its icon at a fixed width (`@media (max-width: 1239px)`), and also
    whenever the Update button shows or in Manual, whatever room is left. Now it shrinks only when its words would not
    fit on the header's one row (measured: a ResizeObserver on the header, or a container query on the header's own
    width), with the same rule for the Update button's words; the hover keeps the full label. Tests: at 1000 px with
    the update button shown the words show when they fit; at 700 px the icon alone.
43. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

44. **Move-out: the PR cards become a component.** *(M · polish)* No visible change. ui/card/, out of index.html's "cards" (~210 lines), with the lock box and the checks' pills. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (3).
45. **Move-out: the My PRs cards become a component.** *(M · polish)* No visible change. ui/mycard/, out of index.html's "My PRs" (~300 lines). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (4).
46. **Move-out: the review queue becomes a component.** *(M · polish)* No visible change. ui/queue/: the queue, your own order (drag, Move up / down) and the workers ring. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (5).
47. **Moving a PR to the front of a full queue pauses a running review and starts it.** *(M · feature)* The maintainer:
    "moving an item higher in the review queue should pause the currently running worker and start a new worker for
    the higher item, in case when I want to move something from waiting for review into being reviewed quicker".
    Then: "if a job in the queue has no free worker to pick it up, and automatically it started reviewing a less
    important PR, and I have a more urgent PR to review, should I say 'sorry, my app decided that it is not your
    turn'". The rule is the one already settled for the working hours, "what you press runs now", extended to work
    already running: a pass that started by itself yields to one you asked for.
    Today Go first, Review now and a drag only reorder: "the pass that runs is never stopped" (DECISIONS), so a PR
    sent to the front waits for a free worker. Now, when that queue's workers are all busy and you send a PR to the
    front (Go first, Review now, a drag to the top, the panel's row): the press asks how (the maintainer: "we could also
    have a dialog providing options of handling this situation, for example pause or increase worker by 1"): "All 2
    PR-review workers are busy. Start <PR> now?" with three answers: "Pause <the review that started by itself last>
    and start it" (focused; no extra use; when every running review is one you asked for, it names the one you asked
    for first), "Add another worker and start it" ("3 reviews at the same time: more of your usage at once"; it counts as the raise the workers' own question
    asks, with its quiet time), and "Wait at the front" (today's behaviour). A box "Do this every time" keeps the
    choice (`auto_review.when_busy`: ask, pause, add, wait; Settings → Reviews changes it back). The panel asks in its
    rows, as its other questions. Look: `~/Workspace/pr-watch-tools/specs/workers8-accepted.png` (accepted: "lgtm") (3). Pause: the moved PR starts at once in that worker.
    Pause: pr-watch interrupts that session in its window (Esc, as you would; never during its own start-pass or
    end-pass: it waits for them), keeps the window and the session, and puts it first in the queue as "Paused"; when
    a worker frees it goes on in the same session (pr-watch types "continue"), its work kept. Paused time does not
    count toward its time limit. On others' PRs its "reviewing" lock stays on GitHub with "paused: another review went
    first", so nothing merges half-reviewed. A card shows "Paused · goes on next" with Go first and Stop. Only your
    press pauses; an event never does. Pause by hand too (the maintainer: "now that we can do it, I think a button
    somewhere in the queue on the job should be there, for pause"): each running row of the Review queue (and the
    panel's row) has Pause; it frees that worker at once, so the next queued PR starts; the paused row shows "‖ paused
    at 19:12 · goes on next, in its own session" with Resume and Stop. Resume puts it first and, with every worker
    busy, asks as the busy dialog does. A card of a paused PR says the same. Look: `~/Workspace/pr-watch-tools/specs/workers8-accepted.png` col. 4 (accepted: "I like it"). Every row of the Review queue (here and in the panel) puts its mark (place
    number, spinner, pause) in the middle of the row's height, and the pause mark is two bars with a clear gap, a little smaller than the spinner (10 × 12 px); a paused row's state line is in the pause mark's amber, as a running row's is in the spinner's blue; the title stays the PR's blue link on every row ("color of the text to match the pause", then "the title is the same always, for those waiting and those running, should we keep it same for pause?") (the
    maintainer: "I wish the icons were more centered, number, spinner, pause, and pause a bit wider gap between lines",
    then "the pause is still not centered with the spinner, and the number"): one 18 px column, each mark centered in
    it both ways; the inline spinner's margin-right (svg.spin, meant for text) is 0 there. DECISIONS: "A card in line has Go first" and "Review now follows the rules of
    an event" change their "never stopped". Tests: with 1 worker busy, Go first on a queued PR pauses the running one
    (Esc sent, status Paused, lock kept) and starts the moved one; when it ends, the paused one goes on in its own
    session; a press during end-pass waits for it.
48. **Move-out: the menu-bar panel becomes a component.** *(M · polish)* No visible change. ui/panel/: /panel's tiles, rows and questions. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (10).
49. **Move-out: the Settings sections become components.** *(M · polish)* No visible change. ui/settings-<section>/, after the Settings frame: fields from RULES, repos and rules, team presets, phone. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (12).
50. **Move-out: bin/github.py, the one place that starts gh.** *(M · polish)* No visible change. Out of prwatch.py: gh_env, gh_run, gh, gh_text, gh_login, gh_path and what a review of ours is; review-status.py and update.py call it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (16).
51. **Move-out: bin/errors.py.** *(M · polish)* No visible change. Out of prwatch.py: report(), the records, and announcing them. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (18).
52. **Move-out: bin/schedule.py.** *(M · polish)* No visible change. Out of prwatch.py: the watcher's schedule, the old Pause, shut down, the working hours. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (19).
53. **Move-out: dashboard/cards.py.** *(M · polish)* No visible change. Out of server.py's "what each card says" (~640 lines), in two modules. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (21).
54. **Move-out: dashboard/presets.py.** *(M · polish)* No visible change. Out of server.py's two team-preset sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (22).
55. **Move-out: dashboard/settings_api.py.** *(M · polish)* No visible change. Out of server.py: Settings' validate, save and undo, and the interval presets. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (23).
56. **Move-out: bin/queue.py.** *(M · polish)* No visible change. Out of background.py: the queue and Review now (order, Go first, your own order). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (25).
57. **Move-out: bin/session.py and bin/tmux.py.** *(M · polish)* No visible change. Out of background.py: one session, Stop and Close; the tmux calls apart. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (26).

58. **Themes by family with Light · Dark · Auto, and a GitHub theme.** *(M · polish)* The maintainer: "add a github
    theme somewhere in the queue, dark light, and segregate colored themes by dark and light, or maybe have them in
    the picker same row, for the same theme with different modes", picked B, then for Settings "figure out an elegant
    solution ... don't take too much vertical space, don't stack them vertically", then "ok, but its big change and
    low priority". New: GitHub Light and GitHub Dark, in GitHub's own Primer colours (canvas, foreground, accent,
    success, attention, danger), tuned to the contrast checks. The themes become families: Plain (Light, Dark),
    GitHub (Light, Dark), Spring (Light = Spring, Dark = Spring Night), Ocean Breeze (light only), Cosmic and
    Steampunk (dark only); a family with both modes also has Auto (its Light by day, its Dark by night, as macOS);
    Plain · Auto is today's Auto (the default; ui.json keeps "auto" and the old ids as they are). The header's picker:
    one row per family, its swatch, name and hint, and Light · Dark · Auto buttons on the row, only the modes it has
    (look: `~/Workspace/pr-watch-tools/specs/themepick-accepted.png`, B). Settings → General: one row of family tiles
    (a preview split light/dark when it has both, a ring on the chosen one, names wrap, never cut) and under it one
    Mode control for the chosen family, its missing modes greyed with why ("Cosmic is dark only") (look:
    `specs/themesettings-accepted.png`). The menu-bar panel and the phone follow. DECISIONS: "Themes" and "The theme
    picker has two groups" change with these words; the theme preview picture and themes.png gain GitHub. Tests: every
    family and mode in the gallery's contrast check; Auto follows the OS for each family; an old ui.json id still
    loads; no cut tile name at 600 px.

59. **PR Watch takes the dev board's look: quiet controls, three levels of text, light on the cards.** *(L · polish)*
    The maintainer, after the dev board's web mockup: "why does devboard spring night look nicer than the pr-watch
    style?", "it's more than that", then "the light effect as well, shining progress bars and icons". Same features,
    places and words; only the look changes, in every theme: regular weight by default (bold only for a card's title, a
    big number and the primary button); one primary button, calm switches and tabs, colour only for state; text in three
    levels (a new --faint); a card's tags become plain text with a coloured dot (no boxes inside boxes); section names
    small inside their cards; a 1 px edge and a faint top light on every card; progress bars in a gradient with moving
    stripes and a glow while they run; icons as tinted rings (done, waiting, running), a soft pulse on what is live,
    nothing moving with reduce motion; mono tabular numbers and aligned values. Look first: a mockup of the main pages
    in Spring Night and Light, accepted before the build. Reference: `~/Workspace/pr-watch-tools/specs/restyle-devboard-reference.png`;
    today: `specs/restyle-before.png`. Tests: the gallery's contrast in every theme; guards on bold and on boxes inside
    cards; no animation with reduce motion. Spec: `~/Workspace/pr-watch-tools/specs/restyle.md`.

## Later (parked, not in the queue)

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.

## Rules for building

- Build in a worktree on a branch, directly in a session opened here. No build workflow from a service-repo session.
- Items that touch different files may build side by side, each in its own folder `../pr-watch-<item>` on a branch
  named after it. Builders leave WORK.md and CHANGELOG.md alone; the session applies both when it pushes.
- One feature per commit, pushed to `main` as soon as its tests pass; a queue item with several features becomes
  several commits. Each pushed change adds its "### <title>" under "## Unreleased" in CHANGELOG.md. When a few are on `main`,
  cut a release: `bin/release.sh vX.Y.Z` (its notes are that section). Keep each job to
  minutes, not hours.
- The full `tests/run.sh` runs the tests side by side (about 2 min; `TEST_JOBS=1` for one at a time). Each test class
  may be split into parts that each set up again: a test never relies on what an earlier test changed.
- Full `tests/run.sh` once before each push, in `../pr-watch-test`, never in the build folder: commit in
  `../pr-watch-dev`, `git -C ../pr-watch-test checkout --detach <commit>`, run the suite there and keep building
  meanwhile; push that commit when it passes. Between commits run only the files you touched (`tests/run.sh test_x`).
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-dev`: it forces the build to rebase.
- Tests only with the fake gh (`tests/fake-gh`) in temporary HOMEs; nothing may reach real GitHub or the real
  LaunchAgent. Time-based features use the injectable clock, no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir` (otherwise macOS
  asks for a keychain on the user's screen).
- Before calling a feature done, check: can the user do this without leaving the dashboard?
- No personal or company strings in tracked files, except `support.json` and `presets/default-presets.json`.
- Commit messages plain; no tool attribution.
- A running build agent must not be messaged directly (that starts a second copy editing the same files).

## Decisions

In `DECISIONS.md`. Add a new one there the moment the maintainer settles it, with its reason.
