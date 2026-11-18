# Controls list
Every control of today's page, card by card: what it sends, the Rust item that built it, the test that covers it. Read from dashboard/ against prw serve on 2026-10-31 (part 1 of the switch item).
The page reads /api/status, /api/stream and its parts from prw; Missing is what the page needs and prw does not give: the switch item builds it, one line at a time, and does not ship while it holds a line. `crates/prw/tests/controls.rs` reads this file: every address and action word of dashboard/ has a backticked request here, each line names a test file, and `prw serve` answers every backticked request under Cards.

## Cards
### header
- Check now (button) · `POST /api/action run` · rust-check-loop · test: check_loop
- Retry on the grey cover (button), the same as Check now · `POST /api/action run` · rust-check-loop · test: check_loop
- Status chip, opens the check's steps (button) · reads status.watcher.steps, no request · rust-check-loop · test: check_loop
- Interval picker: manual, 1m, 5m, 1h, also the after-hours one (menu) · `POST /api/action interval` · rust-settings · test: settings
- Working hours in the picker: from, to, on or off (menu) · `POST /api/action hours` · rust-switch · test: controls
- Power: Shut down and Power on (button) · `POST /api/action shutdown` `POST /api/action power-on` · rust-check-loop · test: check_loop
- Notifications bell (switch) · `POST /api/action notify-on` `POST /api/action notify-off` · rust-settings · test: settings
- Settings gear (button) · opens /settings · rust-install · test: settings_page
- Theme and motion menu (menu) · `POST /api/ui` · rust-serve · test: serve
- Version button, opens What's new (button) · `GET /api/whatsnew` · rust-install · test: updates
- Update available, Install (button) · `POST /api/update` · rust-install · test: updates
- Check for updates (link) · `POST /api/update/check` · rust-install · test: updates
- What's new, Don't show this after updates (switch) · `POST /api/action whats-new` · rust-settings · test: settings
- page only: Coffee, Needs you, the repo tabs, the side column grip, the tour.

### Notices
- Pause note, OK (button) · `POST /api/action pause-note-seen` · rust-switch · test: controls
- Pause note, Back to 5m (button) · `POST /api/action interval` `POST /api/action pause-note-seen` · rust-switch · test: controls
- Banner, Run it from here (button) · `POST /api/action take-watcher` · rust-switch · test: controls
- Banner, Open Settings (button) · opens /settings · rust-install · test: settings_page

### PRs of others (All and the repo tabs)
- Approve and Approve again (button) · `POST /api/approve` · rust-reviews · test: act_review_post
- Review now and Go first (button) · `POST /api/action review-now` · rust-reviews · test: reviews_queue
- Stop a review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue
- End session of a finished review (button) · `POST /api/action review-close` · rust-reviews · test: status_runs
- Open terminal and Reopen terminal (button) · `POST /api/terminal/open` · rust-sessions · test: session_page
- Export of a session (button) · `POST /api/terminal/export` · rust-sessions · test: session_page
- Re-run on a failing check's pill (button) · `POST /api/action check-rerun` · rust-pr-actions · test: controls
- What it did, the run picker (link) · `GET /api/runs` · rust-switch · test: status_runs
- Stages, the map (link) · `GET /api/map/review` `GET /api/map/review/diagram` · rust-serve · test: serve
- page only: Copy as prompt, the folds, the sort.

