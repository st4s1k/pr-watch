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

A channel never leaves a side waiting on nobody: leaving and closing are said in it and acknowledged.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **A channel never leaves a side waiting on nobody: leaving and closing are said in it and acknowledged.** *(S · bug)*
   The maintainer: "I opened a session from UI and it exit for some reason, now my billing session is waiting for
   an answer and I'm not sure anyone on the other end listens", "and without an answer as well", then "I think it
   might be an open channel skill problem, when closing a channel a notification should be written into the
   channel, and acknowledge by the listeners". billing #72: the review's session joined channel billing-72 at
   15:50; at 16:10 your push of afeac1b started a new private review, and background.start() kills "an older window
   of this PR, still open for questions" (`if server_of(name): kill(name)`) without asking channel.holds(), so the
   joined session ended without a word (its last message 16:09); the card still said the review had joined; the billing session's 16:23 message
   got no answer. Fix, four parts.
   (1) The open-channel skill: a session that leaves (its user ends it, or says "leave the channel") appends
   `<this> → all: leave` first; "close the channel" appends `<this> → all: close`, as now. Every listener that reads
   a leave or a close appends one line `<this> → <from>: ack` before it stops its watch; the closer waits up to 30 s
   for an ack from each participant, then deletes the file and tells its user who did not ack.
   (2) pr-watch's review side: while a channel is open, a new private review of that PR runs in a window of its own
   and leaves the joined session alone. The maintainer: "seems like it always opens a session to the repo name + pr
   number, even though it's a new finding": today every pass of a PR is tmux `pr-watch-<repo>-<pr>`
   (background.session_name), one name per PR, so a new pass can only start by killing the window before it. A
   window that a channel holds is renamed to `pr-watch-<repo>-<pr>-channel` when it joins (the channel record keeps
   the new name), so the PR's name is free for the next pass and Open terminal on the card reaches either; when it ends, its open findings go into the channel as one review → <side>
   message. The maintainer: "new findings seem to be not sent to the channel": billing #72's review at 17:28
   (after a description edit) found 2 new findings (f1: the AC's SETTLEMENT_STALE_MAX_AGE_HOURS; f2: the Tests line
   names older commits); they show on the card only, and the channel's last message (17:23, "run 402108 green")
   stays unanswered. Every review of a PR with an open channel posts its result there: new, fixed, still open, each
   by id, in the words of Copy as prompt. Seen at 17:51 on billing #73: asked in its terminal, the new pass did post its finding into the channel,
   then said "I couldn't start a watch on the channel file, because this session doesn't allow the Monitor tool.
   Replies from the billing session won't reach me on their own": a pass's allowed list has no channel tools
   (selfreview.channel_tools() is given only to a session that joins). A pass of a PR with an open channel gets them
   and takes the channel over (the record's session and tmux become its own). If the joined session ends anyway (killed, crashed, its window closed), pr-watch appends the leave line
   for it ("review → all: leave · its session ended; Open channel on the card brings it back") and the card says so,
   never "joined".
   (3) It stays open until the work is done. The maintainer: "I just hoped the session and the channel would remain
   open until all fixes are shipped and acknowledged, and updated in UI". The channel and its review session stay
   open while any finding in it is open: each push the other side announces is read by that same session (it reads
   the new head and answers in the channel which findings it fixes), a running CI check it waits on is answered when
   it ends, and the card shows each finding fixed as the channel says so. When every finding is fixed at a pushed
   head and the other side has acknowledged, the review writes `review → all: close` with what was fixed, waits for
   the acks, closes the channel, then its session; the card says "Channel closed: all fixed at <sha>". Close on the
   card, a merged or closed PR, and 24 h with no message still close it at once. The maintainer, with four channels
   open and two of them with nothing left: "seems like the only open channels should be billing 72 and 73 cause
   they have found issues". So a channel lives only while its PR has an open finding: the moment none is left
   (fixed at a pushed head, or marked Done or Not relevant, also by hand in the card's box, also after a new review
   finds nothing) pr-watch closes it the same way (close line, acks, then its session), and the card says why.
   The maintainer: "when I fix stuff or say that it's irrelevant I expect the session to resolve/dismiss/do
   something, otherwise it looks like the issue is unaddressed in the UI". So the review session acts on each answer
   at once with the card's own marks (each finding's Open / Done / Not relevant box, selfreview.mark, given to the
   session as a pr-watch command, e.g. `watch-prs.py self-mark <repo> <pr> <id> done|"not relevant" --why "<one
   line>"`; the card follows within seconds and shows the why under the finding): a fix it can see at a pushed head
   is Done (with the sha); a fix not pushed yet stays Open with "fixed locally, waits for the push"; one the other
   side calls irrelevant or leaves as is is Not relevant with that reason. No new button: the box stays the way to
   do it by hand.
   A push the channel's session reads is that head's review: billing #73 at 17:36, the session read
   33078bb..6bc7a0c and confirmed both findings fixed in the channel, yet the card kept "2 findings" and the push
   still queued a full private review of 6bc7a0c (the same diff read twice, and its start would end the channel's
   session). So the session records it with a pr-watch command (the review at the new head: fixed, new and open
   findings, as a pass's end does), the card follows at once, and the queued pass for that head leaves the queue
   ("already read in channel billing-73"), as a pass for a head already reviewed does.
   A finding the other side closes without a change (orders #149, 17:18: "3 is closed without a change ... IDE
   formatting has priority") counts as done too: the review answers it in the channel, the card shows it "left as
   is: <the reason>" instead of open, and later private reviews of that PR never raise it again (as a resolved
   thread on others' PRs). Seen twice on 2026-10-03: billing-72 (push at 16:10) and orders-149 (description edit at
   17:08:59) each lost the joined session to the next private review.
   (4) No answer: a message to the review side with no answer after 5 min gets one line in the channel, "No answer
   from review since 16:23: <why>", and the card shows it.
   Tests: the skill's close and leave steps write the lines and the ack (text checks on SKILL.md as the other skill
   tests do); a pass on a PR with an open channel keeps the joined session and posts its findings into the channel;
   a joined session that dies gets the leave line and the card shows it; an unanswered message gets the line after
   5 min (injectable clock); a channel whose findings are all fixed and acknowledged closes itself, and its card says so.
