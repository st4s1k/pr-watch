# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`claude` in the clone), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-work/dev` on a branch named after the item; `../pr-watch-work/test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, in `dev/` (the maintainer, 2026-10-13: "I want to be able to continue development from any github host
   or machine, so pr-watch-tools has to become part of the repo"), each one in `dev/README.md`: the queue runner
   (`dev/run-queue.sh`), the dev board, the build workflow for one queue item (build, one reviewer (Opus), fix),
   `ship.py` (an item's docs at push time), `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour
   window and of the week), `specs/` (the written-up specs of queued items) and Claude's memory notes (`dev/memory/`).
   On another Mac: clone, `./install.sh`, `dev/setup.sh`. The app never ships `dev/`.
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: Settings › Tickets › Jira moves: you map each point of a ticket's work to a Jira status, moved by itself or asked first.
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **A My PRs card's criteria fold hides the out-of-scope ones under a fold of their own.** *(S · behaviour)* The maintainer, 2026-10-19, on API-4664's criteria (three long rows marked out of scope): "can we hide the out of scope items somehow maybe a spoiler, no need to occupy space on screen by default". The list shows met, partly and missed rows as now; the out-of-scope rows move to its end under one closed blue fold, "3 out of scope", that opens them in place. The summary line is unchanged ("AC 4 of 7 met · 3 out of scope"); with every row out of scope the fold is still closed. Code: dashboard/ui/criteria/criteria.js html(); a gallery state "some out of scope". Docs: the My PRs page's Review part, its picture retaken. TOUR: the criteria stop's line names the fold. Test first: a review with 2 met and 3 out of scope draws 2 rows and a closed fold of 3.
   Confirmed: "yes queue it" (the maintainer, 2026-10-19, on the three lines: rows met/partly/missed, a closed blue fold "3 out of scope" at the end, the summary unchanged).