### My PRs
- Review now and Go first (button) · `POST /api/action review-mine` · rust-reviews · test: reviews_private
- Stop a private review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue
- Resume a paused review (button) · `POST /api/action review-resume` · rust-reviews · test: reviews_queue
- Mark a finding: fixed, not relevant, left as is, pick (menu) · `POST /api/action mark-finding` · rust-reviews · test: reviews_private
- Send to my session and Send all (button) · `POST /api/action thread-send` · rust-pr-actions · test: pr_fix
- Switch session, Stop telling, Start telling (menu) · `POST /api/action thread-tell` · rust-pr-actions · test: pr_fix
- Auto-fix of one PR (switch) · `POST /api/action thread-autofix` · rust-pr-actions · test: pr_fix
- Auto-push of one PR (switch) · `POST /api/action thread-autopush` · rust-switch · test: controls
- Rebase now and Rebase all behind (button) · `POST /api/action rebase-now` · rust-pr-actions · test: pr_rebase
- Solve a conflict (button) · `POST /api/action conflict-solve` · rust-switch · test: controls
- Re-run on a failing check's pill (button) · `POST /api/action check-rerun` · rust-pr-actions · test: controls
- Try the fix again, on a check session's call (button) · `POST /api/action check-again` · rust-pr-actions · test: merge
- Try the merge again, on a merge refused twice (button) · `POST /api/action merge-again` · rust-pr-actions · test: merge
- Wait for someone, Set (button) · `POST /api/waits/set` · rust-pr-actions · test: controls_own
- Clear a wait and Clear the after-wait (button) · `POST /api/waits/clear` `POST /api/waits/after/clear` · rust-pr-actions · test: pr_merge
- From reviewers, mark a comment (menu) · `POST /api/teamcomments/mark` · rust-pr-actions · test: pr_fix
- From reviewers, Post the answer (button) · `POST /api/teamcomments/post` · rust-pr-actions · test: act_post_reply
- Auto-rebase in the band's title (switch) · `POST /api/action auto-rebase-on` `POST /api/action auto-rebase-off` · rust-settings · test: settings
- Flow: Private review (switch) · `POST /api/action mine-review-on` `POST /api/action mine-review-off` · rust-settings · test: reviews_private
- Flow: Auto-fix (switch) · `POST /api/action auto-fix-on` `POST /api/action auto-fix-off` · rust-settings · test: settings
- Flow: Auto-push (switch) · `POST /api/action auto-push-on` `POST /api/action auto-push-off` · rust-settings · test: settings
- Flow: Auto-merge (switch) · `POST /api/action auto-merge-on` `POST /api/action auto-merge-off` · rust-settings · test: settings
- Stop a ticket's session on its PR card (button) · `POST /api/tickets/stop` · rust-tickets · test: tickets_work
- The tickets of the PRs, their cards (read) · `GET /api/tickets/groups` · rust-tickets · test: tickets_jira
- Open terminal of the fix, review or ticket session (button) · `POST /api/terminal/open` · rust-sessions · test: session_page
- Stages, the map (link) · `GET /api/map` `GET /api/map/diagram` · rust-serve · test: serve
- What it did, the run picker (link) · `GET /api/runs` · rust-switch · test: status_runs
- page only: Copy as prompt, the folds, the fold of Ready.

### Merged (PRs and My PRs)
- Remove one merged PR, the cross (button) · `POST /api/merged/remove` · rust-pr-actions · test: pr_merge
- Delete branch (button) · `POST /api/merged/branch` · rust-pr-actions · test: pr_merge
- Clear all (button) · `POST /api/merged/clear` · rust-pr-actions · test: pr_merge
- Delete N merged branches (button) · `POST /api/merged/branches` · rust-pr-actions · test: pr_merge