2. **Findings reach your Claude session in the repo by themselves: no copying from PR Watch.** *(M · feature)* The
   maintainer: "I wish to automate what can be automated ... I don't want to maintain two windows, intellij and pr
   watch UI". Today a private review's findings reach the session that fixes them only by a press (Open channel, or
   Copy as prompt) and a copied join line. Now: a private review that leaves open findings opens the channel by
   itself (as Open channel does; one per PR, the channel item keeps it alive and closes it when nothing is left);
   pr-watch's one hook in ~/.claude/settings.json (nothing in your repos) also runs on UserPromptSubmit, and a Claude
   session in a clone of that repo, on that PR's branch, gets one line at its start or its next prompt: "<repo> #N:
   K open findings of the private review in channel <name>; join it with /open-channel join <name> <alias>" and the
   skill's rule that such a session joins it (once per channel per session; a session on another branch hears
   nothing). How it finds the session, with no names to set: the hook gets the session's folder, takes its git origin
   (the repo) and its branch (the PR whose head that is), as the PR list hook does today; two sessions on that branch
   both hear it, the first to join is the fixer and the other is told it has joined. Hook off (setup's "Show waiting
   PRs when you start Claude"): the card's join line as today. The maintainer asked "how will PR Watch know to what
   session to connect? will this work on other people's Macs as well?": nothing here may depend on this Mac's setup
   (any Claude Code front-end, a repo folder or none). Open channel on the card stays for a PR whose review found nothing.
   An Auto-fix switch decides what a session that joins does with the findings (the maintainer: "I want an auto-fix
   toggle if it is going to fix review findings automatically"): next to Auto-rebase and Auto review on the My PRs
   title, `auto_fix.on`, off by default. Off: the session joins, lists the findings in its own window and asks you
   before it changes anything. On: it fixes them in your checkout, runs the repo's tests, stages the change (git add),
   says so in the channel, and stops there: no commit, no push (the maintainer: "no no push, just staged"; both stay
   yours, as with any change in your repo). The line the
   hook gives says which ("auto-fix off: ask before changing anything" / "auto-fix on: fix, test, stage; never commit
   or push"). Each switch flip is a settings.log line; DECISIONS gets the rule. Settings → Reviews: "Open a channel
   for findings by itself", on by default. DECISIONS: "Open channel on a My PRs card" gains the automatic way and
   the hook. Tests: a pass with findings opens the channel without a press; the hook's line comes once to a session
   on that branch and never to one on another branch; a clean pass opens none.
   The debate settles there, not by clicks (the maintainer: "in github I can answer in comments why something is
   irrelevant ... here I have to click on Not relevant, but I want to connect My PR sessions to their development
   sessions where the debate can happen and settle, so that I won't have to do it manually every time, only if I see
   it fit"). When the development session says a finding is irrelevant or won't be done, with a reason, the review
   either agrees (Not relevant, the reason under the finding) or answers once with its case; if the development
   session still says no, the author's word wins, as resolving a thread does on others' PRs: Not relevant, "author's
   call: <reason>", never raised again at later heads. A finding the development session says it fixed is Done once
   the review sees the fix (at a pushed head, or staged with Auto-fix: "fixed, not pushed"). The card's box stays for
   when you want to settle one yourself; a mark you set by hand is final and the channel is told. It goes right after
   the channel fix, ahead of its size (a foundation for how My PRs is used: the maintainer's ask to stop doing it by
   hand every time).
3. **A PR on another PR's branch never says "Behind main".** *(S · bug)* The maintainer, on billing #73 (base
   feature/API-3894, the branch of #72): "I didn't press anything": the card turned red with "Behind main" in its
   first line, while its own red line said "Behind feature/API-3894" (#72 got 03bd572; #73 is 1 behind it). The
   first line's word is fixed text in mineState() ("Behind main"); it takes the base's name as the red line does
   ("Behind feature/API-3894", cut to fit), and the summary line counts it the same way. The red line's "the checks
   do not run on feature/API-3894 as it is now" says plainly what it means: "1 commit of feature/API-3894 (#72) is
   not in this branch". Tests: a PR whose base is another branch shows that branch in the first line and the red line,
   never "main".
4. **An update that waits for jobs says the jobs running now, and installs the moment they end.** *(S · bug)* The
   maintainer, after closing both channels: "closed channels, still get this message": the Update dialog still said
   "installs by itself when the channel of orders #149, the channel of billing #74 end". update.json autoWait was
   written at 19:26:25 with those two jobs; the channels were closed on their cards at 19:26:37 and 19:26:40; the
   dialog and the Update button's hover show autoWait as written until the next look (up to 5 min later). Now: the
   dialog and the hover ask jobfiles for the jobs running at that moment (never the kept list); a job's end (a pass,
   a channel closed, a session ended) triggers the waiting update's next try at once, not at the next look; with no
   job left the dialog says "nothing runs now: installing" and does. Tests: autoWait with a channel that has closed
   since shows no channel and installs; closing the last channel starts the install without waiting for a look.
5. **A review session with nothing left to answer ends by itself.** *(S · behaviour)* The maintainer: "I wish to
   automate what can be automated ... I don't want to maintain two windows, intellij and pr watch UI, making sure I
   don't forget to close a session or whatever". Today a finished review's window stays open for questions 30 min
   (stay_open_minutes), and a clean card hides it behind a fold with End session. Now: a review whose card is clean
   (nothing open) and that holds no channel ends its session when it finishes; one with open findings stays the 30
   min as now, and ends at once when the last finding is fixed or marked; a channel's session ends with its channel
   (the channel item). An ended window says so on the card in one muted line ("session ended: nothing to answer"),
   with Reopen terminal as today. actions.log names each end and why. Tests: a clean pass ends its session at once;
   marking the last finding ends it; a session a channel holds stays.
6. **An edit of only the title or description gets a short pass on the description, not a full review.** *(S · behaviour)*
   Seen 2026-10-03: 8 full private reviews in one afternoon came from description edits alone, the head
   unchanged (billing #72 four times, #73 three, orders #149 once; #73 at 17:55 and again at 18:00). The code had
   been read at that head already. An edit with the same head starts a short pass (as the conflict pass is short):
   it reads the new title and description against the review it already has (the code findings stay as they are),
   checks the claims the text makes (tests named, commits named, ACs), marks the description findings fixed or still
   open, and may add new description findings only; it counts toward the daily limit as one event. A push still
   gets the full review. The maintainer's ask: "I wish to automate what can be automated" and the long-standing "be
   more conservative on the token usage". Tests: a description edit at the same head queues a short pass whose
   prompt names only the description; a push queues the full one.
7. **Your own rebase that changes no patch keeps the private review, as Auto-rebase's does.** *(S · behaviour)* Seen
   2026-10-03 17:44: the maintainer's session rebased billing #73 onto #72's new head (03bd572), head 6bc7a0c ->
   b538b40, right after a clean review of 6bc7a0c; the push queued and started a full private review of the same
   patches (and its start ended the review session still open for questions). Today only Auto-rebase's own push
   carries the review over (git range-diff, patches unchanged). Any push to a PR of yours does the same check first:
   patches unchanged -> the review moves to the new head (findings and marks kept, lines moved, "carried over" on
   the card), no pass, one actions.log line; changed patches -> a push as always. The maintainer's ask: "I wish to
   automate what can be automated". Tests: a hand rebase with unchanged patches queues nothing and the card says
   carried over; a rebase that also changes a patch queues a pass.
8. **My PRs gets its own Auto review switch, next to Auto-rebase.** *(S · feature)* The maintainer: "need an autoreview
   toggle near auto rebase for my prs". A switch "Auto review" next to the My PRs title, beside Auto-rebase, and a row
   "Auto-review my PRs" in the menu-bar panel next to "Auto-rebase my PRs" (`auto_review.mine.on`, on unless off, so
   today's behaviour stays). Off: no private review starts by itself (a new PR, a push, an edit of the title or
   description); the ones queued leave the queue at once, a running one goes on; Review now on a My PRs card still
   runs. The global Automatic review switch still stops all automatic review, yours too. The start step reads it
   just before a private review starts, as it does the repo switches; each flip is a settings.log line. Settings →
   Reviews shows it; DECISIONS: "Your own PRs get a private review" says "with automatic review on and My PRs' Auto
   review on"; the tour and docs (My PRs, the panel) follow. Tests: off, a new own PR and a push queue nothing and
   the queued one leaves; Review now still runs; on again, the next push is reviewed.
9. **Up to 8 workers per review queue; above 4 the question says what each one costs.** *(S · feature)* The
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
10. **Move-out: the health chip and the interval menu become a component.** *(S · polish)* No visible change. ui/chip/, out of index.html's "header" and "the interval". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (2).
11. **Move-out: Recent becomes a component.** *(S · polish)* No visible change. ui/recent/: the timeline and its pages. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (6).
12. **Move-out: the grey cover becomes a component.** *(S · polish)* No visible change. ui/cover/: why the cards are grey. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (7).
13. **Move-out: toasts and dialogs become components.** *(S · polish)* No visible change. ui/toast/ and ui/dialog/; ask() keeps its name. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (8).
14. **Move-out: the terminal sheet becomes a component.** *(S · polish)* No visible change. ui/terminal/; xterm.js still loads only when a terminal opens. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (9).
15. **Move-out: the Settings sheet's frame becomes a component.** *(S · polish)* No visible change. ui/settings/: the sheet, sidebar, search and Save bar. Parent of the Settings sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (11).
16. **Move-out: Updates and What's new become a component.** *(S · polish)* No visible change. ui/updates/. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (13).
17. **Move-out: the Errors sheet becomes a component.** *(S · polish)* No visible change. ui/errors/, with the Health lines. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (14).
18. **Move-out: the tour becomes a component.** *(S · polish)* No visible change. ui/tour/: TOUR and its walker. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (15).
19. **Move-out: bin/clock.py, the one place that reads the time.** *(S · polish)* No visible change. Out of prwatch.py: now, parse_stamp, clock, the day and span words; the ages in server.py go through it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (17).
20. **Move-out: bin/health.py.** *(S · polish)* No visible change. Out of prwatch.py's and server.py's health sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (20).
21. **Conditional GitHub reads: an unchanged answer is a 304.** *(M · behaviour)* The rest of "Push, not poll" (the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat"): the watcher's and the dashboard's REST reads of GitHub (a PR's reviews, the repo, main's head) send If-None-Match with the ETag of the last answer, through prwatch.gh (the one place that starts gh), kept per address in the state folder; a 304 reuses the kept answer and is not counted against the API limit. GraphQL has no ETag: unchanged. The fake gh learns ETags. Spec: `~/Workspace/pr-watch-tools/specs/pushnotpoll.md` (the ETag bullet).
22. **Move-out: dashboard/setup_api.py.** *(S · polish)* No visible change. Out of server.py's "setup wizard". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (24).
23. **The rebase comment says only what the PR's readers need.** *(S · polish)* The maintainer: "Auto-rebase by
    pr-watch, for the PR's author. is a redundant line, no need for it", then "just a message about the rebase and if
    anything else important as well, but not the apps status and stuff". bin/rebasewords.py comment() keeps: what
    the branch was rebased onto and why ("Rebased on main 1a2b3c4 after #72 merged"), the new head and the old one,
    and in plain words whether the changes themselves moved ("The changes are the same; only the base moved." or
    "The rebase changed the patches in <files>: worth a second look."), and a check only when one ran and failed or
    passed ("`mvn -q verify` passed after the rebase"). Out: the footer line, "No check command set for this repo.",
    tool names in brackets ("git range-diff"). The same for Rebase now. Docs and pictures that show the comment follow.
    Tests: the body has no footer, no line about pr-watch's settings, and names the files when the patches changed.
24. **Auto-rebase has one switch, not one per repo.** *(S · polish)* The maintainer, after v1.64.0: "no need for
    autorebase per repo", "just my prs autorebase that's it, cause I can rebase only my prs, at least I have the right
    only for that" (it never touched others' PRs; a switch per repo read as if it might). Take out each repo's Auto-rebase switch (Repos next to Auto review, Settings → Repos & rules,
    `repos[].auto_rebase`): the switch next to the My PRs title (and the panel's "Auto-rebase my PRs" row) alone turns
    it on or off for every repo; a `repos[].auto_rebase` an earlier version wrote is ignored and dropped on Save, and
    bin/switches.py keeps only what the other switches still need. Rebase now and Rebase all behind stay. DECISIONS:
    replace "Each repo has its own Auto-rebase switch" with this rule and the maintainer's words; the tour, the docs
    (Repos, Settings → Repos & rules, My PRs) and their pictures follow. Tests: no Auto-rebase switch in Repos or in
    Settings; a config with `repos[].auto_rebase.on: false` is rebased when the global switch is on, and the key is
    gone after a Save.
25. **Move-out: bin/reopen.py.** *(S · polish)* No visible change. Out of background.py: a closed session, opened again. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (27).
26. **One reader of GitHub: the page shows what the check read.** *(M · behaviour)* The maintainer: "what is reading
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
27. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
28. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

29. **Sessions: every session PR Watch starts, live or ended, what it was for, and any rogue one.** *(M · feature)* The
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
30. **Buy me a coffee keeps its words while the header has room.** *(S · polish)* The maintainer: "why is buy me a
    coffee button small? doesn't it have enough space?" (a window about 1000 px wide, half the header row empty, the
    button a bare cup). index.html shrinks it to its icon at a fixed width (`@media (max-width: 1239px)`), and also
    whenever the Update button shows or in Manual, whatever room is left. Now it shrinks only when its words would not
    fit on the header's one row (measured: a ResizeObserver on the header, or a container query on the header's own
    width), with the same rule for the Update button's words; the hover keeps the full label. Tests: at 1000 px with
    the update button shown the words show when they fit; at 700 px the icon alone.
31. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

32. **Move-out: the PR cards become a component.** *(M · polish)* No visible change. ui/card/, out of index.html's "cards" (~210 lines), with the lock box and the checks' pills. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (3).
33. **Move-out: the My PRs cards become a component.** *(M · polish)* No visible change. ui/mycard/, out of index.html's "My PRs" (~300 lines). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (4).
34. **Move-out: the review queue becomes a component.** *(M · polish)* No visible change. ui/queue/: the queue, your own order (drag, Move up / down) and the workers ring. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (5).
35. **Moving a PR to the front of a full queue pauses a running review and starts it.** *(M · feature)* The maintainer:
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
36. **Move-out: the menu-bar panel becomes a component.** *(M · polish)* No visible change. ui/panel/: /panel's tiles, rows and questions. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (10).
37. **Move-out: the Settings sections become components.** *(M · polish)* No visible change. ui/settings-<section>/, after the Settings frame: fields from RULES, repos and rules, team presets, phone. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (12).
38. **Move-out: bin/github.py, the one place that starts gh.** *(M · polish)* No visible change. Out of prwatch.py: gh_env, gh_run, gh, gh_text, gh_login, gh_path and what a review of ours is; review-status.py and update.py call it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (16).
39. **Move-out: bin/errors.py.** *(M · polish)* No visible change. Out of prwatch.py: report(), the records, and announcing them. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (18).
40. **Move-out: bin/schedule.py.** *(M · polish)* No visible change. Out of prwatch.py: the watcher's schedule, the old Pause, shut down, the working hours. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (19).
41. **Move-out: dashboard/cards.py.** *(M · polish)* No visible change. Out of server.py's "what each card says" (~640 lines), in two modules. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (21).
42. **Move-out: dashboard/presets.py.** *(M · polish)* No visible change. Out of server.py's two team-preset sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (22).
43. **Move-out: dashboard/settings_api.py.** *(M · polish)* No visible change. Out of server.py: Settings' validate, save and undo, and the interval presets. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (23).
44. **Move-out: bin/queue.py.** *(M · polish)* No visible change. Out of background.py: the queue and Review now (order, Go first, your own order). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (25).
45. **Move-out: bin/session.py and bin/tmux.py.** *(M · polish)* No visible change. Out of background.py: one session, Stop and Close; the tmux calls apart. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (26).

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