2. **Settings › Tickets › Jira moves: you map each point of a ticket's work to a Jira status, moved by itself or asked first.** *(L · behaviour)* The maintainer, 2026-10-15, on which statuses PR Watch should move a ticket to: "it should be either configurable, do we have defined app states? can we map them to jira states in settings?", "some stuff in ticket workflow is relevant only for direct terminal work without PR watch, like asking to wait, app wins if auto", then "queue it" to the mockup. What you'll see (mockup: dev/mockups/jira-moves/jira-moves.png): under Your instructions, "Jira moves", four rows, each a status list and a How list (By itself, Ask me), both the app's own dropdown (ui/dropdown/: its box with the chevron, its flat list, the picked one green; never the system's select; the maintainer: "dropdown could look nicer btw more modern"): Work starts (the subtask, and its story while Open) → In Progress, by itself; Its PR opens → Pending, by itself; Its PR merges → Closed, by itself; A story's last subtask merges → Ready to Test, Ask me. Each status list holds "— (no move)" and the project's own statuses, read from Jira (`/rest/api/3/project/<key>/statuses`), with "Statuses read from Jira, project api, at 20:48 · Read again" under the rows. On a phone the two lists sit under each row's name. Ask me puts a question on the ticket's row in My tickets: "Its last subtask merged. Move API-4664 to Ready to Test in Jira?" with Move and Not now. A status Jira cannot reach from where the ticket is: the row says why, and nothing moves. PR Watch's code makes every move, one transition at a time (the guard keeps Jira writes out of the sessions); a move that fails says so on the row and in Errors and is tried again at the next check, never saved as done. The defaults are only for a new install; a team with no Pending picks its own. Where: bin/tickets/move.py (today's one move to In Progress becomes the first row), bin/tickets/flow.py and the watcher's ticket step for the other three points, dashboard/ui/ticketsettings/ (a part of its own, as ui/instructions/ is), the ask on My tickets' row (dashboard/ui/mytickets/, ui/ticketcard/), config.json `tickets.jira_moves`, Settings' search, the tour's Settings stop, docs/using/ for My tickets and Settings. Item "After its PR merges, PR Watch's session on the ticket finishes the delivery" (queued) keeps the words (the session writes the PR's description, the QA note and the close comment; PR Watch posts them); its Jira moves become these rows. DECISIONS.md: a rule of its own with the maintainer's words. Spec: dev/specs/ticket-states.md (its Jira column follows these rows). Test: with "Its PR opens → Pending, By itself", a ticket whose PR opens moves to Pending through Jira's transitions; with Ask me, it asks and moves on Move only; "—" moves nothing; an unreachable status moves nothing and says why; a failed move stays to do and is tried again.
   Confirmed: the maintainer, 2026-10-15: "queue it" (to the mockup dev/mockups/jira-moves).
3. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: the line of words and the stepper that "The lock on GitHub opens with one line of words and a stepper of the six steps" makes (built before this; where specs/lockqa.md says the heading, the emoji bar and the italic time, those stand), then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub: the "What the review did" fold and its per-step tables go. The whole lock as it should look: … #97, review 48146 (hand-written from that review's record; mockups/lockstepper/review-48146-new.md).
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Then, 2026-10-12, on that lock on #97: "leave the mockup there".
   Spec: specs/lockqa.md
4. **Settings has a Usage tab: your plan's numbers, PR Watch's own share by kind, and how much of each 5-hour window and of the week PR Watch may use.** *(L · feature)* The maintainer, 2026-10-13: "I want a usage tab, with gate and stuff, useful, to control own usage, especially on lower subscriptions … I want my fellow users to be able to control how much they want to spend on PR Watch of their usage". The spec, settled with the maintainer (a critic and a rival designer first): dev/specs/usage-tab.md (draft 3 and its last two sections win over the earlier drafts); the mockup: dev/mockups/usage-tab/usage-tab.png (A the read on, B a new install, C a held card). Built in two parts.
   Part 1, the read and what it shows: a Usage tab after Reviews. "Read my plan's usage from Anthropic": off on a new install; PR Watch asks you itself (setup's step and the tab: one plain question, what it reads, that it never stores or sends the login) before the first read; then the numbers /usage shows, read with Claude Code's login on this Mac (the keychain entry "Claude Code-credentials", https://api.anthropic.com/api/oauth/usage, the address Claude Code itself calls; not published), kept 5 min, the token never written, never refreshed; a failed read (401, 429, a changed answer) counts the last reading plus PR Watch's units since for up to 1 h, then "Can't read your plan since 14:20: <why>" and one line in Errors. The tab: "Your whole week: 37 % used · resets Mon 07:59 · 5 h window 52 % · read 01:20"; PR Watch's part in % of the week and of the window ("about … on this Mac"), counted per reply since the plan's reset (Auto-fix and ticket sessions included), the units per % learned from readings of 10 % or more; one row per kind (passes, model, share); "Spend less: Sonnet costs about 0.6 of Opus · Model per review ›". With the read off: PR Watch's passes and units only.
   Part 2, the limits: the grid "PR Watch may use" (5-hour window, week: No limit, 5, 10, 20, 30, 50 %) and "Stop PR Watch when I'm at" (5-hour window, week: Off, 70, 80, 90 %), greyed until the read is on; turning the read on picks week 20 %, window No limit, both stops 90 %. The week's share is spread over the week with one day's head start (a line from 1/7 of it at the week's start to all of it at the reset); the window's is a plain cap; the stops count everything (your sessions, the web, the phone) and hold even in the week's last 12 h, the shares do not hold there. A pass of any kind (reviews, private reviews, Auto-fix, ticket sessions, conflict and failing-check passes, answering your session) starts only if it fits under each limit that applies: its use so far plus what the running passes are still expected to cost plus one average pass of its kind (its last week's average), or with a resume line, as the dev board's gate since 2026-10-14 (dev/specs/board-ghostty.md; code to follow: dev/devboard/hooks/gate.ts, zigzag.ts, weekmarks.ts, dayview.ts, components/DayChart.tsx; pictures dev/specs/usage-lines-accepted.png, usage-resume-accepted.png, usage-zigzag-accepted.png): its own row under the budget, "resume 18 % · gap [on]  1 % ▲▼", the box the gap under the budget line (moving the budget moves both, the gap kept), its switch picking the mode (the maintainer: "disable that fit check when resume is on"): on, passes stop at the budget line and go on only once PR Watch's use is under the resume line, no pass cost counted; off, the room check alone (one average pass of its kind must fit under the budget line). The default gap is what the budget line climbs in about 8 h (1 point of the week on a 20 % budget; the dev board's 5 points are about 8 h of its own line). The tab's chart: Week and Day picks; the days from this Mac's midnight; the budget line and the resume line; PR Watch's use every 15 minutes; a zig-zag from now at PR Watch's usual pace (the median of its 15-minute steps with use), climbing to the budget line and waiting there for the resume line, and a red line with its time where it reaches the whole budget ("runs out · at its usual pace, 0.3 % an hour: passes run about 3 h, then wait about 8 h"); a thin grey dashed line from now across to the budget line where it catches up if PR Watch uses nothing more; each time on top of its line, the later one a row up when they would touch. The Day pick names the next turn ("At its usual pace: passes pause about 05:00, wait about 8 h, go on about Wed 13:20", rings where they pause and go on, those times in the hour row) and, with the resume line off, the next pass's room ("next pass fits · about 0.2 % · 12 min · under the budget line", "budget" in amber). Review now and Build it wait too; a held card says which limit holds it and when it goes on ("Waits: week budget · Tue 23:30", "Waits: 5 h window · 03:10") and offers Copy as prompt and Open in my session, so you can carry on in your own session, which is never held. A running pass finishes. The head of the tab: "PR Watch: week 6 % of its 20 % · ahead (by now 4 %) · window 8 % of its 30 %", when it goes on, and a chart of PR Watch's week against its line. At most one notification a day. DECISIONS: a new entry (the read asked first, the grid, the room rule, Review now waits, the maintainer's words), and "Automatic review has no default limits" says the limits start only with the read; "What you press runs now" says Review now and Build it wait for these limits; Activity's "PR Watch cannot read the plan's window" wording goes. Docs: docs/configuration (the Usage tab), the tour's Settings stop. Tests: the read's consent before any keychain call, a failed read's hour and its Errors line; PR Watch's share since the reset; each limit holds the kinds it should, a pass that fits starts, three that do not wait with their times, the stops hold in the last 12 h and the shares do not; Review now waits with Copy as prompt; at 390 px the grid is two rows of two. Needs first: the bug "test_pages.Pages.test_settings_are_in_sections_with_a_sidebar fails on v1.168.0." (the same Settings sections).
   Confirmed: the maintainer, 2026-10-13: "ask the user" (the read), "yes, a user might want to continue the work manually in their own session" (Review now waits), "how about configuring % of the session and % of the week separately?" then "yes" (the grid), "yes" to room for the next pass instead of a fixed band.

5. **My tickets has "Questions for others": each question a session needs someone else to decide, ready to copy for Slack or Jira, with a box for their answer.** *(L · feature)* The maintainer, 2026-10-13: "there may be discrepancies found, inconsistencies, or missed stuff, clarifications for implementation, those allow the flow to stop and need a place to easily view them and copy them for people who make the architectural or design decisions to decide"; then the answer box must take "a jira or slack thread of comments"; then "check ticketworkflow how handles this type of stuff", "can it be more human looking, better formatting? choices on each own line?", "so how do we achieve that kind of writing?". Mockup: dev/mockups/decisions-needed/decisions-needed.png; the copied texts as agreed in this session (below). Expected: (1) The session asks a question for others in parts, never prose: `pr-watch-ctl.sh question <KEY> --for "<role>" --blocks "<what it stops, or none>" --file <json>` with title, why it waits, case (a real example with numbers), each rule with its link pinned to the commit read, today (what the code does), the choices one by one, its pick and why, what it already checked. Each part passes writing-std's check (sentences of 25 words at most, plain words) or comes back with why. It searches first (notes, related tickets' Jira comments) and asks only what is still open. pr-implement and pr-fix get the voided-bet question as their worked example. (2) Only a question that blocks stops its ticket, and only the criterion it blocks; one that does not block is built as the ticket says (the rule of "PR Watch's sessions settle what rules can answer and ask only what blocks") and shows grey "Built as the ticket says". (3) My tickets, at its top: "Questions for others" with count; a row per question: key, kind (Blocks the build, Built as the ticket says), the question, who decides, age; opened: the parts, Copy for Slack and Copy for Jira (rich text with bold and named links, plain text beside it), then their answer: the answer box of the bug "Your answer on a ticket's card leaves the box" (it grows to about 12 lines, Return adds a line, ⌘Return sends, 20000 characters, a pasted thread taken as it is); and "Link to where it was decided", needed (a decision is cited by its link, never a name alone). (4) After Send the session says what it read under the question: "Decided: … · Slack thread" with Answer again. The decision goes into plan.md, the PR description and the story's status comment, by its link. (5) A pr-fix "your call" that needs someone other than you joins the same list (`question` joins pr-fix's words, bin/fixtools.py CTL_WORDS). The ticket's row says "Waits for a decision · <who>" in amber. Slack copy: a bold title line "<KEY>: <subject>. <the question>?"; one sentence why it waits; the case; one bullet per rule with its link; one line of today; "Which one?" then each choice on its own line as "a) …", "b) …", "c) Something else"; "My pick is a, <why>". Jira copy: bold "Question for the <role>: <subject> (<KEY link>)"; one line of why; sections The case, What the rules say (bullets with links), What the code does today, The choices (one per line), then Our pick, Waits on this, Already checked. Needs first: the bug "Your answer on a ticket's card leaves the box". Tests: a question with a part over 25 words is refused with why; a blocking one stops only its criterion; both copies hold the parts in that order with choices on their own lines; Send without a link is refused; the read decision shows with its link.
   Confirmed: the maintainer, 2026-10-13: "yes, queue everything" (after the gap list, the critic's changes and the mockups).
6. **Setup's Extras can install ticket-workflow and the ticket board, and every skill shows how it works, step by step.** *(L · feature)*
   The maintainer, 2026-10-13: "add ticket-workflow and ticket-board, sanitized, as optional skills plugins to
   enable/install in PR Watch"; "One source" for ticket-workflow (company parts in a local file, not a second copy);
   "Into pr-watch" with its history for the ticket board; then "yes" to mockups/optional-plugins/optional-plugins.png,
   "I hope there is also a way to display in detail what it does, the algorithm of the skill" (mockup
   mockups/skill-howto/skill-howto.png, under pr-watch-tools). Needs first: the move of pr-watch-tools (dev/) and of
   the ticket board (plugins/ticketboard/, with history) into this repo.
   Expected: (1) skills/ticket-workflow: the installed ~/.claude/skills/ticket-workflow taken in at build time (other
   sessions edit it), cleaned of company and person names, hosts, keys and repos. Those parts move to TEAM.md: Jira
   site and projects, teams, repos and their services, people and roles, the dev environment (DEV-ENVIRONMENT.md,
   cloudbeaver-query.py). TEAM.md lives in the user's installed copy; a release never ships or replaces it. The
   skill reads it when there, and says what is missing when not. Its section "What the ticket board reads" keeps its
   meaning (the board parses exactly that table). Each numbered step ("## N. <title>") opens with a one-line gist.
   On a Mac that has its own ticket-workflow folder, install makes it the installed copy, with its company parts in
   TEAM.md, so it behaves as before; skillsync merges later edits like the other skills'. (2) The repo's
   .claude-plugin/marketplace.json lists ticketboard (source ./plugins/ticketboard/ticketboard). Install runs
   `claude plugin marketplace add <the app's pr-watch folder>` and `claude plugin install ticketboard@<marketplace>
   --scope user`; off uninstalls it. A ~/.claude/skills/ticketboard link (a developer's live copy) shows the switch on
   as "linked from your copy" and installs nothing. (3) Setup › Extras (and Re-run setup): two switches, off by default,
   between "Install the review skills" and "Show waiting PRs", as in the picture: "Install the ticket-workflow skill"
   ("Claude takes a Jira ticket from plan to merge in your own session." / "Installed like the review skills. Your
   team's details go in its TEAM.md, which updates never touch. Needs Jira, below.") and "Install the ticket board"
   ("A Claude Code pane with your stories, their PRs and checks. Start runs ticket-workflow on one." / "A Claude Code
   plugin; off removes it. Installs ticket-workflow too."). The board's switch on turns the skill's on. install.sh
   gets --ticket-workflow and --ticket-board; ./install.sh --check lists both as optional. (4) How it works: every
   skill row (the review skills, with a picker of each skill; ticket-workflow; the ticket board, from its README) has
   "How it works ›". It opens a panel over the page like "What the review did": on the left the numbered steps, each
   with its gist, then "Throughout" with the other ## sections; on the right the picked section's text, rendered from
   markdown; under it Open SKILL.md, Open TEAM.md, and "Edited by you: N lines in step k" when the installed copy
   differs from the release. It reads the installed copy, else the release's. ↑ ↓ pick a step. (5) DECISIONS: the two
   optional extras; ticket-workflow is one source with a local TEAM.md; the board's code lives in plugins/ticketboard;
   PR Watch never depends on it. The tour gets a stop for the two switches and one for the panel. Tests: the cleaned
   skill passes the company-string check; install with TEAM.md present keeps it through an update; the board's switch
   turns the skill on; the marketplace lists the plugin at its path; a linked board installs nothing; every shipped
   skill's numbered sections have a gist; the panel lists the steps in order and shows the picked one's text.
   (6) A preview of the ticket board: its Extras row shows a small picture of the pane under its words, drawn from
   the board's own fixture with neutral data (plugins/ticketboard/ticketboard/tools/fixture.mjs), and a click opens
   it full size. The docs: a page docs/using/ticket-workflow-and-ticket-board.md with the Extras picture, the board's
   preview and the How it works panel, and one line in README's features. Pictures are made by the README-pictures
   tooling at their sizes, never by hand.
   Confirmed: the maintainer, 2026-10-13, "yes" to the Extras picture and "I hope there is also a way to display in
   detail what it does, the algorithm of the skill". Then "and a preview of the ticketboard somewhere there as well, and in docs".
7. **My PRs groups PRs by ticket, and a ticket in progress has its controls there: question and answer, plan and Build it, its steps. My tickets keeps the switches.** *(L · feature)*
   The maintainer, 2026-10-16: "My PRs should be grouped by ticket, and if a ticket is in progress, the controls that we have now in My Tickets should be in My PRs page, at the ticket level, leave the toggles in my tickets, but all the stuff that comes after automatic flow is enabled should be done in one page, instead of jumping around from my PRs (to enable auto fix) and my tickets", showing the in-progress ticket card (its question, the answer box with Send, Steps Read ✓ Plan ✓ Build ✓ Test ✓ Draft PR). "don't ask me, just queue it, make it good and user friendly UX/UI-wise".
   Expected:
   - My PRs: one group per ticket, in the cards' order (what needs you first). The group's title line: "API-4819 ↗" (the Jira link), the ticket's title, its state sentence and its owner ("Yours to answer"). Under it, the ticket's PRs as today's cards, each with its own switches (Auto-fix, Push, Ready, Merge). A story groups its subtasks' PRs under one title line, each subtask a sub-line with its PR. PRs with no ticket: one last group, "No ticket".
   - A ticket whose PR Watch session runs shows its group from Start on, before any PR ("No PR yet · Building"), so everything after Start happens on My PRs.
   - The group of a ticket in progress opens, in named parts on its own surface (card structure): Steps, then what waits for you: the question with its answer box and Send, or the plan with Build it, or the error of the last send; then Stop. One shared component for these parts, not a copy of My tickets' code.
   - My tickets keeps its list and the switches (Start, Build by itself and the rest). An in-progress ticket's row there shows its state sentence and "On My PRs ›", which opens My PRs at that group; its controls no longer show on My tickets.
   - Chat, in the group of a ticket whose PR Watch session runs. The maintainer, 2026-10-16: "need a chat window … I want to be able to ask the implementations stuff and get answers without opening the session". A part "Chat" after what waits for you: the thread of you and the session, oldest at the top, each message with its time, every message shown (the part scrolls past 12 messages, opening at the bottom), then a text box and Send (Enter sends, Shift+Enter is a new line). Send reaches the ticket's session the way an answer does (tell, with bug 01's retry), as "Your user asks in the chat on My PRs: <text>". The session answers with `pr-watch-ctl.sh say <KEY> "<text>"`, and the answer shows in the thread at once. Under your last message, until the answer: "Sent · waiting for the session"; amber after 10 minutes. No session runs: the box says "No session runs for this ticket" and Send is off. pr-implement and pr-fix: a chat message is answered with `say` within 10 minutes, in plain words (writing-std), never only in the terminal. The thread is kept with the ticket's state, so it outlives a reload and a restart. Phone: full width, the box at the bottom.
   - Plain words, no pills (dropdowns or plain lists), every theme; phones get the same order in one column.
   TOUR: the My PRs stop names the ticket groups; the My tickets stop says the work goes on in My PRs. Docs: the My PRs and My tickets pages, their pictures.
   Tests: two PRs of one ticket show under one title line; a story's subtasks' PRs group under the story; a PR without a ticket goes under "No ticket"; a started ticket with no PR has its group; its question's Send on My PRs reaches the session; a chat message reaches the session and its `say` answer shows in the thread, also after a reload; with no session the chat's Send is off; My tickets shows no answer box for an in-progress ticket and its "On My PRs ›" opens that group.
   Confirmed: "don't ask me, just queue it, make it good and user friendly UX/UI-wise" (2026-10-16).
   Confirmed: "need a chat window … ask the implementations stuff and get answers without opening the session" (2026-10-16).
8. **New ticket: a chat on My tickets drafts a Jira ticket from what you paste, then creates or edits it on your press; a ticket's session only says one is needed.** *(XL · feature)*
   The maintainer, 2026-10-17: after a talk with a teammate and a ticket's session ended in "a ticket needs to be opened": "integrate write-ticket skill sanitized into the pr-watch repo and use it when the session asks for it, or when I want to, add a button to create a new ticket based on some information pasted, it should analyze code and state and maybe current open PRs and tickets … a ticket could be open without auto flow, manually in the UI … should be a chat window probably, and allow jira modification … think through the edge-cases".
   Then, mid-turn: "the session should never handle ticket opening, ticket opening is for the ticket opening functionality in a separate session". Mockup: dev/mockups/new-ticket/new-ticket.png.
   Built in four parts, each shipped alone.
   Part 0, the chat as one reusable part. The idea behind it (the maintainer, 2026-10-17): "it's basically user communicating with parts of the app and the app should provide tools for the sessions to act upon user's wishes". Then ( "chat will be a popular feature in our app and it should be a configurable and reusable component … should accept args or something to adjust for a specific usecase in the app, not configurable by me, like a template design pattern"): one chat component (dashboard/ui/chat/, a plugin of its own) that does everything every chat needs: the message list, the reply box (Return a line, ⌘Return sends), pasting, its own PR Watch session started on open and ended on close or after 30 idle minutes, kept under state_dir so a restart or the phone shows the same chat, the usage gate, the "Changed: a → b" lines, a slot above the reply box for the use's own view, the phone sheet. Each use gives only its spec, in code, never a setting: its skill and model, what context it starts with, the app tools its session may use (its ctl words), the view in its slot, its buttons, its first message. New ticket is its first use; later chats (a PR's card, Settings, Questions for others) are new specs, not new chats. Tests: a made-up spec with one tool gets the box, the session, persistence and the Changed line with no code of its own; two specs never see each other's tools.
   Part 1, the skill: write-ticket ships in skills/ as PR Watch's own, made general: no team, project, people or service names (tests/strings.sh passes), the ticket key's prefix and the reference repos from the config, its worked example rewritten on a made-up shop. It points at writing-std for every sentence and at check-reference for the reference repos. Only the New ticket session uses it. It creates and edits through skills/jira-ticket (jira-create.py --like, jira-description.py), already shipped and the same as the installed copy (2026-10-17); a part write-ticket needs that jira-ticket lacks goes into skills/jira-ticket, made general the same way. Setup installs it like the others (DECISIONS "The installed skills are your copy"). A write-ticket already in ~/.claude/skills that PR Watch did not install is yours: it is kept, used in place of the shipped one, and Setup says so in one line; never overwritten.
   Part 2, the New ticket chat (mockup 3 and 2), the chat of part 0 with New ticket's spec: a New ticket button at the top of My tickets opens it under it (a sheet on the phone), run by a session of its own, never a ticket's or a fix session (its model: "Planning a ticket" in Settings). You paste anything: a Slack or Jira thread, notes, a log. Before it drafts it reads: the pasted text; the open tickets of your board and the story named; your open PRs and the team's in the configured repos; the code they touch at main; the reference repos at their latest main. It answers with what it read, what it found (possible duplicates first: "SHOP-… looks close: link instead?"), then what it is unsure of as numbered questions, then the draft (write-ticket's layout) in a fold. You reply in the chat to change it. Under the draft one button, Create in Jira…; "rewrite SHOP-… with this" in the chat updates a ticket instead, shown as a before/after of its summary and body. The maintainer, 2026-10-17: "too many controls, check write-ticket skill, it handles many parts, it should be used to autofill values". So the preview has no field controls: write-ticket fills them as its section 9 does (jira-create.py --like): a Task, the project, the epic and the links from the story, team, work-stream and labels copied from the newest ticket of that epic; assignee and sprint left empty (planning's). The preview says that in two lines, the summary, the body in a fold, then Create it; it writes only on that press. The preview stays inside the chat, above the reply box, never a separate dialog (the maintainer, 2026-10-17: "there should always be a chat and the app should have tools to affect the configurations for the given part of the app, that the session can use … I might ask the session to make adjustments or provide new info"). The session has the app's tools for this part, `pr-watch-ctl.sh ticket-draft <chat> set <field> <value>` and `… body <file>` (CTL_WORDS of the New ticket session only): type, project, epic, links and their kind, summary, body, assignee, sprint, labels, priority, any field on Jira's create screen. Each change shows in the preview at once and in one "Changed: a → b" line in the chat; a change that makes Jira need more (a Story needs its user story) is done or asked in the same answer. A field Jira requires that no sibling has is asked in the chat as a question with its choices, never a control. The chat and its draft are kept under state_dir until you close it or it creates, so a restart or the phone shows the same chat.
   Part 3, a ticket's session says a ticket is needed (mockup 1): pr-implement and pr-fix never draft, create or edit a Jira ticket. When a ticket is needed they run `pr-watch-ctl.sh ticket-needed <KEY> --what "<one line>" --why "<one line>"` (joins CTL_WORDS of the ticket and fix sessions) and go on with their own work. The ticket's card on My tickets shows "A ticket is needed", the what, the why, and Open a ticket… · Chat about it · Not needed (the maintainer, 2026-10-17: "Open a ticket, or chat about it"). Both start the New ticket chat with that ask, the story and the session's notes as its context: Open a ticket drafts at once; Chat about it talks first and drafts when you say. Once created, the new key goes into the story's status comment (DECISIONS: a subtask's comment goes on its story) and the asking session hears it in one line.
   Never by itself: no switch, no flow step creates or edits a Jira ticket.
   Edge cases (each one a test):
   - A duplicate: the session searches Jira (summary words, the story's subtasks, links) before drafting; a likely duplicate is named first and Create asks "Create anyway?".
   - Jira refuses (no rights to create, the site down, a 401): the draft stays, the reason shows in plain words with what to do, Errors records it, Try again keeps everything. Required fields come from Jira's create screen for that project and type (read when the chat opens); one the sibling does not fill is asked in the chat, never guessed.
   - No sibling ticket in that epic (a new epic, or none named): the chat asks which recent ticket to copy, offering the three newest of the project.
   - The draft's markdown becomes Jira's format (headings, numbered criteria, code, tables, links); a test round-trips a full write-ticket draft.
   - Pasted secrets (a token, a password line, a private key) are cut from what the session reads and from the draft, and the chat says what it cut.
   - People's names in the paste stay in the Jira text and the chat only: never in the repo, logs or Errors.
   - A ticket PR Watch creates is not started by My tickets' flow (Plan by itself and friends) even when assigned to you: it shows as new, Start is yours.
   - Two asks for the same ticket (the session asks twice, or asks while a chat drafts it): one row, "asked again" on it; Open a ticket goes to the chat already open.
   - An update of a ticket someone changed since it was read: the before/after is read again and shown; nothing is overwritten unseen.
   - The asking session ended or its PR merged before your answer: the ask stays; Open a ticket still works; the key goes into the story's comment only.
   - Usage: the chat's session starts on New ticket only and ends when the chat closes or after 30 minutes idle (its draft kept); the usage gate holds it like the other sessions.
   - Phone: the chat and both buttons work at 375 px; a long draft folds.
   Builder's notes: part 1 needs no UI. The chat's reply box is the answer box of "Questions for others" when it has shipped; if not, a plain box that grows, Return a new line, ⌘Return sends. The look follows the mockup; anything it does not show (the phone sheet) parks with a picture first. Tests: "make it a story, current sprint, assign it to me, it blocks <KEY>" ends in one Changed line and a preview with all four. Tests use a fake Jira: no real Jira write in any test. The guard: the chat session may read Jira, GitHub and the repos; only PR Watch's server writes to Jira, on your press. Docs: docs/using/my-tickets/README.md (a New ticket part with pictures), TOUR (a stop on New ticket), CHANGELOG. DECISIONS gets four lines: "You talk to a part of the app through its chat; the app gives that chat's session tools to do what you ask there. Every chat is the one chat part with a spec per use", "A part of the app with a chat gives its session the app's tools for that part; the session changes values with them, never the screen's controls alone", "PR Watch creates or edits a Jira ticket only on your press, after its preview" and "Only the New ticket session drafts a ticket; a ticket's session only says one is needed".
   Confirmed: "yes queue it" (2026-10-17, after the mockup dev/mockups/new-ticket/new-ticket.png).
9. **docs/reviews/README.md no longer matches the app in 3 places.** *(S · docs)*
   The docs sweep of 2026-10-15 found docs/reviews/README.md no longer matches the app.
   - It still says pr-implement's once Start ships; it is Start shipped; the guard holds both sessions since v1.145.0.
   - It still says by session 35fba710 · Open terminal · Stop; it is Stop in the card's bar; Open terminal in its ⋯ menu since v1.113.0.
   - It still says working hours 08:00–19:00 by default; it is working hours off by default: always working since v1.27.0.
   Change only what drifted; the page's other words stay.
   Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
10. **docs/how-it-works/README.md still says Claude Code in tmux, one PR at a time; it is one per queue by default, up to 8 at once since v1.52.0.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/how-it-works/README.md no longer matches the app.
    - It still says Claude Code in tmux, one PR at a time; it is one per queue by default, up to 8 at once since v1.52.0.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
11. **docs/troubleshooting/README.md still says The banner says GitHub unreachable; it is banner says Can't reach <host> from this Mac, or GitHub error in <repo> since v1.77.2.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/troubleshooting/README.md no longer matches the app.
    - It still says The banner says GitHub unreachable; it is banner says Can't reach <host> from this Mac, or GitHub error in <repo> since v1.77.2.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
12. **docs/configuration/README.md still says config.example.json shows every key; it is example lacks session_list, merged_keep, phone_access, auto_rebase and more since v1.9.2.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/configuration/README.md no longer matches the app.
    - It still says config.example.json shows every key; it is example lacks session_list, merged_keep, phone_access, auto_rebase and more since v1.9.2.
    - Re-shoot docs/configuration/general/settings-general.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (1240 × 940 px), never by hand.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
13. **docs/using/my-prs/README.md no longer matches the app in 8 places.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/using/my-prs/README.md no longer matches the app.
    - It still says a failing check gets its own line in Checks; it is a failing check is a row in the Open part since v1.165.6.
    - It still says Checks says all 9 checks passed; it is Checks says ✓ all 9 passed since v1.165.6.
    - It still says measured when a push adds commits, not across a rebase; it is a rebase or rewrite is measured too since v1.156.3.
    - It still says Under them, folded, the ticket's criteria; it is the criteria sit in the Review part's fold since v1.134.0.
    - It still says the card ends with The next private review starts after a push; it is that line is inside the Review part's fold since v1.134.0.
    - It still says a finding of its own group, From reviewers; it is each comment is a row of Open, grouped by owner since v1.165.6.
    - It still says Auto-fix: started ABC-123's session · fixing f1, f2; it is ABC-123's session is fixing f1, f2. since v1.165.0.
    - It still says keeps it under the check in Checks; it is under the check's row in the Open part since v1.165.6.
    - Re-shoot docs/using/my-prs/my-prs.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (780 × 695 px), never by hand.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
14. **docs/using/cards/README.md still says Waiting on the author; it is the band is called Author's turn since v1.81.3.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/using/cards/README.md no longer matches the app.
    - It still says Waiting on the author; it is the band is called Author's turn since v1.81.3.
    - Re-shoot docs/using/cards/cards.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (780 × 1032 px), never by hand.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
15. **docs/using/how-do-i/README.md still says look at From reviewers; it is teammates' comments are rows in the card's Open part since v1.165.6.** *(S · docs)*
    The docs sweep of 2026-10-15 found docs/using/how-do-i/README.md no longer matches the app.
    - It still says look at From reviewers; it is teammates' comments are rows in the card's Open part since v1.165.6.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
16. **docs/using/README.md no longer matches the app in 2 places.** *(S · docs)*
    The docs sweep of 2026-10-17 found docs/using/README.md no longer matches the app.
    - It still says Build presses Build it on a ready plan of up to 3 points; no points waits; it is Build builds every ready plan, whatever its points; only a ticket you claimed waits since v1.174.6.
    - It still says Settings › Tickets holds the points Build takes; it is Settings › Tickets has no points setting for Build; it holds Sessions at once only since v1.174.6.
    - Re-shoot docs/using/dashboard-all.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (1240 × 1050 px), never by hand.
    - Re-shoot docs/using/dashboard-tab.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (1240 × 760 px), never by hand.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
17. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
    (2026-10-10; part 1 is `bin/reviews/`, ARCHITECTURE.md "Wave 1 of the move-outs"). First the tmux and claude
    calls go to core, with a stand-in for tests. Then into `bin/reviews/`: background.py's queue, starts, turn,
    reopen, save_sessions and timer, review-status.py's loop, readsnow.py, startsoon.py, sessionend.py and rogue.py.
    With them, the parts the other wave 1 items left for this reason: jobfiles.py and jobwait.py (the running jobs,
    from the updates' item), claudedefaults.py, and prwatch.save_config into `bin/settings/` through a "save done"
    hook point that reviews hooks (from the settings' item). skillsync.py moves with the skill files it shares with
    Install. Same rules as wave 1: no visible change, its own tests on the kit, and the item says how long they take.
    Confirmed: "yes to all" (2026-10-06), the four items wave 1 built; the rest of their text.
    The map: it moves the files ARCHITECTURE.md's "Where each file goes" gives it, and takes their rows out. Core imports only core: what `messenger.py`, `paneinput.py` and `sessionenv.py` read of the top or a plugin comes
    in as an argument.
    Built in 5 parts, one per build. Part 1, Claude in core: the tmux and claude calls (`core/tmux.py`, `core/tools.py`,
    the stand-in `fakes.Tmux`), messenger.py, paneinput.py and sessionenv.py. Part 2, Save and Claude Code's defaults:
    prwatch.save_config into `bin/settings/` through Save's hook points that reviews hooks; claudedefaults.py into
    `bin/reviews/`. Part 3, the sessions' files: jobfiles.py, jobwait.py, firstprompt.py, readsnow.py, startsoon.py,
    sessionend.py and rogue.py into `bin/reviews/`; what they read of background.py comes in as a Top until part 4.
    Part 4, the queue and the starts: background.py's queue, starts and turn. Part 5, the rest: background.py's Stop
    and Close, Review now, reopen, save_sessions, the timer, the listing and its command line, review-status.py's loop,
    and shortpass.py's old names.
    skillfiles.py and skillsync.py go with "skills, the rest": skillsync needs skillclash.py, skilltaken.py and
    channelsgone.py, which move there.
    Part 1 built 2026-10-15: Claude in core (the tmux and claude calls with their stand-in, the messenger, the window's
    input, a session's environment, and `reviews.send`). Its tests, every module, in four groups at `TEST_JOBS=4`: 25 min
    before, 28 min after.
    Part 2 built 2026-10-15: Save and Claude Code's defaults (`settings/save.py`, the points `save.compare` and
    `save.done`, `reviews.register`, `reviews/claudedefaults.py`). Its tests, every module, in four groups at
    `TEST_JOBS=4`: 24 min before, 30 min after.
    Part 3 built 2026-10-15: the sessions' files (`bin/reviews/`: `jobfiles.py`, `jobwait.py`, `firstprompt.py`,
    `readsnow.py`, `startsoon.py`, `sessionend.py`, `rogue.py`), what they need of the top as a `Top` (`top.py`, the
    app's `bin/reviewstop.py`), their old names bound to it. Its tests, the 18 modules that cover the moved files, at
    `TEST_JOBS=4`: 4 + 17 min before, 15 + 11 min after (a load average near 150 during the first).
    Part 4 built 2026-10-15: the queue and the starts (`bin/reviews/`: `queue.py`, `queueorder.py`, `startstep.py`,
    `startpick.py`, `launch.py`, `folders.py`, `passend.py`, `turn.py`, `ready.py`), what they need of the top as the
    Top's `QueueTop` (`topqueue.py`; the app's `bin/queuetop.py`), their old names in background.py bound to it. Its
    tests, the 45 modules that cover background.py and the plugin's own, in four groups at `TEST_JOBS=4`: 17 min
    before, 17 min after.




18. **Move-out: reviews, the rest: the queue, a pass's end and the presses.** *(XL · feature)* No visible change. Into `bin/reviews/`, after part 2 moved the sessions. Built in 2 parts, one per build. Part 1, the queue and its presses: autohandled.py, autotakes.py, busyfront.py, fullreview.py, preparing.py, queueplace.py, reviewqueues.py, reviewsave.py, startfail.py, pausepass.py, passstop.py, planlimit.py, limitsaid.py, stoppedlock.py, and dashboard/'s reviewpress.py and workerask.py. Part 2, a pass's end: passapproval.py, passverdict.py, triagenote.py, commentfooter.py, locksleft.py, reviewmarks.py, reviewthreads.py, newerreview.py, passfolder.py, passnotes.py, sessionjob.py, clonetidy.py and dashboard/approvepress.py. The presses' routes go through `routes`.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews into a plugin, part 2"
19. **Move-out: the network pause, the rest: the passes it cut off and the paused start.** *(S · feature)* No visible change. Into `bin/netpause/`: `netpasses.py` (a pass the drop cut off) and `pausedstart.py` (the watcher's start while paused). A pass's pause and its window come through the reviews' api.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews, the rest"
20. **Move-out: the guard, the rest: what a session may run.** *(M · feature)* No visible change. Into `bin/guard/`, beside the PreToolUse hook, the allowed lists and what is on them: `reviewtools.py` (a review session's), `fixtools.py` (PR Watch's own fixer's), `gitreads.py`, `ghbrowser.py`, `buildcommands.py`, `jarentry.py` (a script on the lists: they name its new path) and `refusals.py` (the steps Claude Code refused, in Errors). `bin/sessionguard.py` stays: running sessions name its path.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews into a plugin, part 2"
21. **Move-out: skills, the rest: clashes, edits taken in and their talk.** *(M · feature)* No visible change. Into `bin/skills/`, which reviews part 2 starts with `skillsync.py` and `skillfiles.py`: `skillclash.py`, `skilltaken.py`, `skilltalk.py`, `skillauthor.py` and `channelsgone.py` (the old channels closed at a sync). `bin/skilltaken.py` stays as a thin command line: the runner's prompt runs `bin/skilltaken.py record` by that path.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews into a plugin, part 2"
22. **Move-out: settings, the rest: Undo, the interval and Settings' read.** *(S · feature)* No visible change. Into `bin/settings/`, with their routes through `routes`: `dashboard/configundo.py` (Undo last save), `dashboard/intervals.py` (the check interval's presets and words) and `dashboard/settingsread.py` (GET /api/config). What they read of `bin/setup.py` (the host's app shell) comes in through the host.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews into a plugin, part 2"
23. **Move-out: Activity, Logs and Sessions: the sheets of what PR Watch did.** *(M · feature)* No visible change. A new plugin, `bin/activity/`, with their routes through `routes`: `dashboard/logread.py` (the Logs sheet), `dashboard/modelweek.py` (Activity's numbers of the week), `dashboard/sessionsheet.py` (the Sessions sheet) and `sessionlog.py` (a session's Export). What they read of the review sessions (sessions.log, rogue sessions, the models) comes through the reviews' api.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: reviews into a plugin, part 2"
24. **Plugins can offer hook points of their own and name the plugins they need.** *(M · feature)* No visible change.
    The maintainer, 2026-10-15: "should we have plugins within plugins? given that some of them like review consist of
    multiple parts, coming back to that lego analogy, composable features", then "yes" to the spec: compose them, keep
    the folders flat. Spec: dev/specs/plugin-architecture.md, "Add-ons: plugins on top of a plugin". A plugin's api.py
    may have `POINTS` (named after it, e.g. `reviews.step`), taken by the host at register; `NEEDS = ("reviews",)` names
    what an add-on needs; the host registers in need order and skips one whose need is off; two levels at most.
    `rebase.done` moves from core's POINTS to bin/rebase/api.py. tests/test_layers.py also fails a hook on, or an
    import of, a plugin not in NEEDS, and a circle of needs; tests/kit.py gets `fire(point, …)` for an add-on's tests.
    ARCHITECTURE.md: the host and its hook points. Tests first: a fake add-on hooked on a fake plugin's point; its
    need off, it is not registered; a third level fails; rebase.done still fires from bin/rebase/.
    Pinned: after "Move-out: reviews into a plugin, part 2"
    Confirmed: "yes" (2026-10-15, to queuing the plugin items with the usage dropdown)
25. **Reviews split into a base and add-ons: reviewlock and reviewcard on top, sessions on its own.** *(L · feature)* No visible change.
    The maintainer, 2026-10-15: "composable features", "yes" to the spec (dev/specs/plugin-architecture.md, "Add-ons:
    plugins on top of a plugin", Reviews, the first split). `bin/reviews/` keeps the pass, its steps, loop, mark,
    records, switch-offs and queue, and offers `reviews.step` and `reviews.end`. `bin/reviewlock/` (NEEDS reviews):
    lockbody.py, stepper.py, workflows.py, hooked on both points. `bin/reviewcard/` (NEEDS reviews): passcard.py,
    actions.py, hooked on card.parts and reviews.step. `bin/sessions/`, a plugin of its own: models.py,
    claudedefaults.py, history.py, memory.py, calls.py, used by reviews, the fix and the ticket sessions through its
    api. No new switches. Each folder's README.md says what it takes and gives; ARCHITECTURE.md's map follows.
    Tests move with their modules and run alone on the kit (an add-on fires reviews' points with fixtures).
    Pinned: after "Plugins can offer hook points of their own" (itself after "Move-out: reviews, the rest" in the queue)
    Confirmed: "yes" (2026-10-15, to queuing the plugin items with the usage dropdown)
26. **Move-out: wave 2, My PRs (parts 2 to 4) and cards, built in parallel.** *(L · feature)* Replaces "Move-out: my PRs into a plugin." (part 1 built 2026-10-09) and "Move-out: cards into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 7 and 9; spec dev/specs/plugin-architecture.md). How, as wave 1: from origin/main in ../pr-watch-work/dev, three agents in one message, in the foreground (run_in_background false), each with isolation "worktree": My PRs part 2 (the private review's record), My PRs part 3 (its passes), and cards (the host's card point among it). When all three are back, merge them one by one, each its own commit, resolving what they share (the host's hook points, callers' imports, ARCHITECTURE.md, the README and docs lists, the architecture test's counts). Then one agent builds My PRs part 4 (the My PRs card) on the card point cards gave. Then one reviewer per move-out, in the foreground, all in one message; fix; READY with the last commit. One that fails or conflicts past repair is left out, said in your note, and goes back in the queue as its own item.
    Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? within a main runner that resolves conflicts? those are different files", then "yes" to turning the remaining move-outs into wave items.
    The map: it moves the files ARCHITECTURE.md's "Where each file goes" gives it, and takes their rows out.

27. **Move-out: wave 3, the watcher, then the server's routes, then the pages.** *(L · feature)* Replaces "Move-out: the watcher into a plugin.", "Move-out: the server's routes into a plugin." and "Move-out: the dashboard's pages into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 13, 14 and 15; spec dev/specs/plugin-architecture.md). These are the host itself, so not in parallel: built in 3 parts, one per build, in this order, each part its own READY; the item keeps its title and says under it which parts are built. A part's reviewer runs in the foreground (run_in_background false).
    Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? ...", then "yes" to turning the remaining move-outs into wave items (wave 3: one after another, they are the host).
    Pinned: right after "Move-out: wave 2, My PRs (parts 2 to 4) and cards, built in parallel."
    The map: it moves the files ARCHITECTURE.md's "Where each file goes" gives it, and takes their rows out.
28. **Move-out: My PRs, the rest: findings' words, owners, marks and the watcher's steps.** *(M · feature)* No visible change. Into `bin/myprs/`, after wave 2 moved the private review: `findingwords.py`, `owners.py`, `needsyou.py`, `selfmark.py`, `selfnews.py`, `interdiff.py`, `minereview.py`, `mineevent.py` and `minesteps.py` (the watcher's step 5: hooked on `check`, or called through the api until the watcher's wave makes it a hook).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: wave 2"
29. **Move-out: Merge, the rest: what Merge needs of a PR.** *(S · feature)* No visible change. Into `bin/automerge/`: `mergefacts.py`, what Merge needs of a PR of yours besides the check's read, through the My PRs and waits apis.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: My PRs, the rest"
30. **Move-out: cards, the rest: My PRs' checks and commits, a card's last activity.** *(S · feature)* No visible change. Into `bin/cards/`, which wave 2 makes: `minechecks.py` and `minecommits.py` (the cards' read uses both) and `dashboard/recency.py` (a card's last activity).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: wave 2"
31. **Move-out: the dev session: your ticket's Claude session and PR Watch's own.** *(XL · feature)* No visible change. A new plugin, `bin/devsession/`: the Claude session on a PR's ticket, yours or PR Watch's own (Auto-fix's). Built in 3 parts, one per build. Part 1, which session and telling it: ticketsession.py, tiekey.py, devsession.py, devtell.py, devintro.py, tellcard.py, promptwait.py, answerclock.py and rebasetell.py (it hooks `rebase.done`). Part 2, its answers: answers.py, claims.py, claimwait.py and closedpr.py (the ctl runs claims.py from there). Part 3, PR Watch's own session: devstart.py, devend.py, devhands.py, devcheckouts.py, fixhold.py and takeover.py. The knot (ARCHITECTURE.md, "The move-outs left to do"): where these import the threads, Auto-push or the private review and those import back, one side gets a hook point.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: wave 2"
32. **Move-out: the threads, the rest: the carry, the reply and the review's answer.** *(L · feature)* No visible change. Into `bin/thread/`. Built in 2 parts, one per build. Part 1, the carry and the reply: threadcarry.py, threadsays.py, threadsender.py, threadhint.py, threadreply.py (the ctl's reply runs it from there) and fixplace.py. Part 2, the review's answer and the card: threadreview.py, threadread.py, reviewowes.py, and dashboard/'s minethread.py, threadcard.py and replytext.py, with their routes through `routes`.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the dev session"
33. **Move-out: settle, the rest: the verdict on your session's answer.** *(S · feature)* No visible change. Into `bin/settle/`: `settlefinding.py`, the review's verdict on your session's answer about one finding (sessions name its new path).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the threads, the rest"
34. **Move-out: team comments, the rest: your session's word and the carry.** *(S · feature)* No visible change. Into `bin/teamcomments/`: `commentreport.py` (the ctl's comment runs it from there) and `teamcarry.py` (each teammate's comment carried to your session).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the threads, the rest"
35. **Move-out: Auto-push, the rest: the push, its wait and the replies after it.** *(M · feature)* No visible change. Into `bin/fixpush/`: `pushfixes.py`, `pushready.py`, `pushseen.py`, `pullnote.py` and `postreplies.py` (the ctl's post-replies runs it from there).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the dev session"
36. **Move-out: failing checks, the rest: the pass, its reads and its telling.** *(M · feature)* No visible change. Into `bin/failingchecks/`: `checkpass.py` (the pass, registered as a kind of short pass), `checkread.py` and `scanreport.py` (what it reads; sessions name their new paths) and `checktell.py` (the failing check told to your session, through the dev session's api).
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the dev session"
37. **Move-out: waits, the rest: the wait mark.** *(S · feature)* No visible change. Into `bin/waits/`: `waitmark.py`, the ctl's wait mark on a PR's ticket, through the dev session's and the cards' apis.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the dev session"
38. **Move-out: tickets, the rest: Start, the facts and the ctl's ticket commands.** *(L · feature)* No visible change. Into `bin/tickets/`: `ticketstart.py`, `ticketmine.py`, `ticketflow.py`, `ticketfacts.py`, `ticketroot.py`, `ticketlabels.py`, `ticketclaim.py`, `ticketctl.py` and `dashboard/mytickets.py`. Today the top wires them (ARCHITECTURE.md, "A feature"). The facts from other plugins (the cards, the dev session, the working hours) come in through a hook point of the tickets', which those plugins fill, so no import goes round in a circle with the dev session.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: the dev session"
39. **Move-out: the terminal: Open terminal and which window it attaches.** *(M · feature)* No visible change. A new plugin, `bin/terminal/`: `terminal.py` (a session's tmux window in the page) and `dashboard/termsession.py` (which window Open terminal attaches), with the route through `routes`; tmux through core.
    Same rules as wave 1: its api typed, its README, its own tests on the test kit; the builder runs every test module that covers the moved code, before and after, and says how long they took. What a file needs of the top, or of a plugin not moved yet, comes in through the host, an argument or a hook point: never an import that goes up or round in a circle (tests/test_layers.py). Each moved file's row leaves ARCHITECTURE.md's "Where each file goes"; a thin old name kept for callers keeps its row. Spec: ARCHITECTURE.md, "Where each file goes"; dev/specs/plugin-architecture.md.
    The maintainer, 2026-10-13: "how about we finish with the plugin architecture, the moveouts, and then features will continue to be shipped as plugins", then "yes" to the map first and its move-outs at the top of the queue.
    Pinned: after "Move-out: tickets, the rest"


## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `dev/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first). The map (ARCHITECTURE.md, "The parked move-outs", 2026-10-13) found each one built or
  covered by a queued item: none went back, all stay here.

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.
  Donations (the maintainer, 2026-10-15: "make buy me a coffee a commonly used way to donate, instead of writing my
  personal phone number"): the public copy asks for support through a Buy Me a Coffee link, never a phone number.
  A private copy with the full history is on github.com/st4s1k/pr-watch since 2026-10-15, kept in step by a second
  push address on origin; the public one is still made from a filtered export.
  Then also: the tests job runs there on GitHub (free for a public repo, Mac machines too), and this Mac only reads
  each run's failures and queues them as bugs (the maintainer, 2026-10-13: not possible on the company GitHub, where
  Actions is off and no machine is free).
  Pictures (the maintainer, 2026-10-13: "yes"): the export drops every picture from the history and adds today's in
  its last commit; old commits show none. Old versions do show real names (ticket keys, a service name, a ticket
  session's name, found in 5 files by a scan of 1,517 of 4,534 versions, stopped there), so neither scanning them
  all nor drawing them again. Today's 90 app pictures read clean (mock repos "web" and "api"); the tools' spec
  pictures show real names and stay out, or are drawn again with mock data.
  And Windows (the maintainer's own machine, 2026-10-13: "a compatibility patch ... a release workflow for windows
  as well"): PR Watch runs there and each release has a Windows build from its own GitHub job. To settle at unpark:
  inside WSL (Linux, tmux and Claude Code as on the Mac; the page in the Windows browser; smaller) or native (a tray
  app, Task Scheduler for launchd, no tmux, the bash scripts rewritten; much bigger). About 26 files use Mac-only parts
  (launchctl, osascript, the Swift app).

- **PR Watch in Rust, someday.** The maintainer, 2026-10-13: "how about migrating the app to rust someday?", then
  WASM. Not for speed: the slow parts are GitHub, Claude sessions and the test suite, and the page does little work.
  The gain would be one program for the Mac and Windows (the item above). Once the plugins exist, one plugin at a
  time. It reopens "PR Watch stays Python" (DECISIONS, the plugin architecture): only on the maintainer's word.
  The stack (the maintainer, 2026-10-13: "y"): the core in Rust; Tauri for the app (the system's own web view, the
  menu bar on the Mac and the tray on Windows); the page stays Preact, its components in TypeScript (.tsx), built by
  Vite and type-checked by tsgo (TypeScript 7). That ends "no build step ships" for the page. Not WASM: it draws
  nothing and the page does little computing. Not Blitz or Sciter: each covers only part of the page's HTML and CSS.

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
  on each release tag in `../pr-watch-work/test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write each test first, run only it, see it fail, then pass (2026-10-13, "TDD"); never a full suite or a
  whole module, except a move-out, which runs the test modules of the code it moves.
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-work/dev`: it forces the build to rebase.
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