### My tickets
- Open the tab and Read again (link) · `POST /api/tickets/read` `GET /api/tickets` · rust-tickets · test: tickets_last_list
- Start (button) · `POST /api/tickets/start` · rust-tickets · test: tickets_work
- Resume (button) · `POST /api/tickets/resume` · rust-tickets · test: tickets_work
- Build it (button) · `POST /api/tickets/build` · rust-tickets · test: tickets_work
- Stop (button) · `POST /api/tickets/stop` · rust-tickets · test: tickets_work
- Fully automatic on one ticket (switch) · `POST /api/tickets/auto` · rust-tickets · test: tickets_auto
- Send your answer to a ticket's question (button) · `POST /api/tickets/answer` · rust-tickets · test: tickets_work
- Pick one choice of a question (button) · `POST /api/tickets/choose` · rust-tickets · test: tickets_choose
- Questions for others, Send (button) · `POST /api/tickets/question` · rust-tickets · test: tickets_others
- Decide in the side column (button) · `POST /api/tickets/decision` · rust-tickets · test: tickets_others
- Move and Not now, a Jira move asked of you (button) · `POST /api/tickets/jiramove` · rust-tickets · test: tickets_jira
- Plan by itself (switch) · `POST /api/action ticket-plan-on` `POST /api/action ticket-plan-off` · rust-settings · test: settings
- Build by itself (switch) · `POST /api/action ticket-build-on` `POST /api/action ticket-build-off` · rust-settings · test: settings
- Fully automatic, all tickets (switch) · `POST /api/action ticket-full-on` `POST /api/action ticket-full-off` · rust-settings · test: settings
- A ticket is needed: Open a ticket and Chat about it (button) · `POST /api/newticket/needed/open` · rust-chat · test: newticket
- A ticket is needed: Not needed (button) · `POST /api/newticket/needed/dismiss` · rust-chat · test: newticket
- The asks for a ticket (read) · `GET /api/newticket/needed` · rust-chat · test: newticket
- Comments in the side column (read) · `GET /api/tickets/comments` · rust-tickets · test: controls_own
- Draft under a question, the fold and Copy (read) · `GET /api/tickets/draft` · rust-tickets · test: tickets_instructions
- Stages of a ticket (link) · `GET /api/map` · rust-serve · test: serve
- Open terminal of your session on a ticket (button) · `POST /api/terminal/open` · rust-sessions · test: session_page
- page only: the sprint folds, the sort, Copy.

### Chats (side column)
- Chat, read the thread (read) · `GET /api/chat` · rust-chat · test: chats
- Chat, open a chat (button) · `POST /api/chat/open` · rust-chat · test: chats
- Chat, Send (input) · `POST /api/chat/send` · rust-chat · test: chats
- Chat, Send again and Start the session and send (button) · `POST /api/chat/send` · rust-chat · test: chats
- Chat, Undo a message (button) · `POST /api/chat/undo` · rust-chat · test: newticket
- Chat, mark seen (read) · `POST /api/chat/seen` · rust-chat · test: newticket
- Chat, Stop (button) · `POST /api/chat/stop` · rust-chat · test: controls_own
- Chat, End chat session (button) · `POST /api/chat/close` · rust-chat · test: controls_own
- Ticket chat, the buttons a card shows (read) · `GET /api/ticketchat` · rust-chat · test: chats
- New ticket, the draft (read) · `GET /api/newticket/draft` · rust-chat · test: newticket
- New ticket, Create it and Create anyway (button) · `POST /api/newticket/create` · rust-chat · test: newticket
- New ticket, Update (button) · `POST /api/newticket/update` · rust-chat · test: newticket
- New ticket, take a link off (button) · `POST /api/newticket/unlink` · rust-chat · test: controls_own

### Review queue
- Pause a running review (button) · `POST /api/action review-pause` · rust-reviews · test: reviews_queue
- Resume a paused review (button) · `POST /api/action review-resume` · rust-reviews · test: reviews_queue
- Stop a review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue
- Move up, Move down, drag (button) · `POST /api/action queue-order` · rust-reviews · test: reviews_queue
- Reset to automatic order (button) · `POST /api/action queue-order` · rust-reviews · test: reviews_queue
- Workers minus and plus, and the question before a raise (button) · `POST /api/action at-once` · rust-reviews · test: reviews_queue
- Every worker is busy: how? (button) · `POST /api/action review-busy` · rust-reviews · test: reviews_queue
- Held pass, Open in my session (button) · `POST /api/usage/mine` · rust-switch · test: usage
- page only: Copy as prompt of a held pass, the fold of Next.

