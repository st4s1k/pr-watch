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
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: Start on a ticket, part 6: the card: the question and your answer through the messenger, the steps, the repo, the criteria, Stop and Resume
Next bug: PR Watch lists only live sessions: one stuck exiting is gone, and a repeated name shows its folder.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

1. **Manual's status drops "· last check …" first when the header is short?** *(S · bug)* With a session watching,
   "Manual · press Check now · last check yesterday 14:41" puts the header on two rows at every width (found
   2026-10-09, measured in the test page). Proposed: "· last check …" goes first when room is short, as
   "· again right after" does since "The header stays one row while a check runs"; the status's tooltip then shows it.
   Yes or no? (Its header test is skipped until then.)

2. **The Everyone rule's note goes under the rule sooner, so the rule keeps to one or two lines?** *(S · polish)*
   In Settings in a 760 px window, the Everyone rule squeezes into 3 lines beside its note "Automatic review switch ·
   Settings › Reviews" (found 2026-10-09). Proposed: below about 600 px of room, the note goes under the rule, at the
   right, and the rule takes one line. Pictures: mockups/everyone-note/now-vs-under-502.png (today, proposed);
   under-694.png (a full sheet: no change). Yes or no?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **PR Watch lists only live sessions: one stuck exiting is gone, and a repeated name shows its folder.** *(S · bug)* On 2026-10-10 the cards of trading #195 to #197 said "API-023-trading, API-023-trading and API-023-trading are on this ticket too", and Tell another session… offered the same names twice. The maintainer: "how do I know which session to choose? there are duplicates and old session names, why?" Of those, 3080 (API-023-trading), 20884 (API-4546-trading), 69875 and 76483 (API-026-trading) are Claude processes of closed IntelliJ terminal tabs: ps state "?Es" (exiting), no tty, 0 KB, their parent IntelliJ never reaps them; their sockets refuse a connection; ListAgents and `claude agents` leave them out. bin/health/sessionlist.py counts them live (kill -0 answers and the start matches), and its one-per-id rule misses them since each has its own session id. Expected, the rule agreed with the ticket board (ticket-board-cc, 2026-10-10): live = the pid runs, its start matches the file and its ps state has no E and does not start with Z, read in the one `ps -o pid=,lstart=,stat=` call started() already makes (LC_ALL=C); one row per session id, the one updated last, as today. Where two live sessions share a name, every list and line that names them adds the folder's last part ("API-013 · …"); with the same folder too, when each opened ("opened 02:17"). Tests: an exiting process and a zombie are no session; a name repeated across folders and in one folder.

2. **A long message from your session still reaches the review: tmux no longer refuses it as too long.** When the review's window is closed, PR Watch puts your session's whole message on the tmux new-session command line, and tmux refuses a command that big, so nobody answers. *(S · bug)* Errors record 7dd75f302183 (2026-10-09 22:10:11Z, warning, seen 2 times, my PRs: "trading #196: nobody answers your session's message: tmux: command too long; a new session did not start either: tmux: command too long (trading)", no detail, no link). Both ways in failed the same way: background.reopen() passes `first` (the message) as an argument to `tmux new-session ... claude <first> --resume <session>`, and threadreview.fresh_session() passes the prompt (the message plus FRESH) as an argument to `tmux new-session ... claude <prompt> --session-id ...`. tmux sends the whole command to its server as one message and refuses it over its size limit (about 16 KB), whatever the shell allows. Where: give() in bin/threadreview.py, fresh_session() there, reopen() in bin/background.py; text_of() there builds the message. Fix: never put the message on the tmux command line. Write it to a file in the session's job folder and start claude with a short prompt naming that file (or start claude with no prompt and hand the text in with paneinput's load-buffer paste, as type_into() does for an open window). The same for any other new-session that carries a prompt of unbounded size (background.start() and its siblings: check each). Test: give() with a 40 KB message and no open window starts a session whose tmux command line stays short and whose first message holds the whole text; the reopen path the same.

