# Controls list
Every control of the web page that part 36 of the egui window deleted, card by card: what it sent, the Rust item that built it, the test that covers it. Read from the page's `dashboard/` on 2026-10-31 (part 1 of the switch item); the page and its folder are gone, and the lines stay as the window's feature map.
The window reads state in-process from `prw-backend` (no local HTTP server, port, token, or SSE stream). `crates/ticket-workflow/tests/testsuite/controls.rs` reads this file: each line names a test file or block, and `prw-backend` answers every backticked request under Cards.
The window's feature map (DECISIONS "The window's controls list is its feature map: one test presses each listed control by label"; the dev chat added it on 2026-11-23, part 35 of the move to egui). `crates/window/tests/controls.rs` reads this file too. Each control line ends with what the egui window does with it: `window: <pane> › <label>` names the pane as the View menu names it (the top bar, the status bar, the sidebar and the menu-bar panel are named so) and the control's accessible label as the window draws it; the test opens the pane over the worlds in `crates/window/tests/worlds/`, presses the control and checks the request. A request the window sends that is not the page's follows as `sends <request>`, with no backticks. `asks first` after a window segment says its press shows a question before it sends anything, and Cancel sends nothing. `window: dropped` is followed by `DECISIONS "<title>"`, the entry that drops the control on purpose. `window: missing <pane> › <label>` says the window has not built it yet: it is listed by the ignored test `no_listed_control_is_missing_from_the_window`. A part that moves or renames a control edits its segment in the same commit. `locked: <why>` after a window segment says the control is drawn disabled there and why; without it a disabled control fails the walk. `at once: <words>` after a window segment says the press holds before any answer and checks the next frame for pending `<words>` (or `at once: flipped` for a switch that flips and goes dim). A press that sends something shows its new state in the next frame, dim, until its answer (`Pending`, `crates/window/src/pending.rs`); part 1 covers Rebase now, Rebase all behind, Auto-fix, Auto-push, a repo's Automatic review and a ticket's Fully automatic (`crates/window/tests/rebasenow.rs`). Approve says "Approving…", the busy answer says "Starting the review…" or "Queuing…", and a Sessions row's Stop, End session, Export and End it say "Stopping…", "Ending…" or "Exporting…" (`crates/window/tests/reviews.rs`, `crates/window/tests/reviewgo.rs`, `crates/window/tests/sessions.rs`). A ticket's presses show a word the same way, on its row, its card and its PR's card. The word is "Starting…", "Resuming…", "Claiming…", "Moving…", "Building…", "Sending…" or "Stopping…" (`crates/window/tests/ticketactions.rs`, `crates/window/tests/ticketasks.rs`, `crates/window/tests/mytickets.rs`, `crates/window/tests/cardpresses.rs`). The chat's Stop and Clear say "Stopping…" and "Clearing…" the same way, from the chat's own calls in flight (`crates/window/tests/chat.rs`).

## Cards
### header
- Check now (button) · `POST /api/action run` · rust-check-loop · test: check_loop · window: Top bar › Check now
- Retry on the grey cover (button), the same as Check now · `POST /api/action run` · rust-check-loop · test: check_loop · window: My PRs › Retry
- Status chip, opens the check's steps (button) · reads status.watcher.steps, no request · rust-check-loop · test: check_loop · window: Top bar › Check steps
- Interval picker: manual, 1m, 5m, 1h, also the after-hours one (menu) · `POST /api/action interval` · rust-settings · test: settings · window: Menu-bar panel › Check every · window: Top bar › Every
- Working hours in the picker: from, to, on or off (menu) · `POST /api/action hours` · rust-switch · test: controls · window: Settings › Working hours · sends POST /api/settings/set working_hours.on · window: Top bar › Working hours
- Power: Shut down and Power on (button) · `POST /api/action shutdown` `POST /api/action power-on` · rust-check-loop · test: check_loop · window: Menu-bar panel › Shut down · asks first · window: Menu-bar panel › Power on · window: Top bar › Shut down · asks first · window: Top bar › Power on
- Notifications bell (switch) · `POST /api/action notify-on` `POST /api/action notify-off` · rust-settings · test: settings · window: Menu-bar panel › Notifications · window: Settings › Notifications · sends POST /api/settings/set notifications.on · window: Top bar › Notifications
- Settings gear (button) · opens /settings · rust-install · test: settings_page · window: Top bar › Settings
- Theme and motion menu (menu) · `POST /api/ui` · rust-serve · test: serve · window: Settings › Dark theme · window: Top bar › Theme
- Version button, opens What's new (button) · `GET /api/whatsnew` · rust-install · test: updates · window: Status bar › What's new
- A refused press's words in red at the left of the status bar, until its × or until the same press works (button) · no request · rust-switch · test: controls · window: Status bar › Close the failure
- Update available, Install (button) · `POST /api/update` · rust-install · test: updates · window: Top bar › Update now
- Status button, opens the problems popup (button) · no request · rust-switch · test: status · window: Top bar › Status
- Load meter, opens the Mac load panel (button) · no request · rust-switch · test: status · window: Top bar › Load
- Check for updates (link) · `POST /api/update/check` · rust-install · test: updates · window: Settings › Check for updates
- What's new, Don't show this after updates (switch) · `POST /api/action whats-new` · rust-settings · test: settings · window: Settings › Show What's new · sends POST /api/settings/set update_show_whats_new · window: Status bar › Don't show this after updates · sends POST /api/settings/set update_show_whats_new
- page only: Coffee, Needs you, the repo tabs, the side column grip, the tour.

### Notices
- Pause note, Got it (button) · `POST /api/action pause-note-seen` · rust-switch · test: controls · window: Top bar › Got it
- Pause note, Back to 5m (button) · `POST /api/action interval` `POST /api/action pause-note-seen` · rust-switch · test: controls · window: Top bar › Back to 5 min
- Banner, Run it from here (button) · `POST /api/action take-watcher` · rust-switch · test: controls · window: Top bar › Run it from here
- Banner, Open Settings (button) · opens /settings · rust-install · test: settings_page · window: Top bar › Open Settings
- Provider note, Got it (button) · `POST /api/action provider-note-seen` · rust-switch · test: controls · window: Top bar › Got it, provider note · sends POST /api/action provider-note-seen
- Provider note, AI provider settings (button) · `POST /api/action provider-note-seen` · rust-switch · test: controls · window: Top bar › AI provider settings · sends POST /api/action provider-note-seen
- Plus migration banner, Install PR Watch Plus (button) · `POST /api/update/plus` · rust-updates · test: updates · window: Top bar › Install PR Watch Plus
- Plus migration banner, Keep reviews only (button) · `POST /api/action migration-plus-dismiss` · rust-switch · test: controls · window: Top bar › Keep reviews only