### Repos
- Automatic review, all repos (switch) · `POST /api/action auto-review-on` `POST /api/action auto-review-off` · rust-settings · test: settings
- Automatic review of one repo (switch) · `POST /api/action repo-auto-review-on` `POST /api/action repo-auto-review-off` · rust-settings · test: settings
- page only: the repo rows.

### Recent
- page only: the timeline rows and the pager.

### Activity
- Kind and Repo filters, the pager (menu) · `GET /api/activity` · rust-check-loop · test: errors_health

### Errors
- Errors button, opens the sheet (link) · `GET /api/errors` · rust-check-loop · test: errors_health
- Acknowledge one, Acknowledge all (button) · `POST /api/errors/acknowledge` · rust-check-loop · test: errors_health
- Logs folder (button) · `POST /api/action reveal-logs` · rust-check-loop · test: controls_own
- Support bundle (button) · `POST /api/action support-bundle` · rust-check-loop · test: errors_health
- page only: Copy details, the severity and source filters.

### Health
- Check again (button) · `GET /api/health` · rust-check-loop · test: errors_health

### Logs
- Events and Errors tabs, Show older (read) · `GET /api/logs` · rust-check-loop · test: errors_health
- Show file (button) · `POST /api/action reveal-log` · rust-check-loop · test: errors_health

### Sessions
- Sessions button, the sheet and its pager (link) · `GET /api/sessions` · rust-sessions · test: session_page
- End it on a red row (button) · `POST /api/action end-rogue` · rust-sessions · test: session_page
- Open terminal, Stop, End session and Export on a row: the same buttons as on a card (button) · `POST /api/terminal/open` `POST /api/terminal/export` · rust-sessions · test: session_page

### Usage
- Usage numbers and chart (read) · `GET /api/usage` · rust-settings · test: usage, usage_chart

### Terminal
- Typing in the terminal (input) · `POST /api/terminal/input` · rust-sessions · test: session_page
- Resizing the terminal (read) · `POST /api/terminal/resize` · rust-sessions · test: session_page
- Close (button) · `POST /api/terminal/close` · rust-sessions · test: session_page
- Export (button) · `POST /api/terminal/export` · rust-sessions · test: session_page
- End session (button) · `POST /api/action review-close` · rust-reviews · test: status_runs

### Menu-bar panel
- Quit, Open the dashboard, Settings, Sessions, Logs, Errors (button) · the app and links, no request except the words of the cards above · rust-serve · test: serve
- Notifications and Auto-rebase rows (switch) · same words as the header and My PRs · rust-settings · test: settings

### Page, reads and reports
- The state of every card (read) · `GET /api/status` · rust-serve · test: serve
- Live changes (read) · `GET /api/stream` · rust-serve · test: serve
- A part loaded when first shown (read) · `GET /api/later` · rust-serve · test: serve
- A page error reported (read) · `POST /api/page-error` · rust-check-loop · test: errors_health

