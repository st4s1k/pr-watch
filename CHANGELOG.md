# Changelog

Newest first. The changes since the last release sit on top under "## Unreleased": one "### <title>" each,
then one to four bullets that start with **Added**, **Changed** or **Fixed**. `bin/release.sh vX.Y.Z` writes that
section to `changelog/vX.Y.Z.md` under "## vX.Y.Z · YYYY-MM-DD", takes it off this file and adds the release's line
under its month: `- [vX.Y.Z](changelog/vX.Y.Z.md) · <date> · <its ### titles joined by "; ">`. That file is the
release's notes on GitHub, and the dashboard shows it before an update and in "What's new". The sections from before
the first release ("## <date> · <title>") are in `changelog/<date>.md`, one file per day. Each entry follows the
writing-std skill (`skills-prw/writing-std/`). A check (`prw-dev run check`) fails on a line with no file, a file with
no line, or a file whose first heading differs from its line.

## Unreleased

### Split crates/adapters/src/github.rs

- **Changed** Nothing changes for you. `GithubApi` now delegates host, actions, batch, branch, and release calls to helper types under `crates/adapters/src/github/`, cutting `github.rs` from 1412 to 777 lines.

### Remove the unused dependencies of prw-settings

- **Changed** Nothing changes for you, only an internal cleanup. Removed the unused `num-traits` dependency from `prw-settings`.

### Split `LearnedRules::apply_ops` into smaller functions

- **Changed** Nothing changes for you, only internal code. `LearnedRules::apply_ops` dropped from 180 lines to 31 lines, with op handling moved into `LearnedBatch` (biggest function now 58 lines).

### Updated dashboard user docs to match the current app

- **Changed** Nothing changes in the app. Five pages under `docs/using/` now match the current window.
- **Fixed** Updated the owner line text, the `Update <KEY>` button, and the `+` attach menu in `docs/using/README.md`.
- **Fixed** Updated the Models this week columns, the Watch model note, and the closed-panel poll counts in `docs/using/activity/README.md`.
- **Fixed** Updated failing check pills, Merged today links, and filled card dots in `docs/using/cards/README.md` and `docs/using/my-prs/README.md`.
- **Fixed** Clarified thread folding in `docs/using/my-prs/README.md` and per-repo Auto review scope in `docs/using/repos/README.md`.

### PR Watch has a new app icon

- **Changed** PR Watch, PR Watch Plus, and PR Watch Dev now use a flat radar P logo on a rounded tile. Standard is white on blue with an amber ping dot. Plus uses an amber plus on violet, and Dev uses amber with white `</>` on dark slate.
- **Changed** The menu bar icon now uses the monochrome radar P.

### Your own PRs still get automatic private reviews when a repo turns auto review off

- **Fixed** Your own PRs now start automatic private reviews even when a repo turns off auto review or sets `review_level` to `none`.
- **Fixed** When automatic private review is off for a PR, its card no longer blames the review. App-opened drafts then mark themselves ready without waiting.

### My PRs with hundreds of PRs scrolls as smoothly as with ten

- **Fixed** My PRs stays smooth when you have hundreds of open PRs. Before, every story and PR in the list was drawn again in each frame, also those far out of view.

### Inline code uses 11 pt text with taller lines

- **Changed** Inline code in chats, ticket descriptions, comments, and PR details now uses 11 pt text with 2 px taller lines. Every character, including `y` and `_`, stays inside its box, and stacked boxes stay 2 px apart.

### My tickets

- **Fixed** Clicking a PR link in My tickets or Linked PRs now opens that PR inside PR Watch. Open PRs open in My PRs, teammate PRs open in Reviews, and merged PRs open in My PRs.
- **Fixed** My tickets now fills the full width of its pane instead of stopping at 1080 px.

### Updated docs and skills to match the current app

- **Changed** Updated user docs and `README.md` to match current screens, settings, and Windows support.
  Pages across `docs/using/`, `docs/reviews/`, `docs/configuration/`, `docs/install/`, `docs/troubleshooting/`,
  `docs/how-it-works/`, and `docs/development/` now match the app.
- **Changed** Updated `prw-jira-ticket`, `prw-pr-implement`, `prw-pr-fix`, `prw-pr-check`, `prw-pr-conflict`,
  and `prw-ticket-workflow`. Their docs now match current command exit codes, guard rules, Auto-fix routing,
  and Auto-rebase checks.

### Checks skip git fetch for waiting build sessions when main has not moved

- **Changed** A check with a ticket's build session waiting ends about 2 seconds sooner when `main` has not moved.

### Windows test fixes on befb0c1

- **Fixed** Links beside labels in horizontal rows now align with the label on Windows at every display scale.
- **Fixed** Nine Windows-only test failures from path separators, open database handles, awake-clock offsets, and Unix-only file links.

### Taking off a reviewer that GitHub keeps says so

- **Fixed** Pressing `×` on a reviewer that GitHub keeps, such as a CODEOWNER, now leaves them in Reviewers. PR Watch shows a note explaining why instead of claiming they were taken off.

### A moved ticket's session guard checks the new repo

- **Fixed** Moving a ticket to another repo now removes the old session folder before restarting.
  The session guard checks the new repo and session folder instead of blocking them.

### Deleting an unreadable config.json clears its critical error

- **Fixed** Removing an unreadable or broken `config.json` now clears its critical error in Errors right away.

### Fresh connections after Mac sleep

- **Fixed** Jira and GitHub calls no longer hang on stale connections after the Mac wakes from sleep.

### Follow CLAUDE_CONFIG_DIR for hooks, permissions, and skills

- **Fixed** PR Watch now writes its hook, permission rules, and skills into `CLAUDE_CONFIG_DIR` when set. Existing hooks and skills in `~/.claude` stay until you remove them.

### Resuming a ticket with an unreadable session

- **Fixed** Resuming a ticket at Building or Testing whose only session record cannot be read now starts a Build
  session instead of a Plan session. Its card also says Resume starts a new one.

### Stacked ticket folders move onto amended bases

- **Fixed** A stacked ticket folder now moves cleanly onto its base branch after the base PR amends.
  Previously, PR Watch tried to rebase the old base commit and stopped on a conflict.
  It now sets your tracked edits aside, detaches onto `origin/<base>`, and brings those edits back.
  Folders with commits of their own still rebase onto `origin/<base>`.

### Answering a question on a parked ticket unparks it

- **Fixed** Answering a question on a parked ticket now unparks the ticket and resumes its ended session.

### Your session on a PR whose base just merged is told to move only its own commits

- **Fixed** When your session holds a PR whose base PR just merged, PR Watch now tells it to run
  `git rebase --onto origin/main <old head>` instead of a plain rebase. Your session no longer gets
  conflicts from the merged PR's old commits or a deleted base branch.

### Support file hides plain-word repo names in more log lines

- **Fixed** The support file now hides a plain-word repo name in settings rename lines, unread check lines, and unreadable origin errors. It also matches repo names and logins without letter case, hides secret-like reference page titles, and hides Windows home paths with either slash.

### A moved ticket's old checkout whose removal was cut off is removed at the next check, and a move back never starts in it

- **Fixed** PR Watch can quit while it removes the old checkout of a ticket that moved to another repo. The next check now finishes that removal, and a ticket you move back starts in a new, whole checkout. Before, a half-emptied folder stayed on your disk for good, and a move back started its session among deleted files. A ticket you move back during the removal now waits for it to end. A file you changed in such a folder stays, and PR Watch says where.

### Ticket Detail shows who holds it and its whole title, and ticket rows waste no room

- **Fixed** Ticket Detail now shows who holds a ticket, what it waits for, its blocked line, and a two-line title. The Linked PRs fold now shows only the merged count as its hint, and Stages uses the shared button.
- **Fixed** Ticket rows now measure columns from visible rows only and keep reminder times together. Row icons and dots now align with their lines, and the Chat unread dot sits on the worded button's top right corner.

### A day's log is no longer lost when its archiving stops half way, and one bad log no longer stops the daily clean-up

- **Fixed** Once a day PR Watch archives the logs of the day before. When that stopped half way, for example on a full disk, the day was gone from Logs for good. Now the next try archives it. An archive that was already damaged shows the lines before the damage.
- **Fixed** One log that cannot be read no longer stops the other logs and the rest of the daily clean-up. The message names the log and the reason. One unreadable character in a log no longer hides its whole day.

### `ticket-workflow uninstall` removes the login item

- **Fixed** `ticket-workflow uninstall` now tells the running app to remove its login item before quitting.
  When the app is not running on macOS, it prints how to turn the login item off in System Settings.

### Checks stop at once when the database is busy

- **Fixed** When PR Watch's database is busy, a check now stops at once and logs one error instead of waiting and failing on every PR.

### The words in every text field stand in its middle
- **Fixed** Words in every one-line text field now sit centred in height, lined up with the label beside them.

### The scroll bar keeps its own lane and Welcome grows to the window

- **Fixed** The scroll bar now keeps a lane of its own: it no longer covers checkboxes, fields or the close ×, and its handle is a quiet grey instead of full-strength text.
- **Fixed** Welcome now grows with its rows up to the window height and shows a scroll bar when they run past it, so the last row is always reachable.

### Aligned opened PR points and kept facts whole

- **Fixed** Opened PR points, clear lines, and heads-up notes now align under their fold. Whole facts stay together, PR keys show a space, and Stages matches Chat.

### A long chat with an open draft opens at its last message

- **Fixed** A long chat with a ticket draft now opens at its last message instead of stopping a few lines above it.

### Send on one finding keeps earlier told findings

- **Fixed** Pressing Send to my session on one finding no longer makes other findings your session already has look untold.

### Conflict, check and fix sessions wait for the AI plan's reset with their PR

- **Fixed** A conflict, check or fix session now waits for the AI plan's reset, or hands over to the other AI program.
  Its PR stays in its state until the limit passes after the reset.

### Clearer Settings headings and one name for Auto review

- **Fixed** Page titles in Settings, Usage, and Welcome are now 18 px, larger than section headings. Folds inside Settings use body size in every theme. Chosen sections fill the full list width with no border, and the Rules tab drops its repeated heading. Undo now puts "Only these change:" on its own line.
- **Changed** The `auto_review.on` switch is now called "Auto review" across Settings, the menu bar panel, logs, and docs.

### Merged today links each PR by its number

- **Changed** Under Merged today, each PR links from its repo and number on line two, and the title is plain words.
- **Fixed** Narrow Merged today rows cut long repo names first and align their heading links and refusals. Queue worker counts align, folded review bands drop the leading dot, and review cards say "Changes asked". Recent now spaces PR keys and keeps the arrow on the same line.

### A waiting subtask whose plan could not start is tried again, and one given to someone else is not planned

- **Fixed** When a waiting subtask's turn comes and its plan cannot start, PR Watch now tries again every 10 minutes. The same holds for a ticket that is yours again. Its row says "Planning · PR Watch" until a session is on it. Before, nobody tried again, and the ticket went to Stopped after an hour. A subtask that is a teammate's by then goes to Not yours. Before, a plan could start on it.

### Refused a story wait while Jira has not named the story

- **Fixed** PR Watch now refuses a wait on the whole story while Jira has not named the ticket's story. Before, the mark went under the subtask alone, so Auto-merge could still merge sibling PRs. Try again after the next check, or wait on that PR alone without `--story`.

### A rebase comment and a refused update now name every file

- **Fixed** A PR comment after a rebase now names every changed file instead of stopping after five.
  When a list exceeds GitHub's 65,536-character comment limit, it names whole files until space runs out and explains why.
- **Fixed** A refused update now lists every uncommitted file instead of stopping after five.
  The update dialog scrolls long answers so Done stays in view.

### Accurate help text for solving conflicts and failing checks

- **Fixed** The **Solve conflicts by itself** setting now says it starts its own session and PR Watch pushes. The **My PRs** guide no longer ties your PR's check session to **Look into failing checks**.

### When PR Watch cannot read its list of pull requests, the check leaves your tickets, their questions, claims and Jira statuses as they are

- **Fixed** A check that could not read PR Watch's own list of pull requests took it for "no pull request". It could then close a ticket's open questions or move a ticket in Jira while its PR was still a draft. It could also start a session again for finished work. A turn of the top Fully automatic switch could be lost for the open PRs. Now those steps wait for a check that can read the list, and the log says so.

### Set aside says that your files are set aside, not thrown away

- **Fixed** The answer to **Set aside** said "unsaved changes thrown away", but PR Watch keeps the files in a git stash until the PR merges. It now says "leftover files set aside". A PR whose rebase stopped on leftover files now names the buttons its menu has, **Set aside** and **Keep**. When PR Watch cannot read a PR or its findings, a press on its card says so, and what comes next. Before, it could say that the PR is not one of yours.

### Usage pace gate and charts share one owner for follow anchor, calendar percent and workday cap

- **Changed** Nothing changes for you, only internal cleanup. `follow_anchor`, `calendar_pct`, `WEEK_SECS`, and `Limits::workday_cap` now live in `limits.rs` instead of being repeated across `hold.rs`, `sourcechart.rs`, and `day.rs`.

### When Jira answers with no tickets or refuses your login, My tickets and the check say that, not that Jira did not answer

- **Fixed** When Jira suddenly answers with no tickets, the title of My tickets now says "Jira answered with no tickets", with the time. PR Watch keeps the last list until Jira has answered so for 15 minutes, and **Errors** says so. The check's **Read Jira** step also says when Jira refused your login, or when the read failed for another reason. Before, they all said "Jira did not answer".

### Log failed database opens during review reads

- **Fixed** A failed database open during a review read now writes a line to `actions.log` naming the PR and the error.
  Before, the failure stayed silent, so the read fell back to the PR's newest commit without a trace.

### While PR Watch can't reach GitHub, it no longer reports "Update check failed" too

- **Fixed** While PR Watch waits for GitHub, for example with the VPN off, its own update check and automatic update now wait too. They go on by themselves when GitHub answers. Before, Errors got the warning "Update check failed" on top, again every 30 minutes. **Check for updates** and **Update** still work at once when you press them.

### One place says how often PR Watch checks now

- **Fixed** The `/api/summary` interval now uses the same default and 30 s minimum as the checker loop.

### A git command PR Watch stops at its time limit no longer leaves a lock file that blocks the folder for good

- **Fixed** When a git command passes its time limit, PR Watch asks it to end and waits 2 s before killing it. Git then removes its own `index.lock`. Before, that file could stay, and later git writes in the folder failed until you deleted it by hand.

### Unreadable records no longer drop PR owners or restart closed reviews

- **Fixed** A PR whose stored picture cannot be read now keeps its build session as owner instead of moving away. A closed review whose stored pass cannot be read is no longer started again when its window closes.

### A ticket's second-repo session waits when PR Watch cannot read its note

- **Fixed** A ticket's plan can name a change in a second repo, which gets its own session. When PR Watch could not read what it keeps about that session, it took it for a new one. It told the session Build it a second time, or started one although the repo's PR was open. The ticket could also move on before the second repo had its PR. Now both wait for the next check, and the log says what could not be read.

### PR Watch deletes its own old comment on a merged or closed PR once, not again at every check

- **Fixed** PR Watch takes down its own comment about a conflict or failing checks when a teammate's PR is merged or closed. It now asks GitHub for that once. Before, it sent the same delete again at every check, for up to a week per PR. GitHub limits such calls. A comment that GitHub refuses to take down is still tried again.

### Removed unused driver methods from GitHub, Jira and CLI traits

- **Changed** Nothing changes for you. Removed unused trait methods and helper functions from the
  GitHub, Jira and CLI drivers. The Jira parent and description commands now call `edit_ticket`
  directly with the same request body.

### The span log writes no branch name when a check reads base branches

- **Fixed** When a check reads the tip of a PR's base branch, `spans.log` now writes the read as `"base"`, without the branch name. Before, it wrote the branch name there, so a support bundle kept it readable. The check panel still shows the branch name.

### The copy of your Claude settings stays a full week

- **Fixed** The copy PR Watch makes in `backups` before it changes `~/.claude/settings.json` now stays for a week from the day it was made. Before, on a Mac, settings you had not touched for a week lost that copy at the same start or the next one. Other files in that folder are left alone.

### A parked ticket at Local work says how to go on, instead of naming a Stop it does not have

- **Fixed** A ticket parked at Local work now says "Do the part by hand, then close it in Jira", on its card and in Health. Before, both sent you to a Stop that this step does not have. The card of any other parked step with no Stop, such as an open PR, now says what it waits for. Health says whether that step waits for you or goes on by itself.

### Closing a ticket with nothing to code in Jira ends its Local work

- **Fixed** A ticket at Local work with nothing to code and no PR now goes to Done when you close it in Jira and no session works on it. Before, it stayed at Local work for good. A fix you asked for while Jira still says Done gets its Local work session first. When what PR Watch stored about a PR cannot be read, the ticket stays and the log names that PR.

### The word to finish, the moved-base line, your ticks and your Fully automatic choice on a ticket are kept when PR Watch cannot read them for a moment

- **Fixed** When PR Watch cannot read what it kept about a ticket, it waits for the next check. The session is still told to finish its merged ticket, and still told that its folder moved. A tick you press is refused, so your other ticks and the owners you set stay. A ticket where you turned Fully automatic off gets no automatic fix or push. Before, one failed read was enough to lose each of these.

### An update that waits because config.json does not read says so on the Update page, and Errors names a config.json without read rights

- **Fixed** With auto-update on, a new version that waits because `config.json` does not read now shows in the top bar with the reason. It still installs by itself once the file reads. A `config.json` PR Watch has no right to read is now a critical error in Errors. Before, nothing said that the update waited, and Errors left the unreadable file out.

### Words typed after the rules changed go to no other rule, and Escape sends nothing

- **Fixed** In **Settings › Repos & rules**, an author you type is no longer saved to another rule when the list changes meanwhile. When another rule takes the place, the box shows that rule's author and lets go of the typing. Before, your next letter could change the wrong rule.
- **Fixed** Escape in the author box of a new rule puts the author back and sends nothing. In the working hours at the top, Escape shows the saved hours again. A second Escape closes Settings or the menu. Before, one press sent the half typed words and closed it.

### A PR in Fixing keeps its time while no fix session can start for a fault of the whole Mac

- **Fixed** A PR in Fixing no longer moves to Your call because your list of instructions stayed unreadable for more than 70 minutes. The same holds for a database that cannot be read and for a missing Claude Code or Antigravity. The PR stays in Fixing, and once the fault is mended its fix session starts and gets its 70 minutes. Meanwhile its card says why no fix session starts. Before, each such PR waited for a press, also after the mend, and its card did not name the fault.

### A hint that sends you to Settings names a section that is there

- **Fixed** Hints about a refused token, a missing sign-in, a missing CLI, a rule, a model or a reference repo name the section Settings has now, such as "Settings › Accounts". Before, many named one that is gone, such as "Settings › Jira" or "Settings → Re-run setup".

### A ticket whose own session record is damaged can go on again

- **Fixed** When PR Watch could not read the record of a ticket's last session, and that session was over, the ticket stayed at "working" for ever. Build by itself failed on it every 10 minutes. Now its row says "Its session ended" with **Resume**. Resume goes on in the session before it, or starts a new one when there is none. Build by itself moves the ticket on, and the row offers the same **Resume** when no session is left to build in.

### A ticket moves to another repo also when its own second session works there

- **Fixed** A ticket now moves to a repo where PR Watch already runs a second session for it. That second session ends first, and the ticket's own session goes on in the same folder, with the changes made there. Before, your Yes to "Move to" was refused with "is not resumed there", or the ticket's session ended and did not start again.

### Review now on your own PR always reads the whole PR

- **Fixed** Review now on your own PR always runs the full private review its button promises. Sometimes it ran only a shorter pass: outside your working hours when a pass already waited, after a push, or after an edit of only the title, the description or a reference repo. Go first, and a drag in the queue, still only move the waiting pass ahead.

### In Manual, "Can't reach GitHub" goes away by itself once GitHub answers again

- **Fixed** In Manual, PR Watch now asks every 30 s whether GitHub answers again, as it does with an interval. Once it does, the status shows your last check's result and age, and a running review's time limit counts again. Before, "Can't reach GitHub" stayed until you pressed **Check now**. The same holds when After hours is Manual. PRs are still checked only when you press **Check now**.

### A teammate's reply written in a review and sent later is told, also when another reply came in between

- **Fixed** A teammate can write a reply in a review at 10:00 and send the review at 10:30. PR Watch now counts that reply from 10:30, when it was sent. Before, it never told you about the reply if another one had come at 10:15.

### A session that waits for the plan's reset goes on, also when PR Watch was not running at the reset

- **Fixed** A ticket or fix session that stopped at your AI plan's limit now goes on when you open PR Watch after the reset. Before, a session was closed as "idle too long" when PR Watch had been off and the reset was more than 30 minutes ago. You had to press **Resume**. Time PR Watch is not running no longer counts toward its waits, after a Quit, a crash or a shutdown of the Mac.

### Settings shows what a search finds from its top, and goes back when you clear it

- **Fixed** What Search settings finds is shown from its top, also when you had scrolled down before. Clear the field and the page is back where it was.

### Add repo shows its whole list again after a search with one hit

- **Fixed** Four lists are as high as their rows need at once: Add repo, the notes of an update, What's new and the open Status list. Before, each kept about the height it had when it was short, with a scroll bar.

### Search shows as many hits as the window has room for

- **Fixed** Search now shows as many hits as the window has room for. Before, six found PRs could show as two. A space parts each group from the one above it. A long repo name no longer hides a PR's title: the title gets its room first. Hover a cut row to read all its words.

### In Settings, Save stands under the token it saves, and each row uses the whole width

- **Fixed** In Settings, Accounts, **Save** and **Test** now stand under the token field they belong to. When GitHub refuses your saved token, for example because it ran out, a red line under that host says so. Before, it read "Not signed in", the same as with no token. **Save** of a GitHub token stays off until you paste one.
- **Fixed** The help of a setting now uses the whole width of the page. Dropdowns, switches and fields end on one line at the right.

### A review that cannot start keeps no teammate's PR locked and no paused review waiting

- **Fixed** A review can fail to start at every check, for example because your list of instructions cannot be read. After 10 minutes its second try now takes its "changes requested" off the teammate's PR, and puts it back once it starts. A review you paused for it goes on by itself. It also goes on when the other PR cannot be read, or waits for a limit or your working hours. Before, the merge stayed blocked and the paused review waited, with a worker free.
- **Fixed** A start that fails half way can leave its "changes requested" on the teammate's PR. It now comes off at the next check when you stop that review, or when the review waits for a limit or your working hours. Before, it could stay for up to 3 hours.

### A review that stops because the PR became a draft or was put on hold says that it goes on when the PR is back

- **Fixed** A teammate's PR can become a draft or be put on hold while its review is paused or waits for a second try. The review's note on GitHub now says "The review goes on when the PR is ready." Before, it told the author that a new push starts another review, although the review came back by itself. When the PR was merged or closed, the note now says that.

### The checkout of a finished ticket is removed also when the ticket has left My tickets

- **Fixed** PR Watch now removes a finished ticket's checkout also when the ticket has left My tickets. That happens when its sprint closes or someone else gets it. Before, such a checkout stayed on your disk for good.
- **Fixed** A checkout of a ticket PR Watch no longer keeps anything about goes once it is older than "Keep logs for N days". Each check removes at most five, so old ones go over a few checks.
- **Fixed** A ticket's checkout with an open PR, a running session or a file you did not commit stays, and so does one with a commit on no branch. PR Watch never forces its removal. When git refuses it, as for a checkout you locked, or cannot read the checkout, it stays. For a commit or a refusal the log says once why it stays and where it is. The ticket's branch always stays.
- **Fixed** When a ticket's checkout is gone, the ticket's next start makes it again.

### Docs pictures for GitHub and Advanced settings

- **Fixed** The docs pages for GitHub and Advanced settings show their own part of Settings, from the next full release on.

### The top one of three PRs built on each other is rebased without the lowest one's old commits

- **Fixed** You have three PRs built on each other. PR Watch pushes a change to the lowest one, and you or your session rebase the middle one. PR Watch now rebases the top one without the lowest one's old commits. Before, those could stop the rebase with a conflict that was none, and a conflict session started on it. A session of yours that holds the top PR is now told the right rebase command too.

### With Auto-rebase off, a PR built on one you rebase follows once its own session has ended

- **Fixed** You press **Rebase now** on a PR, and another PR of yours is built on it. If a session, a private review or a job of PR Watch works on that upper PR, it now moves at the first check after that work ends. The same holds for an upper PR whose fixes wait for your push. Before, with Auto-rebase off, it stayed on the old commits until GitHub reported a conflict, and nothing said so.

### A chat that changes a ticket says at once which fields Update cannot change

- **Fixed** When a chat changes a ticket that exists, **Update** sends its summary, description and sprint only. The chat is now told at once when it sets another field, such as a link, a label or an assignee. Before, it said "Changed", and Update left the field out without a word. When a draft for a new ticket turns into a change of one that exists, the chat names the fields that are not sent.

### One damaged ticket draft no longer stops Plan by itself in silence, and you can discard it

- **Fixed** When PR Watch cannot read a ticket draft, Plan by itself starts no ticket. One warning in Errors now says so and gives the command that discards the draft. It goes at the next check that reads. Before, planned tickets never started and only the check's own line said why. When Plan by itself or Build by itself stops because PR Watch cannot read something else, such as your claims, the same warning says so.
- **Fixed** Discard now removes a draft that cannot be read, also in a chat you closed. Before, it answered that the draft is not there. If its Create got no answer, Plan by itself may start that ticket later. The warning and the chat say so. When the database refuses, Discard now says why.

### A ticket that Jira made without a clear answer waits for your Start, also after its draft is discarded or changed

- **Fixed** Plan by itself no longer starts a ticket whose Create got no clear answer after you discard its draft, or use the draft to change a ticket instead. The ticket waits for your Start. When PR Watch cannot save that, the draft stays and Discard says why.

### When GitHub does not answer halfway, the rest of the reviewer group is asked at the next check

- **Fixed** When GitHub does not answer while PR Watch asks a reviewer group, the next check asks the rest of the group. Before, they were never asked. Whoever reviewed already, or whom you took off, is not asked again, and a PR whose group you change halfway keeps who it has. A PR that could not be read at a check asks nobody until a check reads it.

### Try the merge again never merges on what GitHub said before your press

- **Fixed** Press **Try the merge again** while a check runs, and the merge now waits for the next check, which starts at once. Before, the running check merged on what it had read earlier. A change request or a red check that came in between was not seen.

### Try the merge again merges at once, also at night and in Manual

- **Fixed** **Try the merge again** now starts a check at once, also outside your working hours and in Manual. Before, the PR stood on Merging for up to an hour, or until you pressed Check now. When no check can start, the answer says what starts the merge: Power on, or in Manual your next Check now after it.
- **Fixed** Press it on two PRs of one repo and both merge, one check after the other. Before, the second one waited for the next interval, and in Manual for Check now.

### The top bar's menus share one look, and nothing in the bar moves when one opens

- **Fixed** The check's steps, the interval, Load, Status and Theme now open in one frame, with one kind of row. You can press a row over its whole width, and a chosen one is marked at its left edge, in dropdowns too. Before, a green line above the chosen theme looked as if it belonged to the row above. A step's seconds now stand near its name, and Check now no longer jumps when the menu beside it opens.

### prw quit and prw uninstall stop PR Watch also while a review runs or a chat message is typed

- **Fixed** `prw quit` and `prw uninstall` now stop PR Watch with no question in its window, also while a review runs. They return only once it has stopped, also while a chat message is on its way to its session. Before, a running review made both fail after 30 s, until you pressed **Quit** in the window. A chat message on its way let the uninstall remove files while PR Watch still ran. **Quit** in the window and the menus still asks while a review runs.

### After an update, PR Watch's own Terminal can start a second copy again

- **Fixed** In the Terminal inside PR Watch, a line that sets `PR_WATCH_CONFIG` starts or asks the second copy again, also after an update or a restart. Before, the first copy's window came to the front, or its data answered, and nothing said that the variable was not used.
- **Fixed** In the Terminal of a copy that you started with `--state-dir`, `ticket-workflow` words now reach that copy. Before its first update or restart they reached the PR Watch in `~/.pr-watch`, so `ticket-workflow uninstall` removed the wrong one.
- **Fixed** A switch between PR Watch and PR Watch Plus now waits until the old app has gone before it opens the new one, as an update does.

### Uninstall in a second copy leaves the app, its login item and the permission rule to the first copy

- **Fixed** Two copies of PR Watch can run from one app, each with its own state folder. Uninstall in the second copy now removes only that copy. The app, its login item, the permission rule and the saved logins stay for the PR Watch in `~/.pr-watch`, and the dialog says so before you press. When your only copy has a folder of its own, its GitHub and Jira logins go again with **Keep my settings** unticked.
- **Fixed** Uninstall refuses a folder that is not PR Watch's, such as a mistyped one with only a folder called "backups" in it. It also refuses a linked state folder that holds files of yours. Nothing stops and nothing is removed then. When `config.json` cannot be read, it says that a token of another GitHub host may still be in your password store.

### A session you stopped telling about a PR no longer hears of its pushes, replies and handed changes

- **Fixed** After **Stop telling**, PR Watch no longer writes to that session when it pushes, posts replies or gets a change for the PR, or when GitHub answers again. It does not open the session again for it either. Before, the session started to work on the PR again.
- **Fixed** A change handed to the PR while its session is stopped waits on the card under "No session". Before, the card showed it under the stopped session.

### In My PRs and History a ticket's head keeps its title, says its key once, and everything after a caret starts on one edge

- **Fixed** In a narrow pane the head of a ticket in My PRs keeps its title. The count and the note beside it are cut first, and a cut title or note says its whole text on hover. The ticket's key stands once, as the link. The line between a row and the head under it now runs over the whole width in the light Spring theme.
- **Fixed** The grey facts of a PR's row in My PRs are no longer cut inside a word: a fact with no room goes as a whole, and the age stays to the last. The words after a caret start on one edge in every list. The refresh icon stands over the chat buttons, and a link that opens the browser ends with "↗".

### A session that waited for an approval is not told to go on with a ticket that went back to a teammate meanwhile

- **Fixed** You get a ticket back while its session waits for your approval, and then the ticket goes to a teammate again. After your answer, PR Watch no longer tells the session to go on with the teammate's ticket. The session is told once, when the ticket is yours again.

### With Automatic review off, PR Watch warns about a signed-out AI program when a rule of yours still starts reviews, and says so when nothing starts

- **Fixed** With **Automatic review** off, a rule of yours that says **Full review** or **Comments only** still starts reviews. PR Watch now warns when these reviews cannot start: the AI program is signed out or not installed, or its sign-in ends soon. Before, you only saw that a review had not started for 10 minutes. Such a rule you add or change now also starts a check at once.
- **Fixed** With **Automatic review** off and no rule or PR of yours that starts reviews, the Review queue now says "Nothing starts by itself: automatic review is off". Before, it said nothing while **Private review** was on, although no private review starts then.

### Refused review commands that do not say why

- **Fixed** A review session now gives a reason for every command in What it did. The guard refuses a Claude `Bash`
  call in a review when its description misses " — to <why>", except for helper agents, PR Watch's own commands, and
  `rm`.

### Stop, Pause and Resume on a review work right when PR Watch cannot read the PR, and Review now says why it cannot start

- **Fixed** When PR Watch cannot read what it stored about a PR, Resume keeps your stopped review as it is and says why. Before, it could drop the stopped conversation and put a full review in the queue.
- **Fixed** Your Stop of a queued review holds until the next push, also when the PR cannot be read at that moment. Before, the next check put the review in the queue again.
- **Fixed** Review now and the Auto review switch say that the PR cannot be read, and change nothing. Pause, and Resume of a paused review, work also then.

### The switch stops when an old file cannot be read

- **Fixed** Switching from the old app now stops and names the file when an old JSON file cannot be read or parsed.
  Before this fix, PR Watch skipped unreadable files, marked the carry-over done, and deleted them on the next update.

### Removed unused dependency from prw-host
- **Changed** Nothing changes for you. `prw-host` no longer depends on `prw-types`, which it never used.

### Window frames stay under 0.1 s during poll_panel

- **Fixed** The menu-bar icon is now created at window startup instead of on the first frame. Rendered menu-bar icons are cached instead of re-parsed on every change.

### Split usage source chart builder into smaller functions

- **Changed** Nothing changes for you. `SourceView::typed` in `crates/features/usage/src/sourcechart.rs` is now split into smaller helper functions, dropping from 188 lines to 89.

### A review start that fails half way no longer keeps its lock on a teammate's PR for 3 hours

- **Fixed** When PR Watch cannot save its data in the middle of a review's start, for example on a full disk, the review's lock can stay on the teammate's PR. The next start of that review now takes the old lock off and puts up its own. Before, each new start was refused, and the lock held the merge for up to 3 hours.

### A PR built on another of yours is not moved while its private review runs

- **Fixed** When PR Watch rebases a PR of yours, a PR built on it now stays where it is while its own private review runs. While Auto-rebase is on, the next check after the review moves it, also when the base moved more than once meanwhile. Before, the review read a commit that was replaced under it. The question before "Rebase now" no longer lists such a PR.

### A solved conflict is not thrown away and solved again when git fails to answer once

- **Fixed** A solved conflict that waits for its push now stays when git, or PR Watch's own notes, give no answer for a moment. PR Watch says that it is not pushed yet, with the reason, and asks again at the next check. Before, one failed question made it start the rebase over, and a paid session solved the same conflict a second time.
- **Fixed** When the base branch of your PR is gone from GitHub and no merged PR of yours had it, the card now says so. It asks you to set another base on the PR's page. Once you do, PR Watch goes on by itself. Before, each check failed with git's own words, "couldn't find remote ref", and no word on what to do. The PR's session hears it once, not at each check.

### Settings asks before it throws away what you typed in an open group or preset editor

- **Fixed** In **Settings › Repos & rules › Groups & presets**, you can press **Edit**, **Duplicate** or **+ Add** while an open editor holds changes you did not save. PR Watch now asks under that editor. **Discard them** opens what you pressed, and **Cancel** keeps your words. Before, the open editor was replaced at once and what you typed was gone.
- **Fixed** What you type in a team preset while its **Save** still runs is no longer lost when the save is refused.

### A change made to a draft while its ticket is being created is named, not lost

- **Fixed** When a chat changes the draft while Jira is still making the ticket, PR Watch now says that the change is not in the ticket. The chat's session is told how to add it. A link added in that moment is named as "not linked", and an ask named in that moment is closed. Before, PR Watch only said that the ticket was created.

### A ticket whose links failed gets them when the same command runs again

- **Fixed** When a session makes a ticket with `--relates` and a link fails, the same command run again adds the links that are missing. Before, it said "Already there" and the ticket stayed without them. The error now names the ticket and each link that failed, and a key that is not written like PROJECT-123 is refused before a ticket is made.

### In Settings, Usage and Welcome no button scrolls under the Close mark any more

- **Fixed** In Settings, Usage and Welcome the first line now stays in place while the rest scrolls. Before, a button could stand half under the Close mark, and a press on that half closed the dialog. Search settings and Usage's Refresh stay on screen too.

### A repo with a short name of its own no longer lends its settings to another repo

- **Fixed** Say you gave acme/orders the short name "api" and also watch corp/orders. PR Watch no longer uses the settings of acme/orders for corp/orders: **Auto review** off, **Not reviewed**, the reviewer group and the environments.

### One AI provider rule that Settings cannot read no longer hides the others

- **Fixed** Settings › AI provider shows every rule it can read and says how many it could not read and does not use. Before, one bad rule in `config.json` made it say "No rules", and the next **+ Add rule** wrote over the good ones.

### A PR in Merging that GitHub never answers whole moves to Your call after 10 minutes and says why

- **Fixed** With **Auto-merge** on, a PR that GitHub never answers whole no longer holds back your other PRs of its repo for good. After 10 minutes it moves to **Your call** with the reason, and the next PRs merge. Until then its card says "waits: GitHub's answer was not whole" and why. When a check reads it whole again, it goes on by itself.

### An approved PR that waits for its turn to merge stays in Merging

- **Fixed** With **Auto-merge** on, PR Watch merges one PR of a repo at each check. An approved PR that waits for another PR of its repo no longer moves to **Your call** after 10 minutes. Its 10 minutes now count from its turn. Before, it stayed in **Your call** though nothing was wrong with it.

### A message to a session that has ended says so, also when the session was started again in between or never took its first task

- **Fixed** The line on a waiting message now says "has ended" in two more cases. The session was started again and ended again, or it ended before it took its first task. Before, the line said "is still starting", and you waited for a start that did not come.

### A session you told PR Watch to leave alone gets no message when that choice cannot be read

- **Fixed** PR Watch no longer takes a failed read for "not stopped" or "no session". When it cannot read whether you stopped the messages to a session, it sends none and tries again at the next check. When it cannot read the open threads of a PR after a push or a posted reply, the session hears at a later check which ones to resolve. Before, it never did.

### After a repo gets a new short name, a failing check already looked into gets no second look

- **Fixed** When you give a repo a new short name, PR Watch still knows which failing checks and conflicts of its PRs it looked into. Before, each got a second look, and a teammate's PR could get a second comment. The first comment now also goes away, or says "Out of date", once the check passes or the conflict is gone.

### An update with two hidden copies of PR Watch brings no window to the front

- **Fixed** When you run two copies of PR Watch from one app, both with the window hidden, an update no longer puts the window of one over what you type. The second copy also comes back at once. Before, it could take half a minute.

### A session keeps its right to edit its PR's text, and the commands lent to it, when PR Watch cannot read its sessions or the file for a moment

- **Fixed** One failed read no longer takes away what a running session may do. It can still edit the text of a PR of its story or subtask, and run the Git commands lent to it. When the commands of a change you hand over cannot be lent, the answer says so, and the session is still told of the change.

### While config.json does not read, PR Watch keeps its warnings about your reference repos

- **Fixed** With a typo in `config.json`, **Fetch now** and the `read refs` commands now say what is wrong in the file. Before, PR Watch took the list of reference repos as empty. It closed each open warning about a repo it cannot fetch, and **Fetch now** answered "fetched 0 reference repos".

### A PR whose fix session did not start 3 times goes to Your call at the next check, also when the first try to move it failed

- **Fixed** When a fix session does not start 3 times, its PR moves to Your call. If that move fails, PR Watch now tries one more start at the next check. If that start fails too, the PR moves then. Before, it tried 3 more starts first.

### A ticket moved to another repo leaves no empty checkout behind in the old one

- **Fixed** When a ticket moves to another repo, PR Watch removes its checkout in the old repo at a check soon after. Before, each move left a full copy of the old repo on your disk for good. A checkout with a change or an unpushed commit stays, and the log says where.

### No update installs while config.json does not read, and PR Watch says why

- **Fixed** With a typo in `config.json`, an automatic update now waits. It installs by itself once the file reads again. **Update** and **Install PR Watch Plus** install nothing meanwhile. They say what is wrong in the file, and to correct it or press **Undo last save** in Settings. Before, the update installed and restarted PR Watch on the broken file.

### prw quit and prw uninstall wait until PR Watch has stopped, also while a check runs

- **Fixed** `prw quit` and `prw uninstall` now wait up to 30 s for PR Watch to stop. A check that waits for GitHub or Jira can make the stop take more than 10 s. Before, both ended with "PR Watch did not stop within 10 s" while it was still stopping well, and the uninstall removed nothing. After 5 s they now say what PR Watch waits for.

### A review you paused goes on also when its session is gone and it was the second try

- **Fixed** A review's session can end while you have the review paused, for example because PR Watch restarted. The review now goes on in a new session at the next free worker, also when it was on its second try. Before, that second try was given up, and the PR got no review until its author pushed. If the new session stops too, the review is given up as before.

### A PR in Fixing stays there while its fix session works, also when the PR below it moved

- **Fixed** You have a PR built on another of yours, and Auto-rebase is on. When PR Watch pushed the lower PR, it moved the upper one to Behind main, even while a fix session worked on it. The finished fix was then refused and waited for you. Now the upper PR stays in Fixing until its session is done, and moves after that.
- **Fixed** A PR in Your call stays there when the PR below it moves, until you answer. Before, each check took it out, met the same leftover files and asked you again. Rebase now still moves it.

### A plan that Build by itself cannot start says how long it waits and why

- **Fixed** The row of a ready plan keeps the time its wait began: "Builds by itself · waiting since 09:00". Before, each failed try, about every 10 minutes, started the shown time again, so the row never looked late.
- **Added** After 10 minutes of waiting inside the working hours the row turns amber, "waiting 12 min, longer than usual". One warning per ticket in Errors says why. It goes when the build starts, when you claim the ticket or turn Build by itself off, and when the working hours end.

### A ticket whose Create got no clear answer waits for your Start, and is never made twice

- **Fixed** Plan by itself no longer starts a ticket from a chat when the answer to its Create was lost, or PR Watch quit in the middle. The ticket waits for your Start, as every ticket made in a chat does. When PR Watch cannot save that the ticket is yours to start, the draft stays and the press says why.
- **Fixed** When Jira answers Create with a server error, such as HTTP 504, the next press first looks for the ticket Jira may have made. Before, it could make a second one.
- **Fixed** When PR Watch quits after Jira made the ticket and you then change the draft, the next press says that your changes are not in the ticket. Before, it said only that the ticket was created.

### A chat's session is told when the tickets of its card could not be read

- **Fixed** When PR Watch cannot read the tickets, the PRs or the ask of a chat's card, the chat's session is now told so, with the reason. Before, a story's chat then missed the sessions of its subtasks. A session that asks for a ticket while the asks cannot be read is told so too, and the ask is no longer written twice.

### A review that cannot start takes its own lock off the PR, and never the lock of a review that runs

- **Fixed** A review of a teammate's PR puts a lock on it before its session starts. When the start then fails, that lock now comes off again. When another start of the same review already runs, its lock stays. Before, a failed start could leave a lock that held the merge for up to 3 hours, or take the lock of the running review away.

### With Auto-fix off on a PR, its ticket's session no longer hears about rebases

- **Fixed** With Auto-fix off on a PR, or off for every PR in Settings, its ticket's session is no longer told when PR Watch rebases or skips that PR. Before, it was told unless you had turned the PR's own switch off. A line that still waits when you turn Auto-fix off is dropped, not sent later as news.

### A ticket that comes back to you without a PR tells its session to go on, also when the session was waiting for an approval

- **Fixed** When you get a ticket back in Jira before it has a PR, its session is told to go on with the plan. If the session waits for your approval at that moment, it is told once, after your answer. Before, PR Watch said the session goes on, but the session never heard it.

### A git install says that GitHub's release list could not be read, instead of "up to date"

- **Fixed** With Beta updates off, a copy installed from git cannot see a new full release while GitHub's release list cannot be read. **Check for updates** now says so and gives the reason. Before, it said "up to date".

### A press on a PR that PR Watch cannot read says so in plain words

- **Fixed** When PR Watch cannot read what it stored about a PR, **Delete branch** and **Rebase now** say so, and that the next check reads it again. Before, they showed a technical error. **Delete branch** also stops when PR Watch cannot read whether it already deleted the branch. Before, it deleted on GitHub once more, and a new branch of the same name would have gone.

### A damaged review claim no longer blocks its PR for ever

- **Fixed** When PR Watch's own note of who reviews a PR is damaged, it now counts as no claim. The review's lock comes off the PR at the next check, and a new review can start. Before, the lock held the merge and no review of that PR could start again. When the note cannot be read for a moment, the lock stays as before.

### A picture added to a ticket's description in Jira shows in the open ticket

- **Fixed** When someone adds a picture to a ticket's description in Jira, the ticket you have open now shows it after the next check. Before, a line in its place said that Jira has no such file, until you opened another ticket and came back.

### A session is not resumed in a checkout where another session is working

- **Fixed** PR Watch no longer resumes a session while another of its sessions works in the same checkout. It says which session works there. Once that one has ended, the resume works again. Your own sessions and chats do not count, and the session finds its files and a stopped rebase as it left them.

### A session PR Watch cannot read is closed once its program is gone, so tickets go on by themselves

- **Fixed** A session whose record PR Watch cannot read is now closed once its program is gone. Before, such a record stayed for ever: no ticket went on, and no finished ticket's checkout was removed, until someone repaired the database by hand. While its program still runs, everything waits as before.

### When `settled` stops half way, the session is told which ids are done and which are left

- **Fixed** A fix session can settle several findings and comments with one word. When one of them fails, the answer now names the ones that are done and the ones that are left. Before, the session heard only the error and said the whole word again. A finding under debate then counted a second round for one answer, and could come to you as "3 rounds without agreement" too early.
- **Fixed** An answer to a finding that PR Watch could not save no longer counts as a round.
- **Fixed** When only the words for Jira cannot be saved, the session hears that its findings are settled. It also hears the command that gives the words alone.

### A queued short pass no longer says "goes first" while it starts last

- **Fixed** A short pass looks at a conflict, a failing check or an edited description, and starts after the full reviews. When it had waited 15 minutes, its card still said "waited 18 min, goes first". Now only a review that the wait really puts ahead says so. The order is the same as before.

### One damaged entry of another ticket's session no longer keeps a PR's session from hearing that its PR is ready

- **Fixed** When a draft PR becomes ready, PR Watch tells the session on its ticket, and wakes one that ended. One entry it could not read, of any ticket and however old, stopped that for every PR with a ticket. Now only a damaged entry of the PR's own ticket does, and the error names it.

### An edited ticket gets a recheck of its criteria, not a full review of the PR

- **Changed** When only the Jira ticket changed after the private review of your PR, an edit or a new comment, the next review is a recheck. It checks every criterion of the new text and each open finding, not the whole PR again, and it uses the model and effort of the recheck row in Settings. Review now runs a full review, now also when a decision of the story changed.

### A session that waits for the AI plan's reset is no longer closed as idle when the Mac wakes after it

- **Fixed** A ticket or fix session that waits for your AI plan's reset stays open when the Mac sleeps past that reset. It is told to go on once the Mac wakes. The same holds for any idle session that still has work to do. Before, PR Watch could count the sleep as idle time, close the session and leave you only Resume.

### Your session keeps its hold on a PR while it rebases it

- **Fixed** When your own Claude session rebases a PR and git stops at a conflict, PR Watch still sees that the session holds the PR. It starts no conflict session of its own on the same conflict. Before, two sessions could solve it, and one rewrote the branch under the other. Sometimes PR Watch cannot read whether a rebase is stopped in your session's folder. It then leaves the PRs of that repo alone until the next check, and the log says why.

### A session waits only for builds of its own PR Watch, and its card says what it waits for

- **Fixed** A session no longer waits for builds that are not PR Watch's own, such as those of the development tools. Before, a fix that was ready could sit up to 30 minutes behind one.
- **Fixed** While a session waits for another session's build, its card and its row in Sessions say so: "Waits for the build of API-7-orders, 12 min". Before, they kept the last thing it did and called it idle.
- **Fixed** PR Watch no longer asks a session why it is quiet, or ends it as idle, while it waits for a build.

### When PR_WATCH_CONFIG does not name a config.json, a window says so

- **Fixed** `PR_WATCH_CONFIG` must be the full path of a file called `config.json`. For any other value, PR Watch now opens a window that names the value and says how to go on. Before, it did not open, or did not come back after an update, and said nothing. A `PR_WATCH_CONFIG` left from earlier that does name a `config.json` now opens that file's folder, so PR Watch can look newly installed. Remove the variable to get the settings in `~/.pr-watch` back.

### With Private review off, your own PR no longer waits for a private review that never comes

- **Fixed** With **Private review** off, a new commit no longer puts your own PR in In review. It goes on to wait for its approval, or to merge. Before, it waited for a private review that nothing had asked for, and after 10 minutes it stood in **Your call** and was never merged by itself. A PR whose own Auto review switch is on still waits for its review.

### A fix session that works longer than 70 minutes can still hand in its fix

- **Fixed** A fix session that works longer than 70 minutes can still hand in its fix. The PR still goes to Your call at the limit, and you may act there. When the session is done, the PR goes back to Fixing and the fix is staged or pushed as usual. Before, the session was refused with "no fix job runs", and its fix stayed in the folder until you pressed something.
- **Fixed** A PR you claimed, itself or its ticket, is no longer taken back by its fix session. Before, a session that still ran could stage and push its fix while the PR's checks ran, it waited for approval or it was ready to merge.

### PR Watch started in the middle of the day merges all your approved PRs, one per check

- **Fixed** When PR Watch starts late in the day, your approved PRs no longer move to **Your call** after the first merge. It merges one PR of a repo per check, and the others now wait for the next checks. The time limits of **Merging** and **Behind main** count from the first check after the start. Before, they also counted the time PR Watch was closed or shut down.

### A message a chat kept for its session is given once when that session ends and a new one starts

- **Fixed** You write to a chat whose session is starting or waits for your approval, and PR Watch keeps the message for later. When that session ends first, the new session now gets the message once and whole. Before, it got the message in its first words and then typed again, so it could answer twice or do the same work twice.

### The Auto-push switch says when it could not read the PR's Auto-fix

- **Fixed** When PR Watch cannot read whether a PR's Auto-fix is on, its Auto-push switch now says so, with the reason. Before, it said that Auto-fix was off, even when it was on.

### When the PR yours is built on merges, your PR moves onto main without the merged one's old commits

- **Fixed** When the PR yours is built on is squash merged, PR Watch now moves only your own commits onto main, also when your PR still stood on an older commit of the merged one. That happens when PR Watch rebased the PR below while a session held yours or its **Auto-rebase** was off. Before, the merged PR's old commits came along, and your PR showed a conflict that was none. With the merged branch deleted on GitHub, PR Watch did not see that the two PRs belonged together at all.

### After an update the old PR Watch is really gone before the new one starts, also when a check was running

- **Fixed** When PR Watch quits or restarts for an update while a check runs, it now ends that check, so the old app is gone before the new one starts. Before, the old app went on with a slow check without a window. The new one opened beside it, so you saw two Dock icons and two checks worked on the same PRs. A PR job that runs still gets its time. A button you pressed, such as **Push**, still does its work, and a chat message you sent is still typed.

### Delete branch stops when GitHub's list of open PRs on the branch cannot be read whole

- **Fixed** **Delete branch** now stops when GitHub's list of open PRs on the branch names a PR without its number. Before, that PR was left out, and the branch could be deleted under it.

### Auto-merge waits for the next check when a PR's comments could not be read at this one

- **Fixed** With **Auto-merge** on, a PR whose new comments could not be read at a check is no longer merged at that check. It waits for the next one, and so do your later PRs in the same repo. Before, PR Watch could merge it over a teammate's comment it had not seen.

### A conflict on a PR built on another of yours is solved once

- **Fixed** PR Watch no longer moves a PR built on another of yours while its own session solves a conflict there, while the solved conflict still has to be pushed, or while another job runs on that PR. Before, the PR went to Behind main in the middle of that work and its session could not hand in. PR Watch then started a new session on the same conflict, again and again, and each one used your AI plan.
- **Fixed** When your own session holds a PR built on another of yours, PR Watch now tells it the exact command that moves only that PR's own commits: `git rebase --onto` with the old head of the base. Before, it named a plain rebase, which could stop on a conflict in a commit that belongs to the base PR. A PR into main hears the same words as before.

### A state folder given by a relative path is the same folder for the app and for its sessions

- **Fixed** `PRW_STATE_DIR=state` or `--state-dir state` now names one folder, inside the folder where PR Watch was started. Before, each session looked for `state` in its own checkout and wrote its answers there. PR Watch never saw them, so the review or fix ended while PR Watch went on waiting for it.

### Review now gives a full review also when a look at a failing check or a conflict waits in line

- **Fixed** A short look at a failing check or a conflict may wait in line for a teammate's PR. **Review now** on that PR now starts the full review it promises, in the look's place. The review still runs when you turn **Auto review** off after the press. Before, the press only moved the look to the front, so you got one comment and no review. Such a card now always says **Review now**, never **Go first**.

### After an update every PR Watch that ran comes back, also when two copies run from one app

- **Fixed** When you run a second copy with its own `PR_WATCH_CONFIG`, both copies come back after an update. Before, only one of the two did, and it could be your main one that stayed closed. One of the two can take half a minute longer.

### Opening a stacked PR works also when the amended base PR changed a file the ticket changed too

- **Fixed** `prw pr-staged` now opens a ticket's PR also when its amended base PR changed a file that is staged for the ticket. Before, it stopped with "Your local changes to the following files would be overwritten by checkout".
- **Fixed** When both changed the same lines, `prw pr-staged` says that the change does not fit on the base branch. The staged files stay as they were.

### Delete branch stops when new commits were pushed since PR Watch last read the branch

- **Fixed** **Delete branch** on a merged PR now asks GitHub where the branch stands before it deletes it. When someone pushed commits since the last check, or while the question was open, the branch stays, and PR Watch says so. The question names the commits once a check has read them. Before, they were deleted and nothing named them.

### A new instruction you go on typing in while it is saved is added once

- **Fixed** In **Settings**, **AI provider**, you can go on typing in a new text while it is saved. The next Save now changes that text. Before, it added a second one, and every session started with both. **Save** is now grey until the answer comes, so no press is lost.

### An instruction whose Save failed keeps the text you typed

- **Fixed** In Settings, AI provider, text you typed stays when its Save fails, also when you opened another instruction or learned rule meanwhile. Its row says "Not saved", and **Edit** brings the text back to try again. Text you never saved stays the same way when you press **Edit** on another row. Before, it was lost.
- **Fixed** When PR Watch cannot read your instructions or your learned rules for a moment, their rows stay on the screen. An instruction you add at such a moment shows at once.

### The support file hides your repos' names in every log line, also where the name stands alone

- **Fixed** The support file now hides a repo's name also where no PR number follows it, for example in "reading orders failed". The log of how long each read took hides it too. Before, both showed the short names of your repos and reference repos. A name that is also a plain word, such as "docs", still stays readable where the sentence does not mean the repo.

### Work on a ticket is not started over when PR Watch cannot read its last session

- **Fixed** When PR Watch could not read the last session of a ticket, it acted as if the ticket never had one. **Resume** then planned the ticket anew, and a merged ticket could get a second build session. A ticket past its time stopped by itself. **Build it** left the ticket at Build with nothing started, and an answer you gave did not reach the session. Now nothing starts and no step is lost. A press says that the session could not be read, so you can press again, and a check looks again by itself.

### PR Watch started hidden at login opens from the Dock and quits with cmd-Q and prw quit again

- **Fixed** When PR Watch starts hidden, at login or after an update, a click on its Dock icon or a second start shows its window again. Cmd-Q and `prw quit` end it again. Before, only the menu-bar icon worked. The window that says why PR Watch cannot start now ends the app when you close it, and hears `prw quit` too.

### Uninstall and Quit from the terminal stop when they cannot tell whether PR Watch runs

- **Fixed** `prw uninstall`, `prw quit` and words like `prw shutdown` now stop with the reason when they cannot tell whether PR Watch runs. Before, they took it as not running, and an uninstall could delete PR Watch's files while the app still used them.

### A locked keychain is no longer called a missing Jira login on a ticket, a reference page and in a session

- **Fixed** When the Mac's keychain is locked, a ticket's comments, its pictures and a Confluence reference page say what the keychain answered. Before, they said that there is no Jira login, so you could paste a new token for nothing. A session whose words did not go up to Jira hears the one reason. When it is the keychain, the session is told to run its command again later.

### "Keep logs for" also holds for a log that an older version began

- **Fixed** The dashboard log is now put away once a day, like every other log. It is deleted after the days you set in **Keep logs for**. Before, a dashboard log that an older version of PR Watch had begun was never put away, so it kept growing.

### In a chat, Attach, Text… pressed again keeps the text you already pasted

- **Fixed** With a text in the chat's **Add a text** box, pressing **Attach**, **Text…** again emptied the box. Now the text stays, and the cursor goes to its box, so you can go on writing.

### When your list of instructions cannot be read, no PR goes to Your call and no ticket is marked refused for it

- **Fixed** When your list of instructions cannot be read, no session starts. That is now one entry in **Errors**, with the file and the reason. PRs that need a fix stay in Fixing, and tickets wait for the next check. Once the file is mended, both go on by themselves. Before, each PR moved to Your call after three checks and each ticket was marked refused. A database that is busy, or a missing Claude Code or Antigravity, no longer sends a PR to Your call either.

### A teammate's answer in a review thread is told like any new comment

- **Fixed** When a teammate answers in a review thread, you now get the same notification as for a new comment. It works on your own PRs and in the threads you opened on a teammate's PR. Before, only a new thread was told. A thread that someone opens again no longer counts as a new comment.

### The question of a ticket that ended before an update does not come back

- **Fixed** A ticket that ended under an older version could keep its question open, out of sight. A week later the question stood under **Waiting for you**, once for each such ticket. Now the next check closes it.

### The support file also hides a reference repo's name in the errors list, and is written faster with many repos

- **Fixed** The support file now also hides the name of a reference repo that PR Watch could not fetch. Before, the errors list in the file still showed it. A folder written with `~` is hidden in its whole path too, also when PR Watch does not know your home folder. With many repos the file is written faster.

### The chat's foot is no longer squeezed, and a ticket's draft shows its whole title

- **Fixed** In a chat, the quick questions and the draft now stand evenly apart over the message box. A question from a ticket's session shows its time and "Waits for you", like every other message, and all bubbles line up at their edges.
- **Fixed** A ticket's draft says its epic and its links once. It shows a title of up to six lines whole, before it scrolls, and nothing in it is greyed out while it all fits. The draft's pane keeps its title and its × when there is no draft.

### A ticket's steps and the Stages map line up

- **Fixed** On a ticket's card and in its Detail, each step's name stands under its own part of the bar, and headings such as "Question" and "Plan" look like headings. On the Stages map, "now" and the green tick no longer touch the name of their box.

### Uninstall removes only what PR Watch wrote, and never a folder of yours

- **Fixed** Uninstall with **Keep my settings** off now removes only PR Watch's own files. A file of yours in `~/.pr-watch` stays, and Uninstall names it. When the state folder is your home folder, or another folder that also holds files of yours, Uninstall refuses before it stops or removes anything, says why, and the app stays. Before, it deleted the whole folder with everything in it.
- **Fixed** Uninstall of a second copy, one whose state folder is not `~/.pr-watch`, leaves the saved GitHub tokens and Jira login alone and says so. Before, it signed the first copy out too.

### Repos, groups and team presets are one kind of list in Settings

- **Changed** In Settings › Repos & rules, repos, groups and team presets now read the same way. The name stands at the left, its links in one column at the right, and what adds a new one under the list. A preset's Delete is now Remove, and its editor opens in its own place in the list. A repo says its name once, and "Pick from GitHub…" opens the list of your repos.

### A session can no longer make kustomize read files outside its folder

- **Fixed** A session can no longer make kustomize read files outside the folder it builds. The flag that turns off kustomize's own limit, `--load-restrictor LoadRestrictionsNone`, is now refused.

### A git install with Beta updates off stays off betas when GitHub does not answer

- **Fixed** With Beta updates off, a copy installed from git no longer takes a beta when GitHub's release list could not be read. It goes by the last list it read.

### A For QA text that is still owed, the marks of an update and the rounds of a debate stay when PR Watch cannot read them for a moment

- **Fixed** When PR Watch cannot read what it noted, it waits for the next check. A For QA text that is still owed is asked for until it is written, and its session is not ended early. An update you were told about, or one that failed, is not told or tried again. A finding your session and the review cannot settle comes to you after three rounds. Before, one failed read was enough to forget each of these.

### Settings says when a reference repo was really last fetched

- **Fixed** A sync that finds nothing new now counts as a fetch too. Before, a reference repo PR Watch had looked at 5 minutes ago could still read "fetched 9 days ago".

### PRs that came in overnight are reviewed smallest first in the morning, not oldest first

- **Fixed** A PR that waits 15 minutes for its review goes ahead of smaller ones. That wait now counts only while the review could start: not outside the working hours, and not while it waits for its author. Before, the night counted too, so in the morning a big PR of the evening went before a small one, and its card said "waited 14 h, goes first".

### One damaged entry of a session that ended no longer stops the work on every PR

- **Fixed** PR Watch keeps a list of its own sessions. One damaged entry of a session that ended long ago no longer stops the rebases, fixes, conflict sessions and check sessions of all your PRs. PR Watch leaves that entry out and names it once in the log. A damaged entry of a session that still runs stops them as before, because that session may be at work on a PR.

### When a ticket with an open PR comes back to you, its session that was told Stop is told to go on

- **Fixed** When a teammate gets your ticket in Jira, its running session is told to stop and push nothing. When you get the ticket back while your PR is open, that session is now told to go on, once. If it waits for your approval at that moment, it is told after your answer. Before, it heard nothing and stayed stopped.

### A check looks at a story's own subtasks for its Jira moves, not at all your tickets for each of them

- **Changed** With many tickets, a check now decides faster which ones to move in Jira. Which ticket moves, and when, stays the same.

### A teammate's PR whose conflict was just solved can be approved again at once

- **Fixed** When the author of a PR pushes a commit that solves its conflict, a review can approve it at once. Before, while GitHub worked out whether the new commit merges, PR Watch refused the approval for the old conflict.

### A chat's session is told when the sessions of its card could not be read

- **Fixed** When PR Watch cannot read its list of sessions, a chat's session now hears that, with the reason. Before, it was told that the card has no session, so it worked on as if none ran, and a message meant for one was not sent. The card a chat reads says the same under **Sessions**.

### `writing check` says when a skill file breaks a shape rule, not that a sentence is too long

- **Fixed** `prw writing check` on a `SKILL.md` that is only too long or badly shaped now ends with "a skill file breaks a shape rule: fix the lines listed". Before, it blamed a sentence over 25 words, an AI tell or a pronoun, and the file had none. When a text has both kinds of fault, the last line names both.

### A PR built on another of yours is left to your session when that session holds it

- **Fixed** When PR Watch rebases a PR of yours, it no longer moves a PR built on it that your own Claude session holds, or that someone claimed. It tells that session, once for each move, that the base branch moved on. Your session then rebases and pushes. When the session ends first, PR Watch moves the PR at its next check, also when the base moved more than once meanwhile. Before, PR Watch pushed the branch your session was working on, and the session's next push was refused. The question before "Rebase now" no longer lists such a PR. A PR whose own Auto-rebase switch is off now also stays, unless you press "Rebase now".

### A teammate's failing check is looked into once per commit, and the look never suggests splitting the PR

- **Fixed** PR Watch now looks into a required check that fails on a teammate's PR once per commit. Before, it started another session each time a different check turned green or red beside it.
- **Fixed** A look at a failing check, or at a conflict with main, that was taken out of the line before it finished is now made when the check fails or the conflict comes back. Before, that commit never got it.
- **Fixed** The look calls a check flaky only when one commit went red, then green. A timing test that gets slower run after run is reported as "slower since" a commit, with the numbers. The look no longer suggests splitting the PR or moving a failing test out of the required job.
- **Fixed** With **Auto review** off for a PR, PR Watch no longer starts a look at its failing checks or its conflict with main.

### A second copy started with its own config.json keeps its own settings and state again

- **Fixed** A second copy of PR Watch started with its own `PR_WATCH_CONFIG` uses its own settings and state again. Before, it silently used the first copy's. A `PR_WATCH_CONFIG` that does not name a `config.json` file by its full path is now refused with a line that says so. What a second copy saved while it shared the first copy's folder stays in `~/.pr-watch`.

### A chat keeps a line it could not send, and is not marked stopped, when its session's record cannot be read

- **Fixed** When PR Watch could not read whether a chat's session still runs, it acted as if there was no session. A line for the session, such as a ticket's new key, was lost. A step left for after a push was marked done. **Stop** and **Close** marked the chat as ended while its session went on. Now PR Watch keeps the line and the step and sends them at a later check. **Stop** and **Close** change nothing and say why, so you can press again.
- **Fixed** When the record of a chat's session is damaged for good, **Stop** and **Close** still end that session, and your next message starts a new one.

### A locked Mac keychain no longer reads as signed out of GitHub and Jira

- **Fixed** When the Mac's keychain is locked or does not answer, PR Watch goes on with the GitHub token and the Jira login it read last, and asks the keychain again a minute later. When it starts while the keychain is locked, it says that the keychain did not give the login and does not ask you to paste one. Before, it called GitHub without the token, said "GitHub is not signed in for every repo", skipped Jira and asked you to paste logins that were saved.

### A slow window frame names the menu bar part that was slow

- **Changed** When the window is slow because of the menu bar, the error in the error list now names the part that was slow: the icon, its menu, the panel's window, the panel's answer or what you chose there. Before, all five had one name, so the error did not say where the time went.

### A review rule can be moved and removed in every window width

- **Fixed** In Settings, Repos & rules, the arrows and the × of a rule stay in view in a narrow window. A rule takes two lines there. Before, they stood out of sight to the right, and nothing said so.
- **Fixed** The rules, the built-in rules and Everyone now share one set of columns, and each head stands over its values. "Comments only" no longer has the blue of a link where it cannot be pressed.

### With Automatic review off, a rule you wrote still starts reviews, as Settings shows

- **Fixed** With **Automatic review** off, a rule of yours that says **Full review** or **Comments only** now starts reviews for its PRs. Before, **Effective settings** showed the rule's answer, but no review ever started. PRs that no rule answers still wait for **Review now**.
- **Fixed** The short passes on teammates' PRs, for a conflict with main and for a failing check, now follow the same answer as reviews. A PR whose **Auto review** you switched off, or whose rule says **Only when you ask**, no longer gets one by itself. A PR whose rule says **Full review** or **Comments only** gets one, also when its repo's **Auto review** is off.

### A solved merge conflict goes out also when the branch under its PR is gone

- **Fixed** After a session solved a conflict, PR Watch pushes the result at the next check. When the branch under the PR was deleted in between, or the PR got another base, that push could never work and the PR stayed in conflict. Now PR Watch rebases the PR onto the base it has now.
- **Fixed** With **Auto-rebase** on, PR Watch threw a solved conflict away when its session had already ended, and solved it a second time. Now it pushes it.

### An open ticket on My tickets takes less work to draw

- **Fixed** With a ticket open on My tickets, the window searched the whole description and sorted all the comments each time it drew, also with every fold shut. Now it does that once, when the text or the comments arrive. **Description** says "with a table" only when the text holds a real table, not just the word.

### A PR approved or left behind main outside your working hours is merged or rebased in the morning by itself

- **Fixed** With **Working hours** on, a PR that became ready to merge or fell behind main in the evening no longer moves to **Your call** overnight. It waits, and PR Watch merges or rebases it once the hours start, if **Auto-merge** or **Auto-rebase** is on. Its time limit now counts only inside the hours.
- **Fixed** **Try the merge again** now also merges outside your working hours, at the next check. Before, it said so, but the PR waited until the hours started. PR Watch still starts no merge of its own at night.

### A ticket's checkout stays when PR Watch cannot read which sessions run

- **Fixed** PR Watch removes the checkout of a finished ticket, unless a session still works in it. When it could not read its list of sessions, for example because its database was busy, it took that as "no session runs" and could remove a checkout in use. Now every checkout stays until the next check that can read the list, and the log says why.

### After a repo gets a new short name, the merge order of its PRs goes on

- **Fixed** When you give a repo another short name, a PR that merges after one of its PRs now follows it under the new name. Its card shows whether that PR is open, and the line goes once it merged. Before, the card kept the old name with no state, also after the merge.

### Stop on a PR says so when it could not stop

- **Fixed** Stop on a PR is now refused, with the reason, when PR Watch cannot read its sessions or what it knows of the PR. The PR then keeps its state, so you can press Stop again. Before, it said "stopped (0 session(s) ended)" while the session went on working.

### The span log says how long each part of a check's Jira step took

- **Added** Each part of a check's Jira step after the read, such as the Jira moves, the stories and the new comments, writes its own `check.part` line with its time to the span log. A slow check now names the part that held it. Before, one line covered them all.

### A click on a notification about a teammate's PR opens that PR

- **Fixed** A click on a notification about a teammate's PR now opens that PR in PR reviews. Before, it opened My PRs, where the PR is not listed. If the PR is no longer open, Detail says so and links to it on GitHub.

### You are told at any hour when GitHub refuses your sign-in or config.json does not read

- **Fixed** Three problems that stop PR Watch's work now notify you at any hour, also with **Notifications** off and in Manual. GitHub refuses your sign-in, GitHub is signed in as someone else, or `config.json` does not read. The menu-bar icon shows its red dot for them. Before, you got no notification with the switch off or outside your hours, and none at all about `config.json`. When one sign-in stops several repos, you get one notification.

### A PR whose review takes more than 10 minutes stays In review

- **Fixed** A PR now stays In review for as long as its review is queued, running or paused. Before, a review that took longer than 10 minutes moved its PR to Your call while it still ran. The PR stayed there after the review ended, though nobody had anything to decide.

### A ticket or fix session that meets the AI plan's limit waits for the reset and goes on by itself

- **Fixed** A session that plans, builds or fixes your work can meet your AI plan's limit. PR Watch now leaves it alone until the reset the limit names, then tells it to go on. Before, it got messages it could not answer and was closed as idle after 30 minutes. A limit that names no reset, such as a spend limit, is tried again twice, an hour apart. When a ticket's session meets the limit, new sessions wait too, and **Errors** shows it.

### Usage's controls stand in order at any width

- **Changed** The list of the week chart's lines has its own row under the chart's buttons. It now names the week's line that PR Watch follows, and no longer names your sessions, which that chart does not draw.
- **Fixed** The names and fields under "PR Watch may use" stand in one column, and "Follow the week's line" stays beside its switch in a narrow window, as "until" stays beside its list.
- **Fixed** With more than one source, the source in use is named once, and a long line about another source wraps inside the window. The 5h chart says once how its use is split.

### Usage stays inside its window when PR Watch waits

- **Fixed** At a small width, the words that say what PR Watch waits for no longer push Usage out of its window. Where they do not fit, they end in "…", and the whole line shows when you point at it.
- **Changed** Figures that stand under each other now have a gap between them.

### The charts of Usage read whole in a narrow window

- **Fixed** The hours under the Day and 5h charts now show as clearly in a narrow window as in a wide one. Before, they turned pale or went missing.
- **Fixed** In the Day chart, "Each hour" no longer stands on the bars, and the week's 100 % is written once when the week is used up. A day late in the week now fills the chart as an early one does.
- **Fixed** No line runs through the share at the end of the 5h line any more, nor through the share of "Spend now" in the Week chart, and "Runs out" in the Week chart is no longer cut when the week runs out early.
- **Fixed** The Day chart's list of lines names only the lines it draws, and calls your workdays' line "Workdays", as the Week chart does.

### The page takes in a change with less work when you keep many PRs

- **Changed** After a change, PR Watch reads its page anew. That read made five extra copies of what it had just read, and the work grew with the number of PRs you keep. Now it makes one.

### A page read asks for the last 80 changes, not for the whole history since the install

- **Fixed** The page now reads only the 80 newest changes for its Recent list, and the map of a PR or a ticket reads only that card's own. Before, each read every change since the install, thousands after a few weeks, so reads got slower as the history grew. What they show is the same.

### Reading the log of a run with no failed job says so and names the jobs

- **Fixed** When a session asks for the failed jobs' log of a run that has no failed or timed-out job, `read run-log` now says so. It names each job with its result, such as "build: SUCCESS, test: in_progress". A run with no jobs says that too. No file is written. Before, the session got an empty file and the answer "0 lines", with no reason.

### Finding the sessions that run reads only those that have not ended

- **Fixed** Each check, the Health pane and `prw status` read every session PR Watch ever started just to find the ones running now. They now read only the sessions that have not ended. An old session PR Watch cannot read no longer hides a running session that nothing of PR Watch owns.

### A session that forgets to say what it does on a PR is told how, and its card no longer reads "7"

- **Fixed** A session says what it does on a PR with `ticket-workflow now <repo> <pr> "<doing>"`. When it left the text out, PR Watch took the PR's number as the text, and the session's line on the card read "7". Now the command is refused and answers how it is written. On a ticket, a text that is only a number is refused too.

### A check does less work on the database

- **Changed** In a check with nothing new, the steps that look at your sessions and reviews now read each table once. Before, they read it row by row, about 60 reads for each open PR; about 3 are left. The more PRs you have, the more this saves.

### Private review or Auto-rebase switched on starts a check at once

- **Fixed** Switching on **Private review** or **Auto-rebase** in My PRs now starts a check within seconds, also outside the working hours. Before, nothing happened until the next check, up to an hour later at night. Automatic review already did this. In Manual, only **Check now** checks.

### A PR that cannot be read holds only the merges of its own repo

- **Fixed** When PR Watch cannot read whether a PR is about to merge, the later PRs of its repo wait for the next check. Only one PR per repo merges at a check. The other repos go on merging. Before, no repo merged any more at that check. The log says which repo waits.

### Counting your Claude usage looks at each session log once, not at every log for every log

- **Fixed** With many Claude session logs, counting your usage asked the disk about every log again for each log it read. Now PR Watch checks for old and deleted logs at most once in 10 minutes. The usage numbers stay the same.

### Words of a session that Jira refuses are not sent again at every check

- **Fixed** When Jira refuses the words a session wrote for a story's status comment, PR Watch now tells the session so and does not send the same words at every check. The error stays in **Errors** until words go through. The session's next words take the place of the refused ones. Before, they were added behind them and refused too.

### One PR that cannot be read no longer holds up your other PRs

- **Fixed** When the GitHub data PR Watch saved for one PR cannot be read, Auto-fix still starts on your other PRs. Messages to your sessions and the ready word still go out too. Before, one such PR, even a teammate's, stopped them all at every check. The log now names the PR.
- **Fixed** A session whose push failed on the network is told that GitHub answers again also when PR Watch could not read the session at first. Before, that message was lost.

### A PR your own session holds is left alone when PR Watch cannot read its list of sessions

- **Fixed** PR Watch leaves a PR alone while your own Claude session works on it. When one entry in its list of sessions was damaged, also one of a session that ended weeks ago, it went on as if you had no session. It could then rebase and push the branch you worked on, or start its own fix, conflict or check session there. Now it starts no rebase and no such session until it can read the list, and the log says why.
- **Fixed** One PR that PR Watch cannot read no longer stops the "held by" marks of your other PRs.

### When the list of your instructions cannot be read, a session does not start without your rules, and adding one no longer deletes the others

- **Fixed** When the list of your instructions cannot be read, for example after an edit by hand that broke it, no session starts without your rules. The start stops and says why. Add, Edit and Remove in Settings now leave the file as it is and say why too. Before, sessions started on PR Watch's defaults and said nothing, and the next instruction you added replaced all the others.
- **Fixed** **Review now** says at once why the review did not start, when the list of your instructions cannot be read, or when the file, skill or text of one is gone. The PR stays queued, and the next check tries again. Before, it said that the review waits at the front, and the reason came to Errors ten minutes later.

### One PR that cannot be read no longer stops the merges and rebases of your other PRs

- **Fixed** When PR Watch cannot read what it stored about one PR, its other PRs go on. Approved PRs merge, reviewers are asked, red checks run again and PRs behind main are rebased. Before, that one PR could stop all of this at every check. The log now names the PR that could not be read.

### In Activity, a press that failed says so under its own row

- **Fixed** When **Undo**, **Move to Every repo** or **Dismiss** on a learned rule fails, the reason now shows under that rule's links. It stays there when another press goes well. Before, it stood at the top of the list as "Activity did not answer", and the next good press wiped it. While a press waits for its answer, its links are off, so a second press is no longer lost without a word.

### A ticket edit marks every reviewed PR of that ticket out of date

- **Fixed** When two of your PRs share a ticket or a story, an edit of that ticket now marks the private review of each one out of date. Before, a PR whose review ran while the ticket was edited could miss the edit. It then stayed ready on the old ticket text.

### The window's data loads only the notes it shows

- **Changed** Each time PR Watch reads the data for its window, it now loads only the kinds of notes the window uses. Before, it loaded every note it had ever kept, old review runs included, so each read took more memory and work the longer PR Watch was installed.

### One PR whose stored facts are damaged no longer stops every review from starting

- **Fixed** When what PR Watch keeps about one PR cannot be read, the reviews of all other PRs now start as usual. Before, one such PR, even a merged one, stopped every review at each check, and the review list on the page was not updated. The log now names the PR, or the part of the review step that failed.

### After the Mac wakes, PR Watch asks GitHub again as soon as the rate limit's time has passed

- **Fixed** When GitHub's rate limit is used up and the Mac sleeps past the time it ends, PR Watch now asks GitHub again right after the wake. Before, the time asleep did not count, and PR Watch could wait up to one more hour while it named a time that had passed.

### A session that reads a PR's checks gets all of them

- **Fixed** A session that reads a PR's checks now gets all of them, so a red check past the 100th is never reported as "none failing". A check that GitHub could not start counts as failing there too, as on the card. A list of changed files that stops at 100 now says so.

### When Rebase now or Solve pushed nothing, the message says when you can press again

- **Fixed** When the base moved during a rebase, **Rebase now** said to press it again, but that press was refused. The message now says to press again once the card says Behind main. **Solve** now says why it pushed nothing, and to press again once the card shows the conflict. When someone else pushed first, both messages and the check's list say so. Before, some of them said "lease lost".

### One session PR Watch cannot read no longer ends the watch for stuck sessions

- **Fixed** PR Watch looks at its running sessions every minute and sends a silent one a message. When the saved record of one session was damaged, no session was watched any more, and nothing said so. Now the others stay watched, and the log names the session it cannot read, once.
- **Fixed** When the whole list of sessions cannot be read, the log now says so, once. Before, it said nothing.

### When PR Watch's database is busy, Plan by itself waits for the next check

- **Fixed** When PR Watch cannot write to its database, Plan by itself now stops and tries again at the next check. The tickets keep "Queued". Before, each ticket in turn waited for the same database, and its row said "Plan by itself could not start it" with the database's error.

### A session that was at a question still hears which findings a push fixed

- **Fixed** When PR Watch pushes while your session waits at a question or an approval, it tells the session after that. A late reply or a second push in between used to replace that message. The session then never heard of the first push, or which findings it fixed. Now it gets one message, with the newest push and the findings of every push it had not heard of.

### While GitHub has trouble, the banner keeps the time it began

- **Fixed** While GitHub has trouble, its error text often changes from check to check. The banner's "since" now stays at the first failure, and an outage of half an hour is reported in **Errors**. Before, each new text started the time again, so a long outage could go unreported and the "Can't reach" banner could stay hidden. When GitHub cannot finish a query, the banner is now the amber "GitHub down", not a red "Last check failed".

### The check's status shows three steps

- **Changed** The status, and the panel it opens, now show three steps: Read GitHub, Act on each PR and Read Jira. The old Write the cards step is gone. Saving what the check read is part of Read GitHub, so its time counts there, and a save that fails shows there.

### A teammate's PR that was a draft, held or closed while its review was paused is reviewed when it comes back

- **Fixed** A review of a teammate's PR can be paused by a network cut, a plan limit or your **Pause**. If its session then ended while the PR was a draft, held or closed, PR Watch counted that commit as reviewed. When the PR came back with no new commit, no review started, and the card did not say why. Now PR Watch queues a review for it when it comes back.

### A failed check of your PR gets its session also when GitHub refuses to list the runs

- **Fixed** When a required check of your PR fails, PR Watch first asks GitHub for the failed runs, to run them again. Some sign-ins may not read them, and some repos have GitHub Actions switched off. PR Watch now goes on without a re-run, and the check gets its session. Before, it asked again at every check, and the PR stayed at "waits: a check failed" for good.

### On Windows PR Watch takes away the session program copies of older releases

- **Fixed** On Windows, PR Watch now takes away the session program copies of older releases when it starts, instead of keeping one for every update. A copy that a session still runs from stays until a later start.

### Undo on a learned rule takes back that change only, and keeps the rules saved after it

- **Fixed** Undo on a **Learned rules** row in Activity now takes back only the change on that row. Before, it also removed every rule that PR Watch or you had saved since. Undo changes nothing when a later change rewrote the same rule, or removed a rule that this row had reworded. It then asks you to undo that later change first.

### When PR Watch cannot open its database at start, a window says why

- **Fixed** When PR Watch cannot open its database at start, a window now shows the reason, for example that a newer PR Watch wrote it. Before, the app closed without a word.

### Rebase now and Solve say when PR Watch cannot read your PR

- **Fixed** When PR Watch cannot read the state it stored for your PR, **Rebase now** and **Solve** now give that reason. **Solve** also gives the reason when it cannot read the PR's stored facts. Before, they said the PR was not one of your open PRs, although it was.

### When a review stops and PR Watch tries it again, its note on GitHub says so

- **Fixed** When a review stops and PR Watch tries it once more by itself, its note on the PR now says "It tries once more by itself." Before, the note told the author that a new push starts another review, although no push was needed.
- **Fixed** A review that ran out of time now says "The review hit its time limit." on both tries. Before, the first try said that the session stopped answering, and the second said "twice" also when the first had stopped for another reason.

### After an update PR Watch comes back also when the old app takes long to quit

- **Fixed** After an update PR Watch comes back also when the old app takes long to quit, and a failed restart is in the log and in Errors. Before, PR Watch could stay closed after an update, and nothing said why.

### When the window cannot read its page because the database does not open, the log says why

- **Fixed** When the window fails twice in a row to read its page, the actions log now gives the reason, once per outage. When the database does not open, the failure cannot be put in Errors either, and the log says that too. PR Watch then tries to put it in Errors at each later read that fails, until it is there. Before, the failure was lost, and nothing said why the window stood still.

### Delete branch on a merged PR names the commits pushed to it after the merge

- **Fixed** When someone pushed to a merged PR's branch after the merge, its button now says so, as in **Delete branch · 2 new commits**. The question lists those commits before the branch goes. Before, they were deleted with no word.

### Words about reviews and steps match the rest of the app

- **Fixed** "Review now" says in your own time when the day's limit ends: "tomorrow 00:00", where it gave a time in UTC.
- **Fixed** A review that may not approve now names the setting as Settings does, Approve when clear. A step of Stages says "Not started" with a capital, like the steps beside it.

### The load panel says when it could not read the programs

- **Fixed** When the list of running programs cannot be read, the load panel now says "not read" in amber, under "What we run" and under "Rest of the Mac". Before, it looked like a Mac with nothing on it.

### A detail and My tickets keep their lines in place

- **Fixed** In a detail, a long step of a running review wraps instead of passing the edge, a tick box stands at the first line of its words, and Reviewers says its name once.
- **Fixed** In My tickets, "A ticket is needed" stands under the ticket it belongs to, at the same indent.

### What's new, the update question and Settings are drawn cleanly

- **Fixed** In What's new and in the update question, two entries no longer run into each other, and each new heading stands apart.
- **Fixed** Settings, Usage and Welcome have one ground up to the dialog's edge, where the dark themes drew a lighter frame. A control that scrolls under the × no longer shows through it.
- **Fixed** The reason an update waits shows whole in the top bar when there is room for it.

### Buttons and steps have one look in every theme

- **Fixed** The button that goes on in a dialog is now as high as the one beside it, and a button's icon has the colour of its words. Before, the icon of a red button was drawn in black or white.
- **Fixed** A button you cannot press now looks the same everywhere: faint words that stay readable. Before, some buttons and web links faded instead.
- **Fixed** In the bar of steps, a step that has not started yet can be seen in every theme.

### A search in a package cache also counts what it could open but not read

- **Fixed** A search for text in a package cache now also counts a file or jar entry that breaks off while it is read, and a jar entry packed in a way PR Watch cannot unpack. A search of a single jar says the count too. Before, they were skipped without a word, so "no file holds" could mean "not looked at".

### On a PR with more than 100 checks, a check past the 100th that turns red shows on the card at the next look

- **Fixed** On a PR with more than 100 checks, a check past the 100th that turns red now shows on the card at the next look. The same holds for the checks of `main`. Before, the card could keep its old answer until something else on the PR moved.

### A review you paused goes on by itself at the next free worker, as its card says

- **Fixed** Pause on a running review said "goes on next", but it waited for **Resume** for ever. Now it goes on by itself, in its own session, once the PR that took its worker is done. With nothing queued, it goes on after the next review of its queue ends. **Resume** still puts it first.

### A list's heads and a detail's folds are easier to read

- **Changed** In a detail, what an open fold holds now starts after the fold's arrow, beside a thin line, and ends well before the next fold. A fold's count is never cut.

## 2026-12

- [v1.457.0](changelog/v1.457.0.md) · 2026-12-22 · A question a session asks after its ticket ended shows at once; A team preset made from your settings keeps your working hours; Update pressed in the menu bar while an update installs shows that install, not a second "Update now"; A question for you is no longer lost when PR Watch cannot read the list for a moment; A window frame that was slow only because the computer was busy is no longer an error; Turning on Auto-merge or Auto-rebase in Settings asks first; An author typed in Settings, Repos never ends up in another rule's row; A long wait reads "3 d", never "stuck 4320 min" or "30 h"; A ticket you create in a chat waits for your Start; A ticket that waits for your answer is not late, and a parked ticket is yours in Health; Sessions, Activity, Terminal and Logs line up and read whole in a narrow panel; A session's screen and the empty Terminal say each thing once; Escape in a Settings field only puts the saved value back; a second Escape closes Settings; When PR Watch cannot read its sessions, Stop on a ticket says so and changes nothing, and no second session starts on a ticket; A list's heads and a detail's folds are easier to read; A card says "Ready to merge" only when the merge itself waits for nothing; A ticket that is taken from you in Jira goes to Not yours also when it leaves My tickets, and its session goes on when you get it back; A Save of an instruction or learned rules closes only the editor it saved; Words kept for a Jira story, the state of an update and what your reviews already taught stay when PR Watch cannot read them for a moment; Create in New ticket makes no second ticket when you changed the draft after Jira did not answer; The reminder of a PR that waits for checks or an approval says it waits for GitHub or your teammates, not for you; Settings › AI provider stays in its window and its rules line up; Settings › Repos & rules stays in its window and is easy to read; The menu bar panel keeps its words apart; A search with no result says where it looked; The Repos pane lines up, and says how to add the first repo; Show labels says when the window is too narrow for them; A banner's link stands at the right, like the other notices; The top bar fits at 480 px, and its menus show their words whole; The load panel names no runners when you have no dev tools; An empty Recent says what will show there; The Review queue's workers read − 2 +; The Detail of a teammate's PR says each thing once and wraps its stages whole; A narrow PR reviews row keeps its number, its age and its badge; Merged today cuts fewer titles and wraps the long texts under them; Settings says what each switch really does; Undo last save says the time on your clock; Settings › Shortcuts shows each name whole; Search in Settings finds the look of the window; Settings lines up at any width; A new ticket's draft says what its links and its button do; What you attach to a message stands in tidy rows; A chat's messages are easier to tell apart, and say what to do next; Numbered lists in a chat and a draft line up; The Stages map fits a narrow window, and its words stay in their boxes; An opened ticket reads line by line, and says each thing once; My tickets' rows no longer overlap in a narrow window; My PRs and a PR's card stay whole at every width; A ticket you work on shows under Started, not in a closed fold; A teammate's comment written in the seconds a review starts gets its own review pass; PRs are listed by their last activity on GitHub, and a card's age is that time, on both PR lists; A finding your session answered shows that answer, and since when it waits for the review; A solved conflict whose push did not get through goes out at the next check; A PR leaves Your call again after PR Watch told its fix session to go on; The 4-hour reminder no longer says that a teammate's PR waits for you, and it does tell you about a parked ticket; Opening a stacked PR works after its base PR amended; Create in New ticket makes no second ticket after PR Watch quit in the middle; A Settings save never writes over a config.json you are half way through editing; A review whose only open point is the PR's title can no longer end with a change request; PR Watch never approves a PR that conflicts with main or has a red Stale main check; A reply or push note waits when PR Watch cannot read whether its PR is still open; PR Watch does less work each time it reads its page; On Windows, a claim names your session, and a session's build waits its turn; On Windows, a permission rule you copy is valid in Claude's settings.json
- [v1.456.0](changelog/v1.456.0.md) · 2026-12-22 · What PR Watch noted about a session goes a week after the session ended; A PR you are asked to review again says so when nothing on it changed since your last review; A review ends when its PR is merged or closed; PR Watch Plus and PR Watch (Dev) show their Mac notifications again; Ask for reviewers says that it asks only on a PR a PR Watch session built; A ticket whose PR was closed goes back to PR open when you open a new PR for it, or reopen the old one; A conflict session whose push did not go out says what really happens next; "Start in my session" that cannot open its terminal leaves the ticket as it was; A background session can no longer run a hidden command through printf; A resumed review that cannot start asks for changes on the teammate's PR only once; A finding your session already has no longer offers Send to my session; While you rebase a stack with --update-refs, PR Watch moves none of its branches; A session PR Watch ends is really gone, also when its program is slow to stop; PR Watch sends no second approval or comment while GitHub does not say who you are; A running review whose session died is tried again also when PR Watch cannot read its PR at that check; A ticket whose claim PR Watch cannot read stays in Not yours; A PR that merges after another one stays free once that one merged; Errors shows one row a week for the steps sessions were refused; The support file also hides your repo names where they are part of a session or folder name; Sessions are stopped less often on harmless reads; A branch that cannot be deleted marks only its own line; An update on Windows and Linux takes a release that carries the licence files; When the session of a ticket's second repo dies, PR Watch starts it again, and the ticket waits for the second repo's PR; A review that cannot start no longer posts on the teammate's PR at every check; On Windows, a click on a program or script shows it in its folder and never runs it; One session PR Watch cannot read no longer makes every other ticket look as if it never had a session; A story waits for main's checks when GitHub's answer about main was lost; A repo's new short name keeps what PR Watch knew about its PRs; What PR Watch noted about a PR goes when the PR itself is forgotten; While the panel says "Can't reach", "Next check" moves on with each try; The state list says on the PR's own row that a finished job waits for its turn; With checks every 30 minutes or 1 hour, PR Watch takes over a PR from a session it cannot reach; PR Watch leaves your local branch alone when git could not say whether you are rebasing it; Every check of a merge commit or a base branch counts, also past the 100th; A ticket that Jira lists twice shows once in My tickets, never as an empty row; What it did stays on the run you are reading when the running review ends; A rebase or a conflict session no longer fails because of an unrelated PR that cannot be read; A PR of yours on another branch than main keeps its behind count when a check could not read that branch; A sign-in to Antigravity that hangs is ended after 5 minutes and says so; The error about a page that could not be read stays until the page is read again; A review or approval that GitHub answers with a server error is looked up before it is sent again; A stopped review that waits hours for its second try no longer blocks the PR's merge; The error of a story's status comment stays until the comment is right; An empty entry that an older PR Watch left in your Claude Code settings no longer keeps its hook out; A PR whose ticket's claim cannot be read says that someone has the ticket; An open History list asks GitHub and Jira again only at the next check; Claim takes no ticket back from a session while PR Watch cannot read its sessions; Pictures in a Jira description or comment show as small previews; a click opens one large; After an update, What's new opens by itself once; Every dialog has the same edge and no shadow, and a red button no longer wears an X; A new ticket's draft shows its whole title and names each linked ticket once; A review that landed is found also when a comment starts with an empty line; On the first check of a server, a login read that times out no longer makes your own PRs a teammate's; On PR reviews, a deleted branch says so at once; A session that could not be started for a story's QA note is tried again; A queued or paused review stays queued when PR Watch cannot read its PR at one check; Approve never sends a second approval to GitHub; Claiming a ticket stops when PR Watch cannot read its sessions
- [v1.455.0](changelog/v1.455.0.md) · 2026-12-22 · Settings › Rules greys a group while one of its rules is saved; My tickets says when the first read of your Jira fails; A review that was stopped or ended at its time limit lets its PR go at once; A PR built on another keeps its private review when you rebase it onto the base PR's new commit; A PR whose read was cut keeps its card and the time it was really read; When a check could not read a repo's branches, a ticket someone else has a branch for no longer goes to Planning; A link the new-ticket draft could not drop says why, and a panel press that got no answer says so; A check with a story waiting for main's run ends sooner; Update and usage notifications follow the Notifications switch and your working hours; A fix in your own files outside the repo is accepted again when your git writes diffs with another prefix; A session cannot read outside its folders through a file named nul; A session is not nudged again past its limit when the count of its nudges cannot be read; Your look and your default AI tool stay when PR Watch cannot read them for a moment; A problem a session reports no longer sends a notification; Time a session still owes to Jira is kept when its record cannot be read; Your GitHub login works in any letter case in Settings; Building an image with Jib in a session no longer makes macOS ask about Docker Desktop's data; The Mac app carries its two licence files; The Claim question and the note button say it in fewer words; Undo, Move to Every repo and Dismiss in Activity all go out, also one right after the other; A subtask's by-hand checks stay one line in the story's For QA; A change handed to a session that cannot hear it now reaches it later; A message waits while PR Watch cannot read its session's record; A finished rebase is not thrown away when PR Watch cannot read what it kept about it; Two sessions that write at the same moment no longer lose a decision or a file they read; A ticket stays at its step when PR Watch cannot read the running sessions; A command typed in a terminal no longer keeps PR Watch busy until it is answered; An open History fold and the Tickets tab no longer make PR Watch read its whole page again and again; The review queue says when your new order was not saved; The Theme menu waits while your last pick is being saved; A chat message that waits for a working session is no longer thrown away; One session PR Watch cannot read no longer stops the reviews of other PRs; Discard on a new ticket asks before it throws the draft away; My tickets keeps a row's buttons and facts near its title; Settings › Repos keeps what you typed when another save answers; A session still hears that its PR is ready when PR Watch could not read the PR or the session; When PR Watch cannot read its sessions, it leaves worktrees and stopped rebases alone; My tickets says so when all your tickets are done or handed on; Taking PR Watch's hook out of Claude Code leaves no empty entry; A story's status comment takes a teammate's new status again; One PR that cannot be read no longer stops the pushes, notes and replies of every other PR; Removing one place's learned rules leaves your open edit of another's alone; A reference repo added at the same moment as another is removed: both changes stay; A paused review of a merged or closed PR leaves the list even when its session cannot be read; Ask for reviewers tries again after a broken answer from GitHub; A ticket whose claim cannot be read can be claimed back; A status comment Jira refuses is not sent again at every check; A ticket that ends in Jira closes its open question; Approve never sends a second approval to GitHub; Rebase now stops when PR Watch cannot read what it knows about the PR; A ticket's session still hears of a rebase when PR Watch could not read the session or the PR; A review that starts running is stamped with the moment its session started; A second start of a review leaves the running review's lock alone; Delete branch asks GitHub nothing when PR Watch cannot read which branch the PR has; Removing a reference keeps the one you are typing; A ticket whose claim cannot be read counts as claimed; PR Watch stays shut down when it cannot read whether you shut it down; A story held by a red run of its merge commit moves on once a later run of main is green; A ticket's Jira comments show the newest on top again; The Terminal keeps what you typed or pasted in the same moment as a clear or a copy; What it did stays on the running review when you go back to it before an earlier run loads; Claiming a ticket stops when PR Watch cannot read its sessions; A push by PR Watch leaves your local branch alone when git cannot list your checkouts; A subtask's session is not told to write the story's QA note when PR Watch cannot read its tickets; Stop and the dead-session check leave a review alone when its session cannot be read; Health says when it cannot read the database; Your PRs on a GitHub server that answers again stay yours when your login there cannot be read; A ticket's draft that could not be read is read again when you close and open its fold; An app that cannot open its database at start says why in the actions log; A ticket session is no longer stopped as "not yours" when PR Watch cannot read its saved tickets; A stuck session gets no fourth look when its count of looks cannot be read; Approve is refused when PR Watch cannot read whether a review runs or your change request stands; `jira changes --mark` no longer forgets every other ticket's mark when its file cannot be read; A PR or ticket keeps one chat when the list of chats cannot be read; A running review keeps its lock when PR Watch cannot read who holds it; A check that crashes before it begins no longer shows the check before it as ended just now; A ticket stuck at Your call asks Jira for a way once in 15 minutes, not at every check; When PR Watch cannot read its page, it tries once more after 2 seconds, and a second failure shows in Errors; The checker keeps the working hours that Settings shows; The span log names a GitHub call by its kind, never by a branch, a file or a tag; The Sessions count is right as soon as Check now answers; A search by name in a package cache says what it could not read; Turning working hours on or off keeps times you just changed; Check now with no network says it can't reach GitHub; Shut down or Power on that cannot be saved says the choice comes back at the next start; Of two finished subtasks, the one merged later carries the story's move; End session no longer closes a running fix or build when its state cannot be read; A review that starts to wait is stamped with the moment it began to wait; A daily cleanup that fails is tried again after 10 minutes, not every 5 seconds; A failed code search no longer starts a ticket in the wrong repo; The window fills by itself when it could not open the database at the start; When Jira's list of statuses cannot be read, the log says so, and another site's statuses stay out of the search; A QA note that begins with a word like Note, Now or Notifications no longer closes the story; A check with no changed ticket saves only the time of its Jira read; My tickets reads your tickets after you change the Jira site; `--state-dir` with no folder is refused, instead of using your own PR Watch folder; One AI provider rule that cannot be read no longer switches off every other rule; A ticket with no description in Jira is not asked for it again at every check; A message for a session that just ended says it has ended, not that it is still starting; A check that crashed no longer shows as still running; A network drop under a minute no longer turns the panel red; A Jira move through several statuses finds its way in a busy project; A search in a package cache skips what it cannot read and says so; Got it and Keep reviews only say when they could not be saved; `ticket-workflow check --once` sorts a new story's subtasks again; A PR with more than 100 checks has all of them read; An Approve that GitHub took says Approved, also when a review starts meanwhile; While the panel says "Can't reach", "Next check" shows the time of the next try; A check that cannot read your GitHub login no longer handles your own PRs as a teammate's, and says the login was not read; Undo in a chat says that the database failed, instead of "cannot be undone, or was undone already"; Sorting a story's subtasks no longer holds a check; A PR keeps its behind-main count when a check runs out of GitHub time; Two subtasks that merge at the same moment: the story's move and its QA note follow the same one; Rebase now says why it pushed nothing; Create pressed again finds the ticket Jira already made; The window no longer stalls when a new My tickets list arrives; The status bar's error count costs no read of its own while the Errors pane is closed; A story's wait mark goes when your last PR on the story closes; The window reads the sessions less often while their panel is closed; A message meant for a session's old run is never typed into its new run; A merged PR you removed from the list stays gone; A support bundle made while the settings file is broken still hides your names; A GitHub read made of several calls ends within its time limit; The window's update line reads what the page already read; The span log says which repo and which read each GitHub call of a check was; The tickets list reads faster; A push to main no longer reads every open PR twice; A page read asks the database once for what each card needs; The QA note, a status line and a By hand check go only into your own status comment; A click on a file link never holds the window; A paused review whose session died goes on next; On Windows a stopped command takes its child processes with it; A guarded session can no longer put or remove an agent settings file with git mv or git rm; A session ends when its program ends, also when something it started still holds the terminal; A PR whose session of yours cannot be reached goes to PR Watch's own session after 10 minutes; A session of yours that cannot be reached is tried again after 10 minutes; Ticking a By hand step never wipes the steps ticked before; A refused Undo last save shows the new list, so the next press can work; Escape on a refused setting takes its red line away with the typed value; A chat you have read loses its unread mark even when the first try to say so failed; A check asks GitHub once for the branches that name your tickets; Stop on a chat whose session already died stays a stop; A busy repo keeps the PRs it read; A Send to my session that waits is kept until it is really sent; A review post GitHub did not answer is looked up before it is called "not posted"; Opening a stacked PR works after its base PR amended; A path that starts with ~ opens the same folder everywhere, on Windows too; A story with no status comment of yours is read once a check, not twice; With the window in view, a burst of changes is read twice, not at every change; The window's merged lists and history read what the page already read; A fix session stopped by PR Watch's own database error is told to go on again; Stop on a running review stays a stop when a check runs at the same moment; On Windows each session has a pipe name of its own, and the host copy is never used half-written; A check uses the tickets read it just saved without reading it back; A private review gets only your build rules; The UI kit's gate and five-hour samples show the values they are set to; A release made by hand shows its notes in the Update dialog; After an update the new app starts once the old one has quit; The span log records each page read; The load panel never says the load equals the limit when it is over it; The slow database job log writes paths the same way on every system; A repo with a new name keeps its PRs' waiting replies and sessions; Windows paths and session scratchpads work; Windows sessions start, hear prompts, and end; Checks keep their database connection
- [v1.454.0](changelog/v1.454.0.md) · 2026-12-21 · Docs match the v1.453.0 merged cards and Terminal changes; Docs match the v1.451.0 and v1.452.0 window and settings changes; Build each pull request look once per check round; Windows process checks, skill links, rebase lock owner, and PR stages label; Less CPU during each check; Faster Jira ticket list checks; The Windows session connection frees its memory
- [v1.453.0](changelog/v1.453.0.md) · 2026-12-21 · Tests read answer bodies with serde_json; The clock uses chrono instead of its own calendar; Merged today rows name the author and merger, hand steps sit under their PR, and the band folds; Deleted unused helper functions; The Terminal opens in each PR's own folder; Less CPU while the window is out of sight; Five crates drop a dependency they never use; A Pause pressed while a check runs stays paused; Settings uses checkboxes and info icons
- [v1.452.0](changelog/v1.452.0.md) · 2026-12-21 · Settings says plainly when it cannot read your appearance, and Shortcuts names each view; Docs updated for Health placement and Clear this chat; Settings under 700 px shows the section list first; Faster Jira ticket follow with many tickets; A slow window alert names the pane that took the time; Clear in a chat asks before it wipes the thread; Quicker reads from the local store; Settings shows the right sections, aligned columns, blue links and clear hints
- [v1.451.0](changelog/v1.451.0.md) · 2026-12-20 · A ticket's story is looked up once per change; Fixed running reviews disappearing from the status bar after a pause; A check with many PRs reads the settings once for the cards; A Dock click opens a hidden window; Fixed Jira refusing status comment updates with HTTP 400; Narrow windows keep text clear and let open side panes fill the space; The tickets answer copies less; A Settings save that lands during a repos press stays saved; After an update on Mac the Dock shows PR Watch once; Parse the kept tickets read once per change; Side panes and Usage look alike, line up and mark external links; Docs sweep for the user guides; Faster checks by reading each PR picture once; Top bar fit, one Check now button, and clearer update notes; Built cards state once per store change; PRs built on yours also move after a fix or conflict push and at a later check; A whole Settings form saved beside another save keeps both
- [v1.450.0](changelog/v1.450.0.md) · 2026-12-20 · A check with many PRs to review is quicker; Settings rules use one number per row and always show a refused press; Week chart labels stay clear of each other and the axis; Menu-bar panel opens under the clicked icon on any display; The status follow is quicker with many stories; Updated how-it-works docs for review limits and quiet checks; My PRs hides missing subtasks, the queue counts workers once, and Auto review stays grey while idle; Four chat controls work as shown; Spring theme: amber badges and one edge on picked rows; A picked tab of a chat widget stays picked; A link to a PR opens its band even when you folded that band
- [v1.449.0](changelog/v1.449.0.md) · 2026-12-20 · Reference repo reads fetch the latest main themselves; Saving a rule or removing a group keeps other unsaved Settings edits; A rebase by PR Watch moves your PRs built on it; A PR follows its own repo's settings; Mid-flight window requests are queued, and Search reuses the window's tickets list; Two settings saved at the same moment both stay saved; Pressing the rail button of a hidden side panel shows it; Search group heads show the match count; A picked repo narrows My PRs again; A pull request past its time limit moves to Your call; Health shows what is true now; App start keeps the waiting-PRs hook that `session-start --install` put in; A new or renamed group never replaces another group; New chat stays disabled while a chat is opening; PR Watch's share of your Claude plan counts each conversation once, with its helper agents; A ticket refresh running during an update no longer logs a save error; One unreachable GitHub server stops only its own repos; An Antigravity review session no longer gets stuck in plan mode; Solve, Rebase now, Rebase all and Re-run stand only where their press works; A review session may check the syntax of a script in its own scratchpad; At GitHub's limit the app waits for the time GitHub names; History follows the GitHub account you use, and a repo you no longer watch leaves the counts; A session at its limit closes only after the one that goes on for it runs; Jira replies, times and refusals; Simplified BundleMask::from_config; Sleep never counts as work time, also after a restart and on Windows; The window calls the app's own code directly; Reduce animations works in the window again; Round elapsed time when recording a review pass end; PR reviews, My PRs and the review queue count and name things right; Less processor time on each check; A quiet check probes each repo lightly and reads only moved PRs in full; Two Confluence pages with the same title each get their own reference name; A session's settings say that hooks stay on; PR Watch rests while no window is on screen; Usage Day chart shows the whole day cleanly; One failed question to Antigravity no longer empties its usage numbers; PR Watch keeps the status comment in Jira true by itself; A quiet check skips unchanged git and Jira reads; The Terminal panel's Folder button lines up with its tabs; Window frames stay under 0.1 s during menu-bar updates; The Claude sign-in is done when claude ends, even if a helper keeps running
- [v1.448.0](changelog/v1.448.0.md) · 2026-12-19 · `prw paths` lists the settings lock file; PR Watch keeps its speed while its window is hidden; Choice boxes with the same name let the window rest; A switch given by the full repo name turns off the card's own switch; Bottom-left Terminal panel and updated Sessions icon; A typed Settings value is saved when you switch to another section or tab; A check reads each PR's facts with one database lock; A review that found nothing no longer shows "Changes asked" in red after a new push; Messages typed into a session's terminal arrive as plain text; Review discovery reads the paused reviews once, not once per PR; A ticket's rows are read in one read transaction; Saving a setting that did not change leaves the settings file alone; Base PR Watch app is now reviews-only; Updates work on Linux and Windows; Your GitHub and Jira tokens live in the system's password store; PR flow pure rules and state movers; A check with sessions uses less CPU to ask them; The old-folder warning clears when its program quits and never calls a folder unused when its users could not be read; A check with no new commits asks git nothing about a repo's copy it already knows; Every saved file goes through one safe save, and an update swaps the app in one step; A PR's text says when its diff could not be read, never leaves it out; The learned-rules pass asks the model once per batch and waits while the model is held; A chat opened during a usage hold gets its quick questions once the hold ends; Ended ticket session after park or answered question; Light themes and Spring; A chat session working on a long reply is no longer ended as idle; A check with no new commits does not compare your PRs with main again; Update pressed again after a half-done update no longer says "Changed in Jira"; Uninstall with Keep my settings off removes the saved tokens; A reopened ticket needs a PR merged in its new round before its session can mark it done; A stopped review is no longer shown as Changes requested; Chat quick-prompt chips show your message right away; The GitHub token is read from the keychain once a minute; Fixed three guard tests that failed on Linux; A GitHub refusal is read by its status, not its words; Rebase, push and review presses write through the database writer; A reopened ticket uses its new session and PR; The Jira read stays quick with many tickets; The Jira login file keeps its private rights; A program PR Watch starts is seen to end at once; Updated docs and skill notes to match the app; A ticket moved to another repo goes on with its conversation; A chat link to a program shows it in Finder and starts nothing; Resume puts a stopped ticket back in the step it left; Review now always starts the review or asks about the busy session; The trial merge asks git fewer times for each of your PRs; Kept owed ticket messages until delivered and accepted a late done; A teammate's Jira comment is done only inside the ticket's scope; A session log whose last line is long is read whole; The card knows when your approval no longer counts on GitHub; A repo's copy that was cut while it was made is made again; Ticket flow decisions moved to pure rules and mocks are now counted; A check that timed out is run again, as a failed one is; A review paused by a lost network waits for it, and a paused review of a merged PR ends; The GitHub token goes only to its own server; A handed-over review keeps its claim, and a short pass stays short after a usage limit; PR Watch reads its settings file once per change; A watched repo with no open PR no longer keeps the page on "No cards yet"; My tickets keeps the order of its status groups; The trial merge sorts PRs by repo once and clones each repo once a check; One ticket that cannot start no longer stops Plan by itself for the others; Resume works after a new push, and a Resume that fails changes nothing; At night the panel says the after-hours checks when the day is Manual; A build that cannot start leaves the ticket ready to build, and a failed restart keeps its retry; Manual after hours no longer promises a check; Settings shows a change made outside the window; A card that says "Your go" counts as waiting for you; A review keeps its claim while the Mac sleeps or the review is paused; Seven big files split by job, and big files are now counted; A session that ends by itself starts again once, after its program is gone; A sign-in check that gets no answer no longer counts as signed out; A review's end posts nothing when GitHub does not answer a read; A PR that has not moved is not compared with main again; A card of your PRs keeps a refused merge, an open change and a line comment right; Grouped Settings into 8 clear sections and folded model pickers; A typo in a review's findings no longer closes the open ones; A review that cannot take its old lock off does not start; Your approval comes back whenever a review's lock goes off; My tickets reads your settings and sessions once per answer; A check reads 12 repos at once, not 4; A review that died in the middle is tried again; A session reads every comment and file of a PR, not only the first 30; Every save is a short, plain change; Review queue buttons no longer hold up other saves; The menu-bar panel opens at once, also after a break; Push, rebase, merge, fix, and reviews pass one bundle of tools; Compact menu bar popover with three quick switches and a power footer; Each pane of the window asks, waits and answers for itself; Check now always starts a check; A check that was stopped never runs beside the next one; A failed daily cleanup is tried again; A staged fix names who pushes it; A release is no longer stopped by a token that is not one; The session guard refuses a Maven deploy named by its plugin; Review and turn Auto review on starts the review and turns the switch on; Keep brings back only this PR's own files; Session guard judges what a command does
- [v1.447.1](changelog/v1.447.1.md) · 2026-12-18 · A check edits a story's comment only when its text changes; A search with many stars ends at once, and the sign-in text shows every letter whole; A check asks GitHub for a quarter of the points, so a day's work stays under its hourly limit
- [v1.447.0](changelog/v1.447.0.md) · 2026-12-18 · A check reads Jira in as few calls as before 1.446.0; A review reads any repo it needs, not only the ones in Settings; The dot of main follows its checks that are run again or start later; A PR whose Auto review you switched on is reviewed even when its repo's rule says none; A settings file that cannot be read is never written over
- [v1.446.0](changelog/v1.446.0.md) · 2026-12-18 · Start in my session, Claim, step owners and carried Jira moves no longer hold up other saves; Rebase, push, check again and resume buttons no longer hold up other saves; One failed answer from Jira no longer wipes a ticket's sprint; The window draws a ready snapshot; A card that waits for you says why PR Watch stopped; A chat no longer gets a second session when a message and the chat check meet; Your last finished subtask goes to `Ready to Test` while a teammate's subtask is open; A checkout folder you deleted no longer holds the push; A long message no longer freezes a session; A check reads its repos at once again; Ticket buttons and the Jira moves list no longer hold up other saves; Buttons on a PR card no longer hold up other saves while GitHub answers; Chat and new-ticket buttons no longer hold up other saves
- [v1.445.0](changelog/v1.445.0.md) · 2026-12-18 · Slow repos keep their cards and show their age; Checking and ending sessions no longer holds up other saves; A card shows the facts it was meant to show
- [v1.444.1](changelog/v1.444.1.md) · 2026-12-18 · A rebase checks the folder and base branch first; A network drop is told once, where the answer comes in; A session's command takes your GitHub name from what PR Watch kept; A first PR that GitHub opened is found again when its answer was lost; A session reads a PR's code from its copy on this Mac; While the window is out of sight, the pages are read once in 30 seconds, not after every change; A card no longer reads facts that nothing writes; Merge waits until your teammate has read a "not changed" reply of yours; A text that is only an inline code piece sits level with the words beside it; A ticket's first PR keeps every commit made in its folder; My PRs show the check that still runs; While the window is out of sight, a check reads the pages once at its end; The hours of a session reach Jira also when Jira was away at its end; A session's end and its start each leave a clean record; Pages and checks load once what they used to load again for each ticket; The one-minute session check no longer opens every conversation folder
- [v1.444.0](changelog/v1.444.0.md) · 2026-12-17 · PR Watch says a week before that Claude's sign-in ends; A teammate's PR with open review findings no longer shows "Reviewed"; The 30-second session timer reads the pages only when it changed something; The chat's quote bar and bold text with code are drawn right; An Antigravity session never works without its hooks and its guard; A check ends while a rebase, a push or a session start still runs; My tickets and the PR cards find a story's sub-tasks in one pass; The review queue no longer sends its whole order with every card; A message to a session waits while the session asks you something; Inline code is a light box with a thin edge; A PR merges only when one list of conditions holds, and its card shows the same list; A comment or finding that is not really fixed is open work again, and its session is told; Hung commands now stop on time and failed saves are logged
- [v1.443.0](changelog/v1.443.0.md) · 2026-12-17 · PR Watch shows one icon in the Dock, also after an update and after a closed chat; An answer to a teammate waits only for its own comment, and its thread is resolved after the answer is posted; Bounded internal channels, single note owners, and shallower crates; Each check round writes down its CPU and memory; A step is noted as done only after it was done; My tickets and each check stay fast with many pull requests; A review session's words work only on the pull request it was started for; Claude's settings file keeps its private rights; Accented and non-Latin letters in outside text no longer stop PR Watch; Faster check rounds with full timing; The support bundle hides names that are private to you; Tokens of more kinds are blanked in logs and Errors; The Dev app's memory no longer grows while its window is hidden; Removed unused chart, diagram, route and mockup code; The session guard refuses writes under .git, the rg hostname option and Maven deploy goals; A session's file arguments to PR Watch's own words stay in the folders it may use; The session guard refuses writes to agent settings and hook files; The session guard checks every file a read command names; Fewer ticket reads and no idle page refreshes
- [v1.442.1](changelog/v1.442.1.md) · 2026-12-17 · Published builds carry no folder names of the computer that built them; Show already-there review findings in Detail; Include My tickets on the left rail in the README dashboard screenshot; Fixed Windows Clippy unused imports in session host tests; Preserve markdown formatting when copying chat text; Keep dev_panes frame ticks from freeing old board readings; Updated development and dashboard docs for PR Watch Plus
- [v1.442.0](changelog/v1.442.0.md) · 2026-12-16 · Check rounds no longer wait for Antigravity's usage; PR Watch and PR Watch Plus editions; Updated Usage day navigation docs; Rewrote review and dashboard docs into scannable pages; Updated Activity docs and Jira ticket skill
- [v1.441.0](changelog/v1.441.0.md) · 2026-12-16 · Added week, day, and 5h charts and pace gate to app Usage
- [v1.440.0](changelog/v1.440.0.md) · 2026-12-16 · Updated ticket settings and state diagram docs; Save and adapt rules from PR comments into Your instructions; Stop warning that a release download is a slow GitHub call
- [v1.439.0](changelog/v1.439.0.md) · 2026-12-16 · Fixed the menu bar panel's after-hours interval, contrast, and tile pick; Stop dev_panes frame ticks from reparsing settings on every live reading; Split PR waiting states into checks running, waits for approval, and ready to merge; Picture preview fits the image; Docs sweep for four docs pages; Removed two unused dependencies of `prw-backend`; Set sprint on existing Jira tickets from chat and Update in Jira; Changing the model in Dev chat works again; Split the sidebar repo list into smaller functions
- [v1.438.0](changelog/v1.438.0.md) · 2026-12-16 · Discard an open Jira draft from the chat box or CLI; Cleared the shape guard stray in `pr`; Allow mvnw and gradlew inside subfolders in build sessions; Clickable Waits on ticket keys show as links in ticket rows; Chat unread bubble clears on the first click
- [v1.437.0](changelog/v1.437.0.md) · 2026-12-16 · Calm PR and ticket lists with Detail on demand; Updated troubleshooting note for the sidebar red dot
- [v1.436.0](changelog/v1.436.0.md) · 2026-12-15 · Fold rail labels under 1100 px, keep center at 320 px, and keep bars clear; Fixed a crash in `prw jira qa` on fenced code blocks in lists; Refused wrong-binary calls log as info instead of a warning; Report a bug and Documentation links in Help menu and Errors pane; Fixed Windows build of settings accounts test; Allow git restore flags and commit hashes in build and fix sessions; Avoided reparsing usage and settings on dev pane frame ticks
- [v1.435.0](changelog/v1.435.0.md) · 2026-12-15 · Narrow panes wrap tight rows without overlap; Review sessions can run read-only date commands; Repos list shows main CI on each dot; Clicking Dev chat rail button closes the panel when already open; Docs now say how a click selects and opens Detail; Refresh cached PR picture and card after automatic rebase or push
- [v1.434.0](changelog/v1.434.0.md) · 2026-12-15 · Updated row click docs for Detail; Faster paging in Recent; A slow window frame names its slowest step; Consolidated the right-rail dev buttons into six panels
- [v1.433.0](changelog/v1.433.0.md) · 2026-12-15 · Kept dev panes frame ticks off blocking work; Guarded Unix-only test helpers so Windows Clippy passes; Cleared CodeQL log-injection alert in test suite; Review retries no longer loop refused on the same head; Updated six documentation pages to match the app; Tightened the review, fix, implement and ticket workflow skills; Fixed Windows build errors in Unix-only tests; GitHub client fails fast on unreachable hosts; Live session line under the My PRs stepper; Check steps timeline bar no longer overlaps long error lines; Double-click or row Detail button opens Detail across My PRs, My tickets, and PR reviews; Your go wait marks wrap in detail and post to chat; Live and collapsible turn activity in Chat and Dev chat; Remove duplicate plain skill symlinks and stale unprefixed skill folders on install; Removed two unused dependencies of `ticket-workflow`
- [v1.432.0](changelog/v1.432.0.md) · 2026-12-15 · Refused steps that are off on purpose log as info; Ticket questions clear once answered, and a round of questions takes 1-click answers; `refs` read commands split into smaller functions
- [v1.431.0](changelog/v1.431.0.md) · 2026-12-15 · Cleared the last shape guard stray on the devboard; Removed the Title setting; Updated the README, install guide, and event wording; PR Watch opens its window right away and stops duplicate hidden restarts; Reviewing lock fix hint without a repo login; Run in Chat on Your go waits and automatic resume after Clear; Reference repos keep the real git error
- [v1.430.1](changelog/v1.430.1.md) · 2026-12-15 · Cleared nine CodeQL alerts on UI ID names; Clear CodeQL cleartext-logging alerts in crates; Guarded Unix symlink store tests on Windows; Ready drafts resume closed ticket sessions; Refused reads of disallowed skills now log as info; Untouched tickets can now be started; Upgraded tray-icon to remove unsound glib 0.18.5; `pr-watch read` usage names each form's arguments
- [v1.430.0](changelog/v1.430.0.md) · 2026-12-14 · Added GitHub community files, issue forms, and PR template; Faster main-branch checks when GitHub is slow; Fixed slow window frames in dev panes; Full wait steps in Your go rows, Detail header, and list tooltip; Refused writes to read-only folders log as info; Session prompt frames now name the right command; The window no longer freezes while an update restarts the app; Cut icons.rs::svg into smaller functions; Stand-up chat chip asks for a short daily update; Simpler types in the usage code; Updated drifted docs and ticket-workflow skill
- [v1.429.0](changelog/v1.429.0.md) · 2026-12-14 · Unified markdown rendering across chat, drafts and tickets; Cleaner open ticket trees and questions in My tickets; Fixed slow window frames during appearance updates; Updated drifted docs for the top bar, references and releases
- [v1.428.0](changelog/v1.428.0.md) · 2026-12-13 · Persistent quick-prompt chips in chat
- [v1.427.0](changelog/v1.427.0.md) · 2026-12-13 · History shows cached rows right away; GitHub Sponsors link
- [v1.426.0](changelog/v1.426.0.md) · 2026-12-13 · Draft fold renders formatted markdown in a recessed box; Cleaned up the tickets feature; Scope hint under the GitHub token link; Each step of a ticket's flow loads one page: PR Watch's start and end, one main piece, then your appends; PR Watch logs the exact quit trigger in actions.log and dashboard.log; Three repeats removed from My PRs, My tickets and Usage; Status popup scrolls inside the window; Faster reference repo syncs during check rounds; Usage's gap, last 12 hours and 168-hour week written in one place; My tickets' Jira step sends you to Settings for the Jira token; Top-bar interval pill shows after-hours mode and working-hours menu; A finished review pass no longer starts again for comments it already read; A slow window frame now says where its time went; The tickets code passes its outside parts as one bundle; Updated AI provider and usage docs; Confluence pages as reference sources
- [v1.425.0](changelog/v1.425.0.md) · 2026-12-12 · Ticket details put the description and each comment in its own box
- [v1.424.0](changelog/v1.424.0.md) · 2026-12-12 · PR Watch's chat shows a line when its session compacts
- [v1.423.0](changelog/v1.423.0.md) · 2026-12-12 · Empty chat chips come from its own session
- [v1.422.0](changelog/v1.422.0.md) · 2026-12-12 · Updated the My PRs docs for in-process reads; Ticket state machine proof tests; Windows Clippy passes on prw-types tests
- [v1.421.0](changelog/v1.421.0.md) · 2026-12-12 · Dev tool buttons sit below app buttons on both icon rails; Docs sweep for status bar and card switches
- [v1.420.0](changelog/v1.420.0.md) · 2026-12-12 · Ticket waits on a teammate's Jira subtask; README describes PR Watch as a desktop app for macOS, Linux, and Windows; Aligned the `Auto-fix`, `Auto-push`, and `Auto review` toggles
- [v1.419.0](changelog/v1.419.0.md) · 2026-12-12 · Old-note hide failures stop re-reporting from a cached PR picture; Updated docs and review skill for recent changes; The bottom bar and chat pickers name the CLI a session would start on; History puts PRs left in No sprint into their sprint
- [v1.418.0](changelog/v1.418.0.md) · 2026-12-12 · Faster ticket reads without stalling database writes; Claude usage line in the bottom status bar; Fixed Windows Clippy warnings in store and adapters
- [v1.417.0](changelog/v1.417.0.md) · 2026-12-11 · Only show data and controls for the active AI provider; Bundled app finds its skills; Relaunching after auto-update on macOS starts the new app; Right sidebar can expand past 45% of the window; Tickets waiting on others no longer restart their ended session; Stale short comments already gone on GitHub no longer warn; A queue step no longer counts usage and login checks; Fix sessions read the shared rules and review sessions read prw-tests; Removed unused dependencies from `prw-app`; Conflict passes handle force-pushes and missing conflict files; Background sessions allow more safe forms and quiet expected refusals
- [v1.416.0](changelog/v1.416.0.md) · 2026-12-11 · PR Watch no longer needs the GitHub CLI; Faster session-hold checks during Act on each PR; Status counts exclude info guard refusals; Sidebar badges and status pills have more breathing room; A push from the dev chat authenticates with GitHub and never waits on a prompt; Sending `/exit` or `/clear` in the chat box stops or clears the chat; Live panel slices include update status; Antigravity nudges no longer hit a foreign language server; Git credential calls work from `pr-watch` and `pr-watch-app`
- [v1.415.1](changelog/v1.415.1.md) · 2026-12-11 · Open-source release on public GitHub
- [v1.415.0](changelog/v1.415.0.md) · 2026-12-11 · PR reviews moves Stages into Review Detail; Closing waiting ticket asks from any chat; PR Watch (Dev) corner tab app icon and Dev chat icon
- [v1.414.0](changelog/v1.414.0.md) · 2026-12-10 · One-click dismiss for note rows in questions; Default CLI, Chat pickers, and status copy follow the active provider; Antigravity sessions default to Gemini 4 Neon; Closed tickets clear their Questions rows; Clear stale Changes requested after re-requesting a reviewer
- [v1.413.1](changelog/v1.413.1.md) · 2026-12-10 · Restore dropped approval after a clean re-review; GitHub writes, clones and git sign-in now use the pasted token; `prw config me` returns the reviewer's login; A fix session reads its story's notes folder, and a wait on you names the card's Chat; Tickets stuck in Pending find Ready to Test, and stuck rows open Jira; PR Watch reads checks, diffs and releases with your token; Faster check rounds, queue steps, and My PRs ticket lookups; Two tools and no server; PR Watch reads PRs, reviews and threads with your token; Cleared four strays of the shape check in settings; prw merge-after names a PR of the same ticket; prw merge-after names a PR of the same ticket; Settings › GitHub signs in with a token you paste; A window frame no longer counts the wait before drawing; A fix session waiting on you is no longer re-sent open findings; The Review fold waits for a review and shows its summary, and the Reviewers row lists one login per line; The check lists ticket branches in one request per repo and fetches each clone once; Fixed a review pass's state changes carrying a stale time; Fixed a review pass's state changes carrying a stale time; A queue step no longer counts the start of a review; A review session can reply in a review thread; A markdown link whose text is code shows as one code-styled link; Rebase now takes a PR at Waits for GitHub that is behind main; An older PR Watch stops on a newer database instead of failing on its replies; Fixed the dev app's PATH and tmux read errors; Cleared shape guard strays in testkit; Fix sessions wait and resume after PR Watch errors; The git host is one port: writes, branches and sign-ins go through it
- [v1.413.0](changelog/v1.413.0.md) · 2026-12-10 · Refuse file paths passed as reply text; Your own PR leaves In review when no review is coming; A chat's session cut during your order starts again once; A background session's refused reads pass, and a refused curl or mkdir is info; A ticket's PR opens as a draft and is marked ready after its private review; Docs no longer mention the phone
- [v1.412.0](changelog/v1.412.0.md) · 2026-12-09 · An ended session leaves no dead process; The git host's reads are typed, and every PR read goes through one port; A review pass reads its diff at the head it reviews; A reviewer's question is answered from facts first; PR Watch measures how long its calls, checks and sessions take; Every long list draws only the rows in view, and no row pops in or out; A prw word run without its arguments prints its own form; Chat tabs stay in one row; Settings has no Phone section for now; A chat links file paths and markdown links; The check reads its PRs, base tips and compares through the git host port; The conflict pass compares with main once a PR's parent merged; A My tickets row names the ticket that blocks it; A merge-after blocker shows on the PR card; A hold lists its conditions and the PRs it names; A reply is never posted twice; My tickets shows the asks for a ticket again; A chat's "A ticket is needed" card opens the New ticket chat; Buttons, dropdowns and charts read in every theme; PR Watch reads and writes GitHub through one git host port; History shows every PR in its sprint after the first search; The Review count reads the same on every card; Every PR row names its repo; Dialogs end the same way and close from the same X; Plan by itself, the ended-session check and the Jira moves decide from plain values; The subtask sorting turn reads only its own folders; Each PR card has a Reviewers row under its fold; A comment with a long file path stays inside the Detail; Docs match the app again; A PR with every finding handled says All handled; Each PR has its own Auto review switch; The ticket flow and the new-comment check decide from plain values; Reference repos is a picker right after Repos; A refused `git -c` of a background session is info; My tickets' sections are folds; A refused `cd` now shows as info in Errors; A dragged tool button shows the spot where it lands; PR Watch uses much less CPU while nothing changes; A read of many tickets gives one answer per ticket, and new comments are read 4 at once; The README shows today's main window; A chat offers fixed answers as buttons; A click on a teammate's PR in PR reviews opens it in Detail; A selected log box's outline ends at the log's last line; The store writes through one path, and an automated move from an old read writes nothing; Buttons for handover and settle under the prompt; A sent chat message shows at once; The side bar counts the PRs that wait on you; The status bar hover names the real model and effort; Model turns, messages and the plan read leave the core; A chat hears how a push it waits for ends; PR reviews puts a teammate's PR in the first section it matches, and a tag names its state; The session host, the programs and the notices leave the core; A fix session you start can stage its fixes; A new PR in a repo with auto review off waits in Not reviewed; The GitHub, git and Jira adapters leave the core; A ticket card's question now has its Chat button; A build session may search PRs; A refused web search or `python3` script run is info; A refused `docker ps` is info; A refused `helm` is info; A refused read of all ticket checkouts is info; A refused read of all ticket notes is info; A refused read of a watched repo's clone says how to read the repo; A refused `file`, `shellcheck`, `git hash-object` or `gh repo clone` is info; A ticket's plan session stays ended once the plan is ready
- [v1.411.0](changelog/v1.411.0.md) · 2026-12-08 · A defect your PR causes in old code holds it; A part session's time is logged on its ticket in Jira; The database moves out of the core; Claude Code starts with its Chrome integration off; A chat post with no words is refused; The words of a command move out of the core; A chat has a model and effort picker in its message box; A violet Dev chat button in the developer edition; My PRs, Detail and PR reviews keep their parts apart; /settle and /handover in any session on this Mac; The ids and plain values move to their own crate, `prw-types`; A chat table uses its bubble's width, and only known ticket keys link; Status and load in the standard top bar; Fixed Repos auto-review controls, row overlap, and Digs/Runners session views; My PRs History fold; Close mark on every open side and bottom panel
- [v1.410.0](changelog/v1.410.0.md) · 2026-12-07 · Ids that cross adapters are newtypes; Give every dev tab its own icon; Clear the shape guard's strays in cards; Devboard panes draw with PR Watch widgets and themes; Docs match the app again; Refused schedule calls in Antigravity sessions log as info; Cut Start::begin_as into smaller functions; Dev tabs show live state counts on their icons
- [v1.409.0](changelog/v1.409.0.md) · 2026-12-07 · Status bar shows session CLI and dev builds source; Clearer levels, tree guides and folded older sprints on My tickets
- [v1.408.0](changelog/v1.408.0.md) · 2026-12-07 · Stripe labels and developer edition layout; Unified model provider port
- [v1.407.0](changelog/v1.407.0.md) · 2026-12-07 · Draw lag ignores an unfocused window; Refused `prw read job` and `prw read save` name the scratchpad and log as info; Sign in to every CLI from Settings; Cut Jira settings UI into smaller functions; Button labels stay on one line; Stopped review comments say why and what comes next; Developer edition DMG and automatic updates
- [v1.406.0](changelog/v1.406.0.md) · 2026-12-07 · Retried pushes keep replies, and resumed sessions check their worktree; Each `prw` command has its own line in the guard list; Antigravity sessions start in auto mode and handle guard tools; Provider sign-ins move to AI provider and Keys becomes Shortcuts; Review lock posted before the session starts; Ids that cross adapters are newtypes; Per-provider model and effort defaults for every session kind; Developer edition docks devboard panes and dev chat; Fixed text wrapping and decision rows in the ticket Detail view
- [v1.405.0](changelog/v1.405.0.md) · 2026-12-06 · Claim replaces Give back and makes claimed PRs read only; Jira goes through one ticket-board interface
- [v1.404.0](changelog/v1.404.0.md) · 2026-12-06 · Style sheets in all 14 themes, colour fixes, and a contrast guard; One type for PR numbers; The automatic update no longer waits for a note file Claude changed
- [v1.403.0](changelog/v1.403.0.md) · 2026-12-06 · Every session PR Watch started has Stop while its job is open; a PR you stop is Stopped, and Resume is yours; Every component has a style sheet in all 14 themes
- [v1.402.0](changelog/v1.402.0.md) · 2026-12-06 · Run PR Watch sessions on Claude Code or Antigravity
- [v1.401.0](changelog/v1.401.0.md) · 2026-12-05 · A ticket's plan is a list of steps, each Agent or You, with ticks and Done in Detail
- [v1.400.0](changelog/v1.400.0.md) · 2026-12-05 · My PRs gets the rounded tree and taller story heads; A merged PR shows where it is deployed
- [v1.399.0](changelog/v1.399.0.md) · 2026-12-05 · Update check no longer fails with a work tree error; Named fields replace same-type tuples; A merged PR lists the steps left to check by hand; Cleared the board window's shape strays
- [v1.398.0](changelog/v1.398.0.md) · 2026-12-05 · Skills read the same on Claude Code and Antigravity; Fixed an empty row after a long code piece
- [v1.397.0](changelog/v1.397.0.md) · 2026-12-05 · A subtask with a part by hand is offered Close on merge; A Jira list keeps its items and numbers around a code block; A ticket session may build kustomize with a flag and remove tracked files; Fixed missing session-only skill links and local work retries; PR Watch's window restarts into a new version by itself, also while hidden; One odd Jira read no longer moves a ticket to Not yours; A ticket folder that moves onto its base keeps its own commits; `prw pr-staged` refuses a base branch that is gone or whose PR merged; `prw pr-staged` refuses a base branch that is gone or whose PR merged
- [v1.396.0](changelog/v1.396.0.md) · 2026-12-05 · `prw jira` refuses Jira wiki markup in a Markdown file; `prw jira` refuses Jira wiki markup in a Markdown file; Settings, Welcome and Usage open as a modal; Repos & rules shows each rule group as a table; My tickets shows the ticket you pick in Detail; Quitting no longer records a timer error; A solved conflict goes on whatever editor your shell names; Sessions can inspect compiled classes in Maven jars with javap; Stages arrow labels no longer overlap, and arrows cross less; The chat's message box is its bottom section again, three lines tall, growing with the text, no raw session id
- [v1.395.0](changelog/v1.395.0.md) · 2026-12-03 · Settings writes back a repo's old Auto review and undoes the switch in Repos; A card's chat no longer lists its sessions; Sessions in two lines, My tickets as a tree; A ticket with a part by hand left says what is yours, also once it is Done; A review pass stays on the head it reviews; UX sweep of Settings and the menu-bar panel; UX sweep of My tickets, My PRs and the reports
- [v1.394.0](changelog/v1.394.0.md) · 2026-12-02 · A fix session can reword a commit through PR Watch; A review session can view the image files a PR adds; A review session can view the image files a PR adds; A part by hand goes to Local work first; Health says when the checks stopped; A ticket left for your part by hand says what to do; Draw lag ignores a window whose frames come too far apart; A card whose owner session is gone follows the picture after two checks; A 502 from one repo skips that repo; the check reads the others; A 429 on your plan's usage is a wait, not an error; Release notes show formatted, and one cause shows once
- [v1.393.0](changelog/v1.393.0.md) · 2026-12-02 · One chat, docked on the right of the window with tabs, part 17: questions; One chat, docked on the right of the window with tabs, part 16: entries, the sessions head, Ask and the chips; One chat, docked on the right of the window with tabs, part 15: entries, the Chat icon on every row
- [v1.392.1](changelog/v1.392.1.md) · 2026-12-01 · One chat, docked on the right of the window with tabs, part 14: attachments; One chat, docked on the right of the window with tabs, part 13: widgets, the draft row, the Jira comment and a typed "create it"; The chat draws the widgets its session puts in the thread; A review pass stays on the head it reviews; The session viewer scrolls back and opens at the dialog's size; A private review can read the staged fix it is told about; Your PR goes on to merge after the fix session's push; A chat's session can keep a widget in its thread; start-pass fetches the head it locked before it compares a rebase; The chat panel has a tab per chat, a New chat button and Clear; A chat moves and assigns a ticket, and a session raises a note; A chat edits a PR and PR Watch's own comment, with Undo; A chat's switches show Undo, and a chat tells any session; A refused git option that writes a file shows in Errors as info; A Jira request with no answer no longer records an error; Draw lag counts only the time the window could show the change; A chat session hears when Create made its ticket, and links open; A review session takes the model row of its pass; A session is told which call reads a ticket's description; The watch log names the day and each start; The review skill names `"existing": true` before the post; A ticket whose Jira move has no way goes to Your call; A refused bare `prw heartbeat` names `prw review heartbeat`; `prw read refs grep` reads `a|b` as either word; A review can edit its own inline comment; A mistyped `prw read` names only the missing reads; `end-pass --no-mark` says the head stays unmarked; A review held by a fix session says so; One error when origin cannot be read for many repos

## 2026-11

- [v1.392.0](changelog/v1.392.0.md) · 2026-11-30 · The guard no longer refuses a search because its pattern starts with `/`; A checkout's app rebuilds its program after the checkout moves; The Repos button starts first on the right bar; The Repos button no longer shows a made-up badge; A build session waits only for another PR Watch session's build; Made the window's frame drawing simpler; Cut the window's frame drawing into smaller functions
- [v1.391.6](changelog/v1.391.6.md) · 2026-11-29 · A session that stops on Claude's network error goes on by itself once; A chat presses a ticket row's buttons; A health line says when this failure began; The usage error names its cause
- [v1.391.5](changelog/v1.391.5.md) · 2026-11-28 · A fix session may take a file as origin/main has it; A review session may read a repo's releases; A build session may watch a CI run; An open handed change shows on its card, with Mark done; A build or fix session runs its repo's own scripts; A drafted reply posts once after a push; A resolved comment leaves `prw open` at once; A merged ticket with a part by hand says so and becomes your task; Fixed a refused word for an item that another PR also has; A session refused `prw ticket-start` hears where it runs; A conflict session can take one side of a file; A review searches Jira before it says there is no ticket; Selectable chat text and styled code blocks with copy buttons; The rebase question uses the main button and plainer wording; The chat dock fits its space; My PRs Review now and finding marks show their pending state at once
- [v1.391.4](changelog/v1.391.4.md) · 2026-11-27 · A build session may run gh search code; A session may run kubectl kustomize in its folder; A chat's draft and its Create in Jira buttons show only once the session has finished the draft; A "not changed" reply says it posts at the next check when no push is due; Self-start prints the staged work after GitHub refused its push; After a rebase, your PR in a repo with no review goes back to Waits for GitHub, not In review; A review session stopped at Claude Code's trust question never counts as a review; A PR in Fixing whose fix session cannot start says why and moves on, and Detail names one owner; A review session stays open while a finding it put in Debating waits on it; A PR that pr-staged opens is yours at once for pr-edit; A conflict session under a merged parent PR rebases onto main; Detail Not ready rows stay inside the panel, list what they count, and wrap step cells by word; Ticket sessions read Repo / Service lines and prefer sibling PR repos over title words; The window updates PR reviews within a second of a pass state change and logs draw lag; Auto-rebase rebases a PR of yours that is behind main while it waits in Your call; A session may run what its skill or its brief names, and a refused read names the prw word that reads it
- [v1.391.3](changelog/v1.391.3.md) · 2026-11-26 · A new head waits for its own checks and approval; The Review queue's presses show at once; Review now shows at once; A session's screen can type into the session, behind Allow input; A session's screen says when it keeps the session's own size; The list row and the card's head say Rebasing…; A chat can give a ticket's body as a file; The Review queue's presses and a running review's presses show at once
- [v1.391.2](changelog/v1.391.2.md) · 2026-11-26 · The ticket presses show at once; Approve and a Sessions row's press show at once; End chat session answers at once; Every press of a My PRs card shows at once; `prw jira row` finds a row by its PR link, and `--remove` takes a row off
- [v1.391.1](changelog/v1.391.1.md) · 2026-11-26 · A chat presses a card's buttons; A session's screen fills its dialog and draws Claude Code's symbols; A chat on a PR or a ticket starts with the card's whole text; A review reads its checklist right before the verdict; A chat reads any session and every page of the app; The window draws an answer when it comes; Tool buttons can be dragged between the icon bars; Tool buttons can be dragged between the icon bars; Settings, Welcome and Usage open in their own windows; Settings, Welcome and Usage open in their own windows; A press shows at once; Messages send on Return
- [v1.391.0](changelog/v1.391.0.md) · 2026-11-24 · The window works like IntelliJ, with no tabs; A review session may run gh search prs; Ended chats keep their message box; One chat with no guard and no rule of its own; One chat with no guard and no rule of its own; One chat with no guard and no rule of its own; One chat with no guard and no rule of its own; Cmd-Q ends the app, and a launch while the window is hidden shows it; A plan session may search code, and a session may list branches; prw serve stops keeping fold state; A fix the review read while staged is not reviewed again after the push; The UI kit is for the developer edition; My PRs rows open in Detail, and the icon bar holds the main features; The web page and its UI kit are gone; A ticket whose plan is ready offers Build it; The new window answers what your tickets ask; The new window's PR reviews, Review queue and Settings get their last controls; The new window has the chat dock; The new window's My PRs card has every control the old page's card had; PR Watch.app opens the new window; The new window's controls are listed and each one is pressed in a test; The new window stays in the menu bar, and its top bar works; The new window has fourteen themes; The new window closes My PRs and PR reviews with the merged PRs, and Recent shows what happened; Repos & rules, Claude Code, Phone and the Jira lists in the new window's Settings; The new window shows a waiting update beside its buttons; The other Settings sections in the new window; The menu-bar icon and its panel in the new window; A fold in the new window no longer bounces; A New ticket edit shows its description as a diff in the new window; Stages and Expand in the new window; A refused mv is told to use git mv; Usage in the new window; The Review queue in the new window; My tickets names who claimed a ticket; A comment handed over with your-call no longer starts the fix session again; A push that only rebased a PR of yours keeps its private review; Every session may read its git remotes; Fixed a product name flagged by the writing check; PR reviews start a review in the new window; A fix session reads the verify-changes skill on the first try; Fixed a moved ticket's session keeping the old repo's name; A "Repo / Module:" line decides the repo of a ticket; A "Repo / Module:" line decides the repo of a ticket; A ticket folder that cannot move says what to do next; PR reviews open a card in the new window; PR reviews move to the new window; Open terminal and the session presses move to the new window; Sessions move to the new window; Activity and Logs move to the new window; Errors and Health move to the new window; A ticket's buttons stand by weight in the new window; A started ticket opens on My tickets in the new window; My tickets has a Waiting for you band; The new window shows My tickets; PR Watch no longer ships the ticket board; The new window has a search popup; The new window has a Welcome tab; The new window has Settings › Keys; The new window has Settings for Jira, and hides tickets while signed out; The new window has Settings, with GitHub and Credentials; Automatic review turned on reviews at once
- [v1.390.1](changelog/v1.390.1.md) · 2026-11-22 · The new window adds a repo; The new window groups My PRs by ticket; The new window shows a running review with Pause and its nine steps; The new window shows an opened card's replies and Start a fix session; The new window keeps its card folds in prw; My PRs opened card in the new window; My PRs in the new window; App icon from one SVG; UI kit pane; Shared UI toolkit
- [v1.390.0](changelog/v1.390.0.md) · 2026-11-21 · Made the rebase-now wait test faster; The wait line for main's run names the job and links to it
- [v1.389.0](changelog/v1.389.0.md) · 2026-11-21 · The dashboard opens on time after an update or fresh launch; Fixed a generator with no yield in the ticket board test kit; A check no longer keeps a CPU busy for most of a minute; The new window opens as a preview; The Jira move is a step of the ticket
- [v1.388.0](changelog/v1.388.0.md) · 2026-11-21 · The Ticket chat moves its ticket and edits its status comment when you ask; A subtask's merge takes its lines off its story's status comment; The ticket board's CI news reaches a busy session fresh; A session of yours keeps a decision on the story, and the fix session reads it
- [v1.387.0](changelog/v1.387.0.md) · 2026-11-21 · prw claims lists every ticket claim; prw own is now prw yield; Fixed a promise the comment link left unhandled; A teammate's PR with a red Stale main waits for its author
- [v1.386.0](changelog/v1.386.0.md) · 2026-11-20 · Every state's limit names its last stop, and Health lists your long waits; `prw writing check` flags he, she, him, his, her, hers, himself and herself; A conflict or Behind main on one check moves nothing, and Your call leaves by itself; Errors that print only a bare cause name the step that failed; Team presets lists only the presets you add; A new Jira comment turns your ticket's row amber; A PR's state answers every GitHub fact in one place; Fixed a card that moved on GitHub's UNKNOWN answer about conflicts
- [v1.385.3](changelog/v1.385.3.md) · 2026-11-20 · Fixed a stacked PR left in conflict after the PR under it squash-merged
- [v1.385.2](changelog/v1.385.2.md) · 2026-11-20 · Fixed a Jira answer cut off part way still showing as an error in My tickets; Fixed a Jira answer cut off part way still showing as an error in My tickets
- [v1.385.1](changelog/v1.385.1.md) · 2026-11-20 · Made the check loop test faster
- [v1.385.0](changelog/v1.385.0.md) · 2026-11-20 · A ticket reopened in Jira leaves Done and can be started again
- [v1.384.3](changelog/v1.384.3.md) · 2026-11-20 · Fixed a Jira answer cut off part way showing as an error
- [v1.384.2](changelog/v1.384.2.md) · 2026-11-20 · A held PR Behind main tells its session; A build session may run the team skill's CloudBeaver query; A claim holds its PR in every stage
- [v1.384.1](changelog/v1.384.1.md) · 2026-11-19 · A held PR's session hears again what waits on it; A held PR's session hears again what waits on it; A session's bare `prw help` passes the guard; Cleared 31 shape strays in the core code; A refused merge whose base moved goes back to Behind main; A refused merge whose base moved goes back to Behind main; A fix session's refused word names the session that holds the PR; Cleared 32 shape strays in the core code; A PR description edit says when GitHub's text differs from your file; The story's PR line counts a private review's open finding; A press's answer reads true, part 2: a 2xx answer with no JSON body counts as done; Self-start names one head for the last private review; A finished review pass no longer shows Get ready; A review session searches the code at the PR head; Fixed end-pass approving a PR whose base is not the default branch; A build session may run docker image inspect; A press with no answer says it may have worked; A read refused in a package cache names `prw libfile`; prw read job saves a CI log with colour codes; A refused read names prw read refs; A build session can wait for another's build; The push note and the rebase comment end with the AI line
- [v1.384.0](changelog/v1.384.0.md) · 2026-11-19 · My tickets reads Jira again on its own button
- [v1.383.4](changelog/v1.383.4.md) · 2026-11-19 · Cleared 9 shape strays in the core code
- [v1.383.3](changelog/v1.383.3.md) · 2026-11-19 · The Mac app's window loads its page again when its web process dies; `prw libfile` reads and greps a `.pom` in Maven's cache; The story line no longer calls a closed PR merged; A thread another reviewer resolves starts a review pass; A PR whose fix you pushed yourself leaves Fixing; PR Watch never moves a session's folder while its build or test step runs; `prw jira line` changes one line of a story's status comment; Fixed prw read code finding nothing for a pattern with a bar; The triage note says Nothing outstanding only when nothing is open; A review that may not approve says why; PR Watch takes down its own comments once their cause is gone; A review resolve with a PR number says what it wants
- [v1.383.2](changelog/v1.383.2.md) · 2026-11-18 · A review session closes only the threads it began; A review session closes only the threads it began; A review pass is told what is new
- [v1.383.1](changelog/v1.383.1.md) · 2026-11-18 · Fixed a session's guard refusing plain reads and recording its own shell slips as gaps; Fixed a review pass starting for a reply an earlier pass already answered; An aborted fetch is no longer an error; After an update the window comes back as it was
- [v1.383.0](changelog/v1.383.0.md) · 2026-11-18 · A refused merge is tried again once per head, and its card row shows GitHub's words; A story with a subtask still open gets no last-merge word; The prw read usage line writes every refs call with its refs word; prw read refs grep says "no match"; A build's folder follows the plan's base; The My PRs card moves to htmx, part 7
- [v1.382.2](changelog/v1.382.2.md) · 2026-11-18 · A review session can read the team's TEAM.md; A paused Docker reads as a block, and three guard forms refuse harmless calls; A ticket's card draws Open terminal while its session runs
- [v1.382.1](changelog/v1.382.1.md) · 2026-11-18 · A session held at a dialog before its first prompt says Starting and restarts with that prompt
- [v1.382.0](changelog/v1.382.0.md) · 2026-11-17 · The My PRs card moves to htmx, part 6
- [v1.381.3](changelog/v1.381.3.md) · 2026-11-17 · A press on the page no longer reads as failed while it works; A prw word typed with a form it does not take is info in Errors; Fixed a build session that could not read its session-only skills
- [v1.381.2](changelog/v1.381.2.md) · 2026-11-17 · A session with no conversation starts fresh; Cleared 27 shape strays in the tickets crate
- [v1.381.1](changelog/v1.381.1.md) · 2026-11-17 · A finished failing-check or conflict pass stops getting "open items"; The review skill tells a reply-only pass what ends it; Pinned a reply that arrives after the last read of `prw review threads`; A session that may read only the reference repos gets the refs forms for `prw read`; The triage note shows the head and "Nothing outstanding." once; A ticket session no longer stops at "Adding a new directory"; A session may read /dev/null; Old job folders are deleted by the daily step
- [v1.381.0](changelog/v1.381.0.md) · 2026-11-17 · The waiting-PRs hook is kept right and a test run cannot rewrite it; start-pass no longer says a PR conflicts when GitHub says it merges; A failing check GitHub does not require shows on its card again, amber; My tickets no longer freezes when Jira does not answer; A session told to use a skill its Claude Code lacks fails loud and starts again; My tickets row drops a merged PR's "on My PRs" line; The first status comment writes "No: not yet" under For QA; A merged ticket's card leaves My PRs and keeps no dead Stop; Fixed the status comment and QA note landing on an epic; A session changes only its PR's row of the status comment; The merged message goes to a build session; The guard passes a bare `prw jira comment`; A plan session may list a commit's CI runs; Cleared 28 shape strays in the tickets code; The UI kit opens in a PR Watch window; The changelog is one file per release
- [v1.380.0](changelog/v1.380.0.md) · 2026-11-17 · A running ticket's question is answered on its My PRs card; The Fix step tells the truth about idle sessions and teammate comments; A pass end posts its verdict and note once, and a lock whose post timed out is found; An idle session with work open is told by the watch, then looked at; The watch looks at a card that sits past its limit; The app reads a PR again before it puts it in Your call; A ticket's step, a finding and a paused review past their time limit are read again; A PR past its time limit is read again, not parked; Every state says its limit, part 2: one function says a key is late; A pass that recorded nothing it checked cannot end; Every state says its limit, part 1; Fixed faint green text in the light theme's My PRs fold; The ci part draws in the catalogue; An update points old skill links at the current text; An install or update takes out links to session-only skills; With Auto-fix on, the fix session starts at once
- [v1.379.9](changelog/v1.379.9.md) · 2026-11-16 · The catalogue renders clean in every theme, part 15: the New ticket chat and the draft's title fit their boxes; The Copy as prompt mark keeps its size
- [v1.379.8](changelog/v1.379.8.md) · 2026-11-16 · A PR row's check mark fits its title line
- [v1.379.7](changelog/v1.379.7.md) · 2026-11-15 · A long chat answer fades at its fold; The draft's buttons keep one line on a phone; The close mark sits inside its frame in the catalogue
- [v1.379.6](changelog/v1.379.6.md) · 2026-11-15 · The Stages button reads clean in every theme; The Stages popup reads clean in every theme; push and rebase: one file per type; The session viewer reads clean in every theme; newticket and ticketboard: one file per type; The questions for others read clean in every theme; The sessions list reads clean in the catalogue; Try the fix again takes up the check session, and a green check leaves Your call; switch and merge: one file per type; activity, errors, libfile, loop, reads and writing: one file per type
- [v1.379.5](changelog/v1.379.5.md) · 2026-11-15 · updates and install: one file per type
- [v1.379.4](changelog/v1.379.4.md) · 2026-11-15 · guard, health, usage and firstrun: one file per type
- [v1.379.3](changelog/v1.379.3.md) · 2026-11-15 · chat and jira: one file per type
- [v1.379.2](changelog/v1.379.2.md) · 2026-11-15 · sessions: one file per type; prw: one file per type; Cards and fix: one file per type; Cards and fix: one file per type; PR: one file per type
- [v1.379.1](changelog/v1.379.1.md) · 2026-11-15 · A failing check's card says what PR Watch tried; A ticket's PR cards on My PRs reach the band's edges; The devboard's Parts list reads more title forms; The devboard's Parts list reads more title forms; The Merged list reads clean in the catalogue; Settings: one file per type; Serve and pages: one file per type; Serve and pages: one file per type; The mine strip draws in the catalogue; The subtasks list reads clean in the catalogue
- [v1.379.0](changelog/v1.379.0.md) · 2026-11-14 · "Need you" counts only what is yours, and an approved green PR with Merge off needs you; Reviews, the session's words, the lock and the short passes: one file per type; Screen 1 keeps the reason an install failed and says Installing…; A finding and a comment on an opened My PRs card open as PR Watch draws them; The New ticket draft opens beside its chat; Reviews, the queue and the presses: one file per type; The chat bar and your bubble read clean in the catalogue; The New ticket draft is one column again; Below 820 px the cards take the whole width
- [v1.378.1](changelog/v1.378.1.md) · 2026-11-14 · Tickets, the tab and the words: one file per type; A chat's first message holds the thread, a lone Task is its own story, and its key is told; The New ticket draft looks up an assignee in Jira; A chat's session answers in the chat; A build session may look at Docker and its settings; Tickets, the check's side: one file per type; The app comes back after an update or a crash; My PRs: a card row press shows at once; Core and testkit: one file per type
- [v1.378.0](changelog/v1.378.0.md) · 2026-11-14 · The Not ready fold of an opened My PRs card is drawn by PR Watch
- [v1.377.0](changelog/v1.377.0.md) · 2026-11-14 · The shipped skills say what a session PR Watch started does after the merge; A conflict on a PR your session holds goes to that session; A session answers your question and asks its own again
- [v1.376.0](changelog/v1.376.0.md) · 2026-11-13 · A story has one QA note, written by the session of its last merge; A story with no QA note asks on its row and never moves by itself; A session's rows on a My PRs card are its own under its short name; Fixed a story moving before its sessions finished and main's run was green; Core's last 58 string errors are typed; An opened My PRs card's steps come from prw; Fixed a story closing late when its QA note says no under the heading; A ticket with a part by hand goes to Pending after its merge
- [v1.375.2](changelog/v1.375.2.md) · 2026-11-13 · The setup crates return a typed error; The PR crates return a typed error; A session's help names its own kind; My tickets: "My PRs" lands on the ticket; Sessions may read a range of lines with `sed -n`
- [v1.375.1](changelog/v1.375.1.md) · 2026-11-13 · Core's GitHub calls return a typed error
- [v1.375.0](changelog/v1.375.0.md) · 2026-11-13 · Layout, part 6: inline tests leave the type's file; Layout, part 5: every `lib.rs` is its module list, and small helper files join their type; Layout, part 4: a card's kept notes become small types, and each page's methods leave `Pages`; Layout, part 3: reading and saving a setting moves onto `Settings`; Layout, part 2: the methods of the state folder move to the types they serve; A type's methods sit in the type's file, part 1
- [v1.374.31](changelog/v1.374.31.md) · 2026-11-13 · Serve and prw words call one method of a type; The replies table is its own type; The plan reads Ultra and max; The plan read names itself to the usage address; A fix push moves the PRs built on it
- [v1.374.30](changelog/v1.374.30.md) · 2026-11-13 · The ticket's work is code of its own types
- [v1.374.29](changelog/v1.374.29.md) · 2026-11-13 · A claim of a ticket moves its PRs' cards out of Fixing
- [v1.374.28](changelog/v1.374.28.md) · 2026-11-13 · The review pass is one type with methods
- [v1.374.27](changelog/v1.374.27.md) · 2026-11-13 · Your session is refused a PR the fix session took
- [v1.374.26](changelog/v1.374.26.md) · 2026-11-13 · A review session can edit its own skill
- [v1.374.25](changelog/v1.374.25.md) · 2026-11-12 · A fix session puts a file back as HEAD has it
- [v1.374.24](changelog/v1.374.24.md) · 2026-11-12 · Fixed `prw writing check` flagging the colons of a JSON file
- [v1.374.23](changelog/v1.374.23.md) · 2026-11-12 · Settings are read once into one typed value
- [v1.374.22](changelog/v1.374.22.md) · 2026-11-12 · The state folder is a type: `StateDir`
- [v1.374.21](changelog/v1.374.21.md) · 2026-11-12 · Pages: methods on `Pages` and `Run`, one `Form` type
- [v1.374.20](changelog/v1.374.20.md) · 2026-11-12 · Card functions became methods of Card
- [v1.374.19](changelog/v1.374.19.md) · 2026-11-12 · The words that read the database ask `App` for it
- [v1.374.18](changelog/v1.374.18.md) · 2026-11-12 · One root type, part 8: the words that build a Ctx ask the app for it
- [v1.374.17](changelog/v1.374.17.md) · 2026-11-12 · One root type, part 7: the app owns its settings and its database
- [v1.374.16](changelog/v1.374.16.md) · 2026-11-12 · The check's read lives in the PR crate
- [v1.374.15](changelog/v1.374.15.md) · 2026-11-12 · A session of yours can edit its PR's description with `prw pr-edit`
- [v1.374.14](changelog/v1.374.14.md) · 2026-11-12 · An own task ends by itself when a PR of yours opens on its ticket
- [v1.374.13](changelog/v1.374.13.md) · 2026-11-12 · The app runs the check itself
- [v1.374.12](changelog/v1.374.12.md) · 2026-11-12 · A session of yours on a claimed ticket is told the PR's findings
- [v1.374.11](changelog/v1.374.11.md) · 2026-11-12 · The check loop gets its check from the app
- [v1.374.10](changelog/v1.374.10.md) · 2026-11-12 · Three more steps of the check are handed in by their features
- [v1.374.9](changelog/v1.374.9.md) · 2026-11-12 · A claim no longer parks a ticket that is already Done
- [v1.374.8](changelog/v1.374.8.md) · 2026-11-12 · The check runs the steps each feature hands in
- [v1.374.7](changelog/v1.374.7.md) · 2026-11-12 · One root type, `App`, does each `prw` call
- [v1.374.6](changelog/v1.374.6.md) · 2026-11-12 · A subtask blocked by a sibling is planned and waits for it, and a "depends on" link counts
- [v1.374.5](changelog/v1.374.5.md) · 2026-11-12 · A paused review keeps its session past the idle time
- [v1.374.4](changelog/v1.374.4.md) · 2026-11-12 · A refused `git fetch` is info in Errors, and a resumed ticket session reads today's main
- [v1.374.3](changelog/v1.374.3.md) · 2026-11-12 · A session can ask `prw` for a word's help
- [v1.374.2](changelog/v1.374.2.md) · 2026-11-12 · A ticket's session can write on its story as soon as it starts or goes on
- [v1.374.1](changelog/v1.374.1.md) · 2026-11-12 · A question with a recommended answer shows its draft on My tickets
- [v1.374.0](changelog/v1.374.0.md) · 2026-11-12 · The My PRs card moves to htmx, part 2: `prw` draws the band and each card's row
- [v1.373.0](changelog/v1.373.0.md) · 2026-11-12 · Copy on a question for others marks code names for Slack
- [v1.372.0](changelog/v1.372.0.md) · 2026-11-12 · The My PRs card moves to htmx, part 1: `prw` works out the card's state
- [v1.371.0](changelog/v1.371.0.md) · 2026-11-12 · The first-run setup shows its panel again and asks before you leave
- [v1.370.1](changelog/v1.370.1.md) · 2026-11-12 · A wait mark says who set it and when, never "undefined"
- [v1.370.0](changelog/v1.370.0.md) · 2026-11-12 · Settings › Advanced says who Update from branch is for
- [v1.369.0](changelog/v1.369.0.md) · 2026-11-12 · Settings › Phone: a refused switch keeps its reason, and the page says it is plain http
- [v1.368.0](changelog/v1.368.0.md) · 2026-11-12 · Settings › Claude Code: a switch turns off while another is on, and a failed switch says why
- [v1.367.4](changelog/v1.367.4.md) · 2026-11-12 · A press of a button carries its own fields in the code
- [v1.367.3](changelog/v1.367.3.md) · 2026-11-12 · One empty answer from Jira no longer costs your reviewed PRs two full reviews
- [v1.367.2](changelog/v1.367.2.md) · 2026-11-12 · The page's buttons are written once in the code
- [v1.367.1](changelog/v1.367.1.md) · 2026-11-12 · The words of `prw` are written once in the code, part 5
- [v1.367.0](changelog/v1.367.0.md) · 2026-11-12 · Settings › Tickets says when the read from Jira failed
- [v1.366.1](changelog/v1.366.1.md) · 2026-11-12 · The words of `prw` are written once in the code, part 4
- [v1.366.0](changelog/v1.366.0.md) · 2026-11-12 · Settings › Jira loses no typed login and says what Test found
- [v1.365.0](changelog/v1.365.0.md) · 2026-11-12 · Settings › My PRs names Auto-merge and says when its method counts
- [v1.364.1](changelog/v1.364.1.md) · 2026-11-12 · The words of `prw` are written once in the code, part 3
- [v1.364.0](changelog/v1.364.0.md) · 2026-11-12 · Settings › Repos & rules says what Use and its locked lines do
- [v1.363.0](changelog/v1.363.0.md) · 2026-11-12 · Settings › Usage shows the limits a Save will write
- [v1.362.1](changelog/v1.362.1.md) · 2026-11-12 · The words of `prw` are written once in the code, part 2
- [v1.362.0](changelog/v1.362.0.md) · 2026-11-12 · Settings › Reviews says what its limits and switches do; The words of `prw` are written once in the code, part 1
- [v1.361.0](changelog/v1.361.0.md) · 2026-11-12 · Settings › Checking says when a critical error still notifies
- [v1.360.2](changelog/v1.360.2.md) · 2026-11-12 · A review reads the full name of another watched repo instead of guessing it
- [v1.360.1](changelog/v1.360.1.md) · 2026-11-11 · A review of a PR that was just rebased is no longer told it conflicts with its base
- [v1.360.0](changelog/v1.360.0.md) · 2026-11-11 · Settings › Automation asks before Auto-merge turns on
- [v1.359.0](changelog/v1.359.0.md) · 2026-11-11 · Settings › GitHub: Check reads what you typed
- [v1.358.21](changelog/v1.358.21.md) · 2026-11-11 · A stopped rebase left in a PR's folder no longer fails a session's start as "Unsaved changes"
- [v1.358.20](changelog/v1.358.20.md) · 2026-11-11 · A fix session can close an agreed finding whose fix is already pushed
- [v1.358.19](changelog/v1.358.19.md) · 2026-11-11 · A recheck that agrees a debated finding is fixed no longer ends with it open
- [v1.358.18](changelog/v1.358.18.md) · 2026-11-11 · A conflict PR Watch just solved and pushed is no longer rebased again from the old head
- [v1.358.17](changelog/v1.358.17.md) · 2026-11-11 · A conflict session no longer hears the PR's findings
- [v1.358.16](changelog/v1.358.16.md) · 2026-11-11 · A ticket nobody finishes leaves Finishing for Over, and Give back counts only an open PR
- [v1.358.15](changelog/v1.358.15.md) · 2026-11-11 · A ticket with no plan or build session no longer gets the error that its session did not finish the delivery
- [v1.358.14](changelog/v1.358.14.md) · 2026-11-11 · PR Watch's own fix session no longer blocks its rebase, and a stopped rebase stays in Conflicts with main
- [v1.358.13](changelog/v1.358.13.md) · 2026-11-11 · Settings can be saved while GitHub does not answer
- [v1.358.12](changelog/v1.358.12.md) · 2026-11-11 · "Rebase now" runs a stopped rebase again, starts the conflict session, and refuses in red on leftover files
- [v1.358.11](changelog/v1.358.11.md) · 2026-11-11 · A refused `gh pr edit` and a grep refused for a `$` in double quotes are info in Errors
- [v1.358.10](changelog/v1.358.10.md) · 2026-11-11 · An item's, a question's and a pass's moves are sent one typed way, part 3
- [v1.358.9](changelog/v1.358.9.md) · 2026-11-11 · A release cut while GitHub drops waits and is published once GitHub answers
- [v1.358.8](changelog/v1.358.8.md) · 2026-11-11 · A refused `git grep` is info in Errors and its session hears what to use
- [v1.358.7](changelog/v1.358.7.md) · 2026-11-11 · A PR's and a ticket's moves are sent one typed way, part 2
- [v1.358.6](changelog/v1.358.6.md) · 2026-11-11 · A fix session that still says `prw comment` hears "use prw settled"
- [v1.358.5](changelog/v1.358.5.md) · 2026-11-11 · The session skills teach only commands the session guard passes
- [v1.358.4](changelog/v1.358.4.md) · 2026-11-11 · A review session reads the code-style-rules skill
- [v1.358.3](changelog/v1.358.3.md) · 2026-11-11 · A ticket whose idle session PR Watch closed goes on asking you
- [v1.358.2](changelog/v1.358.2.md) · 2026-11-11 · A window open across an update shows the dashboard again by itself
- [v1.358.1](changelog/v1.358.1.md) · 2026-11-11 · The answer box's foot keeps its buttons inside the box
- [v1.358.0](changelog/v1.358.0.md) · 2026-11-11 · Settings › General reads right on a phone and says when a look was not kept
- [v1.357.2](changelog/v1.357.2.md) · 2026-11-11 · A session may run `prw guard words` for its own kind
- [v1.357.1](changelog/v1.357.1.md) · 2026-11-11 · A review session reads the step files of its own skill
- [v1.357.0](changelog/v1.357.0.md) · 2026-11-11 · A reference may be a folder with no git; A reference may be a folder with no git
- [v1.356.0](changelog/v1.356.0.md) · 2026-11-11 · Give back on a ticket you claimed
- [v1.355.0](changelog/v1.355.0.md) · 2026-11-11 · A fix session closes every item with `prw settled`
- [v1.354.0](changelog/v1.354.0.md) · 2026-11-11 · Settings, General: the theme picker is six wide tiles, three to a line
- [v1.353.0](changelog/v1.353.0.md) · 2026-11-11 · The whole ticket opens in a dialog, and comment replies show as threads
- [v1.352.0](changelog/v1.352.0.md) · 2026-11-11 · A teammate's PR can be moved to Quiet by hand
- [v1.351.0](changelog/v1.351.0.md) · 2026-11-11 · A told session asks back in the chat
- [v1.350.0](changelog/v1.350.0.md) · 2026-11-11 · A session asks PR Watch to edit its PR
- [v1.349.0](changelog/v1.349.0.md) · 2026-11-11 · A log of the findings we got wrong
- [v1.348.0](changelog/v1.348.0.md) · 2026-11-11 · Claude sessions of PR Watch send no usage data
- [v1.347.0](changelog/v1.347.0.md) · 2026-11-11 · Session watch: reviews keep going, parks count awake time, stuck sessions are watched
- [v1.346.0](changelog/v1.346.0.md) · 2026-11-11 · A finding on code the PR did not change says Already there
- [v1.345.0](changelog/v1.345.0.md) · 2026-11-11 · Stages on a teammate's PR shows its ten states again
- [v1.344.0](changelog/v1.344.0.md) · 2026-11-11 · The Fable limit holds only Fable starts, and Fable counts twice
- [v1.343.1](changelog/v1.343.1.md) · 2026-11-11 · The PR and step tables are built from each state's own moves, part 1
- [v1.343.0](changelog/v1.343.0.md) · 2026-11-11 · The review lock lists the reference repos one per line, each commit a link; The review lock lists the reference repos one per line, each commit a link
- [v1.342.0](changelog/v1.342.0.md) · 2026-11-11 · A session's end removes the Docker images its build left without a name
- [v1.341.1](changelog/v1.341.1.md) · 2026-11-11 · `health` no longer depends on `updates`
- [v1.341.0](changelog/v1.341.0.md) · 2026-11-11 · The skills install as prw-<name>, and each plain name is your own; The review reads less and checks twice
- [v1.340.2](changelog/v1.340.2.md) · 2026-11-11 · `switch` no longer depends on `updates`
- [v1.340.1](changelog/v1.340.1.md) · 2026-11-11 · `pages` no longer depends on `tickets`
- [v1.340.0](changelog/v1.340.0.md) · 2026-11-11 · Settings fields remember your intervals, check as you type and keep help under them
- [v1.339.1](changelog/v1.339.1.md) · 2026-11-11 · `reviews` no longer depends on `tickets`
- [v1.339.0](changelog/v1.339.0.md) · 2026-11-11 · The QA note lists a case the tester cannot set up under Not visible to QA
- [v1.338.16](changelog/v1.338.16.md) · 2026-11-11 · `tickets` no longer depends on `chat`
- [v1.338.15](changelog/v1.338.15.md) · 2026-11-11 · A build session can write on its ticket's story again
- [v1.338.14](changelog/v1.338.14.md) · 2026-11-11 · A review session's `prw read` usage names only its own reads
- [v1.338.13](changelog/v1.338.13.md) · 2026-11-10 · A fix session writes its description file to its scratchpad, not to `/tmp`
- [v1.338.12](changelog/v1.338.12.md) · 2026-11-10 · `sessions` no longer depends on `jira`
- [v1.338.11](changelog/v1.338.11.md) · 2026-11-10 · A Jira comment by PR Watch names a person with a real mention
- [v1.338.10](changelog/v1.338.10.md) · 2026-11-10 · `prw writing check` passes a line that starts with a short label and a colon
- [v1.338.9](changelog/v1.338.9.md) · 2026-11-10 · `sessions` no longer depends on `cards`
- [v1.338.8](changelog/v1.338.8.md) · 2026-11-10 · A review looks for WORK.md with `find`
- [v1.338.7](changelog/v1.338.7.md) · 2026-11-10 · `updates` no longer depends on the check loop
- [v1.338.6](changelog/v1.338.6.md) · 2026-11-10 · A card in Fixing says when the fix session starts
- [v1.338.5](changelog/v1.338.5.md) · 2026-11-10 · Functions take a `PrKey`, not a repo and a number
- [v1.338.4](changelog/v1.338.4.md) · 2026-11-10 · A refused Start on a subtask row says why
- [v1.338.3](changelog/v1.338.3.md) · 2026-11-10 · A PR Watch session leaves its PR alone after the PR below it merges
- [v1.338.2](changelog/v1.338.2.md) · 2026-11-10 · `PrKey` reads and builds every `repo#number`
- [v1.338.1](changelog/v1.338.1.md) · 2026-11-10 · A PR built on an open PR names that PR at every check
- [v1.338.0](changelog/v1.338.0.md) · 2026-11-10 · Chat on the opened My tickets row
- [v1.337.9](changelog/v1.337.9.md) · 2026-11-10 · Build it puts the ticket's folder on the plan's base
- [v1.337.8](changelog/v1.337.8.md) · 2026-11-10 · One `PrKey` for the `repo#number` of a PR
- [v1.337.7](changelog/v1.337.7.md) · 2026-11-10 · Fixed a rebase restarting the fix wait
- [v1.337.6](changelog/v1.337.6.md) · 2026-11-10 · Every crate asks `PullRequest` about a PR, not the row's text
- [v1.337.5](changelog/v1.337.5.md) · 2026-11-10 · Start in my session names its record like every session
- [v1.337.4](changelog/v1.337.4.md) · 2026-11-10 · The ticket board names a session PR Watch starts before its first turn; The ticket board names a session PR Watch starts before its first turn
- [v1.337.3](changelog/v1.337.3.md) · 2026-11-10 · The missed-moves alarm no longer waits for Finishing on tickets that cannot reach it
- [v1.337.2](changelog/v1.337.2.md) · 2026-11-10 · The session kind is one type in the core
- [v1.337.1](changelog/v1.337.1.md) · 2026-11-10 · A fix session can read the verify-changes skill
- [v1.337.0](changelog/v1.337.0.md) · 2026-11-10 · One Start on the story row starts its subtasks and leaves the sprint as it is
- [v1.336.8](changelog/v1.336.8.md) · 2026-11-10 · A ticket's first session moves it and its story to In Progress
- [v1.336.7](changelog/v1.336.7.md) · 2026-11-10 · Core: GitHub reads before it writes, and one type owns every call
- [v1.336.6](changelog/v1.336.6.md) · 2026-11-10 · One list of what "it never reached GitHub" sounds like, and the merge's GitHub calls in `Github`
- [v1.336.5](changelog/v1.336.5.md) · 2026-11-10 · The reviews, reads, Jira states, settings, first run and tickets ask GitHub through `Github`
- [v1.336.4](changelog/v1.336.4.md) · 2026-11-10 · A pass that ends with a comment verdict leaves one review, not two posts; A finished handed change opens on My PRs
- [v1.336.3](changelog/v1.336.3.md) · 2026-11-10 · Fixed twelve code-scan findings
- [v1.336.2](changelog/v1.336.2.md) · 2026-11-10 · One `Github` type posts, replies, folds and changes a base
- [v1.336.1](changelog/v1.336.1.md) · 2026-11-10 · An open My tickets group draws no line under it
- [v1.336.0](changelog/v1.336.0.md) · 2026-11-10 · My tickets groups a sprint by Jira status; My tickets groups a sprint by Jira status
- [v1.335.0](changelog/v1.335.0.md) · 2026-11-10 · The My PRs page drops "Answer it in its box" and names the Mark status box
- [v1.334.0](changelog/v1.334.0.md) · 2026-11-10 · `prw waiting` says what a PR still has to post or push
- [v1.333.1](changelog/v1.333.1.md) · 2026-11-10 · The review lock and the triage note are PR Watch's words
- [v1.333.0](changelog/v1.333.0.md) · 2026-11-10 · The review lock opens what the review checked once it is done
- [v1.332.5](changelog/v1.332.5.md) · 2026-11-10 · Fixed a mark on you or on a story holding the PR; Tickets folder moves to Settings Tickets
- [v1.332.4](changelog/v1.332.4.md) · 2026-11-10 · A failing required check of another's PR gets its investigation pass again
- [v1.332.3](changelog/v1.332.3.md) · 2026-11-10 · The tickets tests and the spot-checks moved into their parts
- [v1.332.2](changelog/v1.332.2.md) · 2026-11-10 · The page shows the rules row, the worker question's cost and the last try again
- [v1.332.1](changelog/v1.332.1.md) · 2026-11-10 · My PRs are listed by their last activity on GitHub
- [v1.332.0](changelog/v1.332.0.md) · 2026-11-10 · The pushes and reviews tests moved into their parts
- [v1.331.34](changelog/v1.331.34.md) · 2026-11-10 · A change closed with --no-code is no longer logged as a fix
- [v1.331.33](changelog/v1.331.33.md) · 2026-11-10 · Rebase now on a PR behind main with a green Stale main check
- [v1.331.32](changelog/v1.331.32.md) · 2026-11-10 · The shared helpers of the parity tests move to common
- [v1.331.31](changelog/v1.331.31.md) · 2026-11-10 · A change closed with --no-code is done
- [v1.331.30](changelog/v1.331.30.md) · 2026-11-10 · A Task under an Epic no longer waits for a Story
- [v1.331.29](changelog/v1.331.29.md) · 2026-11-10 · A "Jira has no way" line goes once its ticket is done or past the move's target
- [v1.331.28](changelog/v1.331.28.md) · 2026-11-09 · The tickets' Stages map draws every arrow straight across or down
- [v1.331.27](changelog/v1.331.27.md) · 2026-11-09 · Fixed `prw review threads` hiding replies
- [v1.331.26](changelog/v1.331.26.md) · 2026-11-09 · A review recheck reads only what changed since the last review
- [v1.331.25](changelog/v1.331.25.md) · 2026-11-09 · Fixed the review pass naming only the short repo to `gh -R`
- [v1.331.24](changelog/v1.331.24.md) · 2026-11-09 · A Jira worklog, comment or new ticket is read first
- [v1.331.23](changelog/v1.331.23.md) · 2026-11-09 · Fixed a reopened PR staying Closed and a lock dismissed by hand failing every sweep
- [v1.331.22](changelog/v1.331.22.md) · 2026-11-09 · Fixed a waiting reply that never ended
- [v1.331.21](changelog/v1.331.21.md) · 2026-11-09 · Fixed closing a change that only redrafts a reply
- [v1.331.20](changelog/v1.331.20.md) · 2026-11-09 · A review pass cannot mark a head it did not read
- [v1.331.19](changelog/v1.331.19.md) · 2026-11-09 · Ask for reviewers asks the repo's whole group
- [v1.331.18](changelog/v1.331.18.md) · 2026-11-09 · The devboard's Next build time comes from the runner's own pause
- [v1.331.17](changelog/v1.331.17.md) · 2026-11-09 · The chat's refusal line draws red
- [v1.331.16](changelog/v1.331.16.md) · 2026-11-09 · A review with several inline comments posts each whole
- [v1.331.15](changelog/v1.331.15.md) · 2026-11-09 · With Fully automatic on, the Jira move after a merge is made with no ask
- [v1.331.14](changelog/v1.331.14.md) · 2026-11-09 · The Not ready row shows only when something is open and names who holds the ticket
- [v1.331.13](changelog/v1.331.13.md) · 2026-11-09 · Fixed the day's line after a mid-day switch to auto (daily)
- [v1.331.12](changelog/v1.331.12.md) · 2026-11-09 · The review pass map draws each arrow on its own line
- [v1.331.11](changelog/v1.331.11.md) · 2026-11-09 · A session reads from its own scratchpad folder
- [v1.331.10](changelog/v1.331.10.md) · 2026-11-09 · A plan or build session hands back a subtask with nothing to code
- [v1.331.9](changelog/v1.331.9.md) · 2026-11-09 · A ticket session may make a script executable, list processes and check a script's syntax
- [v1.331.8](changelog/v1.331.8.md) · 2026-11-09 · Approved teammate PRs go to Quiet again
- [v1.331.7](changelog/v1.331.7.md) · 2026-11-09 · The Stages map draws every arrow straight across or down
- [v1.331.6](changelog/v1.331.6.md) · 2026-11-09 · Fixed a pass lock saying "nothing to fix" with a finding in the review body
- [v1.331.5](changelog/v1.331.5.md) · 2026-11-09 · A review session is told its folder is not a git checkout
- [v1.331.4](changelog/v1.331.4.md) · 2026-11-09 · The review lock no longer shows a red macro box
- [v1.331.3](changelog/v1.331.3.md) · 2026-11-09 · Replies wait for their fix to be on GitHub
- [v1.331.2](changelog/v1.331.2.md) · 2026-11-09 · Jira moves skip a ticket already at or past the target
- [v1.331.1](changelog/v1.331.1.md) · 2026-11-09 · Rebase now works from Your call, and says the true state
- [v1.331.0](changelog/v1.331.0.md) · 2026-11-09 · A review reads the PR's own files and all of its diff
- [v1.330.2](changelog/v1.330.2.md) · 2026-11-09 · A ticket on pr with no PR gets its PR
- [v1.330.1](changelog/v1.330.1.md) · 2026-11-09 · A description edit is found by its PR number
- [v1.330.0](changelog/v1.330.0.md) · 2026-11-09 · Review passes name the mergeable state and the base PR
- [v1.329.0](changelog/v1.329.0.md) · 2026-11-09 · A My PRs card in Your call says the call once, and its Fix step names who holds the ticket
- [v1.328.1](changelog/v1.328.1.md) · 2026-11-09 · A ticket someone is on never gets a plan session, by any move
- [v1.328.0](changelog/v1.328.0.md) · 2026-11-09 · The review lock shows one row per step, and PR Watch's own texts pass the writing check
- [v1.327.1](changelog/v1.327.1.md) · 2026-11-08 · A PR and a ticket share one machine trait
- [v1.327.0](changelog/v1.327.0.md) · 2026-11-08 · A ticket is a type, part 2: Ticket holds a ticket's step and its moves as methods
- [v1.326.4](changelog/v1.326.4.md) · 2026-11-08 · A pull request is a type in the code
- [v1.326.3](changelog/v1.326.3.md) · 2026-11-08 · A PR's and a ticket's messages are typed
- [v1.326.2](changelog/v1.326.2.md) · 2026-11-08 · A fix session can load its own skill again
- [v1.326.1](changelog/v1.326.1.md) · 2026-11-08 · A PR of yours in Fixing held by your own session is no longer parked; A PR of yours in Fixing held by your own session is no longer parked
- [v1.326.0](changelog/v1.326.0.md) · 2026-11-08 · Docs sweep: the pr-review skill's claim time
- [v1.325.1](changelog/v1.325.1.md) · 2026-11-08 · A private review's end closes an agreed finding the pass no longer finds; A session's screen opens in a big dialog
- [v1.325.0](changelog/v1.325.0.md) · 2026-11-08 · A session's name on My PRs opens its screen
- [v1.324.0](changelog/v1.324.0.md) · 2026-11-08 · The plan reads Max 20x; Session names start with the ticket; Session names start with the ticket
- [v1.323.0](changelog/v1.323.0.md) · 2026-11-08 · A review that waits for its PR's session no longer parks the PR
- [v1.322.0](changelog/v1.322.0.md) · 2026-11-08 · A subtask's dot in the Stages popup is blue while its session runs
- [v1.321.0](changelog/v1.321.0.md) · 2026-11-08 · Backups are kept 7 days
- [v1.320.3](changelog/v1.320.3.md) · 2026-11-08 · A PR of yours in Fixing with Auto-fix off waits on you
- [v1.320.2](changelog/v1.320.2.md) · 2026-11-08 · A PR of yours in Fixing with Auto-fix off leaves Fixing when nothing is open
- [v1.320.1](changelog/v1.320.1.md) · 2026-11-08 · Late moves rows name the real fix, and say when checks are Manual or the PR is parked
- [v1.320.0](changelog/v1.320.0.md) · 2026-11-08 · A test ties the PR and ticket tables to their senders
- [v1.319.1](changelog/v1.319.1.md) · 2026-11-08 · The Health list no longer shows two false red rows
- [v1.319.0](changelog/v1.319.0.md) · 2026-11-07 · Docs sweep: using, reviews, install, troubleshooting and settings pages
- [v1.318.0](changelog/v1.318.0.md) · 2026-11-07 · Every text is checked before it is posted or saved
- [v1.317.0](changelog/v1.317.0.md) · 2026-11-07 · Docs sweep: Advanced, Configuration, How it works, Phone
- [v1.316.0](changelog/v1.316.0.md) · 2026-11-07 · The page can watch a session, part 2: the viewer
- [v1.315.0](changelog/v1.315.0.md) · 2026-11-07 · The page can draw a session's screen in its colors, part 1: the card; Settings fields: a wash under the pointer, a thick line while you type; A box that is off greys what it controls; Mark closes a teammate's comment again; A story's card says each thing once
- [v1.314.0](changelog/v1.314.0.md) · 2026-11-07 · Settings checkboxes have a thin grey line and light up under the pointer; Read my plan's usage is a checkbox row like the rest
- [v1.313.2](changelog/v1.313.2.md) · 2026-11-07 · A stopped ticket's Stages no longer runs blue; A subtask Jira closed shows Done in Stages
- [v1.313.1](changelog/v1.313.1.md) · 2026-11-07 · A delivered ticket shows Done as finished; A red Stale main counts once
- [v1.313.0](changelog/v1.313.0.md) · 2026-11-07 · The running review card has one look; Settings: every toggle is a checkbox, in one column; Settings: a repo opens from its whole row
- [v1.312.1](changelog/v1.312.1.md) · 2026-11-07 · Settings: a group's switches are boxes, two to a row on a wide page; Automation: the switches under the fold sit under the same three headings
- [v1.312.0](changelog/v1.312.0.md) · 2026-11-06 · The Rust source moves from `rust/` to `crates/`
- [v1.311.0](changelog/v1.311.0.md) · 2026-11-06 · The old Python app is gone from the repository
- [v1.310.5](changelog/v1.310.5.md) · 2026-11-06 · My tickets in Rust: the rows, the sprint note and the Start button say what the old ones said
- [v1.310.4](changelog/v1.310.4.md) · 2026-11-06 · After a push, a card reads as it did in the old app
- [v1.310.3](changelog/v1.310.3.md) · 2026-11-06 · The header's check buttons, the update line and Activity say what the old ones said
- [v1.310.2](changelog/v1.310.2.md) · 2026-11-06 · Rust moves a ticket to Pending only after its session opened the PR
- [v1.310.1](changelog/v1.310.1.md) · 2026-11-06 · Rust starts the private review of a PR of yours it has not met
- [v1.310.0](changelog/v1.310.0.md) · 2026-11-06 · Time worked is logged on Jira subtasks by PR Watch itself
- [v1.309.1](changelog/v1.309.1.md) · 2026-11-06 · A PR of yours behind main is rebased at the first check and pushed with a lease
- [v1.309.0](changelog/v1.309.0.md) · 2026-11-06 · The parity run compares a local git remote
- [v1.308.4](changelog/v1.308.4.md) · 2026-11-06 · Health lists the checks the old app listed, with their ids
- [v1.308.3](changelog/v1.308.3.md) · 2026-11-06 · The parity run reads the screens, My tickets with a fake Jira and a second check after a push; A PR rebased by hand leaves Behind main at the next check
- [v1.308.2](changelog/v1.308.2.md) · 2026-11-06 · A failing-check or conflict pass shows as itself and ends at its end word
- [v1.308.1](changelog/v1.308.1.md) · 2026-11-06 · A teammate's reply in an old thread is shown and counts as new
- [v1.308.0](changelog/v1.308.0.md) · 2026-11-06 · Your session that holds a PR is told what waits on it; A quiet review is slow and stuck at the old times; Fix, check and build sessions load the build-and-test rules
- [v1.307.4](changelog/v1.307.4.md) · 2026-11-06 · A fix session reads the code-style-rules skill
- [v1.307.3](changelog/v1.307.3.md) · 2026-11-06 · A running review card shows its step, time and actions again; A PR of yours says on its card what the old app said
- [v1.307.2](changelog/v1.307.2.md) · 2026-11-06 · A card names your session on its comment lines while it holds the ticket; A subtask's Move and Not now have room under the first row; The README pictures are taken again; Settings › General: one left edge, a bar at the bottom, a line you can see
- [v1.307.1](changelog/v1.307.1.md) · 2026-11-06 · A subtask line gives the title more room, steps in under its story and has a one-line head; A subtask line keeps one row and its buttons at the far right; A ticket whose PR merged long ago no longer gets an "Its session ended" record
- [v1.307.0](changelog/v1.307.0.md) · 2026-11-06 · The first check releases a hold the old Stale-main guard left standing
- [v1.306.0](changelog/v1.306.0.md) · 2026-11-06 · Watcher rules in Rust: the network pause, stuck checks, Errors reports and update looks
- [v1.305.2](changelog/v1.305.2.md) · 2026-11-06 · A PR with no checks shows no check dot; A subtask's buttons are one column at the right
- [v1.305.1](changelog/v1.305.1.md) · 2026-11-06 · Your session's answer to a finding wakes the private review; A Task under an epic is a lone ticket for Jira moves; A subtask's own button shows on its line; A finding the review has not settled keeps the card from saying ready; A double-click renames the title in the header; Every dangerous action asks first; Next skips the PRs you have seen, and new ones carry a green New label; A fix session does not start or work beside the ticket's own session; A PR of yours first met starts with Auto-fix and Auto-push off; A ticket Jira shows as deployed or verified is not "Its session ended"; A session the ticket board opened holds PR Watch's fix session off its ticket; A PR stuck on leftover files says where to act; Throw away is now Set aside, asks first, and keeps the files; One-line fields in Settings and setup are a value on a dotted underline
- [v1.305.0](changelog/v1.305.0.md) · 2026-11-06 · A ticket whose session ended is started again once, then yours; Review words: verdicts, criteria, rechecks and a report that reaches the story's session; Ticket rows: a story's PRs and questions, told tickets, question copies and subtask turns
- [v1.304.0](changelog/v1.304.0.md) · 2026-11-06 · Chat files and export; A teammate's PR reads as the old app read it: turn, reason and the lock's own line; A repo's first look starts no review; With background off Rust starts no review session by itself
- [v1.303.0](changelog/v1.303.0.md) · 2026-11-06 · The old app and Rust run six scenarios and the differences are queued; The Stages maps look as before the switch; The old app and Rust can be run on one scenario and compared; A plan or build session lists its ticket folder; A ticket goes to Done when Jira shows a Done status, from any step; PR Watch's session-only skills load only in its own sessions; The page's two answers keep the old shape; Fixed the failing-checks pass log command on an Enterprise repo; The guard tells a dollar in double quotes from a pipe; The side column fits the window when scrolled; Small leftovers in Rust, part 3: the story line, the footer and locks left; Ticket sessions in Rust: they stay open to the merge, load your instructions, and a foreign story stays untouched; Small leftovers in Rust, part 2: the pull note and the go-on message
- [v1.302.0](changelog/v1.302.0.md) · 2026-11-06 · Session lines on the card in Rust: short live words, the right count, thread words and flow rules; Review comments post on GitHub Enterprise, and a review starts once; Throw away on a PR in Your call sends it on; A rebase blocked by unsaved changes goes to Your call at once
- [v1.301.1](changelog/v1.301.1.md) · 2026-11-05 · Fixed rows under a repo's old long name that stayed open
- [v1.301.0](changelog/v1.301.0.md) · 2026-11-05 · A reply PR Watch posted counts as the answer to a review's text; A refused push or a fix start that keeps failing goes to Your call with the reason; Review news, the plan limit and the quiet wait in Rust
- [v1.300.0](changelog/v1.300.0.md) · 2026-11-05 · Review pass rules in Rust: edited text, conflict and failing-check passes; Rebase in Rust keeps the old app's guards, comment and tell; Push words: the review reads a fix first, handed changes close, a fix with no commit; A "not changed" reply goes up at once
- [v1.299.0](changelog/v1.299.0.md) · 2026-11-05 · Sessions list: the latest start, plan rows and a button for its own row; A claimed ticket's PRs get no rebase, conflict, fix or check session
- [v1.298.0](changelog/v1.298.0.md) · 2026-11-05 · My tickets in Rust: the private review reads your rules and the story's decisions; Review now on a busy queue asks its question again, and only when every worker is busy; Push words: the push note is posted, a draft can be dropped, a fix session settles its threads; My tickets in Rust, part 7: sessions in other repos named by the plan; A session that takes over a ticket sweeps its threads, and a new PR gets its reviewers checked; A fix session can read the shared rules file of pr-implement; A PR of yours with its head reviewed no longer stays In review with no pass coming; My tickets in Rust, part 6: a story's unassigned subtasks sorted and yours assigned to you; The Rust app's stream toasts new errors and moves a review's lock in place; Merged list in Rust: who merged it, what its branch allows; Merged list in Rust: who merged it, what its branch allows
- [v1.297.0](changelog/v1.297.0.md) · 2026-11-05 · My tickets in Rust, part 5: the sprint move, waiting texts, Testing statuses and the plan on the card
- [v1.296.0](changelog/v1.296.0.md) · 2026-11-05 · Card pills and order, part 5, reminders and kept answers in Rust; Red checks in Rust: the dot of main's checks and the red and green notices
- [v1.295.0](changelog/v1.295.0.md) · 2026-11-05 · Health in Rust, part 2: pause when Claude is down, review time limit; Health in Rust, part 2: pause when Claude is down, review time limit
- [v1.294.0](changelog/v1.294.0.md) · 2026-11-05 · The rest of the old Settings page is back; Settings controls work as they did before the redesign; My tickets in Rust, part 4: Start in my session, and who is on a ticket; An update merges the ticket skill after its rename; Card pills and order, part 4: calls, debates and handed changes; A handed change keeps its why and shows on the card
- [v1.293.1](changelog/v1.293.1.md) · 2026-11-05 · A finished fix session no longer holds a PR from its review; A ticket session can hand the fix of a finding
- [v1.293.0](changelog/v1.293.0.md) · 2026-11-05 · A rebase no longer overwrites your later push; The ticket-workflow row shows PR Watch's own skill; Merge in Rust keeps the old app's four guards; An update installs at once, also while sessions work
- [v1.292.0](changelog/v1.292.0.md) · 2026-11-05 · A new review pass hides our older locks and requests; PR Watch hides its own older notes on your PRs; A rebase says so once; My PRs cards in Rust, part 3: the ready check's waits and questions, the review's head and a comment's word; Settings and the first run look as they did before the switch
- [v1.291.5](changelog/v1.291.5.md) · 2026-11-05 · A PR left on a merged PR's deleted branch is moved onto main
- [v1.291.4](changelog/v1.291.4.md) · 2026-11-05 · Settings loads its look again; A ticket someone is already on never gets a plan session
- [v1.291.3](changelog/v1.291.3.md) · 2026-11-05 · A PR that was a draft is picked up once it is ready, and a fix with nothing left ends; A review that hangs now ends by itself; A pass that ends early says where it stopped on GitHub
- [v1.291.2](changelog/v1.291.2.md) · 2026-11-05 · A teammate's PR that no rule reviews waits quietly in Waits for GitHub; A test fails on a setting that nothing reads; Settings and the first run: grey explaining lines behind a "?"; Settings and the first run: grey explaining lines behind a "?"
- [v1.291.1](changelog/v1.291.1.md) · 2026-11-05 · Fixed a fix session that could not write to its scratchpad; The same Rust tests stop failing in other runs: the fakes are built and started once; My PRs cards in Rust, part 2: lock, ready time, level, lacks and missing checks
- [v1.291.0](changelog/v1.291.0.md) · 2026-11-04 · Fixed a PR flipping between In review and Waits for GitHub; Fixed a plan usage read that waited and stopped the PR checks; Settings in Rust, part 2: the rows; Health in Rust, part 1: the checks list and the Claude login
- [v1.290.16](changelog/v1.290.16.md) · 2026-11-04 · Review sessions can search `tickets_dir` again; My PRs cards in Rust: the Base moved pill, the changes link and the commit count; A review session may run gh repo view on a watched repo
- [v1.290.15](changelog/v1.290.15.md) · 2026-11-04 · A private review's card stops saying it is reviewing when the review ends; Settings looks like the dashboard, with a way back; Settings looks like the dashboard, with a way back; prw through its PATH link is the app, and a refused update check leaves the Update card alone; The check's steps show their time bars, seconds and lines again
- [v1.290.14](changelog/v1.290.14.md) · 2026-11-04 · A checkout with unsaved changes offers keep or throw away; The Errors sheet's Health answers in time; The Jira sync files a story by its repo's folder and its own Team
- [v1.290.13](changelog/v1.290.13.md) · 2026-11-04 · A long session line on a PR card is cut with "…"
- [v1.290.12](changelog/v1.290.12.md) · 2026-11-04 · A checkout with unsaved changes and no session says so
- [v1.290.11](changelog/v1.290.11.md) · 2026-11-04 · Rust crates with no tests build no test program
- [v1.290.10](changelog/v1.290.10.md) · 2026-11-04 · A session whose first message a hook blocks is ended and reported
- [v1.290.9](changelog/v1.290.9.md) · 2026-11-04 · Fixed a new fix session getting comments that were already answered
- [v1.290.8](changelog/v1.290.8.md) · 2026-11-04 · Fixed GitHub's reason hidden when a review post gets HTTP 422
- [v1.290.7](changelog/v1.290.7.md) · 2026-11-04 · A conflict row names the session that solves it and the base it conflicts with
- [v1.290.6](changelog/v1.290.6.md) · 2026-11-04 · Fixed the long dash in the review's triage heading; A worker is one PR's whole review flow
- [v1.290.5](changelog/v1.290.5.md) · 2026-11-04 · Fixed a private review's end refused after its PR moved on; Sessions and the self-check in Rust, part 2: sessions that end by themselves, late moves, old folders
- [v1.290.4](changelog/v1.290.4.md) · 2026-11-04 · Stopped starting a review session for a Not reviewed PR without Review now; Reviews in Rust go out of date as before, part 2: a reference file changed
- [v1.290.3](changelog/v1.290.3.md) · 2026-11-04 · The Stages popup's PR picker works when a ticket has two or more PRs; Parity check, part 3: the later Python, the live bugs and a run of each folder
- [v1.290.2](changelog/v1.290.2.md) · 2026-11-04 · Fixed a review session refused for naming its repo in full; Rebase in Rust: a base that survives the merge is retargeted too
- [v1.290.1](changelog/v1.290.1.md) · 2026-11-04 · Fixed a review pass that could not read its PR through prw; My tickets in Rust: the row's Start and Resume; Plan by itself and Start skip a ticket that has a PR
- [v1.290.0](changelog/v1.290.0.md) · 2026-11-04 · Each error record carries the release it happened on; Parity check, part 2: 111 unsure lines settled by running prw; Parity check, part 2: 111 unsure lines settled by running prw
- [v1.289.0](changelog/v1.289.0.md) · 2026-11-03 · Rebase in Rust: a PR left on a merged base moves to main, and a rebase leaves one comment
- [v1.288.0](changelog/v1.288.0.md) · 2026-11-03 · A ticket's first PR opens from the session's staged word; Checked every GitHub write against the old app; Findings about the PR description reach the fix session; A PR in Fixing is rebased once its fix session has ended
- [v1.287.0](changelog/v1.287.0.md) · 2026-11-03 · My tickets in Rust, part 1: folders, the top switch and the repo pick; The review's end posts no change request when findings stand; Parity check, part 1: the guards of every irreversible act; A private review with nothing left to answer gives its place back; One row per PR in Rust
- [v1.286.0](changelog/v1.286.0.md) · 2026-11-03 · Sessions and the self-check in Rust, part 1: the session's own line and two health rules; Teammates' comments in Rust: the conversation, named replies, a re-read before posting; Reviews in Rust: a private review goes out of date when its ticket is edited, part 1; Rust clones a repo the way gh is set for its host
- [v1.285.0](changelog/v1.285.0.md) · 2026-11-03 · prw writing check also finds the AI tells
- [v1.284.0](changelog/v1.284.0.md) · 2026-11-03 · A ticket session's round of questions shows as separate questions on My tickets; An update installs the skills new in its release; pr-implement opens its plan with a goal line, ticket-workflow plans a rename in three steps; A review pass starts a new session; it never reopens the PR's ended one
- [v1.283.0](changelog/v1.283.0.md) · 2026-11-03 · A second review of a PR starts its session with words; The writing standard holds every rule against AI-sounding text; The Rust tests let nothing real out; Reading your plan's usage asks for no keychain password
- [v1.282.1](changelog/v1.282.1.md) · 2026-11-03 · PR Watch runs the new code after it updates itself; Fixed My tickets showing every ticket as Nobody's; The guard's refusal speed test no longer fails when the Mac is busy
- [v1.282.0](changelog/v1.282.0.md) · 2026-11-02 · The Rust tests build as one test program
- [v1.281.0](changelog/v1.281.0.md) · 2026-11-02 · Approve by itself approves a clear review again
- [v1.280.0](changelog/v1.280.0.md) · 2026-11-02 · The shipped skills load less
- [v1.279.0](changelog/v1.279.0.md) · 2026-11-02 · My tickets: Accept the recommended answer
- [v1.278.0](changelog/v1.278.0.md) · 2026-11-02 · pr-implement asks every blocking question in one round; Listed what the old app did that Rust lacks; Usage follows your plan, part 2: the tools read a plan with no 5-hour limit
- [v1.277.0](changelog/v1.277.0.md) · 2026-11-02 · Sessions share one tests skill and one diagnose skill; Fixed the release zip so the app installs itself
- [v1.276.1](changelog/v1.276.1.md) · 2026-11-02 · Nine tests that failed after the switch pass again
- [v1.276.0](changelog/v1.276.0.md) · 2026-11-01 · Usage follows your plan: a plan with no 5-hour limit reads and shows right
- [v1.275.2](changelog/v1.275.2.md) · 2026-11-01 · Updates download from your GitHub host
- [v1.275.1](changelog/v1.275.1.md) · 2026-11-01 · A review of a big PR reads its whole diff; Review sessions can use the tickets folder again
- [v1.275.0](changelog/v1.275.0.md) · 2026-11-01 · Rust builds can test on Linux through one command; A review that ended moves its PR on; A review that ended moves its PR on; The review's note on the PR comes back whole; The review's note on the PR comes back whole; The app finds its updates again
- [v1.274.2](changelog/v1.274.2.md) · 2026-11-01 · The Rust tests pass on Linux; Check steps show their time rounded

## 2026-10

- [v1.274.1](changelog/v1.274.1.md) · 2026-10-31 · Fixed the check failing to read three repos
- [v1.274.0](changelog/v1.274.0.md) · 2026-10-31 · The first update after the switch deletes the old app's files
- [v1.273.0](changelog/v1.273.0.md) · 2026-10-31 · The Usage chart, in prw's Settings; PR Watch runs on prw
- [v1.272.0](changelog/v1.272.0.md) · 2026-10-31 · The switch's install, in prw; The old Settings dialog's last controls, in prw's Settings
- [v1.271.0](changelog/v1.271.0.md) · 2026-10-31 · What it did and the run picker, in prw; Approve again and a card's session lines, in prw; The Sessions sheet, a card's session lines and Open in my session, in prw; The review queue's parts of the page, in prw
- [v1.270.0](changelog/v1.270.0.md) · 2026-10-31 · The header's parts of the page, in prw; The controls list of the page, and the controls prw lacked; The shipped skills in prw's words
- [v1.269.14](changelog/v1.269.14.md) · 2026-10-31 · prw checks for new releases and updates itself
- [v1.269.13](changelog/v1.269.13.md) · 2026-10-31 · Settings › Jira and Claude Code in prw
- [v1.269.12](changelog/v1.269.12.md) · 2026-10-31 · A second PR Watch on the same settings folder opens the running one; Fixed test servers left running after the tests; Settings' tools in prw: Rules, Effective settings, Team presets and Uninstall
- [v1.269.11](changelog/v1.269.11.md) · 2026-10-31 · Settings' fields in prw, as htmx pages
- [v1.269.10](changelog/v1.269.10.md) · 2026-10-31 · First run in prw, part 3: the setup page at /setup; Ask › and the My tickets fold headings are no longer faded
- [v1.269.9](changelog/v1.269.9.md) · 2026-10-31 · Ask again also asks a teammate who only commented
- [v1.269.8](changelog/v1.269.8.md) · 2026-10-31 · A teammate's comment after your PR merged makes the session ask you first; A teammate's comment after your PR merged makes the session ask you first
- [v1.269.7](changelog/v1.269.7.md) · 2026-10-31 · Ask for reviewers also asks on a ticket whose story moved on to its next subtask
- [v1.269.6](changelog/v1.269.6.md) · 2026-10-31 · A question about a repo move gets an answer, not a move
- [v1.269.5](changelog/v1.269.5.md) · 2026-10-31 · A ticket the New ticket chat creates under your story is yours; prw installs itself: `prw install`, `prw uninstall` and `prw setup`; The pages' plumbing for the new first run and Settings; My tickets opens on the last list; My tickets opens on the last list; Chats in prw: the chat part, the read list, the Ticket chat and the New ticket chat; Tickets in prw, part 8: the QA note and a session that did not finish; Main passes the architecture test again
- [v1.269.4](changelog/v1.269.4.md) · 2026-10-31 · Start picks the repo the ticket names over a parent's sweep results
- [v1.269.3](changelog/v1.269.3.md) · 2026-10-31 · A chat message's line breaks show as breaks; Tickets in prw, part 7: the step line, the dialog on the card and drafts under a question; Tickets in prw, part 7: the step line, the dialog on the card and drafts under a question
- [v1.269.2](changelog/v1.269.2.md) · 2026-10-30 · A ticket QA cannot test goes to Closed when its PR merges
- [v1.269.1](changelog/v1.269.1.md) · 2026-10-30 · Fixed the divider between the columns running across the repos' row; Tickets in prw, part 6: Plan and Build by themselves, the finishing word, comments, questions for others and decisions; Tickets in prw, part 6: Plan and Build by themselves, the finishing word, comments, questions for others and decisions; Tickets in prw, part 5: your instructions and a session's draft; Settings and Usage in prw, part 2: Settings › Usage; Tickets in prw, part 4: claims, the sibling's plan session and checkouts that go; Tickets in prw, part 3: Start, the session's words, Stop, Resume, the answer and Build it
- [v1.269.0](changelog/v1.269.0.md) · 2026-10-30 · Settings in prw, part 1: config.json read and saved; Tickets in prw, part 2: a ticket's step kept and moved on events; Tickets in prw, part 1: Jira's adapter, My tickets' reads and moves, and `prw jira`; Tickets in prw, part 1: Jira's adapter, My tickets' reads and moves, and `prw jira`; Reviews in prw, part 3: The private review of your own PR; Reviews in prw, part 2: The review session's words; `prw open` shows the reply drafted for a teammate's comment
- [v1.268.0](changelog/v1.268.0.md) · 2026-10-30 · Reviews in prw, part 1: When passes start, and the queue; What prw does to a PR, part 4: What a PR needs to merge; What prw does to a PR, part 3: Behind main and conflicts; What prw does to a PR, part 2: Auto-fix and the fix session's words; The check loop inside prw serve, part 2: Errors, Health, Activity and Logs
- [v1.267.0](changelog/v1.267.0.md) · 2026-10-30 · What prw does to a PR, part 1: the git adapter and Pushing; The check loop inside prw serve, part 1: checks, Check now, the power and the events; Sessions in prw, part 4: hooks, the page's terminal and the hook for your own sessions; Sessions in prw, part 3: sessions by job; Sessions in prw, part 2: the guard; Sessions in prw, part 1: prw host and prw attach; prw serve fills the cards the page reads; prw serve gives the page and its cards; prw keeps a PR's state, reads GitHub in batches and keeps its items as rows
- [v1.266.0](changelog/v1.266.0.md) · 2026-10-30 · prw has a core, a testkit and the door for every state
- [v1.265.34](changelog/v1.265.34.md) · 2026-10-30 · Fixed a review's end-pass running past the 120 s Bash limit
- [v1.265.33](changelog/v1.265.33.md) · 2026-10-30 · Fixed a review's end saying "final status pushed" when GitHub refused it
- [v1.265.32](changelog/v1.265.32.md) · 2026-10-29 · end-pass no longer marks a PR it could not post to
- [v1.265.31](changelog/v1.265.31.md) · 2026-10-29 · A frozen repo fails alone, and a lock never waits for itself
- [v1.265.30](changelog/v1.265.30.md) · 2026-10-29 · Fixed a "ticket is needed" ask that stayed on My tickets
- [v1.265.29](changelog/v1.265.29.md) · 2026-10-29 · The zip library moves to 9.1.3, closing two critical alerts
- [v1.265.28](changelog/v1.265.28.md) · 2026-10-29 · A building ticket's row says Building
- [v1.265.27](changelog/v1.265.27.md) · 2026-10-29 · Fixed tests showing real notifications on the Mac
- [v1.265.26](changelog/v1.265.26.md) · 2026-10-29 · Answered findings no longer wait as asked
- [v1.265.25](changelog/v1.265.25.md) · 2026-10-29 · A test for a second-repo window whose part ended
- [v1.265.24](changelog/v1.265.24.md) · 2026-10-29 · Fixed a recheck's verdict counting fixed threads as comments
- [v1.265.23](changelog/v1.265.23.md) · 2026-10-29 · Fixed what several screens forgot after midnight
- [v1.265.22](changelog/v1.265.22.md) · 2026-10-29 · The state folder's paths each have an owner and a lifetime
- [v1.265.21](changelog/v1.265.21.md) · 2026-10-29 · Checks no longer hang on a repo's review file
- [v1.265.20](changelog/v1.265.20.md) · 2026-10-29 · A merged PR's lines show once in Recent, not twice
- [v1.265.19](changelog/v1.265.19.md) · 2026-10-29 · Fixed a session restart on a new Claude Code breaking
- [v1.265.18](changelog/v1.265.18.md) · 2026-10-29 · The page's refresh list takes each part's own file names; The page's refresh list takes each part's own file names
- [v1.265.17](changelog/v1.265.17.md) · 2026-10-29 · Raw spacing px in the page's CSS can only go down
- [v1.265.16](changelog/v1.265.16.md) · 2026-10-29 · Fixed state files written by two things at once
- [v1.265.15](changelog/v1.265.15.md) · 2026-10-29 · A subtask left at its plan starts again once what it needs is done
- [v1.265.14](changelog/v1.265.14.md) · 2026-10-29 · PR Watch cleans up after updates and closed PRs
- [v1.265.13](changelog/v1.265.13.md) · 2026-10-29 · Jira is asked who you are once per login
- [v1.265.12](changelog/v1.265.12.md) · 2026-10-29 · One function says whether and how a session ended
- [v1.265.11](changelog/v1.265.11.md) · 2026-10-29 · A review pass keeps one record of why it waits, part 1
- [v1.265.10](changelog/v1.265.10.md) · 2026-10-29 · Logs: Keep logs for (days), and the past days after midnight
- [v1.265.9](changelog/v1.265.9.md) · 2026-10-29 · The PR Watch page reports every error, not only one while it starts
- [v1.265.8](changelog/v1.265.8.md) · 2026-10-29 · Auto-fix starts a fix session again when work is still waiting
- [v1.265.7](changelog/v1.265.7.md) · 2026-10-29 · A waiting state reminds you once after 4 hours
- [v1.265.6](changelog/v1.265.6.md) · 2026-10-29 · A required check that stays red gets its own session
- [v1.265.5](changelog/v1.265.5.md) · 2026-10-29 · A ticket whose PRs merged or whose Jira is Closed no longer stays in PR open
- [v1.265.4](changelog/v1.265.4.md) · 2026-10-29 · Logs no longer grow without end
- [v1.265.3](changelog/v1.265.3.md) · 2026-10-29 · A finished ticket's checkout is removed
- [v1.265.2](changelog/v1.265.2.md) · 2026-10-29 · A session held by a repo part of a ticket is no longer called rogue
- [v1.265.1](changelog/v1.265.1.md) · 2026-10-29 · Drafted replies post after any push the review read
- [v1.265.0](changelog/v1.265.0.md) · 2026-10-29 · A subtask whose session went to another subtask says it waits for it
- [v1.264.0](changelog/v1.264.0.md) · 2026-10-29 · PR Watch answers "am I healthy?" itself
- [v1.263.4](changelog/v1.263.4.md) · 2026-10-29 · The PR table has a row from In review to Pushing
- [v1.263.3](changelog/v1.263.3.md) · 2026-10-29 · Settled fixes are pushed also after a rebase
- [v1.263.2](changelog/v1.263.2.md) · 2026-10-28 · A change sent under another PR's comment ids no longer waits on its hand-off
- [v1.263.1](changelog/v1.263.1.md) · 2026-10-28 · Fixed a background review's answer with a `$` being refused
- [v1.263.0](changelog/v1.263.0.md) · 2026-10-28 · My PRs: what a push fixed sits in the Push step, one row per fix; My PRs: what a push fixed sits in the Push step, one row per fix
- [v1.262.0](changelog/v1.262.0.md) · 2026-10-28 · Every state has a time limit, so a stuck flow is seen
- [v1.261.48](changelog/v1.261.48.md) · 2026-10-28 · Fixed every switch being stored in its own shape
- [v1.261.47](changelog/v1.261.47.md) · 2026-10-28 · A PR rebased but not pushed yet says so, with the fix session as owner
- [v1.261.46](changelog/v1.261.46.md) · 2026-10-28 · A ticket whose PR merged leaves My PRs
- [v1.261.45](changelog/v1.261.45.md) · 2026-10-28 · The PR card and the panel list say the same ready line
- [v1.261.44](changelog/v1.261.44.md) · 2026-10-28 · `now --clear` answers at once
- [v1.261.43](changelog/v1.261.43.md) · 2026-10-28 · A review that reads a handed change is told it owes no reply
- [v1.261.42](changelog/v1.261.42.md) · 2026-10-28 · A message that reached its session is no longer reported as not sent
- [v1.261.41](changelog/v1.261.41.md) · 2026-10-28 · A story of yours nobody has worked on gets its subtasks sorted at once
- [v1.261.40](changelog/v1.261.40.md) · 2026-10-28 · A subtask with no repo clue takes its story's
- [v1.261.39](changelog/v1.261.39.md) · 2026-10-28 · A ticket start whose process died fails at once and says why
- [v1.261.38](changelog/v1.261.38.md) · 2026-10-28 · Each switch has one name and one help text
- [v1.261.37](changelog/v1.261.37.md) · 2026-10-28 · One door for a pause's go on, a nudge, a given-back ticket and your session's message to the review
- [v1.261.36](changelog/v1.261.36.md) · 2026-10-28 · Fixed a fix session's worktree not following an amended PR
- [v1.261.35](changelog/v1.261.35.md) · 2026-10-28 · A conflict with main gets its own session; A conflict with main gets its own session
- [v1.261.34](changelog/v1.261.34.md) · 2026-10-28 · PR Watch pushes the fixes your session staged
- [v1.261.33](changelog/v1.261.33.md) · 2026-10-28 · Review windows are named like the other sessions; Review windows are named like the other sessions
- [v1.261.32](changelog/v1.261.32.md) · 2026-10-28 · Sessions are named by their job, ticket, repo and PR
- [v1.261.31](changelog/v1.261.31.md) · 2026-10-27 · Fixed `prw libfile --find` finding nothing inside a package cache
- [v1.261.30](changelog/v1.261.30.md) · 2026-10-27 · Start, Resume, Stop and Build it are decided by the table
- [v1.261.29](changelog/v1.261.29.md) · 2026-10-27 · A fix session or chat that died no longer counts as running; A fix session or chat that died no longer counts as running
- [v1.261.28](changelog/v1.261.28.md) · 2026-10-27 · The New ticket draft preview shows the body as Jira will
- [v1.261.27](changelog/v1.261.27.md) · 2026-10-27 · PR Watch's own chat windows are never called rogue
- [v1.261.26](changelog/v1.261.26.md) · 2026-10-27 · A new ticket's related tickets become real Jira links; A new ticket's related tickets become real Jira links
- [v1.261.25](changelog/v1.261.25.md) · 2026-10-27 · A fix session PR Watch started can give its word on a teammate's comment and post its replies again
- [v1.261.24](changelog/v1.261.24.md) · 2026-10-27 · A session restarted for a Claude Code update keeps its record; A session restarted for a Claude Code update keeps its record
- [v1.261.23](changelog/v1.261.23.md) · 2026-10-27 · The repos sit on their own row, My PRs and My tickets below
- [v1.261.22](changelog/v1.261.22.md) · 2026-10-27 · Fixed a recheck's "Fixed in" reply counted as a comment in its verdict
- [v1.261.21](changelog/v1.261.21.md) · 2026-10-27 · A stuck watcher restarts by itself and says where it was stuck
- [v1.261.20](changelog/v1.261.20.md) · 2026-10-27 · A review's report, answer and skill question reach a session once
- [v1.261.19](changelog/v1.261.19.md) · 2026-10-27 · A subtask's session has its own name and window
- [v1.261.18](changelog/v1.261.18.md) · 2026-10-27 · A row names the session that has it, and what it does now
- [v1.261.17](changelog/v1.261.17.md) · 2026-10-27 · A PR with no fix session says so, and offers to start one
- [v1.261.16](changelog/v1.261.16.md) · 2026-10-27 · A message to a session arrives once
- [v1.261.15](changelog/v1.261.15.md) · 2026-10-27 · My tickets draws again with a ticket's ask and the side chat open
- [v1.261.14](changelog/v1.261.14.md) · 2026-10-27 · A fix session's GitHub step that fails on the network is tried again by itself; A fix session's GitHub step that fails on the network is tried again by itself
- [v1.261.13](changelog/v1.261.13.md) · 2026-10-27 · Fixed fix, ticket and chat sessions missing the shared session setup
- [v1.261.12](changelog/v1.261.12.md) · 2026-10-27 · Every process check follows one rule
- [v1.261.11](changelog/v1.261.11.md) · 2026-10-27 · A ticket's start record no longer says "started" with no process
- [v1.261.10](changelog/v1.261.10.md) · 2026-10-27 · A fix that is only a description edit no longer gets the push word
- [v1.261.9](changelog/v1.261.9.md) · 2026-10-27 · A replaced review session is told at once and gets no more messages
- [v1.261.8](changelog/v1.261.8.md) · 2026-10-27 · A review's verdict no longer counts a finding twice
- [v1.261.7](changelog/v1.261.7.md) · 2026-10-27 · Fixed the page scrolling past the end of My PRs with a side pane open
- [v1.261.6](changelog/v1.261.6.md) · 2026-10-26 · Fixed sessions passing PR Watch's old folder on
- [v1.261.5](changelog/v1.261.5.md) · 2026-10-26 · The check panel's time scale fits its width; Fixed a failing test of the ticket skill's PR rules
- [v1.261.4](changelog/v1.261.4.md) · 2026-10-26 · A ticket's card on My PRs stays once drawn; Fixed 17 failing page tests and three small page faults they found
- [v1.261.3](changelog/v1.261.3.md) · 2026-10-26 · My tickets draws once
- [v1.261.2](changelog/v1.261.2.md) · 2026-10-26 · A busy chat shows a working line
- [v1.261.1](changelog/v1.261.1.md) · 2026-10-26 · A chat message that fails once is tried again
- [v1.261.0](changelog/v1.261.0.md) · 2026-10-26 · The New ticket chat reads tickets, PRs, checks and code
- [v1.260.3](changelog/v1.260.3.md) · 2026-10-26 · A fix session that runs is no longer counted as ended
- [v1.260.2](changelog/v1.260.2.md) · 2026-10-26 · Fixed a fix without a commit leaving the PR in Pushing; Fixed a failing test of a full review's folders
- [v1.260.1](changelog/v1.260.1.md) · 2026-10-26 · A New ticket draft keeps the headings of its body
- [v1.260.0](changelog/v1.260.0.md) · 2026-10-26 · The Stages button is a tinted blue word
- [v1.259.22](changelog/v1.259.22.md) · 2026-10-26 · The PR table has a row for every move PR Watch really makes
- [v1.259.21](changelog/v1.259.21.md) · 2026-10-26 · A background review reads the ticket by the skill's real path
- [v1.259.20](changelog/v1.259.20.md) · 2026-10-26 · A drafted reply posts after a push the review read again
- [v1.259.19](changelog/v1.259.19.md) · 2026-10-26 · A PR Watch test run that holds for a ticket session is no build
- [v1.259.18](changelog/v1.259.18.md) · 2026-10-26 · The ticket card is drawn with the PR card's parts
- [v1.259.17](changelog/v1.259.17.md) · 2026-10-26 · A fix with nothing left open goes on to wait for GitHub
- [v1.259.16](changelog/v1.259.16.md) · 2026-10-26 · A ticket's Open terminal names the session it opens
- [v1.259.15](changelog/v1.259.15.md) · 2026-10-26 · Fixed the live line of a fix session on a My PRs card
- [v1.259.14](changelog/v1.259.14.md) · 2026-10-26 · Queues migrated to item files on queue branch
- [v1.259.13](changelog/v1.259.13.md) · 2026-10-26 · Fixed a failing test of the release's file groups
- [v1.259.12](changelog/v1.259.12.md) · 2026-10-26 · Opened My PRs card body aligned with the title; Stages on a teammate's PR row's second line
- [v1.259.11](changelog/v1.259.11.md) · 2026-10-25 · Fixed a failing test of the unit tests' temp folder; Fixed a failing test of when a host counts as reached
- [v1.259.10](changelog/v1.259.10.md) · 2026-10-25 · Fixed the Draft to Waits for GitHub arrow in the ticket states picture; Fixed a failing test of the Auto-push name in a PR's map
- [v1.259.9](changelog/v1.259.9.md) · 2026-10-25 · Fixed a failing test of the page's size; Fixed a failing test of My tickets' list of functions; Fixed a failing test of the ticket command's decided; Fixed a failing test of the switches' help words; Fixed a failing test of the rebase feature's contract; Fixed a failing test of what's new last showed; Fixed a queued test that already passes; Fixed the size limit test of big files; Fixed the app's download going over 5 MB
- [v1.259.8](changelog/v1.259.8.md) · 2026-10-25 · Fixed a failing test of the tickets' read at a check; Fixed a failing test of the tickets' read; Fixed a failing test of a row's side facts; Fixed a failing test of what the reviews hook on a save; Fixed a failing test of the compiled modules in a sandbox
- [v1.259.7](changelog/v1.259.7.md) · 2026-10-25 · Fixed a failing test of one component per file; Fixed a failing test of a Done row on My tickets; Fixed a failing test of files that name no team's ticket; Fixed a failing test of the limits a session's guard grows
- [v1.259.6](changelog/v1.259.6.md) · 2026-10-25 · Fixed a failing test of the sidegrip's style layer; Fixed two failing tests of review sessions; Fixed a failing test of the cards' golden file; Fixed a failing test of the timers the rule keeps; Fixed a failing test of a ticket session's pull request; Fixed two failing tests of dropping reviews; Fixed a failing test of copying an install; Fixed two failing tests of test_decisions
- [v1.259.5](changelog/v1.259.5.md) · 2026-10-25 · Closed the item for a test that already passes; Fixed a failing test of answering a ticket's question; Fixed the failing test of the page's weight; Fixed 3 failing tests of the My tickets rows
- [v1.259.4](changelog/v1.259.4.md) · 2026-10-25 · Every corner takes one of three sizes
- [v1.259.3](changelog/v1.259.3.md) · 2026-10-25 · Every close mark is a bigger, thicker X; Fixed a failing test of a draft's fold on a phone
- [v1.259.2](changelog/v1.259.2.md) · 2026-10-25 · A band has no line under its chevron
- [v1.259.1](changelog/v1.259.1.md) · 2026-10-25 · A question leaves Questions for others once its session read the answer; Fixed a failing test of My PRs' list of functions
- [v1.259.0](changelog/v1.259.0.md) · 2026-10-25 · The chat is bubbles, Telegram style
- [v1.258.3](changelog/v1.258.3.md) · 2026-10-25 · Every button is one shared component; writing-std names no other skill again; A ticket card's Fully automatic "?" sits after its name, as every switch's does
- [v1.258.2](changelog/v1.258.2.md) · 2026-10-25 · Fixed Stages from a My tickets row's "…" menu in the Mac app
- [v1.258.1](changelog/v1.258.1.md) · 2026-10-25 · Stages on a teammate's PR row's title line
- [v1.258.0](changelog/v1.258.0.md) · 2026-10-25 · Every list row has the same hover, picked and lit look, with the same corners
- [v1.257.13](changelog/v1.257.13.md) · 2026-10-25 · On My tickets nothing opens that has nothing in it
- [v1.257.12](changelog/v1.257.12.md) · 2026-10-25 · Fixed Stages not opening for a ticket kept with no moves
- [v1.257.11](changelog/v1.257.11.md) · 2026-10-25 · Fixed a teammate's PR row not opening again after it was folded; Fixed five failing tests of the ticket commands
- [v1.257.10](changelog/v1.257.10.md) · 2026-10-25 · Fixed the state block under a narrow row's chevron
- [v1.257.9](changelog/v1.257.9.md) · 2026-10-25 · Stages: the diagram fills its pane and zooms
- [v1.257.8](changelog/v1.257.8.md) · 2026-10-25 · Others' PRs are two-line rows, like GitHub's; Fixed a failing test of what reviews may import
- [v1.257.7](changelog/v1.257.7.md) · 2026-10-25 · PR Watch's sessions start without your other servers
- [v1.257.6](changelog/v1.257.6.md) · 2026-10-25 · "Ask ›" turns blue only under the pointer
- [v1.257.5](changelog/v1.257.5.md) · 2026-10-25 · My PRs' rows put their state under the title again in a narrow window
- [v1.257.4](changelog/v1.257.4.md) · 2026-10-25 · Folded rows light up evenly and show the app's own tooltip
- [v1.257.3](changelog/v1.257.3.md) · 2026-10-25 · The column gap is 16 px, and the resize handle's line no longer sticks
- [v1.257.2](changelog/v1.257.2.md) · 2026-10-25 · An opened row in a narrow card keeps its title readable; Fixed the failing test_native tests: a hidden window runs no more timers
- [v1.257.1](changelog/v1.257.1.md) · 2026-10-25 · The side column's five links sit at its left edge
- [v1.257.0](changelog/v1.257.0.md) · 2026-10-25 · The comments and the details move to the side column
- [v1.256.10](changelog/v1.256.10.md) · 2026-10-25 · My tickets' side column names you as Jira does
- [v1.256.9](changelog/v1.256.9.md) · 2026-10-25 · My tickets' side column shows the whole description
- [v1.256.8](changelog/v1.256.8.md) · 2026-10-24 · Add a decision moves to the side column
- [v1.256.7](changelog/v1.256.7.md) · 2026-10-24 · The Update button hides while an update installs
- [v1.256.6](changelog/v1.256.6.md) · 2026-10-24 · Opened subtasks on My tickets stand apart
- [v1.256.5](changelog/v1.256.5.md) · 2026-10-24 · "End chat session" is a small button
- [v1.256.4](changelog/v1.256.4.md) · 2026-10-24 · The header's Update button keeps the same space from the version
- [v1.256.3](changelog/v1.256.3.md) · 2026-10-24 · Header: readable "between checks", a picker that fits, hover on Ocean
- [v1.256.2](changelog/v1.256.2.md) · 2026-10-24 · A fold's content starts after its chevron
- [v1.256.1](changelog/v1.256.1.md) · 2026-10-24 · Every lit row has the same rounded corners
- [v1.256.0](changelog/v1.256.0.md) · 2026-10-24 · My tickets shows the opened ticket in a side column
- [v1.255.12](changelog/v1.255.12.md) · 2026-10-24 · A Stages box's tooltip no longer flashes in the top-left corner
- [v1.255.11](changelog/v1.255.11.md) · 2026-10-24 · The Stages diagram keeps its size on hover; test_app passes again: three tests expect the one ~/.pr-watch folder
- [v1.255.10](changelog/v1.255.10.md) · 2026-10-24 · Fixed the first comment of an opened Comments fold being faded
- [v1.255.9](changelog/v1.255.9.md) · 2026-10-24 · The chat's message box sits at the bottom with the text on top
- [v1.255.8](changelog/v1.255.8.md) · 2026-10-24 · A closed ticket shows no session line, and a stale session on it ends; test_architecture passes again: two comments no longer name one language alone
- [v1.255.7](changelog/v1.255.7.md) · 2026-10-24 · Every fold's line sits under its chevron
- [v1.255.6](changelog/v1.255.6.md) · 2026-10-24 · Docs match the app: My tickets buttons and Stages
- [v1.255.5](changelog/v1.255.5.md) · 2026-10-24 · My tickets shows when the list was read next to its title; Fixed two failing tests of a finished review's skipped steps
- [v1.255.4](changelog/v1.255.4.md) · 2026-10-24 · Fixed a session started before the move to ~/.pr-watch losing its folders; Fixed a failing test of a diff sent with a check's word; Fixed a failing test of a private review's stop; Fixed a failing test of the short passes' list of functions
- [v1.255.3](changelog/v1.255.3.md) · 2026-10-24 · A subtask on My tickets closes by its chevron or its title, and every fold's content starts after its chevron; Fixed a failing test of the ticket rows
- [v1.255.2](changelog/v1.255.2.md) · 2026-10-24 · Fixed the running review light sweep sitting off its words
- [v1.255.1](changelog/v1.255.1.md) · 2026-10-24 · Fix every open SonarQube issue once
- [v1.255.0](changelog/v1.255.0.md) · 2026-10-24 · My tickets keeps a ticket's description in Jira's own format
- [v1.254.5](changelog/v1.254.5.md) · 2026-10-24 · A release goes on when main moved by notes only
- [v1.254.4](changelog/v1.254.4.md) · 2026-10-24 · × hides the chat and the chat button brings it back
- [v1.254.3](changelog/v1.254.3.md) · 2026-10-24 · Stages is the same small button everywhere
- [v1.254.2](changelog/v1.254.2.md) · 2026-10-24 · End chat closes the New ticket box
- [v1.254.1](changelog/v1.254.1.md) · 2026-10-24 · The side chat keeps a gap and fits the window
- [v1.254.0](changelog/v1.254.0.md) · 2026-10-24 · The side column has a resize handle
- [v1.253.8](changelog/v1.253.8.md) · 2026-10-24 · A background review's find in a skill folder is refused again
- [v1.253.7](changelog/v1.253.7.md) · 2026-10-24 · Fixed a background review's find in a skill folder being refused
- [v1.253.6](changelog/v1.253.6.md) · 2026-10-23 · A story's Stages map shows every subtask key in a calm colour
- [v1.253.5](changelog/v1.253.5.md) · 2026-10-23 · A Stages map that starts late says so
- [v1.253.4](changelog/v1.253.4.md) · 2026-10-23 · Stop in a card's ⋯ menu is red
- [v1.253.3](changelog/v1.253.3.md) · 2026-10-23 · My tickets starts the work, My PRs runs it
- [v1.253.2](changelog/v1.253.2.md) · 2026-10-23 · The state map's button is called Stages everywhere
- [v1.253.1](changelog/v1.253.1.md) · 2026-10-23 · My tickets: a sprint heading has room under it
- [v1.253.0](changelog/v1.253.0.md) · 2026-10-23 · A ticket's own card has a soft wash in your theme's colours
- [v1.252.4](changelog/v1.252.4.md) · 2026-10-23 · Out-of-scope criteria are rows of their own
- [v1.252.3](changelog/v1.252.3.md) · 2026-10-23 · A review's comment verdict counts replies in resolved threads and open items in its note
- [v1.252.2](changelog/v1.252.2.md) · 2026-10-23 · A PR with only others left to act says "Ready for review"
- [v1.252.1](changelog/v1.252.1.md) · 2026-10-23 · A review that read a push during its pass can end with its comment verdict
- [v1.252.0](changelog/v1.252.0.md) · 2026-10-23 · A teammate's PR you review has a map: Map › shows where it is
- [v1.251.7](changelog/v1.251.7.md) · 2026-10-23 · The state map's diagram shows its labels whole and fills its pane
- [v1.251.6](changelog/v1.251.6.md) · 2026-10-23 · A failing check that is not required no longer heads a My PRs card
- [v1.251.5](changelog/v1.251.5.md) · 2026-10-23 · A story moves to done once GitHub and Jira say so, and its card reads that state
- [v1.251.4](changelog/v1.251.4.md) · 2026-10-23 · An opened PR card has room above its title row
- [v1.251.3](changelog/v1.251.3.md) · 2026-10-23 · My PRs keeps a gap under its last row
- [v1.251.2](changelog/v1.251.2.md) · 2026-10-23 · Steampunk's brass line keeps the tabs clear
- [v1.251.1](changelog/v1.251.1.md) · 2026-10-23 · Fixed the state map's missing way back to In review
- [v1.251.0](changelog/v1.251.0.md) · 2026-10-23 · Ask › on a My PRs card quotes the row in the ticket's chat
- [v1.250.1](changelog/v1.250.1.md) · 2026-10-23 · Your instructions file says Build it is the word to push
- [v1.250.0](changelog/v1.250.0.md) · 2026-10-23 · My PRs and My tickets jump to each other with a button, and the card you land on lights up
- [v1.249.0](changelog/v1.249.0.md) · 2026-10-23 · A finding's severity is its mark; a change handed with a finding shows in that finding
- [v1.248.5](changelog/v1.248.5.md) · 2026-10-23 · My tickets' "Add a decision" form closes again
- [v1.248.4](changelog/v1.248.4.md) · 2026-10-23 · A ticket card's Fully automatic "?" shows one tip
- [v1.248.3](changelog/v1.248.3.md) · 2026-10-23 · A ticket with no PR yet shows its steps on the card, with no darker box
- [v1.248.2](changelog/v1.248.2.md) · 2026-10-23 · The check interval button holds only the value
- [v1.248.1](changelog/v1.248.1.md) · 2026-10-23 · The instructions file names the same Jira limit as pr-implement
- [v1.248.0](changelog/v1.248.0.md) · 2026-10-23 · Start moves a ticket of a future sprint into the active sprint
- [v1.247.11](changelog/v1.247.11.md) · 2026-10-23 · Every session's Stop hook runs again
- [v1.247.10](changelog/v1.247.10.md) · 2026-10-23 · "Where it is" fills the window and draws its diagram at its own size
- [v1.247.9](changelog/v1.247.9.md) · 2026-10-23 · Configuration and Troubleshooting pages match the app
- [v1.247.8](changelog/v1.247.8.md) · 2026-10-23 · buildwait.py says what it waits for and gives up in time
- [v1.247.7](changelog/v1.247.7.md) · 2026-10-23 · Long texts from GitHub and Jira read fast; A ticket's session opens its PR ready, and PR Watch marks a draft ready itself
- [v1.247.6](changelog/v1.247.6.md) · 2026-10-23 · A My PRs card is calmer, part 3: the Not ready fold
- [v1.247.5](changelog/v1.247.5.md) · 2026-10-23 · A private review can search its ticket's session folder
- [v1.247.4](changelog/v1.247.4.md) · 2026-10-23 · Fixed Auto-push waiting after a rebase for a title or description fix
- [v1.247.3](changelog/v1.247.3.md) · 2026-10-23 · A plan card offers Build it only while its plan waits
- [v1.247.2](changelog/v1.247.2.md) · 2026-10-23 · A ticket's session restarted on a new Claude Code keeps its story's subtasks
- [v1.247.1](changelog/v1.247.1.md) · 2026-10-23 · A session PR Watch starts again no longer stops at the trust question
- [v1.247.0](changelog/v1.247.0.md) · 2026-10-23 · My tickets' flow has a Fully automatic switch; A background review can search its own folder; Fixed a failing test of the page's fonts; A running review's step title shows once
- [v1.246.0](changelog/v1.246.0.md) · 2026-10-23 · Start with no clue looks at merged PRs and the code names before taking the first repo; Fixed a failing test of the Jira rule in the implement skill; A My PRs card is calmer, part 2: the side chat; Fixed a failing test of the states list's log path; A review searches NuGet's cache with `prw libfile`; A My PRs card is calmer, part 1: one card per one-PR ticket, the steps under the title
- [v1.245.0](changelog/v1.245.0.md) · 2026-10-23 · Fixed a failing test of the newer review winning; My tickets is calmer, part 3: no Open in Jira, the no-path line on the row; My tickets is calmer, part 2: comments as a thread; Fixed a failing test of the broken config page; Every font size comes from one shared scale; The docs say what the app does today: 13 pages and one tour stop; Fixed five failing tests of Start in my session; Fixed a failing test of the Automation rows; A ticket's Map opens its own map; A row's "+2 more" checks open on a click; Fixed two failing tests of the reviews contract; Closed a failing test of the errors plugin's hook points; The architecture check can no longer be raised; Fixed a failing test of the ticket session's Jira rule; The architecture check can no longer be raised; Fixed five tests of the review sessions; Plugins can offer hook points of their own and name the plugins they need; test_pushfixes fails on v1.236.4: 42 tests; Fixed a failing test of the two sessions' shared rules; Fixed two failing tests of the review session's prompt and the lock's count; Fixes from a code scan; Fixed two failing tests of the rebase line told to a ticket's session; A skill link into the old state folder is re-pointed to the copy; Fixed a failing test of the pr-implement skill's After the merge part
- [v1.244.2](changelog/v1.244.2.md) · 2026-10-23 · Background reviews start again; Move-out: 49 files into their plugins
- [v1.244.1](changelog/v1.244.1.md) · 2026-10-23 · Fixed Stop staying greyed after a refusal, and the My tickets tests
- [v1.244.0](changelog/v1.244.0.md) · 2026-10-23 · PR Watch keeps its settings and its state in ~/.pr-watch (part 1)
- [v1.243.4](changelog/v1.243.4.md) · 2026-10-23 · A finished ticket's row says done
- [v1.243.3](changelog/v1.243.3.md) · 2026-10-23 · A wait on you says what you do and where, once
- [v1.243.2](changelog/v1.243.2.md) · 2026-10-22 · Fixed the architecture tests: the map's PR pick is PR Watch's own list
- [v1.243.1](changelog/v1.243.1.md) · 2026-10-22 · A second fix on the same head gets its own push word
- [v1.243.0](changelog/v1.243.0.md) · 2026-10-22 · My tickets is calmer, part 1: one click opens one card, the story's, with its subtasks inside
- [v1.242.5](changelog/v1.242.5.md) · 2026-10-22 · A teammate's comment whose fix is already pushed gets its reply
- [v1.242.4](changelog/v1.242.4.md) · 2026-10-22 · Fixed a failing test of the features' addresses and settings
- [v1.242.3](changelog/v1.242.3.md) · 2026-10-22 · Closed a failing test of the page's size that already passes
- [v1.242.2](changelog/v1.242.2.md) · 2026-10-22 · Fixed a failing test of the server's memory
- [v1.242.1](changelog/v1.242.1.md) · 2026-10-22 · The review table has a second pass at a head already reviewed, and every review's start is logged
- [v1.242.0](changelog/v1.242.0.md) · 2026-10-22 · Where it is opens over the page and shows the PR's states only; Fixed a failing test of the layers; Fixed the component tests; Queued is its own band
- [v1.241.6](changelog/v1.241.6.md) · 2026-10-22 · The PR table has the moves a check really sees
- [v1.241.5](changelog/v1.241.5.md) · 2026-10-22 · The review reads a fix your session named while its pass ran
- [v1.241.4](changelog/v1.241.4.md) · 2026-10-22 · An opened card in the review bands is calmer
- [v1.241.3](changelog/v1.241.3.md) · 2026-10-22 · A page opened during an update no longer fails to start
- [v1.241.2](changelog/v1.241.2.md) · 2026-10-22 · A comment written while a review runs gets a recheck
- [v1.241.1](changelog/v1.241.1.md) · 2026-10-22 · A session's name menu lists only sessions you started in the PR's repo
- [v1.241.0](changelog/v1.241.0.md) · 2026-10-22 · A story keeps its decisions; My tickets lists questions for others
- [v1.240.3](changelog/v1.240.3.md) · 2026-10-22 · Fixed the release tests
- [v1.240.2](changelog/v1.240.2.md) · 2026-10-22 · A card says what a session fixes in words, not ids
- [v1.240.1](changelog/v1.240.1.md) · 2026-10-22 · Fixed the layers test: each feature is reached only through its api; Fixed the layers test: each feature is reached only through its api
- [v1.240.0](changelog/v1.240.0.md) · 2026-10-22 · A ticket that needs a second repo gets PR Watch's own session there
- [v1.239.9](changelog/v1.239.9.md) · 2026-10-22 · Fixed a failing test of the words PR Watch's fixer may run
- [v1.239.8](changelog/v1.239.8.md) · 2026-10-22 · Fixed a failing test of a question that names a draft
- [v1.239.7](changelog/v1.239.7.md) · 2026-10-22 · Fixed a failing test of what the app ships
- [v1.239.6](changelog/v1.239.6.md) · 2026-10-22 · A check judged infra is run again, as a flaky one is
- [v1.239.5](changelog/v1.239.5.md) · 2026-10-22 · `pr-watch-ctl.sh` from a checkout shows what really runs
- [v1.239.4](changelog/v1.239.4.md) · 2026-10-22 · A My PRs card whose fix session is at work opens again, and the tour shows My tickets' new parts
- [v1.239.3](changelog/v1.239.3.md) · 2026-10-22 · A failed release keeps the whole log of its README pictures
- [v1.239.2](changelog/v1.239.2.md) · 2026-10-22 · When Auto review comes back on, the PRs it now takes that wait in Your turn are queued at once
- [v1.239.1](changelog/v1.239.1.md) · 2026-10-22 · A criterion whose findings are all fixed no longer asks you to act, and each point of yours says what to do
- [v1.239.0](changelog/v1.239.0.md) · 2026-10-22 · Sessions PR Watch starts show no suggested prompts
- [v1.238.1](changelog/v1.238.1.md) · 2026-10-22 · A failing check GitHub does not require no longer holds the merge
- [v1.238.0](changelog/v1.238.0.md) · 2026-10-22 · Reduce animations; A story's card says one thing, and a delivered story leaves My PRs
- [v1.237.3](changelog/v1.237.3.md) · 2026-10-22 · Fixed two failing architecture tests
- [v1.237.2](changelog/v1.237.2.md) · 2026-10-22 · Fixed a failing test of reviews importing nothing from the top
- [v1.237.1](changelog/v1.237.1.md) · 2026-10-22 · Fixed a failing test of the README pictures
- [v1.237.0](changelog/v1.237.0.md) · 2026-10-22 · Setup's Extras install ticket-workflow and the ticket board, and every skill shows how it works
- [v1.236.4](changelog/v1.236.4.md) · 2026-10-22 · A Jira move walks the shortest path to its status, and a story whose PR opened still reaches its last-subtask move
- [v1.236.3](changelog/v1.236.3.md) · 2026-10-22 · A PR's first state at a check is no longer logged as a move with no row
- [v1.236.2](changelog/v1.236.2.md) · 2026-10-22 · A My PRs row keeps its chevron where it is when it opens
- [v1.236.1](changelog/v1.236.1.md) · 2026-10-22 · A session finds tools from your login shell
- [v1.236.0](changelog/v1.236.0.md) · 2026-10-22 · Every ticket and PR move is a line in state-machine.log, with time limits and next steps in its tables
- [v1.235.4](changelog/v1.235.4.md) · 2026-10-22 · Fixed a failing test of the Everyone rule's note on a phone
- [v1.235.3](changelog/v1.235.3.md) · 2026-10-22 · Your scroll stays yours, part 2: the page holds still
- [v1.235.2](changelog/v1.235.2.md) · 2026-10-22 · Fixed a failing test of the model boxes' open lists
- [v1.235.1](changelog/v1.235.1.md) · 2026-10-22 · Your scroll stays yours: a redraw updates the cards in place
- [v1.235.0](changelog/v1.235.0.md) · 2026-10-22 · "Where it is" shows the ticket's diagram
- [v1.234.0](changelog/v1.234.0.md) · 2026-10-22 · A My PRs card's steps have a Map link that opens "Where it is"; A PR's states are kept at each check, with each one's last 20 moves, for the state map
- [v1.233.0](changelog/v1.233.0.md) · 2026-10-22 · A PR's states are kept at each check, with each one's last 20 moves, for the state map
- [v1.232.9](changelog/v1.232.9.md) · 2026-10-22 · Fixed 6 failing tests of the pages
- [v1.232.8](changelog/v1.232.8.md) · 2026-10-22 · Fixed a failing test of the plan reader on the skill's example
- [v1.232.7](changelog/v1.232.7.md) · 2026-10-22 · Fixed 2 failing tests of the network pause
- [v1.232.6](changelog/v1.232.6.md) · 2026-10-22 · Fixed a failing test of the tickets' turn after each check
- [v1.232.5](changelog/v1.232.5.md) · 2026-10-22 · The light themes get values of their own
- [v1.232.4](changelog/v1.232.4.md) · 2026-10-22 · A fix session waits for its PR's checks
- [v1.232.3](changelog/v1.232.3.md) · 2026-10-22 · A failing-check pass starts when the review's pass ends
- [v1.232.2](changelog/v1.232.2.md) · 2026-10-22 · The check interval reads "1m between checks", not "every 1m"
- [v1.232.1](changelog/v1.232.1.md) · 2026-10-22 · Auto-fix can start on a PR whose branch the story's session still held
- [v1.232.0](changelog/v1.232.0.md) · 2026-10-22 · A My PRs card shows its fix session at work
- [v1.231.0](changelog/v1.231.0.md) · 2026-10-22 · Jib's Docker login lookups in sessions stay off Docker Desktop
- [v1.230.0](changelog/v1.230.0.md) · 2026-10-22 · Read GitHub reads 4 repos at once, one query per repo
- [v1.229.0](changelog/v1.229.0.md) · 2026-10-22 · Earlier review runs in What the review did
- [v1.228.5](changelog/v1.228.5.md) · 2026-10-21 · One row per PR in the Review queue
- [v1.228.4](changelog/v1.228.4.md) · 2026-10-21 · My tickets keeps the switches
- [v1.228.3](changelog/v1.228.3.md) · 2026-10-21 · Start-pass names both tickets when the branch and the title differ
- [v1.228.2](changelog/v1.228.2.md) · 2026-10-21 · A reference repo short pass names only the read files that changed
- [v1.228.1](changelog/v1.228.1.md) · 2026-10-21 · A fix session's worktree on a twin of the old head follows the rebase
- [v1.228.0](changelog/v1.228.0.md) · 2026-10-21 · A ticket in progress is a card on My PRs
- [v1.227.6](changelog/v1.227.6.md) · 2026-10-21 · Fixed the message to an idle ticket session breaking after every check
- [v1.227.5](changelog/v1.227.5.md) · 2026-10-21 · Retry on the "Can't reach GitHub" cover shows it is checking
- [v1.227.4](changelog/v1.227.4.md) · 2026-10-21 · Fixed a short pause before a sleep showing as a long outage
- [v1.227.3](changelog/v1.227.3.md) · 2026-10-21 · A story built by its one session now finishes when its last subtask merges
- [v1.227.2](changelog/v1.227.2.md) · 2026-10-21 · self-end names the ids of the findings it recorded
- [v1.227.1](changelog/v1.227.1.md) · 2026-10-21 · The review's local read leaves out a reply it was not handed yet
- [v1.227.0](changelog/v1.227.0.md) · 2026-10-21 · A ticket's chat on My PRs
- [v1.226.2](changelog/v1.226.2.md) · 2026-10-21 · Resume shows where Stop was on a ticket's card
- [v1.226.1](changelog/v1.226.1.md) · 2026-10-21 · A subtask built under its story's key can say done after its merge
- [v1.226.0](changelog/v1.226.0.md) · 2026-10-21 · `prw libfile` finds a package or a file in a package cache
- [v1.225.3](changelog/v1.225.3.md) · 2026-10-21 · A fix session can change its own PR's title
- [v1.225.2](changelog/v1.225.2.md) · 2026-10-21 · A stacked PR in conflict after the PR below merged is PR Watch's
- [v1.225.1](changelog/v1.225.1.md) · 2026-10-21 · A message told to a session keeps the new head in the log
- [v1.225.0](changelog/v1.225.0.md) · 2026-10-21 · My PRs groups your PRs by ticket
- [v1.224.4](changelog/v1.224.4.md) · 2026-10-21 · Fixed a session's status comment marking your PRs out of date
- [v1.224.3](changelog/v1.224.3.md) · 2026-10-21 · Replies on findings a recheck already closed no longer ask the review to mark or settle them
- [v1.224.2](changelog/v1.224.2.md) · 2026-10-21 · Fixed the gap under the last row's hover wash in My PRs
- [v1.224.1](changelog/v1.224.1.md) · 2026-10-21 · A finished lock no longer greys steps the session did
- [v1.224.0](changelog/v1.224.0.md) · 2026-10-21 · A ticket's session says a ticket is needed; you open it from My tickets; A fix session's push note no longer answers a teammate's comment
- [v1.223.5](changelog/v1.223.5.md) · 2026-10-21 · Fixed a stray "1" under "Searched broadly" on the lock
- [v1.223.4](changelog/v1.223.4.md) · 2026-10-21 · A test run's fake review loop no longer holds the app's update
- [v1.223.3](changelog/v1.223.3.md) · 2026-10-21 · Fixed the check panel showing "Read Jira" as running when no read runs
- [v1.223.2](changelog/v1.223.2.md) · 2026-10-21 · A story's My tickets row says where its PRs stand
- [v1.223.1](changelog/v1.223.1.md) · 2026-10-21 · A fix session's push note no longer answers a teammate's comment
- [v1.223.0](changelog/v1.223.0.md) · 2026-10-21 · A failing-check pass may grep the log it saved
- [v1.222.0](changelog/v1.222.0.md) · 2026-10-21 · New ticket: a chat on My tickets drafts a Jira ticket and creates it when you press
- [v1.221.0](changelog/v1.221.0.md) · 2026-10-21 · A ticket session's wait for the Mac counts sleep and leaves a mark
- [v1.220.4](changelog/v1.220.4.md) · 2026-10-21 · The review's fold lists six steps, not seven
- [v1.220.3](changelog/v1.220.3.md) · 2026-10-21 · A second rebase hand builds from the branch after the first hand
- [v1.220.2](changelog/v1.220.2.md) · 2026-10-21 · Fixed the local read showing only the newest fix
- [v1.220.1](changelog/v1.220.1.md) · 2026-10-21 · An opened item wraps inside its card, and a handed conflict lists its files as names
- [v1.220.0](changelog/v1.220.0.md) · 2026-10-21 · write-ticket ships with PR Watch: Claude writes a Jira ticket in one plain layout; a write-ticket of your own stays and is used
- [v1.219.1](changelog/v1.219.1.md) · 2026-10-21 · Fixed a fix session in the middle of a rebase being warned and given the wrong base
- [v1.219.0](changelog/v1.219.0.md) · 2026-10-21 · A background pass reads its own saved tool output
- [v1.218.0](changelog/v1.218.0.md) · 2026-10-21 · A reusable chat part, the base of New ticket
- [v1.217.3](changelog/v1.217.3.md) · 2026-10-21 · The lock's dismissal is checked and tried again after a timeout
- [v1.217.2](changelog/v1.217.2.md) · 2026-10-21 · A merged subtask is finished when one session builds the whole story
- [v1.217.1](changelog/v1.217.1.md) · 2026-10-21 · A recheck after the base PR merged sees the PR's own patches unchanged
- [v1.217.0](changelog/v1.217.0.md) · 2026-10-21 · Settings › Usage draws PR Watch's week; A held review offers your own session; Settings › Usage limits what PR Watch uses of your plan
- [v1.216.1](changelog/v1.216.1.md) · 2026-10-21 · Fixed a pass on a stacked PR approving it
- [v1.216.0](changelog/v1.216.0.md) · 2026-10-21 · A My PRs card names its open points in order
- [v1.215.14](changelog/v1.215.14.md) · 2026-10-21 · A review may make a ticket's folder in tickets_dir
- [v1.215.13](changelog/v1.215.13.md) · 2026-10-21 · A My PRs card opens in four calm parts
- [v1.215.12](changelog/v1.215.12.md) · 2026-10-21 · A session PR Watch starts finds the docker command
- [v1.215.11](changelog/v1.215.11.md) · 2026-10-21 · A review can raise a finding on a file your local work deletes
- [v1.215.10](changelog/v1.215.10.md) · 2026-10-21 · A fix session can delete and move files
- [v1.215.9](changelog/v1.215.9.md) · 2026-10-21 · A fix session has Open terminal on its card again
- [v1.215.8](changelog/v1.215.8.md) · 2026-10-21 · A My PRs card opens with Ready or Not ready and a checklist of its points
- [v1.215.7](changelog/v1.215.7.md) · 2026-10-21 · A fix session with nothing open gives up its place
- [v1.215.6](changelog/v1.215.6.md) · 2026-10-21 · A PR with nothing open is not called stuck when its fix session is gone
- [v1.215.5](changelog/v1.215.5.md) · 2026-10-21 · A private review can search the skills' files with grep, rg and find
- [v1.215.4](changelog/v1.215.4.md) · 2026-10-21 · Auto-rebase waits for a fix session's unpushed move
- [v1.215.3](changelog/v1.215.3.md) · 2026-10-20 · A running review's card opens "What it did" in the panel
- [v1.215.2](changelog/v1.215.2.md) · 2026-10-20 · The review no longer answers a handed change
- [v1.215.1](changelog/v1.215.1.md) · 2026-10-20 · A page error says it is one, not "Dashboard server stopped"
- [v1.215.0](changelog/v1.215.0.md) · 2026-10-20 · Click the header's status to see the check's steps and what changed on each PR
- [v1.214.5](changelog/v1.214.5.md) · 2026-10-20 · The wait for a build counts PR Watch's own test runs and a busy Mac
- [v1.214.4](changelog/v1.214.4.md) · 2026-10-20 · My tickets' "Started, outside this sprint" heading
- [v1.214.3](changelog/v1.214.3.md) · 2026-10-20 · A queued failing-check pass says what it waits for
- [v1.214.2](changelog/v1.214.2.md) · 2026-10-20 · A My PRs card says what its fix session is doing and what it waits for
- [v1.214.1](changelog/v1.214.1.md) · 2026-10-20 · The fix session's own push no longer counts as someone else's
- [v1.214.0](changelog/v1.214.0.md) · 2026-10-20 · The review's "How this review works" names its sources
- [v1.213.0](changelog/v1.213.0.md) · 2026-10-20 · Start finds the repo a ticket's description names
- [v1.212.5](changelog/v1.212.5.md) · 2026-10-20 · Ticket state machine, step 2: the table decides the session's step words, and every click carries the page's version
- [v1.212.4](changelog/v1.212.4.md) · 2026-10-20 · A handed rebase is allowed with the PR's branch at its end
- [v1.212.3](changelog/v1.212.3.md) · 2026-10-20 · A session started after a hand gets the hand's commands
- [v1.212.2](changelog/v1.212.2.md) · 2026-10-20 · A retarget no longer writes a guard base or tells a worktree it moved
- [v1.212.1](changelog/v1.212.1.md) · 2026-10-20 · Solve's handed rebase of a stacked PR starts from the merged PR's old head
- [v1.212.0](changelog/v1.212.0.md) · 2026-10-20 · A ticket's states are drawn in the docs, and PR Watch logs the moves it would refuse
- [v1.211.3](changelog/v1.211.3.md) · 2026-10-20 · Merge counts an approval whose commit GitHub leaves empty
- [v1.211.2](changelog/v1.211.2.md) · 2026-10-20 · Replies are asked for after any push of the session
- [v1.211.1](changelog/v1.211.1.md) · 2026-10-20 · A rebase handed to the fix session no longer blocks its push
- [v1.211.0](changelog/v1.211.0.md) · 2026-10-20 · A My PRs card shows its working fix session, and no longer says "ready to push" over open comments
- [v1.210.1](changelog/v1.210.1.md) · 2026-10-20 · A fix session's worktree on the newest commit is no longer warned
- [v1.210.0](changelog/v1.210.0.md) · 2026-10-20 · Every check reads your PRs' comments and tries failed steps again; no timer of its own
- [v1.209.8](changelog/v1.209.8.md) · 2026-10-20 · Fixed Resume on a story whose session ended
- [v1.209.7](changelog/v1.209.7.md) · 2026-10-20 · Ask again waits for a review with no commit and for unread comments
- [v1.209.6](changelog/v1.209.6.md) · 2026-10-20 · Solve hands the exact rebase command
- [v1.209.5](changelog/v1.209.5.md) · 2026-10-20 · An open item on a My PRs card shows its text once
- [v1.209.4](changelog/v1.209.4.md) · 2026-10-20 · localreview.py read reads the session's worktree after a later "read again"
- [v1.209.3](changelog/v1.209.3.md) · 2026-10-20 · My tickets sessions come back after the Mac restarts
- [v1.209.2](changelog/v1.209.2.md) · 2026-10-20 · A fix of the PR description alone can be marked fixed locally
- [v1.209.1](changelog/v1.209.1.md) · 2026-10-20 · A session My tickets starts again is the ticket's session at once
- [v1.209.0](changelog/v1.209.0.md) · 2026-10-20 · A fix session that ended starts again when new work comes
- [v1.208.0](changelog/v1.208.0.md) · 2026-10-20 · A review reads a .NET package's files
- [v1.207.0](changelog/v1.207.0.md) · 2026-10-20 · Start on a ticket asks how far PR Watch goes
- [v1.206.0](changelog/v1.206.0.md) · 2026-10-20 · The test suite copies files as APFS clones
- [v1.205.1](changelog/v1.205.1.md) · 2026-10-20 · My PRs opens again when a PR has a handed change and no session
- [v1.205.0](changelog/v1.205.0.md) · 2026-10-19 · Settings has a Usage tab: your plan's numbers and PR Watch's share by kind
- [v1.204.0](changelog/v1.204.0.md) · 2026-10-19 · The review's lock shows its questions, its broad search and its limits
- [v1.203.2](changelog/v1.203.2.md) · 2026-10-19 · A handed change already on the PR says "done, on the PR"
- [v1.203.1](changelog/v1.203.1.md) · 2026-10-19 · A message that timed out twice goes again
- [v1.203.0](changelog/v1.203.0.md) · 2026-10-19 · Settings › Tickets › Jira moves: each point of a ticket's work moves it in Jira, by itself or asked
- [v1.202.0](changelog/v1.202.0.md) · 2026-10-19 · Each PR Watch session knows the sessions it reaches
- [v1.201.0](changelog/v1.201.0.md) · 2026-10-19 · Shipped code, skills and docs name no repo language, build tool or team; a test keeps it so
- [v1.200.0](changelog/v1.200.0.md) · 2026-10-19 · A My PRs card says Ready only when nothing is left
- [v1.199.2](changelog/v1.199.2.md) · 2026-10-19 · A release takes its README pictures again when Chrome stops answering
- [v1.199.1](changelog/v1.199.1.md) · 2026-10-19 · Handed changes done with no new code no longer hold Auto-push
- [v1.199.0](changelog/v1.199.0.md) · 2026-10-19 · A session reads its PR's open list word for word
- [v1.198.0](changelog/v1.198.0.md) · 2026-10-19 · Each PR Watch session shows live on its card what it does and what it waits for; A handed change is no longer put to the review to answer
- [v1.197.1](changelog/v1.197.1.md) · 2026-10-19 · A failed Dependabot job no longer turns a repo's main red
- [v1.197.0](changelog/v1.197.0.md) · 2026-10-19 · A reference repo change after the private review makes the PR not ready, and a short pass checks it
- [v1.196.5](changelog/v1.196.5.md) · 2026-10-19 · Open terminal after a refused findings sentence
- [v1.196.4](changelog/v1.196.4.md) · 2026-10-19 · An idle session on an older Claude Code restarts on the installed one
- [v1.196.3](changelog/v1.196.3.md) · 2026-10-19 · A refused answer names the PR's handed changes
- [v1.196.2](changelog/v1.196.2.md) · 2026-10-19 · A message that timed out goes again by itself
- [v1.196.1](changelog/v1.196.1.md) · 2026-10-19 · Fixed old moves staying open on a PR's card
- [v1.196.0](changelog/v1.196.0.md) · 2026-10-19 · A session reads a pinned library's own files from any package cache
- [v1.195.0](changelog/v1.195.0.md) · 2026-10-19 · A handed rebase and a release's new command reach sessions already running
- [v1.194.0](changelog/v1.194.0.md) · 2026-10-19 · A fix session's worktree follows a push by anyone
- [v1.193.3](changelog/v1.193.3.md) · 2026-10-19 · A review whose Claude Code froze starts again
- [v1.193.2](changelog/v1.193.2.md) · 2026-10-19 · My PRs' tab badge counts the PRs that need you
- [v1.193.1](changelog/v1.193.1.md) · 2026-10-19 · A review that is still working is not shown as waiting for your answer
- [v1.193.0](changelog/v1.193.0.md) · 2026-10-19 · A ticket edit or a new Jira comment after the private review makes the PR not ready and starts a recheck by itself
- [v1.192.11](changelog/v1.192.11.md) · 2026-10-19 · Fixed two failing tests of the ticket session's skill
- [v1.192.10](changelog/v1.192.10.md) · 2026-10-19 · Fixed a failing test of a click on a ticket's row
- [v1.192.9](changelog/v1.192.9.md) · 2026-10-19 · Fixed a failing test of the private review's jar line
- [v1.192.8](changelog/v1.192.8.md) · 2026-10-19 · Fixed a failing test of the architecture counts
- [v1.192.7](changelog/v1.192.7.md) · 2026-10-19 · Fixed a failing test: the release named a dev tools folder
- [v1.192.6](changelog/v1.192.6.md) · 2026-10-19 · Fixed a failing test of the memory notes' word check
- [v1.192.5](changelog/v1.192.5.md) · 2026-10-19 · Fixed a failing test of the conflict pass's tool list
- [v1.192.4](changelog/v1.192.4.md) · 2026-10-19 · Fixed a failing test of the Python cache in the ticket order
- [v1.192.3](changelog/v1.192.3.md) · 2026-10-19 · Fixed a failing test of a background review inside the app
- [v1.192.2](changelog/v1.192.2.md) · 2026-10-19 · Fixed a failing test of a feature's whole numbers
- [v1.192.1](changelog/v1.192.1.md) · 2026-10-19 · Fixed a failing type-check test of the reviews modules
- [v1.192.0](changelog/v1.192.0.md) · 2026-10-19 · A story's session hears only what is its own job
- [v1.191.1](changelog/v1.191.1.md) · 2026-10-19 · Fixed three failing tests in test_server
- [v1.191.0](changelog/v1.191.0.md) · 2026-10-19 · PR Watch sees a build of any tool, and its sessions wait for one safely
- [v1.190.0](changelog/v1.190.0.md) · 2026-10-19 · A session says what it waits for, and a hook makes it say so
- [v1.189.0](changelog/v1.189.0.md) · 2026-10-19 · A ticket's own session may mark a handed change done after an update
- [v1.188.1](changelog/v1.188.1.md) · 2026-10-19 · A finding told to a busy session is sent again
- [v1.188.0](changelog/v1.188.0.md) · 2026-10-19 · PR Watch's sessions set a wait mark when they ask someone outside GitHub
- [v1.187.1](changelog/v1.187.1.md) · 2026-10-19 · A failing-check pass leaves the queue when its checks go green
- [v1.187.0](changelog/v1.187.0.md) · 2026-10-19 · A story's session sees its PRs' state with every message
- [v1.186.1](changelog/v1.186.1.md) · 2026-10-19 · A change PR Watch hands for a PR waits for its fix session
- [v1.186.0](changelog/v1.186.0.md) · 2026-10-19 · A story's session shows its PRs' state at the bottom of its window
- [v1.185.2](changelog/v1.185.2.md) · 2026-10-19 · A My PRs card's "You" lists only what is yours
- [v1.185.1](changelog/v1.185.1.md) · 2026-10-19 · Sessions leave the code they touch a bit cleaner; The out-of-scope fold stays open; A fix session's worktree follows PR Watch's rebase of its PR
- [v1.185.0](changelog/v1.185.0.md) · 2026-10-19 · A card's criteria hide the out-of-scope ones
- [v1.184.0](changelog/v1.184.0.md) · 2026-10-19 · After its PR merges, PR Watch's session finishes the delivery in Jira
- [v1.183.0](changelog/v1.183.0.md) · 2026-10-19 · A story's opened card lists the Jira comments you posted on it and its subtasks
- [v1.182.1](changelog/v1.182.1.md) · 2026-10-19 · The header's theme button shows the mode, and Settings is a cog; The README says what PR Watch does
- [v1.182.0](changelog/v1.182.0.md) · 2026-10-19 · Settings has an Automation tab: every step PR Watch takes by itself, in the order it happens, each with its switch
- [v1.181.0](changelog/v1.181.0.md) · 2026-10-19 · Settings' model lists show what /model shows: Default, Opus, Fable, Sonnet, Haiku, each with its version and its line
- [v1.180.0](changelog/v1.180.0.md) · 2026-10-17 · Settings has a GitHub tab; Save and Undo last save keep Settings open
- [v1.179.1](changelog/v1.179.1.md) · 2026-10-17 · PR Watch's session on a ticket opens its PR ready for review
- [v1.179.0](changelog/v1.179.0.md) · 2026-10-17 · A Not reviewed card has Review now; a press runs Comments only
- [v1.178.0](changelog/v1.178.0.md) · 2026-10-17 · With the flow on, a session that stopped is started again once, and a conflict with main is solved by itself
- [v1.177.4](changelog/v1.177.4.md) · 2026-10-17 · Docker in PR Watch's sessions asks nothing
- [v1.177.3](changelog/v1.177.3.md) · 2026-10-17 · A group in Settings is removed with a red Remove, not an ×
- [v1.177.2](changelog/v1.177.2.md) · 2026-10-17 · A PR's number, "#97 ↗", sits in its own column right after the title, on every PR row and card. A ticket's key link has the same blue ↗
- [v1.177.1](changelog/v1.177.1.md) · 2026-10-17 · Settings: Reference repos move to "Repos & rules"; "Jira & references" becomes "Jira"
- [v1.177.0](changelog/v1.177.0.md) · 2026-10-17 · A PR's one-line row starts with its number, "#97 ↗", in a column of its own; the repo's name follows the title, whole; A conflict's row on a My PRs card has Solve: your session on the PR's ticket, or PR Watch's own, rebases and fixes it
- [v1.176.0](changelog/v1.176.0.md) · 2026-10-17 · A failing check's row on a My PRs card has Re-run: it runs the check's failed jobs again on GitHub.; On My tickets, the key "API-8032 ↗" is the Jira link; a click anywhere else on a story's row shows or folds its subtasks.
- [v1.175.2](changelog/v1.175.2.md) · 2026-10-17 · Fixed Review now presses going in line in the wrong order
- [v1.175.1](changelog/v1.175.1.md) · 2026-10-17 · Shut down with a review running answers again; A test of a held push names the folder as git does; Four tests of pausing a review pass again; A test of the carets reads the review fold's own caret; A test of the menu bar panel's Escape reads the page's new line; My PRs' opened card keeps "Open terminal" after its sentence; A test of Auto-fix's limit of three sessions passes again; A My tickets test no longer depends on the tests run before it; Two failing tests fixed: the Tickets settings page and a reply's diff; A test of the conflict pass checks git's reads, not "no git"; check.temp-folders fails on v1.172.7; updates.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.172.7; tickets.test_api.Contract.test_pyright_finds_no_fault_in_its_modules fails on v1.172.4; test_writingstd fails on v1.172.4: 3 tests; test_watcher.Tidy.test_the_watcher_sweeps_once_after_an_update fails on v1.172.4; test_ticketsession.TicketSession.test_the_hook_tells_only_the_tickets_session fails on v1.172.4; test_threadread.RecordsThePushItReads.test_a_push_of_work_read_before_it_moves_the_review_first_and_the_reading_is_of_the_text fails on v1.172.4; test_pages fails on v1.168.1: 10 tests; test_components.Components.test_an_approving_note_your_session_left_as_is_is_settled_with_its_why_and_keeps_post fails on v1.172.3; test_takeover.Takeover.test_pr_watchs_own_fixer_is_never_told_to_run_wait_or_unwait fails on v1.172.4; test_sessions fails on v1.172.4: 2 tests; test_sessionprotocol.Protocol.test_a_reply_names_the_session_that_ran_it_never_the_one_told fails on v1.172.4; test_server fails on v1.172.3: 3 tests; test_layers.Layers.test_the_code_keeps_the_layers fails on v1.172.3; test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in fails on v1.172.3; test_changed fails on v1.172.3: 2 tests; test_architecture fails on v1.167.7: 2 tests
- [v1.175.0](changelog/v1.175.0.md) · 2026-10-17 · A question on My tickets that names a draft shows the draft's text in a fold, with Copy; Your answer on My tickets reaches a live, idle ticket session: a send that times out is tried again, and never lost; A private review can search the ticket in tickets_dir: its folders include tickets_dir, not only its record folder; A running ticket session gets the guard's new rights after an update, without a restart; A running fix session gets the new pr-watch-ctl words after an update, without a restart
- [v1.174.13](changelog/v1.174.13.md) · 2026-10-17 · A reply that changes nothing posts itself after the push, and Merge waits for that teammate
- [v1.174.12](changelog/v1.174.12.md) · 2026-10-16 · A stack follows a push by PR Watch's own fix session
- [v1.174.11](changelog/v1.174.11.md) · 2026-10-16 · PR Watch's sessions search with grep and find in Bash
- [v1.174.10](changelog/v1.174.10.md) · 2026-10-16 · A change the ticket's session hands a fix session gets PR Watch's push word
- [v1.174.9](changelog/v1.174.9.md) · 2026-10-16 · Auto-fix starts its session however many repos you watch; An approval with optional comments: your session does the small ones; A wait holds the PR it names and the PRs stacked on it; `--story` holds the whole story; PR Watch's sessions settle what rules can answer and ask only what blocks
- [v1.174.8](changelog/v1.174.8.md) · 2026-10-16 · Merge sees an approval GitHub Enterprise leaves out of its latest reviews; A test class that only reads starts its dashboard once
- [v1.174.7](changelog/v1.174.7.md) · 2026-10-16 · Ready asks a reviewer, and a push asks again whoever it lost; A Jira comment about a subtask goes on its story; `pr-watch-ctl.sh switches` prints one PR's switches; A ticket's session takes back a question answered elsewhere; In the automatic flow each PR gets a fix session of its own, named by its ticket; the ticket's session only builds
- [v1.174.6](changelog/v1.174.6.md) · 2026-10-16 · PR Watch's session on a ticket picks its own base and never asks you; Build by itself builds every ready plan: no points cap; New PRs of yours start with Fix and Push on, so the flow does not stall after the draft PR; PR Watch's messages to its own sessions are never held for approval in their window; PR Watch's session on a ticket writes each criterion's test first and sees it fail before the change; Merge needs a person's approval of the PR's current commit; A drop under a minute shows nothing; PR Watch's Opus sessions that run alone keep going when a turn ends with work still owed; With Build by itself on, a ready plan has no Build it, and a long wait turns amber; My tickets reads Jira at every check, so a new ticket shows within a minute; A story's next subtask starts once the PR before it is open; PR Watch's sessions may write in their own Claude Code memory folder; A private review's report reaches its ticket's session by itself; A private review of a ticket's PR reads your rules for that ticket first; A clean private review asks your session for nothing; My tickets lists every subtask of a ticket of yours, whoever has it; PR Watch builds only those assigned to you, one at a time; A ticket's session ends once its PR merged; Before the push, a subtask that was never yours is not "reassigned"; A conflict pass may run its trial merge; A ticket's session posts its Jira comments and moves its own tickets; A background pass reads the ticket whole when a hook of yours has rtk shorten command output; PR Watch's guard knows a path set earlier in the same command; A story's row shows its subtasks' questions and steps, and the card answers Claude Code's question dialog
- [v1.174.5](changelog/v1.174.5.md) · 2026-10-16 · A hook of yours that rewrites Bash commands no longer stops a background pass from using git
- [v1.174.4](changelog/v1.174.4.md) · 2026-10-15 · Two tests that read the action log too early now wait for its line
- [v1.174.3](changelog/v1.174.3.md) · 2026-10-15 · Fixed a reply on an Enterprise PR failing with 404 in a background pass
- [v1.174.2](changelog/v1.174.2.md) · 2026-10-15 · One PR waiting has no Next, and the round's end says All seen while one waits
- [v1.174.1](changelog/v1.174.1.md) · 2026-10-15 · Your own skills load at a session's start and win over PR Watch's
- [v1.174.0](changelog/v1.174.0.md) · 2026-10-15 · Settings › Model per review: Planning a ticket and Building a ticket
- [v1.173.3](changelog/v1.173.3.md) · 2026-10-15 · Fixed Claude Code's own line in PRs and commits of PR Watch's sessions
- [v1.173.2](changelog/v1.173.2.md) · 2026-10-15 · Fixed the conflict pass being refused a git read
- [v1.173.1](changelog/v1.173.1.md) · 2026-10-15 · Two automatic updates no longer run at once
- [v1.173.0](changelog/v1.173.0.md) · 2026-10-15 · A ticket moves to In Progress when PR Watch's session starts on it
- [v1.172.13](changelog/v1.172.13.md) · 2026-10-15 · A ticket session does what your answer on My tickets asks, a GitHub or Jira comment included
- [v1.172.12](changelog/v1.172.12.md) · 2026-10-15 · Move-out: the review queue and the starts
- [v1.172.11](changelog/v1.172.11.md) · 2026-10-15 · A story's session may push the branch of a subtask of that story
- [v1.172.10](changelog/v1.172.10.md) · 2026-10-15 · Move-out: the sessions' files
- [v1.172.9](changelog/v1.172.9.md) · 2026-10-15 · Move-out: Save and Claude Code's defaults
- [v1.172.8](changelog/v1.172.8.md) · 2026-10-15 · Move-out: tmux and Claude Code in core
- [v1.172.7](changelog/v1.172.7.md) · 2026-10-15 · Fixed three failing tests of the finished review lock
- [v1.172.6](changelog/v1.172.6.md) · 2026-10-15 · Fixed the type check of the reviews feature
- [v1.172.5](changelog/v1.172.5.md) · 2026-10-15 · Fixed a failing test of My tickets on a phone
- [v1.172.4](changelog/v1.172.4.md) · 2026-10-14 · Move-out: the reference repos
- [v1.172.3](changelog/v1.172.3.md) · 2026-10-14 · Open on your phone moves into a plugin
- [v1.172.2](changelog/v1.172.2.md) · 2026-10-14 · The conflict pass moves into the rebase plugin
- [v1.172.1](changelog/v1.172.1.md) · 2026-10-14 · The short passes' frame moves into a plugin
- [v1.172.0](changelog/v1.172.0.md) · 2026-10-14 · When you name another repo, PR Watch's session on a ticket moves there
- [v1.171.2](changelog/v1.171.2.md) · 2026-10-14 · Main's own CI moves into the main-red feature
- [v1.171.1](changelog/v1.171.1.md) · 2026-10-14 · Your answer on a ticket's card leaves the box at once
- [v1.171.0](changelog/v1.171.0.md) · 2026-10-14 · Six more adapters move into core
- [v1.170.7](changelog/v1.170.7.md) · 2026-10-13 · PR Watch's guard refuses launchctl load and bootstrap
- [v1.170.6](changelog/v1.170.6.md) · 2026-10-13 · PR Watch's guard sees the files launchd writes for launchctl
- [v1.170.5](changelog/v1.170.5.md) · 2026-10-13 · What's new moved into the updates feature
- [v1.170.4](changelog/v1.170.4.md) · 2026-10-13 · A PR GitHub blocks says why on its card, also when its checks look green
- [v1.170.3](changelog/v1.170.3.md) · 2026-10-13 · An approving review's note that your session left unchanged no longer holds Merge
- [v1.170.2](changelog/v1.170.2.md) · 2026-10-13 · The error commands and a page's start error move into the errors plugin
- [v1.170.1](changelog/v1.170.1.md) · 2026-10-13 · Ready by itself waits for a PR into main whose checks passed
- [v1.170.0](changelog/v1.170.0.md) · 2026-10-13 · PR Watch's session on a ticket runs in Claude Code's auto mode
- [v1.169.3](changelog/v1.169.3.md) · 2026-10-13 · A map of where each file goes
- [v1.169.2](changelog/v1.169.2.md) · 2026-10-13 · Start picks the repo a ticket names in its title, its component or a file
- [v1.169.1](changelog/v1.169.1.md) · 2026-10-13 · A running row's blue dot shows its full round glow
- [v1.169.0](changelog/v1.169.0.md) · 2026-10-13 · Your PR's session hears each rebase and skip by PR Watch
- [v1.168.6](changelog/v1.168.6.md) · 2026-10-13 · PR Watch's guard reads the command that launchctl runs
- [v1.168.5](changelog/v1.168.5.md) · 2026-10-13 · Messages to PR Watch's own fixer no longer offer `wait` and `unwait`
- [v1.168.4](changelog/v1.168.4.md) · 2026-10-13 · A review of someone else's PR never asks about its description
- [v1.168.3](changelog/v1.168.3.md) · 2026-10-13 · Your reply in a PR's conversation answers only the comment it names
- [v1.168.2](changelog/v1.168.2.md) · 2026-10-13 · A claim takes the story's PRs in its own repo only
- [v1.168.1](changelog/v1.168.1.md) · 2026-10-13 · PR Watch's own fixer runs only the pr-watch-ctl.sh words pr-fix needs
- [v1.168.0](changelog/v1.168.0.md) · 2026-10-13 · A review with findings that stand says it dropped your approval, and offers Approve again
- [v1.167.9](changelog/v1.167.9.md) · 2026-10-13 · A switch's "?" help no longer shows by itself after the app restarts
- [v1.167.8](changelog/v1.167.8.md) · 2026-10-13 · A review that meets your Claude plan's limit ends and waits for the reset
- [v1.167.7](changelog/v1.167.7.md) · 2026-10-13 · The pictures in tests/looks/ show no real names
- [v1.167.6](changelog/v1.167.6.md) · 2026-10-13 · My tickets colours each status by its kind and each priority by Jira's arrow
- [v1.167.5](changelog/v1.167.5.md) · 2026-10-13 · A criterion named by a word on a My PRs card keeps its word whole
- [v1.167.4](changelog/v1.167.4.md) · 2026-10-13 · A new install runs every session on Claude Code's own model and effort
- [v1.167.3](changelog/v1.167.3.md) · 2026-10-13 · A teammate's comment made before an update now shows on your PR's card
- [v1.167.2](changelog/v1.167.2.md) · 2026-10-13 · My PRs' closed row says whose move it is
- [v1.167.1](changelog/v1.167.1.md) · 2026-10-13 · Settings says the effort Claude Code really runs at
- [v1.167.0](changelog/v1.167.0.md) · 2026-10-13 · The tour shows who has each item on your PR's card
- [v1.166.1](changelog/v1.166.1.md) · 2026-10-13 · My PRs' rows show a short title for each finding
- [v1.166.0](changelog/v1.166.0.md) · 2026-10-12 · My PRs' opened rows show the item in full, its replies and its fix
- [v1.165.7](changelog/v1.165.7.md) · 2026-10-12 · Ocean Breeze shows a white focus ring on every control in its blue header
- [v1.165.6](changelog/v1.165.6.md) · 2026-10-12 · My PRs' opened card lists the open items by who has them
- [v1.165.5](changelog/v1.165.5.md) · 2026-10-12 · Fixed a failing test of a finding sent to your session
- [v1.165.4](changelog/v1.165.4.md) · 2026-10-12 · Fixed a failing test of Undo last save
- [v1.165.3](changelog/v1.165.3.md) · 2026-10-12 · Fixed a failing test of Go first on My PRs
- [v1.165.2](changelog/v1.165.2.md) · 2026-10-12 · A header on two rows stays so while a check runs
- [v1.165.1](changelog/v1.165.1.md) · 2026-10-12 · Fixed a long author name in a rule on a narrow window
- [v1.165.0](changelog/v1.165.0.md) · 2026-10-12 · My PRs' opened card says whose move it is and where the PR stands
- [v1.164.7](changelog/v1.164.7.md) · 2026-10-12 · Fixed a failing test of the session name's menu
- [v1.164.6](changelog/v1.164.6.md) · 2026-10-12 · Fixed a failing test of the Activity tab's colours
- [v1.164.5](changelog/v1.164.5.md) · 2026-10-12 · Fixed a failing test of Review now on My PRs
- [v1.164.4](changelog/v1.164.4.md) · 2026-10-12 · Fixed the time fields' lists in Settings
- [v1.164.3](changelog/v1.164.3.md) · 2026-10-12 · Fixed a failing test of the panel's questions
- [v1.164.2](changelog/v1.164.2.md) · 2026-10-12 · The time fields and the setup page open PR Watch's own list
- [v1.164.1](changelog/v1.164.1.md) · 2026-10-12 · Fixed a failing test of a card's age in weeks
- [v1.164.0](changelog/v1.164.0.md) · 2026-10-12 · Fixed two failing tests of the page's switches
- [v1.163.2](changelog/v1.163.2.md) · 2026-10-12 · Fixed a failing test of the Logs sheet on a hidden page
- [v1.163.1](changelog/v1.163.1.md) · 2026-10-12 · Fixed a failing test of a page that opens hidden
- [v1.163.0](changelog/v1.163.0.md) · 2026-10-12 · Fixed a failing test of a hidden page that runs nothing
- [v1.162.0](changelog/v1.162.0.md) · 2026-10-12 · One caret for every fold, and a click anywhere on a PR's row opens or folds its card
- [v1.161.8](changelog/v1.161.8.md) · 2026-10-12 · Fixed a failing test of what a switch turned off takes off the review queue
- [v1.161.7](changelog/v1.161.7.md) · 2026-10-12 · Fixed a failing test of the code's layers
- [v1.161.6](changelog/v1.161.6.md) · 2026-10-12 · Fixed a failing test of which config the app's copy reads
- [v1.161.5](changelog/v1.161.5.md) · 2026-10-12 · A ticket's card shows its coloured words darker in the light themes
- [v1.161.4](changelog/v1.161.4.md) · 2026-10-12 · Fixed a failing test of which tests run for a changed file
- [v1.161.3](changelog/v1.161.3.md) · 2026-10-12 · Fixed a failing test of health's list of functions
- [v1.161.2](changelog/v1.161.2.md) · 2026-10-12 · A Claude session in a watched repo starts in a few seconds
- [v1.161.1](changelog/v1.161.1.md) · 2026-10-12 · A teammate's comment in your PR's conversation shows under From reviewers
- [v1.161.0](changelog/v1.161.0.md) · 2026-10-12 · With no dev session, PR Watch's own session fixes and pushes, part 4: it waits for your work, tells you to pull, and ends
- [v1.160.7](changelog/v1.160.7.md) · 2026-10-12 · A stopped review no longer drops your earlier approval
- [v1.160.6](changelog/v1.160.6.md) · 2026-10-12 · The README fits on one screen; its table of tasks is a How do I… page
- [v1.160.5](changelog/v1.160.5.md) · 2026-10-12 · A teammate's comment your session fixed says where the fix is
- [v1.160.4](changelog/v1.160.4.md) · 2026-10-12 · With no dev session, PR Watch's own session fixes and pushes, part 3: it runs only a list of commands fixed at its start
- [v1.160.3](changelog/v1.160.3.md) · 2026-10-12 · A review keeps the approval you gave before it
- [v1.160.2](changelog/v1.160.2.md) · 2026-10-12 · The review reads only the fix your session's reply names
- [v1.160.1](changelog/v1.160.1.md) · 2026-10-12 · Reviews leave comments only by default
- [v1.160.0](changelog/v1.160.0.md) · 2026-10-12 · A click on a green or blue main dot opens its checks
- [v1.159.1](changelog/v1.159.1.md) · 2026-10-12 · A check GitHub does not require gets no failing-check pass
- [v1.159.0](changelog/v1.159.0.md) · 2026-10-12 · A running review's step line has a light sweeping across it
- [v1.158.0](changelog/v1.158.0.md) · 2026-10-12 · Your session can say its word on a failing check
- [v1.157.0](changelog/v1.157.0.md) · 2026-10-12 · A story can wait for someone: its PRs turn amber and Merge holds them
- [v1.156.3](changelog/v1.156.3.md) · 2026-10-12 · A recheck after a rewritten push measures the change and shows its diff
- [v1.156.2](changelog/v1.156.2.md) · 2026-10-12 · A failing-check pass lists a scan report's findings without python3
- [v1.156.1](changelog/v1.156.1.md) · 2026-10-12 · A review's history search no longer breaks when git tidies PR Watch's clone
- [v1.156.0](changelog/v1.156.0.md) · 2026-10-12 · My tickets groups subtasks under their story, and Start takes the story
- [v1.155.3](changelog/v1.155.3.md) · 2026-10-12 · A DMG that will not open is never released, and the app no longer blames the disk for one
- [v1.155.2](changelog/v1.155.2.md) · 2026-10-12 · An update covers the page only right before its swap
- [v1.155.1](changelog/v1.155.1.md) · 2026-10-12 · PR Watch's first message to your session says why the PR is yours
- [v1.155.0](changelog/v1.155.0.md) · 2026-10-12 · My tickets groups your tickets by where the work is
- [v1.154.4](changelog/v1.154.4.md) · 2026-10-12 · A review that cannot start names the real cause in its Fix
- [v1.154.3](changelog/v1.154.3.md) · 2026-10-12 · "Background reviews not starting" opens Errors when Setup cannot fix the cause
- [v1.154.2](changelog/v1.154.2.md) · 2026-10-12 · The lock on GitHub opens with one line of words and a row of six steps
- [v1.154.1](changelog/v1.154.1.md) · 2026-10-12 · A review that cannot start holds back only its own PR
- [v1.154.0](changelog/v1.154.0.md) · 2026-10-12 · A dot shows main's CI before each repo, and the pulse page is gone
- [v1.153.1](changelog/v1.153.1.md) · 2026-10-12 · The review reads a fix your session sent as a diff
- [v1.153.0](changelog/v1.153.0.md) · 2026-10-12 · The card names the ticket's criteria as the ticket does, and says when it has none
- [v1.152.2](changelog/v1.152.2.md) · 2026-10-12 · A review or a message from your session starts even when its text is long
- [v1.152.1](changelog/v1.152.1.md) · 2026-10-12 · Session lists show only live sessions, and two of one name show their folder
- [v1.152.0](changelog/v1.152.0.md) · 2026-10-12 · The Everyone rule keeps to one line in a narrow Settings window
- [v1.151.4](changelog/v1.151.4.md) · 2026-10-12 · A skill in Your instructions only adds checks
- [v1.151.3](changelog/v1.151.3.md) · 2026-10-12 · In Manual the status reads like every mode's: the last check's result and its age
- [v1.151.2](changelog/v1.151.2.md) · 2026-10-10 · A stuck finding points at the Session line instead of its own menu
- [v1.151.1](changelog/v1.151.1.md) · 2026-10-10 · A session's name on a My PRs card is its own menu
- [v1.151.0](changelog/v1.151.0.md) · 2026-10-10 · Start in my session: your own Claude session on a ticket, from its row
- [v1.150.0](changelog/v1.150.0.md) · 2026-10-10 · Your instructions, part 1: your own rules on top of PR Watch's skill
- [v1.149.0](changelog/v1.149.0.md) · 2026-10-10 · Plan, Build and Ready, part 2: My tickets' flow has its switches, and Settings has Tickets
- [v1.148.0](changelog/v1.148.0.md) · 2026-10-10 · Plan, Build and Ready, part 1: My tickets' flow runs by itself from config.json
- [v1.147.0](changelog/v1.147.0.md) · 2026-10-10 · A ticket PR Watch builds has a card: answer its question there, follow its steps, or stop it
- [v1.146.5](changelog/v1.146.5.md) · 2026-10-10 · Rebase, updates, settings and reviews move into plugins of their own
- [v1.146.4](changelog/v1.146.4.md) · 2026-10-10 · A story's dev session gets a checkout of every PR it is told about
- [v1.146.3](changelog/v1.146.3.md) · 2026-10-10 · An answer on a merged PR is refused and names the open findings
- [v1.146.2](changelog/v1.146.2.md) · 2026-10-10 · PR Watch's own sessions may always run its own command, and one held by a prompt says so on its card
- [v1.146.1](changelog/v1.146.1.md) · 2026-10-10 · An opened card at the end of My PRs keeps space under it
- [v1.146.0](changelog/v1.146.0.md) · 2026-10-10 · Start on a ticket, part 5: a story's subtasks in order, and a stop before the push
- [v1.145.2](changelog/v1.145.2.md) · 2026-10-09 · The tests of the cards' read pass again
- [v1.145.1](changelog/v1.145.1.md) · 2026-10-09 · The page's size guard passes again
- [v1.145.0](changelog/v1.145.0.md) · 2026-10-09 · Start on a ticket: PR Watch plans it and builds it after your Build it
- [v1.144.1](changelog/v1.144.1.md) · 2026-10-09 · The gh call guard passes again
- [v1.144.0](changelog/v1.144.0.md) · 2026-10-09 · My tickets says who is on each ticket, and you can claim one
- [v1.143.0](changelog/v1.143.0.md) · 2026-10-09 · Start on a ticket, part 2: a guard holds PR Watch's own sessions to their limits
- [v1.142.6](changelog/v1.142.6.md) · 2026-10-09 · Fixed a failing test of the app's plugged-in features
- [v1.142.5](changelog/v1.142.5.md) · 2026-10-09 · The README fits its 130 lines again
- [v1.142.4](changelog/v1.142.4.md) · 2026-10-09 · The tour's help page links back to the README again
- [v1.142.3](changelog/v1.142.3.md) · 2026-10-09 · The × on a merged PR's line is easy to read again
- [v1.142.2](changelog/v1.142.2.md) · 2026-10-09 · Fixed a failing test of the Push step in My PRs' flow
- [v1.142.1](changelog/v1.142.1.md) · 2026-10-09 · Fixed the opened card's test, which could not run
- [v1.142.0](changelog/v1.142.0.md) · 2026-10-09 · Start on a ticket, part 1: the pr-implement skill and the commands it reports with
- [v1.141.1](changelog/v1.141.1.md) · 2026-10-09 · A skill's helper file no longer writes into the app
- [v1.141.0](changelog/v1.141.0.md) · 2026-10-09 · My tickets: your Jira tickets, one line each
- [v1.140.0](changelog/v1.140.0.md) · 2026-10-09 · PR Watch's own session takes a PR when your session is silent or gone
- [v1.139.0](changelog/v1.139.0.md) · 2026-10-09 · The session Auto-fix starts follows PR Watch's own fix skill
- [v1.138.3](changelog/v1.138.3.md) · 2026-10-09 · The page's size guard passes again
- [v1.138.2](changelog/v1.138.2.md) · 2026-10-09 · The Sessions sheet says again what each live session is doing
- [v1.138.1](changelog/v1.138.1.md) · 2026-10-09 · The pulse page keeps to one component per file
- [v1.138.0](changelog/v1.138.0.md) · 2026-10-09 · The writing rules name the standards they come from
- [v1.137.9](changelog/v1.137.9.md) · 2026-10-09 · The panel's doc links to "Quit the app" again
- [v1.137.8](changelog/v1.137.8.md) · 2026-10-09 · Fixed a failing test of the page's frame
- [v1.137.7](changelog/v1.137.7.md) · 2026-10-09 · The tour's Reviewing now example shows its stage bar
- [v1.137.6](changelog/v1.137.6.md) · 2026-10-09 · Fixed a failing test of a reviewing card's steps
- [v1.137.5](changelog/v1.137.5.md) · 2026-10-09 · Fixed a failing test of folded bands after a reload
- [v1.137.4](changelog/v1.137.4.md) · 2026-10-09 · Fixed a failing test of a red check's pass on your own PR
- [v1.137.3](changelog/v1.137.3.md) · 2026-10-09 · My PRs' flow stays one row down to 300 px
- [v1.137.2](changelog/v1.137.2.md) · 2026-10-09 · Fixed a failing test of which tests a changed file runs
- [v1.137.1](changelog/v1.137.1.md) · 2026-10-09 · Three Tell another session tests pass again
- [v1.137.0](changelog/v1.137.0.md) · 2026-10-09 · A folded row lights up a little under the mouse
- [v1.136.4](changelog/v1.136.4.md) · 2026-10-09 · The rule grid's tooltip is never cut by its pane
- [v1.136.3](changelog/v1.136.3.md) · 2026-10-09 · The code's size guard passes again
- [v1.136.2](changelog/v1.136.2.md) · 2026-10-09 · Your session pushes the settled fixes without asking you, when Auto-push is on
- [v1.136.1](changelog/v1.136.1.md) · 2026-10-09 · Every list on the page opens PR Watch's own list, as wide as its widest choice
- [v1.136.0](changelog/v1.136.0.md) · 2026-10-09 · An ack names the comment it was told, not findings already fixed
- [v1.135.1](changelog/v1.135.1.md) · 2026-10-09 · The header's tests know today's parts
- [v1.135.0](changelog/v1.135.0.md) · 2026-10-09 · A finished review is one line on its card; What it did opens its steps in a panel
- [v1.134.2](changelog/v1.134.2.md) · 2026-10-09 · My PRs' flow sits in one row
- [v1.134.1](changelog/v1.134.1.md) · 2026-10-09 · A full review can no longer open a page in your browser
- [v1.134.0](changelog/v1.134.0.md) · 2026-10-09 · My PRs' opened card in named parts, on its own surface, with a › on each row
- [v1.133.2](changelog/v1.133.2.md) · 2026-10-09 · Pulse has a way back to the dashboard
- [v1.133.1](changelog/v1.133.1.md) · 2026-10-09 · A conflict pass no longer reads back its own comment
- [v1.133.0](changelog/v1.133.0.md) · 2026-10-09 · The Everyone rule's note stays inside its row
- [v1.132.13](changelog/v1.132.13.md) · 2026-10-09 · A rule's words open our own list, as wide as its widest choice
- [v1.132.12](changelog/v1.132.12.md) · 2026-10-09 · The header stays one row while a check runs
- [v1.132.11](changelog/v1.132.11.md) · 2026-10-09 · A new finding with an old id shows only its own replies
- [v1.132.10](changelog/v1.132.10.md) · 2026-10-09 · Merged today is the last part of My PRs, with no box of its own
- [v1.132.9](changelog/v1.132.9.md) · 2026-10-09 · A private pass can no longer open a page in your browser
- [v1.132.8](changelog/v1.132.8.md) · 2026-10-09 · What's new wraps a long name inside the dialog
- [v1.132.7](changelog/v1.132.7.md) · 2026-10-09 · A PR row shows no steps; its review's result joins the review line
- [v1.132.6](changelog/v1.132.6.md) · 2026-10-09 · A new finding no longer takes the id of a fixed one
- [v1.132.5](changelog/v1.132.5.md) · 2026-10-09 · A rule's author list shows each name whole
- [v1.132.4](changelog/v1.132.4.md) · 2026-10-09 · My PRs becomes a plugin, part 1: the red line, the ticket's criteria, the text pass and Auto-fix
- [v1.132.3](changelog/v1.132.3.md) · 2026-10-09 · Settings' Groups show each group's whole name
- [v1.132.2](changelog/v1.132.2.md) · 2026-10-09 · The review reads your fix when your clone has another branch checked out; Health is a plugin: its checks and the list of Claude Code sessions in one folder; The conflict comment ends with its suggestions
- [v1.132.1](changelog/v1.132.1.md) · 2026-10-09 · A PR found when you add a repo says its review starts at its next push
- [v1.132.0](changelog/v1.132.0.md) · 2026-10-09 · The menu-bar panel has its own short tour
- [v1.131.4](changelog/v1.131.4.md) · 2026-10-09 · post-replies can post a reply twice: it trusts the last read, not GitHub, for a reply of yours already there
- [v1.131.3](changelog/v1.131.3.md) · 2026-10-09 · The tour's Settings chapter has a stop for every setting
- [v1.131.2](changelog/v1.131.2.md) · 2026-10-09 · A step a private pass is told not to use, such as git grep, is filed in Errors as a gap in its list
- [v1.131.1](changelog/v1.131.1.md) · 2026-10-09 · A skill clash right after an update runs the new skilltalk against the old messenger, and fails after the message went
- [v1.131.0](changelog/v1.131.0.md) · 2026-10-09 · A My PRs card says which check still runs and since when
- [v1.130.0](changelog/v1.130.0.md) · 2026-10-09 · The tour's Panels and menus chapter opens each one, walks it and closes it
- [v1.129.1](changelog/v1.129.1.md) · 2026-10-09 · A background review can read the OpenAPI spec pages to quote a rule
- [v1.129.0](changelog/v1.129.0.md) · 2026-10-09 · The tour's My PRs chapter walks a PR of yours from top to bottom
- [v1.128.0](changelog/v1.128.0.md) · 2026-10-09 · The components page test passes again
- [v1.127.0](changelog/v1.127.0.md) · 2026-10-09 · The tour's Main page chapter goes over the whole page in reading order
- [v1.126.0](changelog/v1.126.0.md) · 2026-10-09 · The tour runs in chapters, with one short line per card
- [v1.125.1](changelog/v1.125.1.md) · 2026-10-09 · The card no longer shows a past closing time while the review owes your session an answer
- [v1.125.0](changelog/v1.125.0.md) · 2026-10-09 · A live pulse page for a second screen
- [v1.124.1](changelog/v1.124.1.md) · 2026-10-09 · Old replies no longer wait on a review's new findings with the same id
- [v1.124.0](changelog/v1.124.0.md) · 2026-10-09 · A review can read a file inside a dependency jar
- [v1.123.0](changelog/v1.123.0.md) · 2026-10-09 · Long bands fold to one line per PR by themselves
- [v1.122.29](changelog/v1.122.29.md) · 2026-10-09 · A reopened review window saves the push it was told to read
- [v1.122.28](changelog/v1.122.28.md) · 2026-10-09 · The review answers about a teammate's comment your session fixed
- [v1.122.27](changelog/v1.122.27.md) · 2026-10-09 · A private review may list a repo's CI runs
- [v1.122.26](changelog/v1.122.26.md) · 2026-10-09 · The check for personal or company words passes again
- [v1.122.25](changelog/v1.122.25.md) · 2026-10-09 · Fixed a failing test of the log while GitHub can't be reached
- [v1.122.24](changelog/v1.122.24.md) · 2026-10-09 · The Logs, Errors, Sessions and What's new sheets, the tour and the menus look like the page
- [v1.122.23](changelog/v1.122.23.md) · 2026-10-09 · Fixed a failing test of which tests a change runs
- [v1.122.22](changelog/v1.122.22.md) · 2026-10-09 · Fixed a failing test of the menu-bar icon after the pause came back
- [v1.122.21](changelog/v1.122.21.md) · 2026-10-09 · The review can answer your session about a finding a newer pass recorded as fixed
- [v1.122.20](changelog/v1.122.20.md) · 2026-10-09 · A failing check's pass says "slower since" a commit when a timing test climbs, and shows every attempt of main's runs
- [v1.122.19](changelog/v1.122.19.md) · 2026-10-09 · My PRs say what each PR waits for, and Settings looks like the page
- [v1.122.18](changelog/v1.122.18.md) · 2026-10-09 · The stage ring's blue dot sits in the ring's centre in the app
- [v1.122.17](changelog/v1.122.17.md) · 2026-10-09 · The theme menu and Settings' Mode look as their accepted pictures
- [v1.122.16](changelog/v1.122.16.md) · 2026-10-09 · My PRs as rows, each finding on one line
- [v1.122.15](changelog/v1.122.15.md) · 2026-10-09 · A failing-checks pass reads a whole failed log from a file
- [v1.122.14](changelog/v1.122.14.md) · 2026-10-09 · When your lower PR merges, the PR above it moves onto main and its note says "merged"
- [v1.122.13](changelog/v1.122.13.md) · 2026-10-08 · PRs as rows, a bigger Reviewing now and the header on one row
- [v1.122.12](changelog/v1.122.12.md) · 2026-10-08 · The interval menu fits a narrow phone again
- [v1.122.11](changelog/v1.122.11.md) · 2026-10-08 · Buttons show the arrow again, not the hand
- [v1.122.10](changelog/v1.122.10.md) · 2026-10-08 · The test of the app's plugged-in features knows Merge's settings
- [v1.122.9](changelog/v1.122.9.md) · 2026-10-08 · The panel's doc links to "Quit the app" again
- [v1.122.8](changelog/v1.122.8.md) · 2026-10-08 · The picker's menu is back in the components gallery
- [v1.122.7](changelog/v1.122.7.md) · 2026-10-08 · The Jira skill's new script leaves no cache folder in the app
- [v1.122.6](changelog/v1.122.6.md) · 2026-10-08 · The Logs page of the docs links back to the README again in its first lines
- [v1.122.5](changelog/v1.122.5.md) · 2026-10-08 · Fixed a failing test of a teammate's comment after your reply is posted
- [v1.122.4](changelog/v1.122.4.md) · 2026-10-08 · New fonts, smaller switches, plain tabs and flat cards
- [v1.122.3](changelog/v1.122.3.md) · 2026-10-08 · A failing-check pass may list a workflow's runs, see a run's summary and read git log in its folder
- [v1.122.2](changelog/v1.122.2.md) · 2026-10-08 · A failing-check pass may read its PR's branches and checks, and Errors names the pass
- [v1.122.1](changelog/v1.122.1.md) · 2026-10-08 · A pass's own folder starts at the PR's head
- [v1.122.0](changelog/v1.122.0.md) · 2026-10-08 · PR Watch reads main's own CI in each repo
- [v1.121.0](changelog/v1.121.0.md) · 2026-10-08 · PR Watch keeps a log of what moved
- [v1.120.6](changelog/v1.120.6.md) · 2026-10-08 · A PR's findings never go to a session named for another story
- [v1.120.5](changelog/v1.120.5.md) · 2026-10-08 · A private review may list its own record folder
- [v1.120.4](changelog/v1.120.4.md) · 2026-10-08 · A failing-check pass no longer reads the PR back to check its words
- [v1.120.3](changelog/v1.120.3.md) · 2026-10-08 · Your merged PRs use the same one-line list as others' on All
- [v1.120.2](changelog/v1.120.2.md) · 2026-10-08 · A finding you marked Not relevant stays settled when a review leaves it out
- [v1.120.1](changelog/v1.120.1.md) · 2026-10-08 · Self-start prints each earlier finding whole
- [v1.120.0](changelog/v1.120.0.md) · 2026-10-08 · Next takes you through the PRs that wait for you, one at a time
- [v1.119.1](changelog/v1.119.1.md) · 2026-10-08 · A red required check on your PR is yours to fix; Review comments say the way out again, only where the review approves by itself
- [v1.119.0](changelog/v1.119.0.md) · 2026-10-08 · Each rule answers one question, and the switches are the lowest rule of their kind
- [v1.118.1](changelog/v1.118.1.md) · 2026-10-08 · Stop telling holds: nothing more goes to that session; A Jira reply goes into the comment's thread; Review comments no longer end with "Wrong or disagree? Resolve this thread…"; PR Watch reaches your session after you rename it
- [v1.118.0](changelog/v1.118.0.md) · 2026-10-08 · A notification opens its PR's card in the app, not GitHub; A review's window waits until it answers your session; writing-std no longer names a skill that is gone
- [v1.117.2](changelog/v1.117.2.md) · 2026-10-08 · "What the review did" drops the rows that say only "ran a command"
- [v1.117.1](changelog/v1.117.1.md) · 2026-10-08 · The review's answer goes to the session that sent the reply
- [v1.117.0](changelog/v1.117.0.md) · 2026-10-08 · Sessions follow one protocol: a session claims its PR, every message gets an answer, every open item has an owner
- [v1.116.2](changelog/v1.116.2.md) · 2026-10-08 · "Tell another session…" is on every telling line and lists all your sessions
- [v1.116.1](changelog/v1.116.1.md) · 2026-10-08 · Fixed a failing test of the setup's Extras words
- [v1.116.0](changelog/v1.116.0.md) · 2026-10-08 · Rules in four groups, the switches as built-in rules, checked as you edit, with an effective settings grid
- [v1.115.0](changelog/v1.115.0.md) · 2026-10-08 · PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when they answer
- [v1.114.0](changelog/v1.114.0.md) · 2026-10-08 · An update stops warning about skill edits the release already has
- [v1.113.0](changelog/v1.113.0.md) · 2026-10-08 · A PR card's buttons in one bar on top; each finding's two on one row
- [v1.112.0](changelog/v1.112.0.md) · 2026-10-08 · Themes by family with Light · Dark · Auto, and a GitHub theme
- [v1.111.1](changelog/v1.111.1.md) · 2026-10-08 · writing-std holds only writing rules, and each skill that uses it keeps its own details
- [v1.111.0](changelog/v1.111.0.md) · 2026-10-08 · A PR of yours keeps one commit, and your session replies to and resolves review comments by your rules
- [v1.110.1](changelog/v1.110.1.md) · 2026-10-08 · The old `push-fixes` command is gone
- [v1.110.0](changelog/v1.110.0.md) · 2026-10-08 · Merge merges only a PR that is current with main, and another service's wait is a heads-up
- [v1.109.0](changelog/v1.109.0.md) · 2026-10-08 · Auto-push: your session pushes the settled fixes its own way
- [v1.108.0](changelog/v1.108.0.md) · 2026-10-08 · Notifications in the header, Automatic review on the Repos heading, the picker in the control bar; Releases take the README pictures again; One writing-std skill holds every writing standard; simple-message moves into it; Merged PRs on All are one short list with Clear all; The findings hook's test follows Auto-push and one dev session per ticket; My PRs' switches as one flow, and Merge; The dashboard's code watcher loads on its own again
- [v1.107.1](changelog/v1.107.1.md) · 2026-10-07 · The test of an approval the lock dropped names the lock's removal by its address
- [v1.107.0](changelog/v1.107.0.md) · 2026-10-07 · A teammate's comment goes through the same flow as a finding: fixed, your call, Auto-push, a reply to post
- [v1.106.8](changelog/v1.106.8.md) · 2026-10-07 · The thread test expects Copy as prompt on a marked finding too
- [v1.106.7](changelog/v1.106.7.md) · 2026-10-07 · What waits for a review is called the queue everywhere
- [v1.106.6](changelog/v1.106.6.md) · 2026-10-07 · A finding's "earlier" toggle and the session menu's rows show the arrow
- [v1.106.5](changelog/v1.106.5.md) · 2026-10-07 · The stage ring's blue dot sits in the ring's exact centre
- [v1.106.4](changelog/v1.106.4.md) · 2026-10-07 · Every tab of the Logs sheet shows the newest on top
- [v1.106.3](changelog/v1.106.3.md) · 2026-10-07 · The test of what a core file runs counts every feature's own tests
- [v1.106.2](changelog/v1.106.2.md) · 2026-10-07 · A card's running review shows its steps in the stage line's ring, not a spinner
- [v1.106.1](changelog/v1.106.1.md) · 2026-10-07 · Settings: Uninstall at the foot, clear Check and Undo
- [v1.106.0](changelog/v1.106.0.md) · 2026-10-07 · The logs are one sheet of the dashboard: Events, Activity and Errors
- [v1.105.0](changelog/v1.105.0.md) · 2026-10-07 · Moving a PR to the front of a full queue pauses a running review and starts it
- [v1.104.0](changelog/v1.104.0.md) · 2026-10-07 · Each PR card shows its review's stages on one line: Next check, Queue, Get code, Review, Result; switching Auto review on checks at once.
- [v1.103.0](changelog/v1.103.0.md) · 2026-10-07 · A teammate's open comment on your PR shows on its My PRs card as a finding; Auto-fix tells your session
- [v1.102.0](changelog/v1.102.0.md) · 2026-10-07 · Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.
- [v1.101.0](changelog/v1.101.0.md) · 2026-10-07 · A failing check gets a short pass that investigates it and suggests a fix
- [v1.100.0](changelog/v1.100.0.md) · 2026-10-07 · Your PR's card says when its checks fail
- [v1.99.0](changelog/v1.99.0.md) · 2026-10-07 · Auto-fix starts the ticket's dev session itself when none exists
- [v1.98.0](changelog/v1.98.0.md) · 2026-10-07 · One dev session per ticket: every PR of a ticket tells the same session, chosen once
- [v1.97.1](changelog/v1.97.1.md) · 2026-10-07 · Buy me a coffee keeps its words while the header has room
- [v1.97.0](changelog/v1.97.0.md) · 2026-10-07 · Push by itself is Auto-push, with Enable Auto-push next to the My PRs title
- [v1.96.2](changelog/v1.96.2.md) · 2026-10-07 · Health's Check again says it is checking, then what came of it
- [v1.96.1](changelog/v1.96.1.md) · 2026-10-07 · After an update the dashboard server runs the new code, never a mix
- [v1.96.0](changelog/v1.96.0.md) · 2026-10-07 · Next to Auto-fix, the card says the finding waits for a session on the PR's branch
- [v1.95.1](changelog/v1.95.1.md) · 2026-10-07 · Plugin architecture, not lego: ARCHITECTURE.md and DECISIONS say what it is
- [v1.95.0](changelog/v1.95.0.md) · 2026-10-07 · Any session reports a PR Watch problem with one command
- [v1.94.1](changelog/v1.94.1.md) · 2026-10-07 · A push of work read before it is carried over only when the review answered each open finding
- [v1.94.0](changelog/v1.94.0.md) · 2026-10-07 · Auto-fix pushes once everything is settled; what waits for your call shows plainly.
- [v1.93.0](changelog/v1.93.0.md) · 2026-10-07 · A reply on a finding reads as written: its lines, its code, a long one folded.
- [v1.92.1](changelog/v1.92.1.md) · 2026-10-07 · The review answers your session itself, never asks for a go-ahead in its window.
- [v1.92.0](changelog/v1.92.0.md) · 2026-10-07 · A review and your session settle each finding together; the card ends clean
- [v1.91.6](changelog/v1.91.6.md) · 2026-10-07 · An update never swaps the files under a running watcher check
- [v1.91.5](changelog/v1.91.5.md) · 2026-10-07 · The Stale main pill opens the PR, where Update branch is, not the run on main
- [v1.91.4](changelog/v1.91.4.md) · 2026-10-07 · Thread, not talk: a finding's replies are its thread
- [v1.91.3](changelog/v1.91.3.md) · 2026-10-07 · Every tracked file is in a job group again
- [v1.91.2](changelog/v1.91.2.md) · 2026-10-07 · end-pass approves again when dismissing the lock dropped the earlier approval
- [v1.91.1](changelog/v1.91.1.md) · 2026-10-07 · A run by test name works again
- [v1.91.0](changelog/v1.91.0.md) · 2026-10-07 · Channels retire: pr-watch carries each finding's talk itself, shown under the finding
- [v1.90.3](changelog/v1.90.3.md) · 2026-10-06 · A review can mark a finding fixed locally
- [v1.90.2](changelog/v1.90.2.md) · 2026-10-06 · "Default" in Settings says what it is
- [v1.90.1](changelog/v1.90.1.md) · 2026-10-06 · The full suite runs in about 13 min
- [v1.90.0](changelog/v1.90.0.md) · 2026-10-06 · Lego foundation: a small host with hook points, features as plugins, a test kit, tests by changed files
- [v1.89.2](changelog/v1.89.2.md) · 2026-10-06 · The full suite keeps to its budget of dashboard starts again
- [v1.89.1](changelog/v1.89.1.md) · 2026-10-06 · Two panel switch tests no longer read settings.log too early
- [v1.89.0](changelog/v1.89.0.md) · 2026-10-06 · pr-watch-ctl.sh lists and acknowledges error records
- [v1.88.1](changelog/v1.88.1.md) · 2026-10-06 · Background reviews' git and gh steps are refused less
- [v1.88.0](changelog/v1.88.0.md) · 2026-10-06 · The full suite, fifth cut: a stopped server no longer holds a test for 60 s
- [v1.87.8](changelog/v1.87.8.md) · 2026-10-06 · The full suite, fourth cut: test_update's repos are made once per run
- [v1.87.7](changelog/v1.87.7.md) · 2026-10-06 · A check asks GitHub for each thing once, and reads a repo's PRs side by side
- [v1.87.6](changelog/v1.87.6.md) · 2026-10-06 · The personal-strings check passes again
- [v1.87.5](changelog/v1.87.5.md) · 2026-10-06 · Tests: the fake gh a third cheaper, no 10 s wait for Chrome, larger parts for shared setups
- [v1.87.4](changelog/v1.87.4.md) · 2026-10-06 · Auto-rebase has one switch, not one per repo
- [v1.87.3](changelog/v1.87.3.md) · 2026-10-06 · A slow `claude auth status` is not "not logged in"
- [v1.87.2](changelog/v1.87.2.md) · 2026-10-06 · Conditional GitHub reads: an unchanged answer is a 304
- [v1.87.1](changelog/v1.87.1.md) · 2026-10-06 · The tour's card no longer covers what it lights on a phone or a short window
- [v1.87.0](changelog/v1.87.0.md) · 2026-10-06 · Up to 8 workers per review queue; past 4 the question says what each one takes
- [v1.86.0](changelog/v1.86.0.md) · 2026-10-06 · My PRs has its own Auto review switch, next to Auto-rebase
- [v1.85.5](changelog/v1.85.5.md) · 2026-10-06 · A PR of yours built on another open PR shows grey "Base moved" when that PR moves, red only on a conflict
- [v1.85.4](changelog/v1.85.4.md) · 2026-10-06 · The test that Settings is in sections with a sidebar passes again
- [v1.85.3](changelog/v1.85.3.md) · 2026-10-06 · Activity: a Settings save names only what it changed
- [v1.85.2](changelog/v1.85.2.md) · 2026-10-06 · Your own rebase that changes no patch keeps the private review
- [v1.85.1](changelog/v1.85.1.md) · 2026-10-06 · Settings' Model per review and the panel's Working hours row fit their boxes again
- [v1.85.0](changelog/v1.85.0.md) · 2026-10-06 · A question circle next to each switch says what it does
- [v1.84.0](changelog/v1.84.0.md) · 2026-10-06 · Model and effort per kind of review, in Settings; a trial of Sonnet for your PRs' rechecks
- [v1.83.1](changelog/v1.83.1.md) · 2026-10-06 · What the review did: the Step column stays on one line
- [v1.83.0](changelog/v1.83.0.md) · 2026-10-06 · Sessions: every session PR Watch starts, live or ended, and any rogue one
- [v1.82.14](changelog/v1.82.14.md) · 2026-10-06 · The test that a reviewing card's step count moves at once passes again
- [v1.82.13](changelog/v1.82.13.md) · 2026-10-06 · A finished review's fold on a card has the arrow, as every plain control
- [v1.82.12](changelog/v1.82.12.md) · 2026-10-06 · The test that a new file stays small passes again: selfreview.py split by job
- [v1.82.11](changelog/v1.82.11.md) · 2026-10-06 · The test that a failed session is cleaned up and the next PR starts: already fixed
- [v1.82.10](changelog/v1.82.10.md) · 2026-10-06 · The test that a queued pass waits while every worker is busy: already fixed
- [v1.82.9](changelog/v1.82.9.md) · 2026-10-06 · The test that a refused step is in the Errors panel once: already fixed
- [v1.82.8](changelog/v1.82.8.md) · 2026-10-06 · The test that a failed session leaves another session's lock: already fixed
- [v1.82.7](changelog/v1.82.7.md) · 2026-10-06 · PR cards newest first, in every band
- [v1.82.6](changelog/v1.82.6.md) · 2026-10-06 · The test that a background review runs from inside the app: already fixed
- [v1.82.5](changelog/v1.82.5.md) · 2026-10-06 · The test that a pass ending between checks frees its worker passes again
- [v1.82.4](changelog/v1.82.4.md) · 2026-10-06 · The test that background reviews run one at a time, smallest first, passes again
- [v1.82.3](changelog/v1.82.3.md) · 2026-10-06 · The test that a recheck in an open window ends with the window passes again
- [v1.82.2](changelog/v1.82.2.md) · 2026-10-06 · The test that a failed session is cleaned up and the next PR starts passes again
- [v1.82.1](changelog/v1.82.1.md) · 2026-10-06 · The test that a queued review waits while every worker is busy passes again
- [v1.82.0](changelog/v1.82.0.md) · 2026-10-06 · A reviewing card shows the review's steps and what it did, live
- [v1.81.14](changelog/v1.81.14.md) · 2026-10-06 · The test that a refused step is in the Errors panel once passes again
- [v1.81.13](changelog/v1.81.13.md) · 2026-10-06 · The test that a failed session leaves another session's lock passes again
- [v1.81.12](changelog/v1.81.12.md) · 2026-10-06 · The test that a background review runs from inside the app passes again
- [v1.81.11](changelog/v1.81.11.md) · 2026-10-06 · The test that Review now on your own PR runs a full review: already fixed
- [v1.81.10](changelog/v1.81.10.md) · 2026-10-06 · A finding about the PR description alone never holds the approval
- [v1.81.9](changelog/v1.81.9.md) · 2026-10-06 · The test that a queued Review now outlasts a check with nothing new: already fixed
- [v1.81.8](changelog/v1.81.8.md) · 2026-10-06 · The test that Review now after an edit of your PR's title runs a full review passes again
- [v1.81.7](changelog/v1.81.7.md) · 2026-10-06 · The test that Review now on your own PR runs a full review passes again
- [v1.81.6](changelog/v1.81.6.md) · 2026-10-06 · A queued review starts at once while its queue has a free worker
- [v1.81.5](changelog/v1.81.5.md) · 2026-10-06 · The test that a queued Review now outlasts a check with nothing new passes again
- [v1.81.4](changelog/v1.81.4.md) · 2026-10-06 · The test that a new file stays small passes again
- [v1.81.3](changelog/v1.81.3.md) · 2026-10-06 · Review now on every PR card, always: a press runs a full review, on others' PRs and on yours
- [v1.81.2](changelog/v1.81.2.md) · 2026-10-06 · The install-copy test passes every time
- [v1.81.1](changelog/v1.81.1.md) · 2026-10-06 · After the first private review, a pass on your PR is a recheck: it converges
- [v1.81.0](changelog/v1.81.0.md) · 2026-10-06 · The first private review goes through the ticket criterion by criterion, critical first
- [v1.80.0](changelog/v1.80.0.md) · 2026-10-06 · Tests: one bytecode cache per run, about half the time per test
- [v1.79.1](changelog/v1.79.1.md) · 2026-10-06 · The slow-check schedule test passes every time
- [v1.79.0](changelog/v1.79.0.md) · 2026-10-06 · Beta updates: each version at once, for who opts in
- [v1.78.5](changelog/v1.78.5.md) · 2026-10-06 · The test that what waits for a review is the queue passes again
- [v1.78.4](changelog/v1.78.4.md) · 2026-10-06 · Auto-fix on each My PRs card is a toggle that stays on for that PR
- [v1.78.3](changelog/v1.78.3.md) · 2026-10-06 · The test that the unit tests leave the temp folder clean passes again
- [v1.78.2](changelog/v1.78.2.md) · 2026-10-06 · The test of a lock's age across checks passes again
- [v1.78.1](changelog/v1.78.1.md) · 2026-10-06 · The test of importing a running checkout into the app passes again
- [v1.78.0](changelog/v1.78.0.md) · 2026-10-06 · Auto-fix per PR: a switch on each My PRs card; Enable Auto-fix only shows them
- [v1.77.6](changelog/v1.77.6.md) · 2026-10-06 · The tests start the app's own dashboard on its setup page again
- [v1.77.5](changelog/v1.77.5.md) · 2026-10-06 · The channel box's session picker has the arrow, as every plain control
- [v1.77.4](changelog/v1.77.4.md) · 2026-10-06 · Renaming a repo renames it in the rules at once, and its rules follow it
- [v1.77.3](changelog/v1.77.3.md) · 2026-10-06 · Settings: a wrong field turns only itself red, and its red goes the moment it is fixed
- [v1.77.2](changelog/v1.77.2.md) · 2026-10-06 · One reader of GitHub: the page shows what the check read
- [v1.77.1](changelog/v1.77.1.md) · 2026-10-06 · Coming back to the window never blurs the cards
- [v1.77.0](changelog/v1.77.0.md) · 2026-10-06 · pr-watch tells the Claude session on your PR's branch each new finding
- [v1.76.3](changelog/v1.76.3.md) · 2026-10-06 · A finished pass's head is in past.json the moment its end shows
- [v1.76.2](changelog/v1.76.2.md) · 2026-10-06 · A push the channel's review reads counts as that head's review
- [v1.76.1](changelog/v1.76.1.md) · 2026-10-05 · Another reviewer's approval is not news, and a pass that finds nothing new still leaves Your turn
- [v1.76.0](changelog/v1.76.0.md) · 2026-10-05 · A rebase by pr-watch moves the PRs of yours built on the rebased one
- [v1.75.1](changelog/v1.75.1.md) · 2026-10-05 · The rebase comment says only what the PR's readers need
- [v1.75.0](changelog/v1.75.0.md) · 2026-10-05 · The test suite sets up once per class: one install copied, one Chrome with a private window per test
- [v1.74.0](changelog/v1.74.0.md) · 2026-10-05 · Tests never write a file a running app reads in place
- [v1.73.6](changelog/v1.73.6.md) · 2026-10-05 · A finding already in the PR's channel says "in api-199 since 11:56", not Send to channel
- [v1.73.5](changelog/v1.73.5.md) · 2026-10-05 · The review really joins its channel
- [v1.73.4](changelog/v1.73.4.md) · 2026-10-05 · The unanswered-GitHub test passes every time
- [v1.73.3](changelog/v1.73.3.md) · 2026-10-05 · The background queue test passes every time
- [v1.73.2](changelog/v1.73.2.md) · 2026-10-05 · The update test passes again after a release
- [v1.73.1](changelog/v1.73.1.md) · 2026-10-05 · The My PRs Auto-rebase test passes every time
- [v1.73.0](changelog/v1.73.0.md) · 2026-10-05 · The tests never show a notification on the Mac's screen
- [v1.72.3](changelog/v1.72.3.md) · 2026-10-05 · The Review now card test passes every time
- [v1.72.2](changelog/v1.72.2.md) · 2026-10-04 · A late read no longer puts back older cards
- [v1.72.1](changelog/v1.72.1.md) · 2026-10-04 · An edit of only the title or description gets a short pass on the description, not a full review
- [v1.72.0](changelog/v1.72.0.md) · 2026-10-04 · A review session with nothing left to answer ends by itself
- [v1.71.2](changelog/v1.71.2.md) · 2026-10-04 · An update that waits for jobs says the jobs running now, and installs the moment they end
- [v1.71.1](changelog/v1.71.1.md) · 2026-10-04 · A PR on another PR's branch never says "Behind main"
- [v1.71.0](changelog/v1.71.0.md) · 2026-10-04 · A PR with no ticket never shows "reading the ticket"
- [v1.70.1](changelog/v1.70.1.md) · 2026-10-04 · The tests that failed more than once on 2026-10-03 pass every time
- [v1.70.0](changelog/v1.70.0.md) · 2026-10-04 · Review before the push: the reviewer reads your local changes through the channel, you push once; Findings reach your Claude session in the repo by themselves: no copying from PR Watch; Send to channel on a My PRs finding, next to Copy as prompt
- [v1.69.0](changelog/v1.69.0.md) · 2026-10-04 · A channel never leaves a side waiting on nobody: leaving and closing are said in it and acknowledged
- [v1.68.0](changelog/v1.68.0.md) · 2026-10-03 · A channel shows whether each side is busy, idle or gone
- [v1.67.2](changelog/v1.67.2.md) · 2026-10-03 · A new PR of yours is queued the moment the dashboard sees it
- [v1.67.1](changelog/v1.67.1.md) · 2026-10-03 · The page shell is a component
- [v1.67.0](changelog/v1.67.0.md) · 2026-10-03 · The panel's picker menu gets the dashboard's pieces
- [v1.66.0](changelog/v1.66.0.md) · 2026-10-03 · What's new shows every release since you last saw it, and older ones on request
- [v1.65.0](changelog/v1.65.0.md) · 2026-10-03 · A dashboard that cannot start says so, and an update never leaves an old one running
- [v1.64.0](changelog/v1.64.0.md) · 2026-10-03 · Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch
- [v1.63.0](changelog/v1.63.0.md) · 2026-10-03 · An update waits only when it changes what a running job uses
- [v1.62.1](changelog/v1.62.1.md) · 2026-10-03 · Red buttons look like Power
- [v1.62.0](changelog/v1.62.0.md) · 2026-10-03 · Feels like a Mac app, not a web page in a window
- [v1.61.0](changelog/v1.61.0.md) · 2026-10-03 · A finished review's session: "End session", not "Close"
- [v1.60.1](changelog/v1.60.1.md) · 2026-10-03 · Push, not poll: the page, the panel and the app hear changes the moment they happen
- [v1.60.0](changelog/v1.60.0.md) · 2026-10-03 · The foundation: components, CSS per component, and guard tests for clean code
- [v1.59.1](changelog/v1.59.1.md) · 2026-10-03 · The tests that fail only when the Mac is busy pass every time
- [v1.59.0](changelog/v1.59.0.md) · 2026-10-03 · An automatic update that does not install says why, and tries again at the next look
- [v1.58.0](changelog/v1.58.0.md) · 2026-10-03 · A conflict with main gets a short pass that suggests the resolution
- [v1.57.0](changelog/v1.57.0.md) · 2026-10-03 · Open channel: the review that found the problems talks to the session that fixes them
- [v1.56.1](changelog/v1.56.1.md) · 2026-10-03 · One way to stop the automatic checks: Manual
- [v1.56.0](changelog/v1.56.0.md) · 2026-10-03 · Open terminal reopens a closed review session, with its memory
- [v1.55.4](changelog/v1.55.4.md) · 2026-10-03 · The panel: a line under the status; its questions in the panel's own style
- [v1.55.3](changelog/v1.55.3.md) · 2026-10-02 · The menu-bar icon changes at once with Pause, Resume, Shut down and Power on
- [v1.55.2](changelog/v1.55.2.md) · 2026-10-02 · No second queue entry for the code a running review already reads
- [v1.55.1](changelog/v1.55.1.md) · 2026-10-02 · Copy as prompt states the findings; it tells no one what to do
- [v1.55.0](changelog/v1.55.0.md) · 2026-10-02 · My PRs: a changed description counts as new
- [v1.54.2](changelog/v1.54.2.md) · 2026-10-02 · A rebase that changes no patch keeps its review
- [v1.54.1](changelog/v1.54.1.md) · 2026-10-02 · Check now: the status says "checking now" at once
- [v1.54.0](changelog/v1.54.0.md) · 2026-10-02 · No approval on a branch that must be updated first
- [v1.53.0](changelog/v1.53.0.md) · 2026-10-02 · My PRs rebase themselves when main moves
- [v1.52.6](changelog/v1.52.6.md) · 2026-10-02 · Main moving after your approval is no longer news
- [v1.52.5](changelog/v1.52.5.md) · 2026-10-02 · Workers: a ring with the number and ▲▼, next to each queue's title
- [v1.52.4](changelog/v1.52.4.md) · 2026-10-02 · Power and Pause in their places: the dashboard row and the panel
- [v1.52.3](changelog/v1.52.3.md) · 2026-10-02 · Comments only still locks while it reviews
- [v1.52.2](changelog/v1.52.2.md) · 2026-10-02 · The theme survives a restart
- [v1.52.1](changelog/v1.52.1.md) · 2026-10-02 · The menu-bar icon comes back after Quit
- [v1.52.0](changelog/v1.52.0.md) · 2026-10-02 · Reviews at once: choose how many run side by side, per queue
- [v1.51.1](changelog/v1.51.1.md) · 2026-10-02 · The panel's top line fits in one line
- [v1.51.0](changelog/v1.51.0.md) · 2026-10-02 · Docs: every part of the dashboard explained, with its picture
- [v1.50.0](changelog/v1.50.0.md) · 2026-10-02 · Docs: every Settings section explained, with its picture
- [v1.49.0](changelog/v1.49.0.md) · 2026-10-02 · Drag the review queue into any order
- [v1.48.0](changelog/v1.48.0.md) · 2026-10-02 · The menu-bar panel, compact
- [v1.47.3](changelog/v1.47.3.md) · 2026-10-02 · "Queue", never "line"
- [v1.47.2](changelog/v1.47.2.md) · 2026-10-02 · The support bundle has the app's dashboard log; the app says why it could not start
- [v1.47.1](changelog/v1.47.1.md) · 2026-10-02 · Power and Pause are icon buttons; Quit is red
- [v1.47.0](changelog/v1.47.0.md) · 2026-10-02 · The tour walks through Settings too
- [v1.46.1](changelog/v1.46.1.md) · 2026-10-02 · The working hours move into the check menu
- [v1.46.0](changelog/v1.46.0.md) · 2026-10-02 · open-channel ships with pr-watch
- [v1.45.1](changelog/v1.45.1.md) · 2026-10-02 · My PRs: room to breathe, a colour per state, every card folds
- [v1.45.0](changelog/v1.45.0.md) · 2026-10-02 · The menu-bar icon says paused and shut down
- [v1.44.4](changelog/v1.44.4.md) · 2026-10-02 · "Fixed since" stays open
- [v1.44.3](changelog/v1.44.3.md) · 2026-10-02 · Error records close when the problem is fixed; a failed watcher reload is critical
- [v1.44.2](changelog/v1.44.2.md) · 2026-10-02 · The review timer never dies silently
- [v1.44.1](changelog/v1.44.1.md) · 2026-10-02 · Your new PRs get a private review by themselves
- [v1.44.0](changelog/v1.44.0.md) · 2026-10-02 · Quit stops everything; opening the app starts it again
- [v1.43.1](changelog/v1.43.1.md) · 2026-10-01 · A broken config.json never takes the dashboard down
- [v1.43.0](changelog/v1.43.0.md) · 2026-10-01 · PR lists read every open PR, not the first 30
- [v1.42.2](changelog/v1.42.2.md) · 2026-10-01 · The review's status loop survives a blip and ends with its session
- [v1.42.1](changelog/v1.42.1.md) · 2026-10-01 · A review's end never fails in silence
- [v1.42.0](changelog/v1.42.0.md) · 2026-10-01 · After an update, What's new opens by itself
- [v1.41.4](changelog/v1.41.4.md) · 2026-10-01 · Every failing check is a pill: red when required, amber when not
- [v1.41.3](changelog/v1.41.3.md) · 2026-10-01 · Show all has Show less
- [v1.41.2](changelog/v1.41.2.md) · 2026-10-01 · Ages read in weeks past 7 days
- [v1.41.1](changelog/v1.41.1.md) · 2026-10-01 · The menu-bar panel uses the same interval picker as the dashboard
- [v1.41.0](changelog/v1.41.0.md) · 2026-10-01 · Docs: one folder per doc, shown when opened
- [v1.40.0](changelog/v1.40.0.md) · 2026-10-01 · The tour shows an example where the page has nothing to show
- [v1.39.0](changelog/v1.39.0.md) · 2026-10-01 · The review line, in one place
- [v1.38.0](changelog/v1.38.0.md) · 2026-10-01 · A PR in line can be sent to the front
- [v1.37.1](changelog/v1.37.1.md) · 2026-10-01 · A private review waits until you stop pushing
- [v1.37.0](changelog/v1.37.0.md) · 2026-10-01 · No PR waits forever behind smaller ones
- [v1.36.5](changelog/v1.36.5.md) · 2026-10-01 · The review writes its whys
- [v1.36.4](changelog/v1.36.4.md) · 2026-10-01 · My PRs: the "Fixed since" list reads like the findings
- [v1.36.3](changelog/v1.36.3.md) · 2026-10-01 · Your own PRs never hold up the others' reviews
- [v1.36.2](changelog/v1.36.2.md) · 2026-10-01 · The tour shows every part of the page
- [v1.36.1](changelog/v1.36.1.md) · 2026-10-01 · What the review did says why
- [v1.36.0](changelog/v1.36.0.md) · 2026-10-01 · My PRs: the prompts push, so the next review sees the fix
- [v1.35.0](changelog/v1.35.0.md) · 2026-10-01 · My PRs: a PR behind main says so, with a prompt to rebase
- [v1.34.0](changelog/v1.34.0.md) · 2026-10-01 · An update says the app will restart, and restarts at once
- [v1.33.2](changelog/v1.33.2.md) · 2026-10-01 · My PRs: the findings panel reads cleanly
- [v1.33.1](changelog/v1.33.1.md) · 2026-10-01 · A session that dies says why; a private one never mentions a claim or lock
- [v1.33.0](changelog/v1.33.0.md) · 2026-10-01 · The Stale-main guard leaves pr-watch
- [v1.32.3](changelog/v1.32.3.md) · 2026-10-01 · The waiting overlay covers the whole page's data, blurred
- [v1.32.2](changelog/v1.32.2.md) · 2026-10-01 · No more "prevented from modifying apps" pop-ups, take two
- [v1.32.1](changelog/v1.32.1.md) · 2026-10-01 · The spinner is text-sized again
- [v1.32.0](changelog/v1.32.0.md) · 2026-10-01 · My PRs: a private review of your own PRs
- [v1.31.0](changelog/v1.31.0.md) · 2026-10-01 · Errors, part 3: outside calls that fail, broken files, a support bundle
- [v1.30.0](changelog/v1.30.0.md) · 2026-10-01 · A guided tour after the first setup
- [v1.29.0](changelog/v1.29.0.md) · 2026-10-01 · Settings in sections, a sidebar on the left
- [v1.28.1](changelog/v1.28.1.md) · 2026-10-01 · Rules and groups in Settings: clear approval box, members as a list
- [v1.28.0](changelog/v1.28.0.md) · 2026-10-01 · Settings: Save within reach, also from "Save changes?"
- [v1.27.0](changelog/v1.27.0.md) · 2026-10-01 · Working hours are optional: off means always working
- [v1.26.0](changelog/v1.26.0.md) · 2026-10-01 · Release notes: a tag on every line, wrapped lines joined
- [v1.25.2](changelog/v1.25.2.md) · 2026-10-01 · Review now: never held by the working hours, and says at once when there is nothing to review
- [v1.25.1](changelog/v1.25.1.md) · 2026-10-01 · The check interval: one small button inside the chip
- [v1.25.0](changelog/v1.25.0.md) · 2026-10-01 · Uninstall leaves nothing behind, from the dashboard

## 2026-09

- [v1.24.3](changelog/v1.24.3.md) · 2026-09-30 · What a review may do, per repo and author; approval is yours by default
- [v1.24.2](changelog/v1.24.2.md) · 2026-09-30 · The running step's action count moves while it runs
- [v1.24.1](changelog/v1.24.1.md) · 2026-09-30 · The page says why it is grey: an overlay with a spinner and a line
- [v1.24.0](changelog/v1.24.0.md) · 2026-09-30 · A pass starts only if its switches still say so at that moment
- [v1.23.0](changelog/v1.23.0.md) · 2026-09-30 · Open on your phone over the same Wi-Fi, instead of Tailscale
- [v1.22.0](changelog/v1.22.0.md) · 2026-09-30 · The README is short; the details moved to docs/
- [v1.21.5](changelog/v1.21.5.md) · 2026-09-30 · Can't reach GitHub, never "Stopped": a check gives up on a host at once
- [v1.21.4](changelog/v1.21.4.md) · 2026-09-30 · Wait only while the author is working through your comments; The author on its own line, as GitHub does
- [v1.21.3](changelog/v1.21.3.md) · 2026-09-30 · The menu-bar panel opens over a full-screen app
- [v1.21.2](changelog/v1.21.2.md) · 2026-09-30 · A finished pass leaves Reviewing now at once
- [v1.21.1](changelog/v1.21.1.md) · 2026-09-30 · No second pass for a head already reviewed
- [v1.21.0](changelog/v1.21.0.md) · 2026-09-30 · A panel from the menu-bar icon
- [v1.20.0](changelog/v1.20.0.md) · 2026-09-30 · Terminal in the dashboard
- [v1.19.0](changelog/v1.19.0.md) · 2026-09-30 · Events and Actions logs open in their own window
- [v1.18.0](changelog/v1.18.0.md) · 2026-09-30 · Skill edits stay active across updates
- [v1.17.0](changelog/v1.17.0.md) · 2026-09-30 · Spring and Spring Night themes
- [v1.16.0](changelog/v1.16.0.md) · 2026-09-30 · A new release arrives within 5 minutes
- [v1.15.1](changelog/v1.15.1.md) · 2026-09-30 · Phone-friendly dashboard
- [v1.15.0](changelog/v1.15.0.md) · 2026-09-30 · Open the dashboard from your phone (Tailscale)
- [v1.14.0](changelog/v1.14.0.md) · 2026-09-30 · A review pass does its bookkeeping in two commands
- [v1.13.2](changelog/v1.13.2.md) · 2026-09-30 · The reviewing card follows the review live
- [v1.13.1](changelog/v1.13.1.md) · 2026-09-30 · Review now on several cards at once
- [v1.13.0](changelog/v1.13.0.md) · 2026-09-30 · Jira team and tickets folder in the setup
- [v1.12.0](changelog/v1.12.0.md) · 2026-09-30 · The author's name on every card
- [v1.11.1](changelog/v1.11.1.md) · 2026-09-30 · No more "prevented from modifying apps" pop-ups
- [v1.11.0](changelog/v1.11.0.md) · 2026-09-30 · Shut down / Power on for the watcher
- [v1.10.2](changelog/v1.10.2.md) · 2026-09-30 · The pagers sit on top of their lists
- [v1.10.1](changelog/v1.10.1.md) · 2026-09-30 · Check for updates installs at once when auto-update is on
- [v1.10.0](changelog/v1.10.0.md) · 2026-09-29 · What the review did, on the PR; Your edits to the pr-review and simple-message skills are kept
- [v1.9.12](changelog/v1.9.12.md) · 2026-09-29 · Review now answers at once, and a hold's words follow the push
- [v1.9.11](changelog/v1.9.11.md) · 2026-09-29 · A spotty network: calls tried again, and errors that say what is wrong now
- [v1.9.10](changelog/v1.9.10.md) · 2026-09-29 · The countdown in minutes
- [v1.9.9](changelog/v1.9.9.md) · 2026-09-29 · Pause and Resume answer at once
- [v1.9.8](changelog/v1.9.8.md) · 2026-09-29 · Working hours for the whole checker
- [v1.9.7](changelog/v1.9.7.md) · 2026-09-29 · Background reviews look for files with Glob
- [v1.9.6](changelog/v1.9.6.md) · 2026-09-29 · Times in minutes and hours, with presets
- [v1.9.5](changelog/v1.9.5.md) · 2026-09-28 · Your team is chosen in the repos step
- [v1.9.4](changelog/v1.9.4.md) · 2026-09-28 · Settings: the technical fields under Advanced
- [v1.9.3](changelog/v1.9.3.md) · 2026-09-28 · Settings: the repos, one line each
- [v1.9.2](changelog/v1.9.2.md) · 2026-09-28 · Nothing written into your repos, and a simpler Extras step
- [v1.9.1](changelog/v1.9.1.md) · 2026-09-28 · Reviews wait for a quiet PR, and you choose their model and effort
- [v1.9.0](changelog/v1.9.0.md) · 2026-09-28 · Your edits to a skill survive an update
- [v1.8.0](changelog/v1.8.0.md) · 2026-09-28 · Stale guard messages fold away, one hold at a time
- [v1.7.0](changelog/v1.7.0.md) · 2026-09-28 · Your open comments keep a PR in Author's turn; A triage note after every review again; The review never waits for CI; No more negative step counts in the review status; Background reviews: no refused steps, and the lock always folded away
- [v1.6.3](changelog/v1.6.3.md) · 2026-09-28 · Long file paths no longer run off the page; Has a ticket changed? Without downloading it again
- [v1.6.2](changelog/v1.6.2.md) · 2026-09-28 · No false "GitHub read failed" at an update; The next check counts from the end of the last one
- [v1.6.1](changelog/v1.6.1.md) · 2026-09-28 · A background review no longer waits at "Is this a project you trust?"
- [v1.6.0](changelog/v1.6.0.md) · 2026-09-28 · README pictures, retaken at every release; Settings: Save only after a change, and errors you cannot miss
- [v1.5.1](changelog/v1.5.1.md) · 2026-09-28 · The review status on the PR shows your time too; Automatic updates no longer wait for a review that is not running
- [v1.5.0](changelog/v1.5.0.md) · 2026-09-28 · The chip tells the real time in Manual and paused; Cosmic: a milder night sky, and a name without a colour; The setup: skills with automatic review, rules with a button
- [v1.4.0](changelog/v1.4.0.md) · 2026-09-28 · Cancel a setup run again; The setup says why; The controls row on one line
- [v1.3.0](changelog/v1.3.0.md) · 2026-09-26 · Error notifications, health check, Activity; Updates keep running while paused or in Manual; Background review sessions; Team presets of your own
- [v1.2.0](changelog/v1.2.0.md) · 2026-09-26 · Desktop app (DMG); Team presets
- [v1.1.0](changelog/v1.1.0.md) · 2026-09-26 · Errors in one place; Automatic review keeps working hours
- [v1.0.0](changelog/v1.0.0.md) · 2026-09-26 · The first release; Releases: updates follow release tags
- [2026-09-26](changelog/2026-09-26.md) · 2026-09-26 · Releases: updates follow release tags; Manual checking; Reference repos at their latest main; Company-neutral skills; Settings: empty fields take their default; Fast tests; A tidy header when an update is waiting; Resolved comments count as a change; Two header fixes; Stale-main note on your own finding; Theme picker in two groups; Steampunk theme; Theme preview with every theme; Ocean Breeze theme
- [2026-09-25](changelog/2026-09-25.md) · 2026-09-25 · Themes; Buy me a coffee; Check presets; Recent in pages; One session per review pass; Your own finding stays, uninstall asks in a terminal; Release asks everywhere, a hook typo stops early; The guard asks first, an honest health chip; Setup page and automatic updates; Your turn first; Safer Stale-main guard; Review status: no leaks, no overwrites; Review skill: the author can overrule a comment; Review skill: references for every claim; Automatic review on, off, or limited; Update from the dashboard; Settings, dependency check and review skills; Watcher, rebase blocker, dashboard and installer