### PRs of others (All and the repo tabs)
- Approve and Approve again (button) · `POST /api/approve` · rust-reviews · test: act_review_post · window: Detail › Approve · at once: Approving… · window: Detail › Approve again · at once: Approving…
- Review now and Go first (button) · `POST /api/action review-now` · rust-reviews · test: reviews_queue · window: Detail › Review now · asks first · at once: Queuing… · window: Detail › Go first · at once: Queuing…
- Auto review of one PR (switch) · `POST /api/action pr-auto-review` · rust-reviews · test: press · window: Detail › Auto review · at once: flipped · window: My PRs › Auto review · at once: flipped
- Review and turn Auto review on, in Review now's question (button) · `POST /api/action review-now` · rust-reviews · test: press · window: Detail › Review and turn Auto review on · sends POST /api/action review-now
- Resume a stopped review (button) · `POST /api/action review-resume` · rust-reviews · test: press · window: Detail › Resume · at once: Resuming… · sends POST /api/action review-resume
- Move to Not reviewed (button) · `POST /api/action quiet-move` · rust-reviews · test: review_bands · window: Detail › Move to Not reviewed · at once: Moving… · sends POST /api/action quiet-move
- Stop a review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue · window: Detail › Stop · asks first · at once: Stopping…
- End session of a finished review (button) · `POST /api/action review-close` · rust-reviews · test: status_runs · window: Sessions › End session · at once: Ending…
- Open terminal and Reopen terminal (button) · `GET /api/sessions/screen` · rust-sessions · test: session_page · window: Detail › Open terminal · sends GET /api/sessions/screen
- Export of a session (button) · `POST /api/terminal/export` · rust-sessions · test: session_page · window: Sessions › Export · at once: Exporting…
- What it did, the run picker (link) · `GET /api/runs` · rust-switch · test: status_runs · window: Detail › What it did · sends GET /api/did?repo=api&pr=209
- Stages, the map (link) · `GET /api/map/review` · rust-serve · test: serve · window: Detail › Stages · sends GET /api/stages
- Row Detail icon button, opens Detail for that PR (button) · no request · rust-reviews · test: reviews · window: PR reviews › Open Detail for api#209
- page only: Copy as prompt, the folds, the sort.