## Replaced
### The old Settings dialog (index.html), now /settings
- Search settings (input), now Find on /settings · opens /settings · rust-install · test: settings_page
- Section list (link), now the section links on /settings · opens /settings · rust-install · test: settings_page
- Theme tiles (button), now General then Theme · `POST /api/ui` · rust-serve · test: serve
- Every field and Save (button), now Save of each section · `GET /api/config` `POST /api/config` · rust-settings · test: settings
- Check (button), now Check of each section · `POST /api/config` · rust-settings · test: settings
- Discard (button), now a section shows what is saved until Save · no request · rust-install · test: settings_page
- Undo last save (button), now Undo of each section · `GET /api/config/undo` `POST /api/config/rollback` · rust-settings · test: settings
- Take the tour (link), now Take the tour on /settings · opens the page's tour · rust-install · test: settings_page
- Re-run setup (link), now Re-run setup on /settings, opens /setup · opens /setup · rust-install · test: settings_page
- Uninstall (button), now Uninstall on /settings · `POST /api/setup/uninstall` · rust-install · test: install
- Rule lines, Add rule, the effective grid (input), now Repos and rules then Effective settings · `POST /api/rules/check` · rust-settings · test: controls_own
- Add them for me (button), now Permission rules then Add them for me · `POST /api/setup/rules` · rust-settings · test: settings
- Open on your phone (switch) and its link, now Phone then Open on your phone · `GET /api/phone` `POST /api/phone` · rust-serve · test: serve
- Team presets, Use (button), now Team presets then Use · `GET /api/presets` `POST /api/presets/preview` · rust-settings · test: settings
- Team presets, New, New from your config, Edit, Duplicate, Delete or Hide, Save (button), now Repos & rules then Team presets · `POST /api/presets/save` `POST /api/presets/delete` · rust-switch · test: settings_screens
- Team presets, Restore built-in (button), now Restore built-ins (N) under Team presets · `POST /api/presets/restore` · rust-switch · test: settings_screens
- Reference repos, the list and Fetch now (button), now Repos & rules then Reference repos (Advanced), the lines under the box and Fetch now · `GET /api/refs` `POST /api/refs/fetch` · rust-switch · test: settings_screens
- Your instructions, Add, Edit, Remove (button), now Claude Code then Your instructions · `GET /api/tickets/instructions` `POST /api/tickets/instructions/add` `POST /api/tickets/instructions/edit` `POST /api/tickets/instructions/remove` · rust-tickets · test: tickets_instructions
- Start in my session (menu), now Tickets then Start in my session · `POST /api/tickets/instructions/mine` · rust-tickets · test: tickets_instructions
- Jira moves, the lists and Read again (menu), now Tickets then Jira moves: the status boxes are text, the project's statuses and Read again are under them · `GET /api/tickets/jiramoves` `POST /api/tickets/jiramoves/read` · rust-switch · test: settings_screens
- Usage rows (read), now Usage then Your plan's numbers: the share, your plan's numbers, a row per kind · `GET /api/usage` · rust-switch · test: settings_screens
- Usage chart (read), now Usage then Read my plan's usage, under the kinds: Week and Day in a dropdown (select), no request of its own · `GET /api/usage` · rust-switch · test: usage_chart
- Add a repo, with suggestions (input), now Repos and GitHub access on /settings · /api/setup/repos is not served; /settings reads GitHub itself · rust-install · test: settings_page
- How a skill works and Show file (button), now Claude Code then How it works · /api/setup/skill and /api/setup/reveal-skill are not served; now POST /settings/claude/how and /settings/claude/reveal · rust-install · test: settings_page
- The ticket board's picture (read), now Claude Code then Ticket board · /api/setup/board-preview is not served; the picture is in the page · rust-install · test: settings_page
- Jira site, email, token and Test (input), now Jira then Test and Save · /api/setup/jira is not served; now POST /settings/jira/test and /settings/jira/login · rust-install · test: settings_page
- Banner, Undo last save (button), now Undo of each section on /settings; the banner keeps Open Settings · opens /settings · rust-install · test: settings_page

### The old setup screen (setup.html), now /setup
- The checks and Check again (button), now the checks of /setup · /api/setup/state is not served; now GET /setup/before · rust-install · test: first_run
- Fix, Log in, Add scopes (button), now Fix and Log in on /setup · /api/setup/fix and /api/setup/login are not served; now POST /setup/fix and POST /setup/login · rust-install · test: first_run
- Import its settings (button), no control on /setup · /api/setup/import is not served; `prw install --switch`, which prw serve runs at its first start, takes what you set per PR from the old state once (config.json, presets and the rest are read in place) · rust-switch · test: switch
- The repo list, search and Add by name (input), now the repo picker of /setup · /api/setup/repos and /api/setup/readable are not served; now GET /setup/repos, GET /setup/search and POST /setup/add · rust-install · test: first_run
- Your team, Use it and Undo (button), now Your team on /setup · `GET /api/presets` `POST /api/presets/preview` · rust-settings · test: settings
- The options: name, limits, hours, skills, sessions, Jira (input), now Settings after the first run · /api/setup/jira and /api/setup/skill are not served; now /settings · rust-install · test: settings_page
- Install and Save and reinstall (button), now Start watching on /setup · /api/setup/install and /api/setup/progress are not served; now POST /setup/start · rust-install · test: first_run
- Back, Next, the stepper, Cancel (button), now Back on /setup · no request; now POST /setup/back · rust-install · test: first_run
- Uninstall PR Watch (button), the same as Uninstall on /settings · `POST /api/setup/uninstall` · rust-install · test: install