3. **The review reads the fix your session sent as a diff when no folder holds it, and a folder that is gone says so.** When your session fixes a PR in a copy PR Watch does not know and sends the fix with `reply --diff`, the review's `localreview.py read` looks only in folders, finds nothing, and the review cannot mark the finding fixed locally. *(S · bug)* Errors record e5d220416a32 (2026-10-09 22:17:32Z, warning, seen once, reported by pr-watch-trading-197-reopened: "trading PR 197: localreview.py read could not find the branch session's checkout: it looked only at the main clone (on feature/API-4766, its feature/API-4675 at the reviewed head) and at .dev/trading-193 (not a clone of trading), while API-023-trading says its fix is staged", no detail, link https://github.….com/…-…/…-trading/pull/197). What happened: API-023-trading (the user's session, given API-3937 on #197's card at 22:03) sits in ~/Workspace/…-trading, on another branch. It made the #197 fix in a `git clone --local` in its own scratchpad, staged it, and at 22:17:04 ran `pr-watch-ctl.sh reply trading 197 f1 "Fixed locally …" --diff <scratchpad>/sbk4675-fix.diff`. The review got the text and the diff, but RULES in bin/threadreview.py sends it to `localreview.py read`, which reads only folders() (the thread's told folders, then the repo's own): the main clone, its feature/API-4675 still at the head reviewed, and checkouts/.dev/trading-193, a worktree already removed at 21:56Z yet still in the thread's "folders", reported as "not a clone of trading". So no read, no "fixed locally" mark, and an error. It passed only because the session pushed 703defb at 22:18 and the review checked that push. Where: work() and read() in bin/localreview.py, look() there (the "not a clone" words), folders() and thread "folders" (bin/thread/record.py), the stored reply diff (bin/threadreply.py). Fix: when no folder holds work off the head reviewed, read() takes the newest diff the session sent with a reply on that PR since the review (the patch id from `git patch-id --verbatim` on it, the changed lines from its hunks; the record's "folder" says "the diff sent with the reply"), and says so in its output; the RULES line names that fallback. A told folder that no longer exists is skipped and named "gone", not "not a clone". Tests: a reply with --diff and no folder holding the work reads as local work with the same patch id a push of that change gets in landed(); a told folder deleted from disk shows as gone.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Start on a ticket: PR Watch's own session plans it, asks you on the page, builds a draft PR.** *(L · feature)* Start on a To Do ticket starts PR Watch's own session (one per story, its subtasks in order) in PR Watch's own clone, by a new shipped skill pr-implement (made with create-skill, neutral like pr-fix, a stripped ticket-workflow): it reads the ticket and the reference docs, picks the repo, writes a plan per acceptance criterion, asks you when unsure, waits for Build it, builds with a test per criterion, and opens a draft PR; then My PRs' flow takes over and the same session answers the findings. Questions show on the row in amber and you answer in the ticket's card, also from the phone. The card: the question, the steps, the repo, the criteria, Open terminal, Open in Jira, Stop and Resume. Nobody else may be on the ticket (a branch or PR with the key, your session, a WORK.md; a new claim-ticket command). One Jira write: To Do to In Progress when the build starts. A guard hook refuses merge, pushes to other branches and writes outside its folders, whatever the prompt says.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 2)
   Built in 6 parts: 1 the pr-implement skill, shipped and installed like pr-fix, and the commands it reports with
   (step, ask, its plan.md read); 2 the guard: a hook in its session's settings (and the own fixer's) refuses merge,
   pushes to another branch, a force without the lease, writes outside its folders and Jira writes; 3 the claim:
   nobody else on the ticket (claim-ticket, unclaim-ticket, the row says who); 4 Start, the plan and Build it: one
   session per story in PR Watch's own clone, the one Jira move, the row's states, the Implementing model; 5 a
   story's subtasks in order: Start on another subtask of a story PR Watch's session holds waits ("Waits for
   ABC-11's PR", blockers first, then Jira's rank), and the session takes it once that PR merged; a ticket
   reassigned, Done or out of the sprint stops it before the push; 6 the card: the question and your answer through
   the messenger, the steps, the repo, the criteria, Stop and Resume (part 4 split in two on 2026-10-09: the
   subtasks' order was too much for one build).
   Part 1 built 2026-10-09: the pr-implement skill ships and installs like pr-fix; the session reports with
   `pr-watch-ctl.sh step` and `ask`, kept in the ticket's folder beside its plan.md, read for the row and the card.
   Part 2 built 2026-10-09: the guard (bin/guard/, a PreToolUse hook) holds the own fixer to its limits from its
   launch; part 4 gives it to the implementing session with `guard.limits([worktree, ticket folder], keys=[...])`.
   Part 3 built 2026-10-09: the claim. The row says who is on a ticket (your PR or a teammate's, your session, your
   claim, your WORK.md, a branch on origin); `claim-ticket` and `unclaim-ticket`; a claimed ticket's step says stop.
   Part 4's Start asks `tickets.taken(...)` and refuses when it gives anyone; it reads the one key's branches again
   first, and leaves out its own session's branch and draft PR.
   Part 4 built 2026-10-09: Start, the plan and Build it. Start on a To Do ticket nobody is on starts PR Watch's
   session in a worktree of its clone at main, keyed by the story (bin/ticketstart.py, bin/tickets/start.py); Build
   it tells the session, then moves the ticket to In Progress; the row says each state (Start, Planning, Asks you,
   Plan ready + Build it, Building, Draft PR, Could not start + Start, ended + Resume); "Implementing a ticket" in
   Model per review. Not yet: a second Start on a story PR Watch holds is refused (part 5); the phone hides Build it
   until the card (part 6).
   Part 5 built 2026-10-09: a story's subtasks in order. Start on another subtask while the story's session runs or
   its draft PR is open waits ("Waits for ABC-11's PR"); after each check, once that PR merged or closed, or the
   ticket left you, the next one (blockers first, then Jira's rank) starts in a new session in the same worktree
   (bin/tickets/subtasks.py, order.py, prs.py; the watcher's check through ticketstart.register; the facts moved to
   bin/ticketfacts.py). Before the push, `step <KEY> pr` asks Jira (left.py): reassigned, Done or out of its sprint
   stops it, and the row says "Stopped before the push: …".
   Pinned: right after "My tickets: your Jira tickets, one line each."
2. **Plan, Build and Ready: My tickets' flow runs by itself.** *(M · feature)* At the top of My tickets, a stepper like My PRs' flow: Plan (PR Watch plans by itself each To Do ticket of your active sprints that nobody is on and nothing blocks, inside the working hours), Build (it builds after the plan without your Build it, for tickets up to 3 points), Ready (it marks the draft PR ready once the private review leaves nothing open and the tests ran), then "then My PRs: Review, Fix, Push, Merge". All off by default. Sessions at once 1 to 4, default 1.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 3)
   Pinned: right after "Start on a ticket: PR Watch's own session plans it, asks you on the page, builds a draft PR."
3. **Your instructions: your own rules and skills on top of PR Watch's skill.** *(M · feature)* Settings › Tickets › Your instructions: a plain list of files on your Mac, installed skills and pasted text, for every repo or one repo; they come on top of pr-implement, the repo's own after every repo's, and the guard stays above them all. A gone file stops the start and says so on the row. "Start in my session": a skill picked here (for you, ticket-workflow) gets a row menu item that opens your own Claude session with it on that ticket; you drive it. One module builds the extra prompt, so Fix can take the same list later.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 4)
   Pinned: right after "Plan, Build and Ready: My tickets' flow runs by itself."
4. **The session's name is its own picker: "API-3937 ▾" replaces Tell another session… and Stop telling.** *(S · behaviour)* The maintainer, 2026-10-10: "can we rename the session dropdown for a better fitting name?", then "y" to the name being the dropdown. Today a card's Session line says who is told, then "Open terminal · Stop telling" and a "Tell another session…" select. Expected: the session's name itself is the dropdown (ui/dropdown/'s moves, as today's select): "Auto-fix: started **API-3937 ▾**'s session · fixing f1, f2", "**API-023-trading ▾** is on it". Its menu: "Switch to:" and the sessions in today's order (the ticket's others first, then the repo's, then the rest, the most recent first; the queued live-session rule applies), then "Stop telling" (or "Tell again" once stopped) last. With nobody told: "**a session ▾**" in the same place ("4 findings wait for a session ▾"). Open terminal stays a link beside it. Every place that says "Tell another session…" or "Stop telling" (the cards, the tour, the docs, DECISIONS' "One dev session per ticket" entry) says it the new way; the queued "A stuck finding has no session picker of its own" points at this name ("switch the session above").
   Confirmed: the maintainer, 2026-10-10: "y" to "the session's name is the dropdown".
5. **The pulse page goes; main's CI shows on the Repos list instead.** *(M · behaviour)* The maintainer, 2026-10-09: "drop, seems useless, we have recent on the main page, activity log, and stuff except the main build status". Remove the #pulse page and all that only it uses: dashboard/ui/pulse/ (and pulsevisit.js), the header's pulse link and its "‹ Dashboard", the Mac app's window for it (app/PRWatch.swift), pulse.log and its writer (bin/pulse/: record, moves, logfile, visit, pageview, routes, api, reviews), `POST /api/pulse/visit`, `/api/status?pulse=1`, the stream's "pulse" kind, its tour stop, docs/using/pulse/ and every mention in README.md, docs/ and ARCHITECTURE.md, its tests and the fake-gh parts only they use; `dashboard_bytes` goes down by what left. Keep main's own CI: the read (bin/mainci.py, one read per repo per check with its ETag) and "mainCi" on the repo's cards. Show it on the main page: a repo's row in the Repos list (ui/repos/) gets a red line "main red since 14:02 · <the failing check>", the check's name its link, only while main is red; green or running shows nothing (only what is broken shows). DECISIONS: "The pulse page is the dashboard at #pulse" and "What moved goes to pulse.log" are taken out, with one line saying why in "Main's own CI is one read per repo", which now says where it shows. Tests: the Repos row with main red, green and running; `git grep -i pulse` finds nothing outside DECISIONS.md and CHANGELOG.md.
   Confirmed: the maintainer, 2026-10-09: "why did we create Pulse?", then "drop, seems useless, we have recent on the main page, activity log, and stuff except the main build status".
6. **The card calls the ticket's criteria what the ticket calls them, and says when it has none.** *(M · behaviour)* Today the private review decides what counts as a criterion: it numbers unnumbered ones itself, calls a "Definition of done" "AC", and with none may build some from the description, so the card shows "AC 3 of 3 met" for criteria the ticket never had. Expected (specs/acs-kinds-accepted.png): "AC" and a number only when the ticket has them; another heading shows as the ticket names it ("Definition of done: 2 of 2 met"); unnumbered ones show bullets; each row in the ticket's own words, verdict on the right, file, line and test muted under it; the fold ends "From API-4590 · Acceptance criteria"; no criteria: "API-4673 has no acceptance criteria · checked against the description", nothing made up.
   Confirmed: the maintainer, 2026-10-10: "then maybe those aren't ACs, to not confuse them with ACs from actual ticket", then "yes" to the picture.
   Spec: specs/acs-kinds.md
7. **With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes.** *(L · behaviour)* Today Auto-fix and Auto-push need your Claude session open on the PR; when it is closed or does not answer, nothing happens (a PR's session ended overnight on 2026-10-08 and its comment waited for the morning). Expected: your session first, as today; none there, or no answer in 10 minutes, PR Watch starts its own session in its own checkout of the branch: it fixes, tests, folds into the one commit, force-pushes with a lease, posts the push note and replies. It follows PR Watch's own fix skill (pr-fix: where to look, what to check, how to push; every PR Watch part it touches: the findings, teammates' comments and their threads, failing checks, the title and description, the push note, Jira read only, the reference docs set in Settings › Jira & references, the card and its calls), a stripped-down ticket-workflow with nothing of your folders or local skills. It holds, as a call on the card, while your copy has unpushed work on that branch. Merge stays Auto-merge's.
   Confirmed: the maintainer, 2026-10-09: "do we need a dev session when we have those turned on", then "go with your pick" (DECISIONS: "Auto-push needs no dev session"), then "PR watch should use it's own version of ticket-workflow when fixing stuff … like a stripped down version of ticket-workflow", then "make sure to cover all relevant parts that exist in PR Watch, like jira, github description, comments, etc".
   Spec: specs/own-fixer.md
   Built in 4 parts: 1 the pr-fix skill, shipped and installed like pr-review, and the session Auto-fix starts
   follows it; 2 no answer from your session in 10 min starts PR Watch's own (its card line, a late answer told it is
   taken), and a new teammate's comment starts it too; 3 its fixed command list (the repo's build and test commands,
   git add, commit --amend, push --force-with-lease to that branch only); 4 the hold while your checkout has unpushed
   work on the branch, the pull note to a session that opens there after its push, and its end once the push is seen
   and the replies posted, or once you give the PR back on the card (it is told it no longer has the PR, and its
   claim is refused).
   Part 1 built 2026-10-09: the pr-fix skill ships and installs like pr-review; the session Auto-fix starts follows
   it, and a start without it is a call.
   Part 2 built 2026-10-09: no answer from your session in 10 min, or your session gone, starts PR Watch's own; it
   takes the ticket (its card line says why, a late claim or answer is told it is taken), and a teammate's comment
   alone starts it too.
8. **One dropdown of our own replaces every native select and type-ahead list.** *(L · feature)* On 2026-10-09 a rule's
   author field showed the system's type-ahead list as narrow as the field ("bayv", "Dani", "Nicc"); the maintainer:
   "how about we create a plugin or component whatever for the dropdown ... this way we have more control and don't
   rely on macos", then "makes it a feature, and removes the bug fix". Today: 9 native selects (ui/wordpick/ under every
   word of a rule sentence; index.html's Errors filters and Settings fields; ui/telling, owner, reviewmodels, activity,
   logsheet, teamcomments, findings) and 2 datalists (index.html's ruleAuthors and memberAuthors). Expected: one
   component (ui/dropdown/, Preact with htm, on ui/floatmenu/'s placing, keys and outside press) draws each of them:
   its list as wide as its widest choice (never past the window), opening upward when there is no room below, scrolling
   past about 10 rows; ↑ ↓ Enter Esc, typing narrows the list; Tab reaches it and a screen reader reads it as a
   listbox; look A in every theme. The author and group fields type into their box and pick from the same list under
   it. The word picker keeps its look (the word, a dotted underline); only its menu is ours. Whatever the bug fix "A
   rule's word pickers open their list as wide as the widest name in it." added for the native list goes. No context
   menu (there is none today). The menu-bar panel's native-menu rows stay (DECISIONS: the panel is frozen). Built in
   parts if it is too big for one: 1 the component and Settings → Rules (word pickers, author and group fields); 2 the
   page's other lists; 3 the time fields and the setup page. Gallery states for each; tour stops where a stop showed a native menu; dashboard_bytes raised. Tests: each
   former select and datalist opens the component; the list is as wide as its widest choice; the keys pick; typing
   narrows; no <select> or <datalist> is left in dashboard/ (tests/test_architecture).
   Confirmed: the maintainer, 2026-10-09: "makes it a feature" to "one dropdown of our own replaces all 11 ... the author
   and group fields use the same list ... the menu-bar panel's native menu rows stay". Built in 3 parts: part 2 found
   the time fields (common.js) shared with the setup page, which loads no components yet, so they move together in
   part 3, with the setup page's GitHub host and team lists; then tests/test_architecture allows no select at all.
   Part 1 built 2026-10-09: the component (ui/dropdown/) and Settings → Rules (word pickers, author and group fields).
   Part 2 built 2026-10-09: the page's other lists (the Errors, Logs and Activity filters, Settings' lists and Model
   per review, a finding's and a teammate's comment's mark, the card's moves, Tell another session).
9. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: heading ("🟢 Reviewed 060e7bb · nothing to fix"), the emoji bar, a blank line, the italic time, then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub.
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Spec: specs/lockqa.md
10. **My PRs' opened card says whose move it is, shows where the PR stands, and lists the open items by owner.** *(L · feature)* The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little structure". Today #195's card is about 1,000 px of text: four full findings, each with its own stuck line, a five-line Session part. Expected (specs/mycard-owners-accepted.png): one sentence with the owner's name as its picker and the one action; a stage strip Review → Fix → Push → Merge; one list of open items (findings, teammates' comments, failing checks, conflicts), one row each, grouped by owner with their state; settled items in one named fold; Checks, Merge and Review one line each; a row opens to its full text, thread, status menu and fix; the review writes a short title per finding. Built in 5 parts, one per build, in the spec's order.
    Confirmed: the maintainer, 2026-10-10: "yeah have a combat", then "now looks better" to the redrawn picture.
    Spec: specs/mycard-owners.md
11. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).
    Built in 4 parts, into `bin/myprs/`: 1 the red line, the ticket's criteria, the text pass and Auto-fix; 2 the
    private review's record (selfreview.py, selfcarry.py); 3 its passes (selfstart.py, selfrecheck.py, passfound.py,
    localreview.py); 4 the My PRs card (dashboard/mine.py), through the host's card point. What a part needs of the
    top comes in as an argument, through the host, or moves to core.
    Part 1 built 2026-10-09: behind.py, criteria.py, textpass.py and autofix.py moved in, with the api, README and
    tests.

12. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

13. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
    (2026-10-10; part 1 is `bin/reviews/`, ARCHITECTURE.md "Wave 1 of the move-outs"). First the tmux and claude
    calls go to core, with a stand-in for tests. Then into `bin/reviews/`: background.py's queue, starts, turn,
    reopen, save_sessions and timer, review-status.py's loop, readsnow.py, startsoon.py, sessionend.py and rogue.py.
    With them, the parts the other wave 1 items left for this reason: jobfiles.py and jobwait.py (the running jobs,
    from the updates' item), claudedefaults.py, and prwatch.save_config into `bin/settings/` through a "save done"
    hook point that reviews hooks (from the settings' item). skillsync.py moves with the skill files it shares with
    Install. Same rules as wave 1: no visible change, its own tests on the kit, and the item says how long they take.
    Confirmed: "yes to all" (2026-10-06), the four items wave 1 built; the rest of their text.

14. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

15. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

16. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/index.html: a shell; each feature's components under dashboard/ui/<feature>/, typed with JSDoc that tsc checks in the tests (no build step) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).


## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `~/Workspace/pr-watch-tools/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first).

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
- The full `tests/run.sh` runs the tests side by side (about 13 min at `TEST_JOBS=4`: five tests job runs in a row,
  2026-10-06; `TEST_JOBS=1` for one at a time). Each test class may be split into parts that each set up again (an
  install is copied, one Chrome per part): a test never relies on what an earlier test changed.
- Before each push, only a parse check of the changed scripts; then push and release. The full `tests/run.sh` runs
  on each release tag in `../pr-watch-test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write tests and run none until the suite is fast. Between commits run only the files you touched (`tests/run.sh test_x`).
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