### My PRs
- Review now and Go first (button) · `POST /api/action review-mine` · rust-reviews · test: reviews_private · window: My PRs › Review now · asks first · at once: Starting the review… · window: My PRs › Go first · at once: Starting the review…
- Stop a private review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue · window: My PRs › Stop · asks first · at once: Stopping…
- Resume a paused review (button) · `POST /api/action review-resume` · rust-reviews · test: reviews_queue · window: My PRs › Resume · at once: Resuming…
- Resume a stopped PR (button) · `POST /api/action pr-resume` · rust-pr · test: pr · window: My PRs › Resume · at once: Resuming… · sends POST /api/action pr-resume
- Mark a finding: fixed, not relevant, left as is, pick (menu) · `POST /api/action mark-finding` · rust-reviews · test: reviews_private · window: My PRs › Mark this finding · at once: Not relevant
- Mark a handed change done (button) · `POST /api/action mark-finding` · rust-reviews · test: cards · window: My PRs › Mark done · at once: Marking…
- Send to my session and Send all (button) · `POST /api/action thread-send` · rust-pr-actions · test: pr_fix · window: My PRs › Send to my session · at once: Sending… · window: My PRs › Send all to my session · at once: Sending…
- Switch session (menu) · `POST /api/action thread-tell` · rust-pr-actions · test: pr_fix · window: dropped · DECISIONS "One dev session per ticket, the one that claims it; PR Watch's own pick only proposes."
- Stop telling, Tell again, Start a new fix session, Keep in a fix session, Set aside (menu of the card's session) · `POST /api/action thread-tell` · rust-pr-actions · test: pr_fix · window: My PRs › Start a fix session · at once: Starting… · window: My PRs › Stop telling · at once: Stopping… · window: My PRs › Tell again · at once: Telling… · window: My PRs › Start a new fix session · at once: Starting… · window: My PRs › Keep in a fix session · at once: Keeping… · window: My PRs › Set aside · asks first · at once: Setting aside…
- Auto-fix of one PR (switch) · `POST /api/action thread-autofix` · rust-pr-actions · test: pr_fix · window: My PRs › Auto-fix · at once: flipped
- Auto-push of one PR (switch) · `POST /api/action thread-autopush` · rust-switch · test: controls · window: My PRs › Auto-push · at once: flipped
- Rebase now and Rebase all behind (button) · `POST /api/action rebase-now` · rust-pr-actions · test: pr_rebase · window: My PRs › Rebase now · asks first · at once: Rebasing… · sends GET /api/action rebase-now · window: My PRs › Rebase all behind · asks first · at once: Rebasing…
- Solve a conflict (button) · `POST /api/action conflict-solve` · rust-switch · test: controls · window: My PRs › Solve · at once: Solving…
- Re-run on a failing check's pill (button) · `POST /api/action check-rerun` · rust-pr-actions · test: controls · window: My PRs › Re-run · at once: Re-running…
- Try the fix again, on a check session's call (button) · `POST /api/action check-again` · rust-pr-actions · test: merge · window: My PRs › Try the fix again · at once: Trying the fix again…
- Try the merge again, on a merge refused twice (button) · `POST /api/action merge-again` · rust-pr-actions · test: merge · window: My PRs › Try the merge again · at once: Merging…
- Reviewers row: take one off, Undo, + Add, Ask a group (button) · `POST /api/action pr-reviewers` · rust-pr-actions · test: controls · window: My PRs › Take mira-k off · at once: Taking off… · window: My PRs › Undo · at once: Asking… · window: My PRs › + Add · window: My PRs › Ask team-api · at once: Asking…
- Wait for someone, Set (button) · `POST /api/waits/set` · rust-pr-actions · test: controls_own · window: My PRs › Wait for someone · window: My PRs › Set · at once: Setting the wait…
- Clear a wait and Clear the after-wait (button) · `POST /api/waits/clear` `POST /api/waits/after/clear` · rust-pr-actions · test: pr_merge · window: My PRs › Clear the wait · at once: Clearing… · window: My PRs › Clear the after-wait · at once: Clearing…
- Mark a hold's condition met (button) · `POST /api/waits/met` · rust-pr-actions · test: pr_merge · window: My PRs › Mark met · at once: Marking…
- From reviewers, mark a comment (menu) · `POST /api/teamcomments/mark` · rust-pr-actions · test: pr_fix · window: My PRs › Mark this comment · at once: Done
- From reviewers, Post the answer (button) · `POST /api/teamcomments/post` · rust-pr-actions · test: act_post_reply · window: My PRs › Post the answer · at once: Posting…
- Auto-rebase in the band's title (switch) · `POST /api/action auto-rebase-on` `POST /api/action auto-rebase-off` · rust-settings · test: settings · window: Settings › Auto-rebase · asks first · sends POST /api/settings/set auto_rebase.on
- Flow: Private review (switch) · `POST /api/action mine-review-on` `POST /api/action mine-review-off` · rust-settings · test: reviews_private · window: Settings › Private review · sends POST /api/settings/set auto_review.mine.on
- Flow: Auto-fix (switch) · `POST /api/action auto-fix-on` `POST /api/action auto-fix-off` · rust-settings · test: settings · window: Settings › Auto-fix · sends POST /api/settings/set auto_fix.on
- Flow: Auto-push (switch) · `POST /api/action auto-push-on` `POST /api/action auto-push-off` · rust-settings · test: settings · window: Settings › Auto-push · sends POST /api/settings/set auto_push.on
- Flow: Auto-merge (switch) · `POST /api/action auto-merge-on` `POST /api/action auto-merge-off` · rust-settings · test: settings · window: Settings › Auto-merge · asks first · sends POST /api/settings/set auto_merge.on
- Stop a ticket's session on its PR card (button) · `POST /api/tickets/stop` · rust-tickets · test: tickets_work · window: My PRs › Stop the ticket's session · asks first · at once: Stopping…
- Claim a claimed ticket back for PR Watch (button) · `POST /api/tickets/unclaim` · rust-tickets · test: claims · window: My PRs › Claim · asks first · at once: Claiming…
- The tickets of the PRs, their cards (read) · `GET /api/tickets/groups` · rust-tickets · test: tickets_jira · window: My PRs › [API-5] Cancel an order · sends GET /api/my-prs
- Open terminal of the fix, review or ticket session (button) · `GET /api/sessions/screen` · rust-sessions · test: session_page · window: My PRs › Open terminal · sends GET /api/sessions/screen
- Live line and active step words under the stepper (link) · `GET /api/sessions/screen` · rust-sessions · test: session_page · window: My PRs › Running the upload tests · sends GET /api/sessions/screen · window: My PRs › on it · 6 min · sends GET /api/sessions/screen
- Stages, the map (link) · `GET /api/map` · rust-serve · test: serve · window: My PRs › Stages · sends GET /api/stages
- What it did, the run picker (link) · `GET /api/runs` · rust-switch · test: status_runs · window: My PRs › What it did · sends GET /api/did?repo=api&pr=221
- History fold (header) · `GET /api/history` · rust-cards · test: history · window: My PRs › History
- History sprint fold (header) · reads the kept layout, no request · rust-cards · test: history · window: My PRs › Sprint 23
- History story fold (header) · reads the kept layout, no request · rust-cards · test: history · window: My PRs › Export job retries
- History ticket link (link) · opens Jira, no request · rust-cards · test: history · window: My PRs › KIT-143 ↗
- History PR link (link) · opens GitHub, no request · rust-cards · test: history · window: My PRs › harbor #214 ↗
- Row Detail icon button, opens Detail for that PR (button) · no request · rust-cards · test: myprs · window: My PRs › Open Detail for api#221
- page only: Copy as prompt, the folds, the fold of Ready.

### Merged (PRs and My PRs)
- Remove one merged PR, the cross (button) · `POST /api/merged/remove` · rust-pr-actions · test: pr_merge · window: PR reviews › Remove web#75 from this page
- Delete branch (button) · `POST /api/merged/branch` · rust-pr-actions · test: pr_merge · window: PR reviews › Delete branch · asks first
- Clear all (button) · `POST /api/merged/clear` · rust-pr-actions · test: pr_merge · window: PR reviews › Clear all
- Delete N merged branches (button) · `POST /api/merged/branches` · rust-pr-actions · test: pr_merge · window: PR reviews › Delete merged branches… · asks first
- Tick a step checked by hand (tick box) · `POST /api/merged/hand` · rust-pr-actions · test: pr_merge · window: My PRs › Press Reload

### My tickets
- Open the tab and Read again (link) · `POST /api/tickets/read` `GET /api/tickets` · rust-tickets · test: tickets_last_list · window: My tickets › Refresh My tickets
- My tickets section fold and group fold (header) · reads the kept layout, no request · rust-tickets · test: mytickets · window: My tickets › Questions
- Start (button) · `POST /api/tickets/start` · rust-tickets · test: tickets_work · window: My tickets › Start · at once: Starting…
- Resume (button) · `POST /api/tickets/start` · rust-tickets · test: tickets_work · window: My tickets › Resume · at once: Resuming… · sends POST /api/tickets/start
- Build it (button) · `POST /api/tickets/build` · rust-tickets · test: tickets_work · window: My tickets › Build it · at once: Building…
- Stop (button) · `POST /api/tickets/stop` · rust-tickets · test: tickets_work · window: My tickets › Stop · asks first · at once: Stopping…
- Claim a claimed ticket back for PR Watch (button) · `POST /api/tickets/unclaim` · rust-tickets · test: claims · window: My tickets › Claim · asks first · at once: Claiming…
- Fully automatic on one ticket (switch) · `POST /api/tickets/auto` · rust-tickets · test: tickets_auto · window: My tickets › Fully automatic · at once: flipped
- Send your answer to a ticket's question (button) · `POST /api/tickets/answer` · rust-tickets · test: tickets_work · window: dropped · DECISIONS "A question is kept in parts, listed at the top of My tickets as"
- Pick one choice of a question (button) · `POST /api/tickets/choose` · rust-tickets · test: tickets_choose · window: My tickets › Pick a choice · at once: Sending…
- Questions, a row's Chat opens the question's chat (button) · `POST /api/chat/open` · rust-chat · test: chats · window: My tickets › Chat about A booking cancelled after check-in: refund the price, or keep the fee?
- Questions, a Note row's × dismisses the note (button) · `POST /api/tickets/question-dismiss` · rust-tickets · test: tickets_others · window: My tickets › Dismiss CI skips the nightly smoke test on forks.
- Questions for others, Send (button) · was POST /api/tickets/question · rust-tickets · test: tickets_others · window: dropped · DECISIONS "A question is kept in parts, listed at the top of My tickets as"
- Decide in the side column (button) · was POST /api/tickets/decision · rust-tickets · test: tickets_others · window: dropped · DECISIONS "A question is kept in parts, listed at the top of My tickets as"
- Move, Close and Not now, a Jira move asked of you; Close is the ask of a merged subtask whose by-hand checks go to its story's For QA (button) · `POST /api/tickets/jiramove` · rust-tickets · test: tickets_jira · window: My tickets › Move · at once: Moving… · window: My tickets › Close · at once: Moving… · window: My tickets › Not now · at once: Sending…
- A ticket is needed: Open a ticket and Chat about it, on My tickets and on a chat's card; both open the New ticket chat (button) · `POST /api/newticket/needed/open` · rust-chat · test: newticket · window: My tickets › Open a ticket · window: My tickets › Chat about it · window: Chat › Open a ticket… · window: Chat › Chat about it
- A ticket is needed: Not needed, on My tickets and on a chat's card (button) · `POST /api/newticket/needed/dismiss` · rust-chat · test: newticket · window: My tickets › Not needed · window: Chat › Not needed
- A ticket is needed: Open the chat, on the line of an ask whose New ticket chat started (link) · `POST /api/chat/open` · rust-chat · test: newticket · window: My tickets › Open the chat
- The asks for a ticket (read) · `GET /api/newticket/needed` · rust-chat · test: newticket · window: My tickets › A ticket is needed · sends GET /api/newticket/needed
- Plan by itself (switch) · `POST /api/action ticket-plan-on` `POST /api/action ticket-plan-off` · rust-settings · test: settings · window: Settings › Plan by itself · sends POST /api/settings/set tickets.auto_plan
- Build by itself (switch) · `POST /api/action ticket-build-on` `POST /api/action ticket-build-off` · rust-settings · test: settings · window: Settings › Build by itself · sends POST /api/settings/set tickets.auto_build
- Fully automatic, all tickets (switch) · `POST /api/action ticket-full-on` `POST /api/action ticket-full-off` · rust-settings · test: settings · window: Settings › Fully automatic · sends POST /api/settings/set tickets.auto_full
- Comments, in the picked ticket's Detail and its Expand ticket (read) · `GET /api/tickets/comments` · rust-tickets · test: controls_own · window: My tickets › Expand ticket
- A picture in a ticket's description or comment shows small in its Detail and its Expand ticket; a press shows it large until Esc or a click outside (button) · no request · rust-tickets · test: controls_own · window: My tickets › Open image-1.png
- Draft under a question, the fold and Copy (read) · `GET /api/tickets/draft` · rust-tickets · test: tickets_instructions · window: My tickets › Draft · sends GET /api/tickets/draft?key=API-301&name=jira-comment-API-301.md
- Stages of a ticket, in the picked ticket's Detail (link) · `GET /api/map` · rust-serve · test: serve · window: My tickets › Stages · sends GET /api/stages
- Open terminal of your session on a ticket (button) · `GET /api/sessions/screen` · rust-sessions · test: session_page · window: My tickets › Open terminal · sends GET /api/sessions/screen
- Tick a step, in the picked ticket's Detail (switch) · `POST /api/tickets/steps` · rust-tickets · test: steps · window: My tickets › Tick a step
- Give a step to the other owner, its Agent or You word in the picked ticket's Detail (button) · `POST /api/tickets/steps` · rust-tickets · test: steps · window: My tickets › Give a step
- Done, on once every step of yours is ticked, in the picked ticket's Detail (button) · `POST /api/tickets/steps` · rust-tickets · test: steps · window: My tickets › Done
- Row Detail icon button, opens Detail for that ticket (button) · no request · rust-tickets · test: ticketdetail · window: My tickets › Open Detail for API-212
- page only: the sprint folds, the sort, Copy.

### Chats (side column)
- Chat, read the thread (read) · `GET /api/chat` · rust-chat · test: chats · window: Chat › the thread · sends GET /api/chat?id=ab12cd34
- Chat, open a chat (button) · `POST /api/chat/open` · rust-chat · test: chats · window: Chat › New chat · window: My tickets › Chat about API-40 · window: My PRs › Chat about api#221 · window: Sidebar › Chat about api · window: My PRs › Ask › · window: My PRs › Run in Chat
- Chat, Send (input) · `POST /api/chat/send` · rust-chat · test: chats · window: Chat › Send
- Chat, a chip of an empty thread, from the session's widget, sends its question (button) · `POST /api/chat/send` · rust-chat · test: chats · window: Chat › Chip
- Chat, a persistent quick-prompt chip near the composer sends its prompt even in active chats (button) · `POST /api/chat/send` · rust-chat · test: chats · window: Chat › Stand-up
- Chat, Send again and Start the session and send (button) · `POST /api/chat/send` · rust-chat · test: chats · window: Chat › Send again · window: Chat › Start the session and send
- Chat, a widget's button (button) · `POST /api/chat/widget` · rust-chat · test: chat · window: Chat › Post the note
- Chat, Chat about this and Dismiss close a widget (button) · `POST /api/chat/widget/close` · rust-chat · test: chat · window: Chat › Chat about this · window: Chat › Dismiss
- Chat, a question round's Accept recommended, Accept, Accept all, Undo and Send (button) · `POST /api/tickets/mark` · rust-chat · test: chatround · window: Chat › Accept recommended · window: Chat › Accept · window: Chat › Accept all (2) · window: Chat › Undo · window: Chat › Send
- Chat, Undo a message (button) · `POST /api/chat/undo` · rust-chat · test: newticket · window: Chat › Undo
- Chat, mark seen (read) · `POST /api/chat/seen` · rust-chat · test: newticket · window: Chat › the end of the thread
- Chat, model and effort (menu) · `POST /api/chat/model` · rust-chat · test: chats · window: Chat › Sonnet · sends POST /api/chat/model
- Chat, Stop (button) · `POST /api/chat/stop` · rust-chat · test: controls_own · window: Chat › Stop · at once: Stopping…
- Chat, Clear (an eraser icon in the head): ends the tab's session and opens a clean chat in the same tab (button) · `POST /api/chat/clear` · rust-chat · test: chats · window: Chat › Clear this chat · asks first · at once: Clearing…
- Chat, a tab's name (without "Chat · ") picks it and the × in its box hides it, its session running on (button) · no request · rust-chat · test: chats · window: Chat › Hide Chat
- Chat, ⌄ More chats lists every open chat; a pick opens it and its × hides it (button) · no request · rust-chat · test: chats · window: Chat › More chats · window: Chat › Open Chat
- Chat, Picture or file… opens the system's file dialog and attaches every file picked (button) · no request · rust-chat · test: chatattach · window: Chat › Picture or file…
- Chat, a picture's thumbnail shows it large until Esc or a click outside (button) · no request · rust-chat · test: chatattach · window: Chat › Open shot.png
- Ticket chat, the buttons a card shows (read) · `GET /api/ticketchat` · rust-chat · test: chats · window: My tickets › Chat about API-31, new messages · sends POST /api/chat/open
- New ticket, the draft (read) · `GET /api/newticket/draft` · rust-chat · test: newticket · window: Chat › the draft · sends GET /api/newticket/draft?chat=ab12cd34
- New ticket, Create it and Create anyway (button) · `POST /api/newticket/create` · rust-chat · test: newticket · window: Chat › Create it
- New ticket, Update (button) · `POST /api/newticket/update` · rust-chat · test: newticket · window: Chat › Update
- New ticket, Discard (button) · `POST /api/newticket/discard` · rust-chat · test: chatdraft · window: Chat › Discard · asks first
- New ticket, take a link off (button) · `POST /api/newticket/unlink` · rust-chat · test: controls_own · window: Chat › Remove a link

### Review queue
- Pause a running review (button) · `POST /api/action review-pause` · rust-reviews · test: reviews_queue · window: Review queue › Pause · at once: Pausing…
- Resume a paused review (button) · `POST /api/action review-resume` · rust-reviews · test: reviews_queue · window: Review queue › Resume · at once: Resuming…
- Stop a review (button) · `POST /api/action review-stop` · rust-reviews · test: reviews_queue · window: Review queue › Stop · asks first · at once: Stopping…
- Move up, Move down, drag (button; the window has no drag handle, its two buttons make the same move) · `POST /api/action queue-order` · rust-reviews · test: reviews_queue · window: Review queue › Move up · at once: Moving… · window: Review queue › Move down · at once: Moving…
- Reset to automatic order (button) · `POST /api/action queue-order` · rust-reviews · test: reviews_queue · window: Review queue › Reset to automatic order · at once: Resetting…
- Workers minus and plus, and the question before a raise (button) · `POST /api/action at-once` · rust-reviews · test: reviews_queue · window: Review queue › PR reviews: one worker less · at once: 1 · window: Review queue › PR reviews: one more worker · at once: 3 · window: Review queue › Add a worker · at once: 3
- Every worker is busy: how? (button) · `POST /api/action review-busy` · rust-reviews · test: reviews_queue · window: PR reviews › Wait at the front · at once: Queuing…
- Held pass, Open in my session (button) · `POST /api/usage/mine` · rust-switch · test: usage · window: Review queue › Open in my session · at once: Opening…
- page only: Copy as prompt of a held pass, the fold of Next.

### Repos
- Repos button, shows or hides the repos list; a new layout has it first on the right icon bar, closed (button) · reads the kept layout, no request · rust-switch · test: iconbar · window: Icon bar › Repos
- Panel close mark, closes any open side or bottom panel (button) · reads the kept layout, no request · rust-switch · test: panelclose · window: Repos › Close Repos
- Hide labels and Show labels on each icon bar (button) · reads the kept layout, no request · rust-switch · test: iconbar · window: Icon bar › Hide labels
- Automatic review, all repos (switch) · `POST /api/action auto-review-on` `POST /api/action auto-review-off` · rust-settings · test: settings · window: Settings › Automatic review · sends POST /api/settings/set auto_review.on
- Automatic review of one repo (switch) · `POST /api/action repo-auto-review-on` `POST /api/action repo-auto-review-off` · rust-settings · test: settings · window: Settings › Auto review acme/api · sends POST /api/settings/repos repo.set · window: Sidebar › Auto review, api · at once: flipped
- Environments of one repo (input) · `POST /api/settings/repos repo.set environments` · rust-settings · test: settings · window: Settings › Environments of acme/api · sends POST /api/settings/repos repo.set
- Pick a repo to narrow the lists (button) · reads `watched`, no request · rust-switch · test: myprs · window: Sidebar › web

### Recent
- page only: the timeline rows and the pager.

### Local terminal
- Terminal button (button) · no request · rust-window · test: terminal · window: Icon bar › Terminal
- Clear buffer (button) · no request · rust-window · test: terminal · window: Terminal › Clear the screen
- New terminal tab (button) · no request · rust-window · test: terminal · window: Terminal › New terminal
- Folder picker (button) · no request · rust-window · test: terminal · window: Terminal › New in folder

### Activity
- Kind and Repo filters, the pager (menu) · `GET /api/activity` · rust-check-loop · test: errors_health · window: Activity › Kind · window: Activity › Older
- Learned rules Undo, Move to Every repo, Dismiss (link) · `POST /api/activity/learned/undo` `POST /api/activity/learned/promote` · rust-sessions · test: activity · window: Activity › Undo · sends POST /api/activity/learned/undo · window: Activity › Move to Every repo · sends POST /api/activity/learned/promote · window: Activity › Dismiss · sends POST /api/activity/learned/promote

### Errors
- Errors button, opens the sheet (link) · `GET /api/errors` · rust-check-loop · test: errors_health · window: Icon bar › Errors: 2 open
- Acknowledge one, Acknowledge all (button) · `POST /api/errors/acknowledge` · rust-check-loop · test: errors_health · window: Errors › Acknowledge: GitHub rejected the token · window: Errors › Acknowledge all
- Logs folder (button) · `POST /api/action reveal-logs` · rust-check-loop · test: controls_own · window: Errors › Logs folder
- Support bundle (button) · `POST /api/action support-bundle` · rust-check-loop · test: errors_health · window: Errors › Support bundle
- Report a bug (link) · opens GitHub, no request · rust-check-loop · test: errors · window: Errors › Report a bug
- page only: Copy details, the severity and source filters.

### Health
- Check again (button) · `GET /api/health` · rust-check-loop · test: errors_health · window: Errors › Check again · sends GET /api/health?fresh=1
- Health sign in (button) · `POST /api/settings/sign-in` · rust-firstrun · test: errors · window: Errors › Sign in… · sends POST /api/settings/sign-in

### Logs
- Events and Errors tabs, Show older (read) · `GET /api/logs` · rust-check-loop · test: errors_health · window: Logs › Show older
- Show file (button) · `POST /api/action reveal-log` · rust-check-loop · test: errors_health · window: Logs › Show the file

### Sessions
- Sessions button, the sheet and its pager (link) · `GET /api/sessions` · rust-sessions · test: session_page · window: Icon bar › Sessions: 3 live sessions, 1 rogue · window: Sessions › Refresh Sessions
- End it on a red row (button) · `POST /api/action end-rogue` · rust-sessions · test: session_page · window: Sessions › End it · asks first · at once: Ending…
- Open terminal, Stop, End session and Export on a row: the same buttons as on a card (button) · `GET /api/sessions/screen` `POST /api/terminal/export` · rust-sessions · test: session_page · window: Sessions › api #212 · review, running · started 14:41, Reading the diff · Bash · sends GET /api/sessions/screen · window: Sessions › Stop · asks first · at once: Stopping… · sends POST /api/action review-stop · window: Sessions › End session · at once: Ending… · sends POST /api/action review-close · window: Sessions › Export · at once: Exporting…
- Stop a fix, conflict, check or rework session (button) · `POST /api/action pr-stop` · rust-sessions · test: page · window: Sessions › Stop · asks first · at once: Stopping… · sends POST /api/action pr-stop
- Stop a plan or build session (button) · `POST /api/tickets/stop` · rust-sessions · test: page · window: Sessions › Stop · asks first · at once: Stopping… · sends POST /api/tickets/stop
- End session when the job is done or it is a watch (button) · `POST /api/action session-end` · rust-sessions · test: page · window: Sessions › End session · at once: Ending… · sends POST /api/action session-end

### Usage
- Usage numbers and chart (read) · `GET /api/usage` · rust-settings · test: usage, usage_chart · window: Usage › Refresh Usage
- Usage mode (select) · `POST /api/settings/set` · rust-usage · test: usage · window: Usage › PR Watch may use · sends POST /api/settings/set usage.mode
- Usage follow line (switch) · `POST /api/settings/set` · rust-usage · test: usage · window: Usage › Follow the week's line · sends POST /api/settings/set usage.follow_line
- Usage resume (switch) · `POST /api/settings/set` · rust-usage · test: usage · window: Usage › Resume · sends POST /api/settings/set usage.resume
- Usage week stop (select) · `POST /api/settings/set` · rust-usage · test: usage · window: Usage › Stop PR Watch at, week · sends POST /api/settings/set usage.stop_week

### Terminal
- Typing in the terminal (input), now Allow input in the session's screen, which asks first; then the keys typed in the dialog go to the session · `POST /api/sessions/keys` · rust-sessions · test: sessions · window: Sessions › Allow input · asks first · DECISIONS "A session's terminal is your own"
- Resizing the terminal (read) · `POST /api/sessions/size` · rust-sessions · test: session_page · window: dropped · DECISIONS "A session's terminal is your own"
- Close (button) · hides the screen (was POST /api/terminal/close) · rust-sessions · test: session_page · window: Sessions › Close the screen
- Export (button) · `POST /api/terminal/export` · rust-sessions · test: session_page · window: Sessions › Export · at once: Exporting…
- End session (button) · `POST /api/action review-close` · rust-reviews · test: status_runs · window: Sessions › End session · at once: Ending…

### Menu-bar panel
- Quit, Open the dashboard, Settings, Sessions, Logs, Errors (button) · the app and links, no request except the words of the cards above · rust-serve · test: serve · window: Menu-bar panel › Quit PR Watch · sends PR Watch quits · window: Menu-bar panel › Open PR Watch · sends the window shows My PRs · window: Menu-bar panel › Settings… · sends the window shows Settings · window: Menu-bar panel › Sessions · sends the window shows Sessions · window: Menu-bar panel › Logs · sends the window shows Logs · window: Menu-bar panel › Errors · sends the window shows Errors
- Notifications and Working hours rows (switch) · same words as the header and Settings · rust-settings · test: settings · window: Menu-bar panel › Notifications · sends POST /api/action notify-off · window: Menu-bar panel › Working hours · sends POST /api/action hours

### Page, reads and reports
- The state of every card (read) · `GET /api/status` · rust-serve · test: serve · window: dropped · DECISIONS "The window is drawn in Rust with egui on macOS, Windows and Linux, with no browser in it"
- Live changes (read) · in-process WAL and data_version watch (was GET /api/stream) · rust-backend · test: serve · window: dropped · DECISIONS "The window is drawn in Rust with egui on macOS, Windows and Linux, with no browser in it"
- A page error reported (read) · was POST /api/page-error · rust-check-loop · test: errors_health · window: dropped · DECISIONS "The window is drawn in Rust with egui on macOS, Windows and Linux, with no browser in it"

## Replaced
### The old Settings dialog (index.html), now /settings
- Search settings (input), now Find on /settings · opens /settings · rust-install · test: settings_page · window: Settings › Search settings · sends GET /api/settings/fields?find
- Section list (link), now the section links on /settings · opens /settings · rust-install · test: settings_page · window: Settings › Reviews
- Theme tiles (button), now General then Theme · `POST /api/ui` · rust-serve · test: serve · window: Settings › Dark theme · window: Settings › Reduce animations
- Every field and Save (button), now Save of each section · `GET /api/config` `POST /api/config` · rust-settings · test: settings · window: Settings › Auto-fix · sends POST /api/settings/set auto_fix.on
- Check (button), now Check of each section · `POST /api/config` · rust-settings · test: settings · window: Settings › Check GitHub access · sends POST /api/settings/github/access
- Discard (button), now a section shows what is saved until Save · no request · rust-install · test: settings_page · window: dropped · DECISIONS "Settings checks each field with the rules Save applies"
- Undo last save (button), now Undo of each section · `GET /api/config/undo` `POST /api/config/rollback` · rust-settings · test: settings · window: Settings › Undo last save · asks first
- Take the tour (link), now Take the tour on /settings · opens the page's tour · rust-install · test: settings_page · window: dropped · DECISIONS "(Retired 2026-11-23) The tour follows the page"
- Re-run setup (link), now Re-run setup on /settings, opens /setup · opens /setup · rust-install · test: settings_page · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- Uninstall (button), now Uninstall on /settings · `POST /api/setup/uninstall` · rust-install · test: install · window: Settings › Uninstall · asks first
- Rule lines, Add rule, the effective grid (input), now Repos and rules then Effective settings · was POST /api/rules/check · rust-settings · test: controls_own · window: Settings › + Add rule
- Add them for me (button), now Permission rules then Add them for me · was POST /api/setup/rules · rust-settings · test: settings · window: Settings › Add them for me · sends POST /api/settings/ai-provider/rules
- Open on your phone (switch) and its link, now Phone then Open on your phone · GET /api/phone POST /api/phone deleted · rust-backend · test: serve · window: dropped · DECISIONS "(Retired 2026-12-01) Phone access is Same Wi-Fi only."
- Team presets, Use (button), now Team presets then Use · `GET /api/presets` (was POST /api/presets/preview) · rust-settings · test: settings · window: Settings › Use · sends POST /api/settings/repos preset.use
- Team presets, + Add preset, + Add from your config, Edit, Duplicate, Remove, Save (button), now Repos & rules then Team presets · was POST /api/presets/save, /api/presets/delete · rust-switch · test: settings_screens · window: Settings › + Add preset · sends POST /api/settings/repos preset.open · window: Settings › Duplicate · window: Settings › Remove preset · asks first · sends POST /api/settings/repos preset.delete
- Reference repos, a row per reference with ×, the folder field with Add, Pick from GitHub… and Fetch now (button), now Repos & rules then Reference repos, right after Repos · `GET /api/refs` (was POST /api/refs/fetch) · rust-switch · test: settings_screens · window: Settings › Fetch now · sends POST /api/settings/repos refs.fetch · window: Settings › Remove decisions · sends POST /api/settings/repos refs.drop · window: Settings › Pick from GitHub… · window: Settings › Add a reference: folder or Confluence page · sends POST /api/settings/repos refs.add
- Reviewer groups: Groups › under Ask for reviewers, a repo added in a group editor (button) · no request · rust-settings · test: settings · window: Settings › Groups › · window: Settings › Add a repo to this group
- A group or preset opened while another one's editor holds unsaved changes: Discard them and Cancel, under that editor (button) · no request · rust-settings · test: settings · window: Settings › Discard them · asks first
- Your instructions, Add, Edit, Remove (button), now AI provider then Your instructions · `GET /api/tickets/instructions` `POST /api/tickets/instructions/add` `POST /api/tickets/instructions/edit` `POST /api/tickets/instructions/remove` · rust-tickets · test: tickets_instructions · window: Settings › Add text · window: Settings › Remove · asks first
- Your learned rules, Edit, Remove (button), in AI provider then Your instructions · `POST /api/tickets/instructions/learned/edit` `POST /api/tickets/instructions/learned/remove` · rust-sessions · test: settingstools · window: Settings › Edit learned rules · window: Settings › Remove learned rules · asks first · sends POST /api/tickets/instructions/learned/remove
- Sessions run on (menu), in Settings › AI provider · `POST /api/settings/set` · rust-settings · test: settings · window: Settings › Sessions run on · sends POST /api/settings/set sessions.cli
- When usage runs out, go on with the other provider (switch), in Settings › AI provider · `POST /api/settings/set` · rust-settings · test: settings · window: Settings › When usage runs out, go on with the other provider · sends POST /api/settings/set sessions.usage_fallback
- Provider rules, + Add rule (menu), in Settings › AI provider · `POST /api/settings/set` · rust-settings · test: settings · window: Settings › + Add rule, AI provider · sends POST /api/settings/set sessions.provider_rules
- Claude Code sign in (button), in Settings › AI provider · `POST /api/settings/sign-in` · rust-firstrun · test: settings · window: Settings › Sign in, Claude Code · sends POST /api/settings/sign-in
- Antigravity sign in (button), in Settings › AI provider · `POST /api/settings/sign-in` · rust-firstrun · test: settings · window: Settings › Sign in, Antigravity · sends POST /api/settings/sign-in
- Sign-in send code (button), in Settings › AI provider · `POST /api/settings/sign-in/code` · rust-firstrun · test: settings · window: Settings › Send code · sends POST /api/settings/sign-in/code
- Sign-in send Enter (button), in Settings › AI provider · `POST /api/settings/sign-in/code` · rust-firstrun · test: settings · window: Settings › Send Enter · sends POST /api/settings/sign-in/code
- Sign-in cancel (button), in Settings › AI provider · `POST /api/settings/sign-in/cancel` · rust-firstrun · test: settings · window: Settings › Cancel · sends POST /api/settings/sign-in/cancel
- GitHub token, Save and Create a token ↗ (input, button, link), in Settings › GitHub · `POST /api/settings/github/token` · rust-settings · test: settings · window: Settings › Save, GitHub token · sends POST /api/settings/github/token · window: Settings › Create a token ↗, GitHub
- Start in my session (menu), now Tickets then Start in my session · `POST /api/tickets/instructions/mine` · rust-tickets · test: tickets_instructions · window: Settings › Skill for Start in my session
- Jira moves, the lists and Read again (menu), now Tickets then Jira moves: the status boxes are text, the project's statuses and Read again are under them · `GET /api/tickets/jiramoves` `POST /api/tickets/jiramoves/read` · rust-switch · test: settings_screens · window: Settings › Read again
- Usage rows (read), now Usage then Your plan's numbers: the share, your plan's numbers, a row per kind · `GET /api/usage` · rust-switch · test: settings_screens · window: Usage › Refresh Usage
- Usage chart (read), now Usage then Read my plan's usage, under the kinds: Week and Day in a dropdown (select), no request of its own · `GET /api/usage` · rust-switch · test: usage_chart · window: Usage › Read my plan's usage · sends POST /api/settings/set usage.read
- Add a repo, with suggestions (input), now Repos and GitHub access on /settings · /api/setup/repos is not served; /settings reads GitHub itself · rust-install · test: settings_page · window: Sidebar › Add repo · sends POST /api/repos/add
- How a skill works and Show file (button), now AI provider then How it works · /api/setup/skill and /api/setup/reveal-skill are not served; now POST /settings/ai-provider/how and /settings/ai-provider/reveal · rust-install · test: settings_page · window: Settings › How it works · sends GET /api/settings/ai-provider/how?name=prw-pr-review · window: Settings › Open SKILL.md · sends POST /api/settings/ai-provider/reveal
- The ticket board's picture (read), now Claude Code then Ticket board · /api/setup/board-preview is not served; the picture is in the page · rust-install · test: settings_page · window: dropped · DECISIONS "One optional extra: ticket-workflow"
- Jira site, email, token and Test (input), now Jira then Test and Save · /api/setup/jira is not served; now POST /settings/jira/test and /settings/jira/login · rust-install · test: settings_page · window: Settings › Test · sends POST /api/settings/jira/test · window: Settings › Save · sends POST /api/settings/jira/login
- Banner, Undo last save (button), now Undo of each section on /settings; the banner keeps Open Settings · opens /settings · rust-install · test: settings_page · window: Settings › Undo last save · asks first · sends POST /api/config/rollback

### The old setup screen (setup.html), now /setup
- The checks and Check again (button), now the checks of /setup · /api/setup/state is not served; now GET /setup/before · rust-install · test: first_run · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- Fix, Log in, Add scopes (button), now Fix and Log in on /setup · /api/setup/fix and /api/setup/login are not served; now POST /setup/fix and POST /setup/login · rust-install · test: first_run · window: dropped · DECISIONS "PR Watch calls the Jira and GitHub APIs itself, with a token you paste in the app, and needs neither acli nor gh (2026-12-08)."
- Welcome GitHub token, Save and Create a token ↗ (input, button, link) · `POST /api/settings/github/token` · rust-firstrun · test: welcome · window: Welcome › Save, GitHub token · sends POST /api/settings/github/token · window: Welcome › Create a token ↗, GitHub
- Import its settings (button), no control on /setup · /api/setup/import is not served; `prw install --switch`, which the app runs at its first start, takes what you set per PR from the old state once (config.json, presets and the rest are read in place) · rust-switch · test: switch · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- The repo list, search and Add by name (input), now the repo picker of /setup · /api/setup/repos and /api/setup/readable are not served; now GET /setup/repos, GET /setup/search and POST /setup/add · rust-install · test: first_run · window: Sidebar › Add repo · sends POST /api/repos/add
- Your team, Use it and Undo (button), now Your team on /setup · `GET /api/presets` (was POST /api/presets/preview) · rust-settings · test: settings · window: Settings › Use · sends POST /api/settings/repos preset.use
- The options: name, limits, hours, skills, sessions, Jira (input), now Settings after the first run · /api/setup/jira and /api/setup/skill are not served; now /settings · rust-install · test: settings_page · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- Install and Save and reinstall (button), now Start watching on /setup · /api/setup/install and /api/setup/progress are not served; now POST /setup/start · rust-install · test: first_run · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- Back, Next, the stepper, Cancel (button), now Back on /setup · no request; now POST /setup/back · rust-install · test: first_run · window: dropped · DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest"
- Uninstall PR Watch (button), the same as Uninstall on /settings · `POST /api/setup/uninstall` · rust-install · test: install · window: Settings › Uninstall · asks first
- Welcome, Pick the default provider (button), Use Claude Code and Use Antigravity · `POST /api/settings/set` · rust-install · test: first_run · window: Welcome › Use Claude Code · sends POST /api/settings/set sessions.cli · window: Welcome › Use Antigravity · sends POST /api/settings/set sessions.cli
- Welcome, No AI provider signed in (button), Open Settings › AI provider · opens /settings · rust-install · test: first_run · window: Welcome › Open Settings › AI provider

## Missing

## Built
Built by part 10 (`prw/tests/usage_chart.rs`, `prw/tests/controls.rs`):
- Replaced › Usage chart: the week's use in a point every 15 minutes (kept by each check), `GET /api/usage` sends `chart` (the budget line, the go-on line, the use, the zig-zag from now at the usual pace, where the week runs out and where the line catches up, with the words under them), and Settings › Usage draws the Week and the Day; the check that Missing is empty is `nothing_the_page_needs_is_missing`
Built by part 9 (`prw/tests/switch_app.rs`):
- The page opens the new screens: the gear, `#settings` and `#settings/<section>`, Re-run setup and My tickets' Connect Jira leave the page for `/settings`, `/settings/<section>` and `/setup` with the token; the old Settings dialog, Team presets manager and `dashboard/setup.html` are gone with the components only they used; the tour's Settings chapter is the gear's two stops
Built by part 8 (`prw/tests/switch.rs`, `prw/tests/act_switch.rs`):
- Replaced › Import its settings: `prw install --switch` takes the old state once, at the app's first start or by hand: the LaunchAgent booted out and its plist removed, the old tmux server ended once no session works, the release's skills over the old copies (your edits stay), the hook and the permission rules in prw's words, wait marks, merge-after marks, each PR's Auto-fix and Auto-push and your final marks on findings copied into pr-watch.db (the lock, the timer and the Mac marks are not); `switch-version` and `switch-time` are kept in the memory table
Built by part 7 (`prw/tests/settings_screens.rs`, `prw/tests/controls_own.rs`):
- Settings › Repos & rules › Team presets: + Add preset, + Add from your config, Edit, Duplicate, Remove and the editor (title, host, Jira team, working hours, check interval, a line per repo `owner/name | short name | host | off | why`, an error under its field, a change made in another tab told before it is lost); `GET /settings/repos/presets`, `POST /settings/repos/presets/save`, `/delete`
- Settings › Repos & rules › Reference repos: right after Repos, a row per reference with when it was fetched, what it reads and ×, a folder field with Add, Pick from GitHub…, and Fetch now (`POST /settings/repos/refs/fetch`)
- Settings › Usage: Your plan's numbers (the share, your plan's own numbers, the head line, what waits, a row per kind) loaded with the section (`GET /settings/usage/numbers`)
- Settings › Tickets › Jira moves: the project's statuses and when they were read, and Read again (`GET /settings/tickets/statuses`, `POST /settings/tickets/statuses/read`)
- Wait for someone, the Jira comments of a story, Stop, taking a link off a new ticket, the rules' check and the Logs folder each have a test of their own (`controls_own`); they cover what the code already did and could not fail first
Built by part 6 (`prw/tests/status_runs.rs`, a line added to `reviews_private.rs`):
- PRs, My PRs › What it did, the run picker: `GET /api/runs?repo=&pr=` lists the PR's passes newest first as `{runs: [{at, head, outcome, tone, findings, kind}]}` and `&at=` gives one as `{run: {title, steps, did, startedAt, endedAt, head, outcome, tone, findings, kind}}` (400 for a name that is not one or a time that is not one, 404 for no such run); a pass keeps its steps and rows (the tool calls of its session, a repeat merged, PR Watch's own words as bookkeeping) and is saved at its end, its stop or its release
- PRs, My PRs: a running card carries its steps in `background.progress` {step, of, name, detail, waiting, actions, steps, did, changedAt}; a finished card whose session closed carries `past.reviewed` {steps, title, did, startedAt, endedAt, head}, left out when the pass was stopped (the card says it stopped early)
Built by part 5 (`prw/tests/status_threads.rs`):
- PRs › Approve again: `pr.approvalDropped` is the head at which a pass put its lock over your approval (a Full review), until GitHub counts an approval of yours again, a pass offers the approval (Approve) or your change request stands; the press (`POST /api/approve`) takes that head too, and refuses while a review runs on the PR or your change request stands
- My PRs › Switch session, Stop telling, Tell again, Start a fix session, Give it to a session (thread-tell): `pr.thread.tell` {state (started, telling, stopped, off, none), name, session, ours, ticket, number, branch, ids, told {at, status}, also, menu} and `pr.thread.owners` {item id or check: sent, on it, approval, stuck, waits (with acts and ids on the first of a kind that asks something, comment on a teammate's comment)}; what a session heard of a PR is kept with its time (`toldat`)
Built by the switch item:
- conflict-solve: Solve on a conflict's row (My PRs)
- hours: the working hours in the interval picker (header)
- pause-note-seen: Got it and Back to on the pause note (header)
- take-watcher: Run it from here on the banner (header)
- thread-autopush: a PR's own Auto-push switch (My PRs)
- check-rerun: Re-run on a failing check's row (My PRs, PRs), with ci.failing as rows {name, required, url, at, run}
Built by part 4 (`prw/tests/status_sessions.rs`, `usage.rs`):
- Sessions: the whole sheet as `{rows, page, pages, total, live, rogue, path}`, a `can` per row (Open terminal, Stop or End session by the kind and state, Export, End it), live rows first, a host nothing owns in red; End it sends the row's `tmux` (its host's name)
- PRs, My PRs: `pr.live` (the line of the session working on the PR: fix, who, doing, now, busy, text) and `pr.past` (a closed review session: at, startedAt, session, open), so Reopen terminal, Export and End session show
- Review queue: Open in my session of a held pass (`POST /api/usage/mine`): your own session in your folder of the repo, no guard, started with `queued.usageWait.prompt`
Built by part 3 (`prw/tests/status_reviews.rs`, `usage.rs`, `pr_push.rs`):
- PRs, My PRs: `status.background` (active, why, running, runs by queue, atOnce, atOnceMost), so Review now, Go first and the workers' steppers are drawn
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