## Missing

## Built
Built by part 10 (`prw/tests/usage_chart.rs`, `prw/tests/controls.rs`):
- Replaced › Usage chart: the week's use in a point every 15 minutes (kept by each check), `GET /api/usage` sends `chart` (the budget line, the go-on line, the use, the zig-zag from now at the usual pace, where the week runs out and where the line catches up, with the words under them), and Settings › Usage draws the Week and the Day; the check that Missing is empty is `nothing_the_page_needs_is_missing`
Built by part 9 (`prw/tests/switch_app.rs`):
- The page opens the new screens: the gear, `#settings` and `#settings/<section>`, Re-run setup and My tickets' Connect Jira leave the page for `/settings`, `/settings/<section>` and `/setup` with the token; the old Settings dialog, Team presets manager and `dashboard/setup.html` are gone with the components only they used; the tour's Settings chapter is the gear's two stops
Built by part 8 (`prw/tests/switch.rs`, `prw/tests/act_switch.rs`):
- Replaced › Import its settings: `prw install --switch` takes the old state once, at prw serve's first start or by hand: the LaunchAgent booted out and its plist removed, the old tmux server ended once no session works, the release's skills over the old copies (your edits stay), the hook and the permission rules in prw's words, wait marks, merge-after marks, each PR's Auto-fix and Auto-push and your final marks on findings copied into pr-watch.db (the lock, the timer and the Mac marks are not); `switch-version` and `switch-time` are kept in the memory table
Built by part 7 (`prw/tests/settings_screens.rs`, `prw/tests/controls_own.rs`):
- Settings › Repos & rules › Team presets: New preset, New from your config, Edit, Duplicate, Delete (Hide for a built-in one), Restore built-ins (N) and the editor (title, host, Jira team, working hours, check interval, a line per repo `owner/name | short name | host | off | why`, an error under its field, a change made in another tab told before it is lost); `GET /settings/repos/presets`, `POST /settings/repos/presets/save`, `/delete`, `/restore`
- Settings › Repos & rules › Reference repos: each repo with when it was fetched and what it reads, and Fetch now (`POST /settings/repos/refs/fetch`)
- Settings › Usage: Your plan's numbers (the share, your plan's own numbers, the head line, what waits, a row per kind) loaded with the section (`GET /settings/usage/numbers`)
- Settings › Tickets › Jira moves: the project's statuses and when they were read, and Read again (`GET /settings/tickets/statuses`, `POST /settings/tickets/statuses/read`)
- Wait for someone, the Jira comments of a story, Stop and End chat session, taking a link off a new ticket, the rules' check, Restore built-ins and the Logs folder each have a test of their own (`controls_own`); they cover what the code already did and could not fail first
Built by part 6 (`prw/tests/status_runs.rs`, a line added to `reviews_private.rs`):
- PRs, My PRs › What it did, the run picker: `GET /api/runs?repo=&pr=` lists the PR's passes newest first as `{runs: [{at, head, outcome, tone, findings, kind}]}` and `&at=` gives one as `{run: {title, steps, did, startedAt, endedAt, head, outcome, tone, findings, kind}}` (400 for a name that is not one or a time that is not one, 404 for no such run); a pass keeps its steps and rows (the tool calls of its session, a repeat merged, PR Watch's own words as bookkeeping) and is saved at its end, its stop or its release
- PRs, My PRs: a running card carries its steps in `background.progress` {step, of, name, detail, waiting, actions, steps, did, changedAt}; a finished card whose session closed carries `past.reviewed` {steps, title, did, startedAt, endedAt, head}, left out when the pass was stopped (the card says it stopped early)
Built by part 5 (`prw/tests/status_threads.rs`):
- PRs › Approve again: `pr.approvalDropped` is the head at which a pass put its lock over your approval (a Full review), until GitHub counts an approval of yours again, a pass offers the approval (Approve) or your change request stands; the press (`POST /api/approve`) takes that head too, and refuses while a review runs on the PR or your change request stands
- My PRs › Switch session, Stop telling, Tell again, Start a fix session, Give it to a session (thread-tell): `pr.thread.tell` {state (started, telling, stopped, off, none), name, session, ours, ticket, number, branch, ids, told {at, status}, also, menu} and `pr.thread.owners` {item id or check: sent, on it, approval, stuck, waits (with acts and ids on the first of a kind that asks something, comment on a teammate's comment)}; what a session heard of a PR is kept with its time (`toldat`)
Built by the switch item:
- conflict-solve: Solve on a conflict's row (My PRs)
- hours: the working hours in the interval picker (header)
- pause-note-seen: OK and Back to on the pause note (header)
- take-watcher: Run it from here on the banner (header)
- thread-autopush: a PR's own Auto-push switch (My PRs)
- check-rerun: Re-run on a failing check's row (My PRs, PRs), with ci.failing as rows {name, required, url, at, run}
Built by part 4 (`prw/tests/status_sessions.rs`, `usage.rs`):
- Sessions: the whole sheet as `{rows, page, pages, total, live, rogue, path}`, a `can` per row (Open terminal, Stop or End session by the kind and state, Export, End it), live rows first, a host nothing owns in red; End it sends the row's `tmux` (its host's name)
- PRs, My PRs: `pr.live` (the line of the session working on the PR: fix, who, doing, now, busy, text) and `pr.past` (a closed review session: at, startedAt, session, open), so Reopen terminal, Export and End session show
- Review queue: Open in my session of a held pass (`POST /api/usage/mine`): your own session in your folder of the repo, no guard, started with `queued.usageWait.prompt`
Built by part 3 (`prw/tests/status_reviews.rs`, `usage.rs`, `pr_push.rs`):
- PRs, My PRs: `status.background` (active, why, running, runs by queue, atOnce, atOnceMost, raiseQuiet), so Review now, Go first and the workers' steppers are drawn
- Review queue: a paused pass is `background.phase` reviewing with `paused` (and `resume` when it goes on first), so Resume and Stop show; `queued` carries `placed`, `order`, `asked` and `place` in its own queue, so Reset to automatic order and the Queued label show; `queued.why` is hours while the working hours hold it
- PRs: `turn` is reviewing, queued, ready, me, author or done; Approve is drawn at ready (`review-offered` is the head a pass offered)
- Review queue: Copy as prompt of a held pass (`queued.usageWait` {limit, until, prompt}, `place` left out while a hold is in force)
- My PRs: the Push step's line, `fixPush.line` {text, needs, sha, ids, others}: the push made at this head, or why the fixes wait (Auto-push off)
Built by part 2 (`prw/tests/status_header.rs`):
- header: `status.watcher` (Check now, the interval picker, Power, Notifications, the chip and its steps), `status.health`, and every press answered with the whole status
- header: `status.autoReview` (the switch, the limits, today's count, the working hours with `afterEvery`)
- My PRs: `status.autoRebase.on`, and `status.mineReview` read from `auto_review.mine.on`
- Repos: `repos[].autoReview`
- header: `status.errors`, `status.sessions`, `status.ui` and `status.whatsNewSeen`
