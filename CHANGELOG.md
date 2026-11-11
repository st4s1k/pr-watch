# Changelog

Newest first. The changes since the last release sit on top under "## Unreleased": one "### <title>" each,
then one to four bullets that start with **Added**, **Changed** or **Fixed**. `bin/release.sh vX.Y.Z` turns
that heading into "## vX.Y.Z · YYYY-MM-DD"; that section is the release's notes on GitHub, and the dashboard
shows it before an update and in "What's new". The sections from before the first release
("## <date> · <title>") stay as they are. Each entry follows the writing-std skill (`skills-prw/writing-std/`).

## v1.344.0 · 2026-11-11

### The Fable limit holds only Fable starts, and Fable counts twice

- **Changed** After "You've reached your Fable limit", a session set to Fable starts at once on Opus. It runs one
  effort up: Fable high becomes Opus xhigh. This lasts until Fable's reset. Its log line says "Fable limit, on Opus".
  Every other start goes on; nothing waits for Fable.
- **Fixed** PR Watch no longer reads the Fable limit line as the plan's limit and held every start for 1 h. The plan's
  own limit lines still hold every start.
- **Changed** The usage meter counts a Fable 5.2 reply twice an Opus one (`2.0` against `1.0`).
- **Changed** Settings names the Fable model "Fable 5.2" (`claude-fable-5-2`).

## v1.343.1 · 2026-11-11

### The PR and step tables are built from each state's own moves, part 1

- **Changed** Nothing changes for you. The PR table and the ticket step table have the same states, moves and senders as before.
- **Changed** Each state is an enum whose `links` lists its moves, with no `_` arm. A new state must say where it can go.
- **Changed** `Step::WORKING` and `Step::AFTER_PR` are each declared once. Before, each was declared twice in the tickets crate.

## v1.343.0 · 2026-11-11

### The review lock lists the reference repos one per line, each commit a link
- **Changed** Under step 2 of the review lock, each reference repo has its own line, with its short commit linking to that
  commit on GitHub. A repo not on GitHub shows the plain commit.
- **Changed** The reference repos' sync now records each repo's GitHub address in `refs.json`.

### The review lock lists the reference repos one per line, each commit a link
- **Changed** Under step 2 of the review lock, each reference repo has its own line, with its short commit linking to that
  commit on GitHub. A repo not on GitHub shows the plain commit.
- **Changed** The reference repos' sync now records each repo's GitHub address in `refs.json`.

## v1.342.0 · 2026-11-11

### A session's end removes the Docker images its build left without a name

- **Fixed** Nothing changes on a screen. When a session PR Watch started ends, it runs `docker image prune -f`
  against the session's `DOCKER_HOST`. A service build in a session tags its image. The image that had the tag
  was left with no name, and 363 piled up, 17 GB.
- **Changed** Only unnamed images that no container uses go. Docker that is missing, down, failing or slow changes
  nothing. One line in the actions log names the count and the room freed.

## v1.341.1 · 2026-11-11

### `health` no longer depends on `updates`
- **Changed** Nothing changes for you, only the code. Health's Updates line still warns when the last look for updates failed.
- **Changed** The caller of `prw_health::check` and `answer` now hands over the function that reads that failure, `prw_updates::last_failure`. Health no longer reads the update status itself.
- **Changed** The crate graph loses its last of 8 edges, `prw-health -> prw-updates`, and stays 10 deep. `owners.json` holds the new count.

## v1.341.0 · 2026-11-11

### The skills install as prw-<name>, and each plain name is your own

- **Changed** Every PR Watch skill now installs as `prw-<name>`, for example `prw-pr-review` and `prw-tests`. Your
  skill folders keep their plain names, and nothing replaces them.
- **Changed** An update moves each skill you already have to its `prw-` name, with your edits. It takes out the
  old link PR Watch made, and writes a small skill at the plain name when you have none. That small skill loads the
  `prw-` one and holds your team's rules. PR Watch never reads, replaces or removes it.
- **Changed** A `write-ticket` of yours is no longer used in place of PR Watch's. It stays yours, and
  `prw-write-ticket` installs beside it. The Ticket-workflow switch writes a small `ticket-workflow` when you have none.

### The review reads less and checks twice

- **Changed** The `prw-pr-review` skill is a short core with eight step files in `references/`, read one at a time.
  Reviews load less text. The rules are the same.
- **Added** The review runs two checks and never mixes them. The Spec check quotes the ticket line each finding fails.
  The Standards check starts from `code-style-rules`, and marks each code smell "possible". The record and the triage
  note list each under its own head.
- **Added** On a risky diff the review looks for the blast radius. It names the one fact the change is safe because of,
  looks where grep stops, and names the cheapest test to run before the merge.
- **Added** A comment about behaviour carries the command or test that shows it, or says "not run". On a teammate's
  test it says which edit of the two-edit test the test passes or fails. It names every place of the same mistake.

## v1.340.2 · 2026-11-11

### `switch` no longer depends on `updates`
- **Changed** Nothing changes for you, only the code. The switch from the old app still reads the release this copy
  runs and compares it with the one it switched at.
- **Changed** `prw_core::here::Here` now says what this copy is (the app or a checkout, `Here::running_version`), and
  `prw_core::version` compares releases (`newer`). `prw-updates` and `prw-switch` both use them.
- **Changed** The crate graph loses 1 edge, `prw-switch -> prw-updates`, and stays 10 deep. `owners.json` holds the
  new count.

## v1.340.1 · 2026-11-11

### `pages` no longer depends on `tickets`
- **Changed** Nothing changes for you, only the code. Settings still lists, adds, edits and removes your
  instructions, keeps the Start in my session pick and shows the Jira moves.
- **Changed** `prw serve`, the parent, hands the pages those six functions of My tickets through `Tickets` in
  `prw_pages`. The pages no longer call `prw-tickets`.
- **Changed** The crate graph loses 1 edge, `prw-pages -> prw-tickets`, and stays 10 deep. `owners.json` holds the
  new count.

## v1.340.0 · 2026-11-11

### Settings fields remember your intervals, check as you type and keep help under them

- **Added** "Check PRs every" and "Merged PRs stay for" list the last three custom values you saved, next to their
  presets. A value in neither still reads Other.
- **Changed** A field's red text shows as you type, with the same words Save gives. The 300 ms pause is gone.
- **Changed** A field's help is one dim line under it. **More** opens the rest in place. The "?" stays on section
  headings and "What these may never do".

## v1.339.1 · 2026-11-11

### `reviews` no longer depends on `tickets`
- **Changed** Nothing changes for you, only the code. A story's decisions moved down to `core`, as the type
  `Story` in `prw_core::story`. My tickets and the private review both read them there.
- **Changed** The private review gets its ticket's rules and its question for the architect from `prw`, its
  parent. It no longer calls My tickets for them.
- **Changed** The crate graph loses 1 edge, `prw-reviews -> prw-tickets`, and stays 10 deep. `owners.json`
  holds the new count.

## v1.339.0 · 2026-11-11

### The QA note lists a case the tester cannot set up under Not visible to QA
- **Changed** A QA note no longer gives the tester a step that needs a write they cannot make, such as rows
  in a read-only database. The session puts that case under "Not visible to QA", with the automated test
  that covers it. The rule is one line in `skills-prw/prw-ticket-workflow/SKILL.md`.

## v1.338.16 · 2026-11-11

### `tickets` no longer depends on `chat`
- **Changed** Nothing changes for you, only the code. A chat's record and thread moved down to `core`, as the
  type `Chat` in `prw_core::chat`. My tickets reads and writes the Ticket chat through it.
- **Changed** The crate graph loses 1 edge, `prw-tickets -> prw-chat`, and is 10 deep, down from 11.
  `owners.json` holds the new count.

## v1.338.15 · 2026-11-11

### A build session can write on its ticket's story again

- **Fixed** A build session on a subtask can post the story's status comment and its QA note again. Before, both
  were refused. It may now comment on its ticket, the ticket's story and the story's other subtasks.
- **Fixed** The first prompt of a ticket's session says `Finish in Jira: on.` again while the switch is on. The
  pr-implement skill reads that line before it posts the status comment.

## v1.338.14 · 2026-11-11

### A review session's `prw read` usage names only its own reads
- **Fixed** A review session no longer tries `prw read list` and lands a warning in Errors. The usage line of
  `prw read` named `list`, `<address>`, `ticket` and `board` to every session. It now names only the reads the
  calling session's kind may run. A chat and a terminal still see them all.

## v1.338.13 · 2026-11-10

### A fix session writes its description file to its scratchpad, not to `/tmp`

- **Fixed** A fix session no longer leaves its PR description in the worktree's `target/` folder. The skills said
  "the temp folder", the session read that as `/tmp`, and the guard refused the write.
- **Changed** The `pr-fix`, `pr-implement` and `pr-check` skills now name the session's own scratchpad folder and say
  `/tmp` itself is refused. The guard is unchanged.

## v1.338.12 · 2026-11-10

### `sessions` no longer depends on `jira`
- **Changed** Nothing changes for you, only the code. A session's time went to Jira through the crate of the
  `prw jira` words. Now `Jira` in `core` logs it with `log_work`, and `prw jira worklog` posts the same way.
- **Changed** The crate graph loses 2 edges, `prw-sessions -> prw-jira` and `prw-reads -> prw-jira`. It stays
  11 deep, and `owners.json` holds the new count.

## v1.338.11 · 2026-11-10

### A Jira comment by PR Watch names a person with a real mention

- **Fixed** A Jira comment that names a person with "@" and their exact Jira name now notifies them. Before, "@Name"
  went out as plain text and Jira told nobody. It holds for `prw jira comment`, `prw jira qa` and
  `prw jira worklog --comment`.
- **Fixed** A name that is not exact, or that two people share, now sends nothing. The answer lists the nearest Jira
  names, so you can correct the text. `--dry-run` shows the mention with its account id.

## v1.338.10 · 2026-11-10

### `prw writing check` passes a line that starts with a short label and a colon

- **Fixed** `prw writing check` no longer reports "unslop 14: colon in the middle of a sentence" for a label line such
  as "Why this repo: ...", "Tests not run here: ..." or "Then (2026-11-10): ...". A label is up to four words at the
  start of its line or its sentence. A bracket right after it is not counted. Three or four words with "is", "are",
  "was", "were", "has" or "have" are a sentence and stay a tell.
- **Fixed** The rule counted the words from the last full stop of the paragraph. A label on the line under another
  label line was read as the end of one long sentence.

## v1.338.9 · 2026-11-10

### `sessions` no longer depends on `cards`
- **Changed** Nothing changes for you, only the code. The hook of a Claude you open read PR Watch's cards itself.
  Now `prw session-start` reads them and hands the hook the open PRs.
- **Changed** The crate graph is 11 deep, from 12. The edge `prw-sessions -> prw-cards` is gone, and
  `owners.json` holds the new count.

## v1.338.8 · 2026-11-10

### A review looks for WORK.md with `find`

- **Fixed** The pr-review skill now tells a review to look for `WORK.md` with
  `find <tickets_dir>/<service> -name WORK.md`. Two lines still said "the Glob tool, never `ls` or `find`", and a
  review session has no Glob tool.
- **Fixed** The skill's closing checklist says the same: `find` or the Glob tool, never `ls`.

## v1.338.7 · 2026-11-10

### `updates` no longer depends on the check loop
- **Changed** Nothing changes for you, only the code. The updater asked the check loop two things. Is PR Watch
  shut down, and does a check run now? `Power` in `core` answers both.
- **Changed** The crate graph is 12 deep, from 13. The edge `prw-updates -> prw-loop` is gone, and
  `owners.json` holds the new count.

## v1.338.6 · 2026-11-10

### A card in Fixing says when the fix session starts
- **Fixed** A My PRs card in Fixing with Auto-fix on now says when the fix session starts, for example "fix session
  starts at 11:54". It says so in the Fix step and over the open items, for the 10 minutes Auto-fix waits. Before, the
  step said "yours" and the items said "No session", as if nothing was coming.
- **Fixed** With Auto-fix off the card reads as before, because no session is coming. The same holds while your own
  session holds the ticket, or after `prw claim`.

## v1.338.5 · 2026-11-10

### Functions take a `PrKey`, not a repo and a number

- **Changed** Nothing changes for you, only the code. 69 functions that took a repo and a PR number as two values
  now take one `PrKey`.
- **Changed** Each `prw` word and each press on the page builds the key once. The functions below it no longer
  build it again.

## v1.338.4 · 2026-11-10

### A refused Start on a subtask row says why

- **Fixed** A refused Start or Resume on a subtask now shows the reason on that subtask's line for a minute. A
  story row already did. For example: "This ticket changed: reload".
- **Fixed** A Start refused because the ticket has a PR now names it: "API-213 already has a PR: orders #167". It
  said nothing before. A refusal with no words shows "Start was refused".
- **Added** Every refused press on a ticket leaves a line in `actions.log`:
  `tickets: <key> <act> refused: <why>`.

## v1.338.3 · 2026-11-10

### A PR Watch session leaves its PR alone after the PR below it merges

- **Fixed** A session PR Watch started no longer plans `gh pr edit --base main` after the PR below its own merges.
  It does not rebase or push either.
- **Fixed** PR Watch sets the base to main and moves the PR onto main, then tells the session the result in one
  line. The `pr-implement` and `prw-ticket-workflow` skills and the session's `instructions.md` now say so.
- **Changed** A session sets a base only for one the plan got wrong. The PR below must be open, or the base a
  plain branch. A team rule to retarget at once still holds for a session you run by hand.

## v1.338.2 · 2026-11-10

### `PrKey` reads and builds every `repo#number`

- **Changed** Nothing changes for you, only the code. The last 43 hand reads and 28 hand builds of a PR's key now
  go through `PrKey` in the core crate.
- **Changed** The folding of old notes and old reviews moved from the `push` crate to the `Github` type in the core
  crate. The `reviews` crate no longer depends on `push`.

## v1.338.1 · 2026-11-10

### A PR built on an open PR names that PR at every check

- **Fixed** A PR of yours built on an open PR now always names that PR. Its card shows "Waits for #N to merge"
  and is not ready. `prw review self-start` prints `base PR: #N is still open`.
- **Fixed** Before, a green or pending Stale main check dropped the name. The review then said the base PR
  "merged or closed", and the card looked ready.

## v1.338.0 · 2026-11-10

### Chat on the opened My tickets row

- **Added** On My tickets, the opened ticket's side column has **Chat** for every ticket. It opens the Ticket chat.
- **Changed** The Ticket chat's box is on until you end the chat. Your message starts its session, after 30 idle minutes
  too. Opening the chat starts nothing.
- **Changed** The Ticket chat puts a text you will paste elsewhere alone in its own message, so **Copy** takes only it.

## v1.337.9 · 2026-11-10

### Build it puts the ticket's folder on the plan's base

- **Fixed** After Build it, a ticket's folder is now on the base its plan names in its `Base:` line, for example
  an open PR's branch. Before, it stayed on main, and the session's tests could not compile.
- **Changed** The folder moves only when it has no tracked change. Untracked files stay. A plan with `Base: main`
  changes nothing.

## v1.337.8 · 2026-11-10

### One `PrKey` for the `repo#number` of a PR

- **Changed** Nothing changes for you, only the code. A PR's key is now parsed and built by `PrKey` in the core crate,
  in 60 places that did it by hand.
- **Changed** `push::split` and `push::key_of` are gone; each caller uses `PrKey`.

## v1.337.7 · 2026-11-10

### Fixed a rebase restarting the fix wait

- **Fixed** A PR that goes Fixing, Behind main, Fixing keeps its first start. The fix session now starts 10 minutes
  after the first entry into Fixing, not 10 minutes after the rebase.

## v1.337.6 · 2026-11-10

### Every crate asks `PullRequest` about a PR, not the row's text

- **Changed** Nothing changes for you, only the code. A PR's state and its job are typed values now, so a new state
  cannot be missed in a text match.
- **Changed** The review pass states moved from `reviews` to `core`, so `pr` names them as an enum with no `_ =>`.
  `PullRequest` answers `is_rebasing()`, `is_checking()` and the like, and a job's kind is parsed once from its id.

## v1.337.5 · 2026-11-10

### Start in my session names its record like every session

- **Fixed** Start in my session on a ticket now names the session `API-4725-orders-mine`, as other sessions are named. It was `api-4725-mine`, in lower case and without the repo.

## v1.337.4 · 2026-11-10

### The ticket board names a session PR Watch starts before its first turn
- **Fixed** A session PR Watch starts for a ticket now gets the board's name (for example `ORD-034-orders`) at once.
  Before, the name came after the first turn as a `/rename` line, once 6 minutes late.
- **Changed** The board's prompt hook (`ticketboard` 0.45.1) also matches the start prompt "Use the <skill> skill:
  let's work on KEY". It reads the stories once first, about one second, then sets `sessionTitle`.

### The ticket board names a session PR Watch starts before its first turn
- **Fixed** A session PR Watch starts for a ticket now gets the board's name (for example `ORD-034-orders`) at once.
  Before, the name came after the first turn as a `/rename` line, once 6 minutes late.
- **Changed** The board's prompt hook (`ticketboard` 0.45.1) also matches the start prompt "Use the <skill> skill:
  let's work on KEY". It reads the stories once first, about one second, then sets `sessionTitle`.

## v1.337.3 · 2026-11-10

### The missed-moves alarm no longer waits for Finishing on tickets that cannot reach it
- **Fixed** The health list no longer shows "Missed moves" for a merged PR whose ticket is Not yours, Waits or Done.
  Before, it expected Finishing after every merge, though only a ticket at PR open can reach it. A ticket at PR open
  still alarms after 10 minutes.

## v1.337.2 · 2026-11-10

### The session kind is one type in the core

- **Changed** Nothing changes for you, only the code. A session's kind (`review`, `fix`, `plan` and the rest) is now
  one type in the core, not text in seven crates.
- **Changed** Six crates no longer depend on the guard. Stored rows keep the same kind words.

## v1.337.1 · 2026-11-10

### A fix session can read the verify-changes skill
- **Fixed** A fix session can now read the verify skills. Before, its Read of `~/.claude/skills/verify-changes/SKILL.md`
  was refused as outside its folders, and it went on without the build and test rules.

## v1.337.0 · 2026-11-10

### One Start on the story row starts its subtasks and leaves the sprint as it is

- **Changed** On My tickets, Start sits on the story row only. One press moves the story to In Progress and starts
  its first subtask. The others follow one at a time, as before. Subtask rows have no Start and show their place:
  "1st", "2nd", "next".
- **Changed** The story's card has Stop while one of its subtasks runs. It stops that subtask, and no later one starts.
- **Changed** Start no longer moves a ticket of a future sprint into the active sprint. The sprint stays as it is.
  The card says so: "Start does it now, the sprint stays."

## v1.336.8 · 2026-11-10

### A ticket's first session moves it and its story to In Progress

- **Added** A ticket in To Do moves to In Progress at the next check after its PR Watch session starts. Start or
  Plan on its own both count. Its story moves too, if the story is in To Do. The same session moves nothing more.
- **Fixed** The "Work starts" row in Settings, Tickets, Jira moves did nothing since the Rust port. It works again.
  With the row set to "—" nothing moves.

## v1.336.7 · 2026-11-10

### Core: GitHub reads before it writes, and one type owns every call
- **Changed** PR Watch now reads a PR before it writes to it. It posts no push or rebase note on a merged or closed PR, and a rebase note is not posted twice.
- **Changed** A reviewer already asked is not asked again, and an approval is refused when the PR ended or its head moved. A review already dismissed is not dismissed again.
- **Changed** Every call to GitHub now goes through one type with one 60 s limit. The install check, the first-run screen and the update look waited 20 or 30 s before and wait 60 s now.

## v1.336.6 · 2026-11-10

### One list of what "it never reached GitHub" sounds like, and the merge's GitHub calls in `Github`

- **Changed** Nothing changes for you, except one case. A merge stopped with its check, because the check ran past
  its limit, is no longer shown as "Merge refused". It stays in Merging, and the next check tries it again.
- **Changed** `gh` and `git` failures are read by one list of words, not three. A 404 page that names a URL with
  "network" in it, or a 504, no longer counts as the network being gone.
- **Changed** A push stopped with its check is tried again at the next check. So is a reviewer asked while `gh` is
  missing. Before, both were kept as refused.

## v1.336.5 · 2026-11-10

### The reviews, reads, Jira states, settings, first run and tickets ask GitHub through `Github`

- **Changed** Nothing changes for you. Six parts of PR Watch now reach GitHub through the one `Github` type. They are
  the review pass, `prw read`, a Jira status comment's State column, Save's checks, the first run and a ticket's first
  PR.
- **Changed** Every call to GitHub has one limit, 60 seconds, and one wording when it does not answer: "gh did not
  answer in time". Save's checks, a PR's switches and a ticket's branch search had 20 or 30 seconds.
- **Changed** A comment that is gone already (a 404 on a delete) and a review dismissed already count as done.

## v1.336.4 · 2026-11-10

### A pass that ends with a comment verdict leaves one review, not two posts
- **Changed** A pass that ends with the comment verdict now leaves one COMMENT review on the PR. Its body is the triage text. The "Reviewed: nothing blocking from me." line and the separate triage note are gone.
- **Changed** The triage before it is removed. An old note is deleted and an old triage review is hidden. Approve and request verdicts, and a pass with no verdict, post the triage note as before.

### A finished handed change opens on My PRs
- **Fixed** My PRs no longer stops with "h.done.pushed.slice is not a function" once a change handed to the fix session is done. Its line reads "done: <what was done> · pushed".

## v1.336.3 · 2026-11-10

### Fixed twelve code-scan findings
- **Fixed** One small change you may notice. In Settings, a group's login row no longer takes keyboard focus, so `Delete` on it does nothing. Its × button still removes the login.
- **Fixed** The Phone code and the usage chart are marked as our own drawing by one `drawn` function, not `|safe` in two templates.
- **Fixed** Promise calls are marked `void`, the dialogs lose `autofocus`, and a test no longer reads a pattern that backtracks.

## v1.336.2 · 2026-11-10

### One `Github` type posts, replies, folds and changes a base

- **Changed** Nothing changes for you. A comment, a thread reply, a fold or a base change on GitHub now goes through one `Github` type
  in `prw-core`. It replaces three copies of the call.
- **Changed** A reply whose `gh` call was stopped with its check, timed out or lost its answer is marked unsure.
  It is read again before it is posted a second time.

## v1.336.1 · 2026-11-10

### An open My tickets group draws no line under it
- **Fixed** On My tickets, an open group no longer has a line across under it. Its vertical line under the chevron
  ends clean and no longer meets a horizontal line in a T. A closed group keeps its line.

## v1.336.0 · 2026-11-10

### My tickets groups a sprint by Jira status

- **Changed** On My tickets, each active sprint's tickets sit in one fold per Jira status, such as "Pending · 2" or
  "Closed · 10", in the board's column order. Folds up to Pending start open, the rest folded.
- **Added** Settings › Tickets has "Open groups up to" (`tickets.open_up_to`, default `"Pending"`) to pick where the
  open folds end. The statuses of the Jira moves lists now come in the board's order too.

### My tickets groups a sprint by Jira status

- **Changed** On My tickets, each active sprint's tickets sit in one fold per Jira status, such as "Pending · 2" or
  "Closed · 10", in the board's column order. Folds up to Pending start open, the rest folded.
- **Added** Settings › Tickets has "Open groups up to" (`tickets.open_up_to`, default `"Pending"`) to pick where the
  open folds end. The statuses of the Jira moves lists now come in the board's order too.

## v1.335.0 · 2026-11-10

### The My PRs page drops "Answer it in its box" and names the Mark status box

- **Changed** Nothing changes for you, only the docs. The My PRs page no longer lists "Answer it in its box", gone since `v1.329.0`.
  It says the status box of a teammate's comment reads "Mark".

## v1.334.0 · 2026-11-10

### `prw waiting` says what a PR still has to post or push

- **Added** Your sessions can now tell a reply that waits from one that is posted. `prw waiting <repo> <pr>` lists
  a line for each reply: "written, posts with the next push", "due, posts at the next check", "posted 15:08" or
  "unsure, read before it goes again". It also lists a staged push, a kept push note and a pass end that is not
  finished. A PR with nothing says "nothing waits". The word writes nothing.
- **Changed** `prw post-replies` says why it posted nothing, such as "1 reply was posted at 15:08, none is due",
  in place of "0 of 0 due replies posted". The fix, build, review and chat sessions may run `prw waiting`. The
  `pr-fix` and `prw-ticket-workflow` skills tell a session to run it before it calls a reply stuck.

## v1.333.1 · 2026-11-10

### The review lock and the triage note are PR Watch's words

- **Fixed** The review's progress line shows `@Transactional` and `List<Order>` as plain text. Before, a session's
  `--detail` or `--waiting` reached the lock unchecked, so `List<Order>` broke the drawing and `@Transactional`
  mentioned a user.
- **Changed** `prw review end-pass` writes the triage note's first line itself. It names the head (`abc1234`) and says
  "Nothing outstanding." when no thread of yours is open. The session's file goes under it.

## v1.333.0 · 2026-11-10

### The review lock opens what the review checked once it is done
- **Changed** Once a review has ended with a checked list, its lock on GitHub opens "What the review checked" and closes
  "How this review works". While it runs, and when nothing was checked, "How this review works" stays open.

## v1.332.5 · 2026-11-10

### Fixed a mark on you or on a story holding the PR

- **Fixed** A wait mark on you (`you`, your login, your GitHub name or its first word) now holds the merge as "held: your go".
  Before, only the word `you` did.
- **Fixed** A mark on a whole story (`--story`) now holds the PR of a sibling subtask too.
- **Fixed** A mark goes when its PR is merged or closed, and a story's mark when no PR of the story is open.

### Tickets folder moves to Settings Tickets

- **Changed** The Tickets folder field (`tickets_dir`) now sits under Advanced in Settings › Tickets, not Jira. The key and its meaning stay the same.

## v1.332.4 · 2026-11-10

### A failing required check of another's PR gets its investigation pass again

- **Fixed** A failing required check of someone else's PR now starts the failing-check pass (`prw review checks-start`)
  when Look into failing checks is on. Before, the full review was lined up first, so the pass never got a turn.
- **Changed** A short pass shows in the sessions list as `conflict` or `check`, no longer as `review`.

## v1.332.3 · 2026-11-10

### The tickets tests and the spot-checks moved into their parts

- **Changed** Nothing changes for you, only where tests live. The `parity_tickets*` and `parity_spotcheck` test files are now the `tickets/` folder and `cards_recency.rs`. No `parity_` file is left. No test changed.

## v1.332.2 · 2026-11-10

### The page shows the rules row, the worker question's cost and the last try again
- **Fixed** A repo's own Auto review switch shows in the Rules list again, as "Auto review switch on · Settings › Repos".
- **Fixed** Raising a queue past 4 workers asks with a cost line. It says "not known yet" until PR Watch keeps what a review used.
- **Fixed** When GitHub cannot be read, the cover shows the time of the last try, and each repo says why it failed.

## v1.332.1 · 2026-11-10

### My PRs are listed by their last activity on GitHub

- **Fixed** Your PRs are listed again by when GitHub last saw activity on them, newest first. Before, they were
  ordered by when PR Watch last changed their state. The check now reads `updatedAt`.

## v1.332.0 · 2026-11-10

### The pushes and reviews tests moved into their parts

- **Changed** Nothing changes for you, only where tests live. The `parity_pushes*` and `parity_reviews*` test files are now the `pushes/` and `reviews/` folders. No test changed.

## v1.331.34 · 2026-11-10

### A change closed with --no-code is no longer logged as a fix

- **Fixed** Nothing changes for you, only the log. A change closed with `prw change-done ... --no-code` now shows
  "Open → Agreed (agree)" then "Agreed → Done (edited)" in `state-machine.log`. Before, it also showed
  "Fixed locally", so it read as a fix. Its rider finding takes the same two moves.

## v1.331.33 · 2026-11-10

### Rebase now on a PR behind main with a green Stale main check

- **Fixed** A PR behind main now shows "Behind main" with its main commit and `Rebase now` even when the repo's
  Stale main check is green. Before, only a red or missing check filled them in.

## v1.331.32 · 2026-11-10

### The shared helpers of the parity tests move to common
- **Changed** Nothing changes for you, only the tests. The helpers of the parity tests now live in `common/`. Each test can then move next to its part. This is part 1 of 4, and no test moved yet.

## v1.331.31 · 2026-11-10

### A change closed with --no-code is done

- **Fixed** A change closed with `prw change-done ... --no-code` is now done, not fixed locally. Before, it stayed
  fixed locally until the PR ended, and `prw fixes-staged` refused it with "`git add` the fix first".

## v1.331.30 · 2026-11-10

### A Task under an Epic no longer waits for a Story

- **Fixed** A Task of yours under an Epic, beside a Story of yours under the same Epic, now gets its plan.
  Before, its row said "Waits for a subtask" and named the Story.
- **Changed** Only subtasks wait for subtasks. A subtask still waits for an earlier subtask of its own story, with the
  same words.

## v1.331.29 · 2026-11-10

### A "Jira has no way" line goes once its ticket is done or past the move's target

- **Fixed** A "Jira has no way from Verified on Dev to Ready to Test." line no longer stays on My tickets after the
  ticket is closed or has moved past the target. It goes at the next check.
- **Fixed** A line on a ticket still before the target stays as it was.

## v1.331.28 · 2026-11-09

### The tickets' Stages map draws every arrow straight across or down

- **Fixed** In a ticket's Stages popup, every arrow now runs straight across or down. Eight ran on a slant.
- **Changed** The layout check refuses an arrow on a slant on every map, the tickets' map included.

## v1.331.27 · 2026-11-09

### Fixed `prw review threads` hiding replies

- **Fixed** A review session now sees every reply in a thread, not only the first comment. `prw review threads` printed
  one line per thread; it now adds an indented `<author>: <text>` line for each reply.

## v1.331.26 · 2026-11-09

### A review recheck reads only what changed since the last review

- **Fixed** A private review that checks a PR again now reads only the new commits. Its `range:` line names
  `prw read pr <repo> <n> range <old> <new>`, which prints the changes between the two heads. Before, the session
  had no way to diff them and read the whole PR again.
- **Added** `prw read pr <repo> <n> range <old> <new>` prints the changes between two heads of a PR.

## v1.331.25 · 2026-11-09

### Fixed the review pass naming only the short repo to `gh -R`
- **Fixed** A review session now gets the full repo for `gh -R` (`owner/repo`, or `host/owner/repo` on Enterprise).
  Before, it got the short name, such as `auth`, and `gh` refused it. The `prw` commands keep the short name.

## v1.331.24 · 2026-11-09

### A Jira worklog, comment or new ticket is read first

- **Fixed** A repeat no longer posts twice to Jira. Logged time, a comment and a new ticket are read first, and
  only a missing one is sent.
- **Fixed** `prw jira comment` and `prw jira create` answer "Already there" with the comment's id or the ticket's
  key when a repeat finds it, and post nothing.
- **Fixed** A mark of logged time that fails to save is now a line in the actions log, not silent.

## v1.331.23 · 2026-11-09

### Fixed a reopened PR staying Closed and a lock dismissed by hand failing every sweep
- **Fixed** A PR you closed and reopened on GitHub comes back in its card at the next check, In review (Draft for a
  draft). A merged PR stays Merged.
- **Fixed** A review lock dismissed by hand, or with its review or PR gone, comes off the record at the next sweep.
  It logs one line. The sweep no longer fails on it, and PR Watch never edits a dismissed lock.

## v1.331.22 · 2026-11-09

### Fixed a waiting reply that never ended

- **Fixed** A reply waiting to be posted now ends when its thread is gone or resolved. The replies after it go up in
  the same check. A reply behind a newer teammate comment still waits for a new word, but holds no other reply.
- **Fixed** A PR that merges or closes no longer keeps an unposted reply, staged fixes or a push note. The daily
  clean-up forgets them with the PR.
- **Fixed** A push note that GitHub did not take stays kept, and the next check posts it. It was lost before.

## v1.331.21 · 2026-11-09

### Fixed closing a change that only redrafts a reply

- **Fixed** A fix session can now close a handed change that stages no code. `prw change-done <id> "<what you did>" --no-code`
  marks it done without a staged diff. It was refused with "nothing is staged" when the change only redrafted a reply
  with `prw comment`, so the change stayed open.

## v1.331.20 · 2026-11-09

### A review pass cannot mark a head it did not read
- **Fixed** A review pass now ends only at the head it started on. `prw review end-pass` refuses another `--head` and says
  which head the pass read. Before, a push during a pass could leave the mark and the comment links on a head the pass
  had not read.

## v1.331.19 · 2026-11-09

### Ask for reviewers asks the repo's whole group

- **Fixed** A new PR of yours now asks every member of its repo's reviewer group at once. You are left out. The
  Activity line says "asked the group <name>, N people". Set `reviewer_group` on a repo entry, or
  `default_reviewer_group` at the top, to a name from `groups`.
- **Changed** With no group set, nothing changes. One recent reviewer is asked in turn.

## v1.331.18 · 2026-11-09

### The devboard's Next build time comes from the runner's own pause

- **Fixed** A paused runner no longer shows the room time of an earlier pause. The Usage card said "Next build about 13:25"
  from 13:40, a time already past. A pause with no note of its own now shows when the runner looks next.

## v1.331.17 · 2026-11-09

### The chat's refusal line draws red

- **Fixed** A refusal in the chat thread now draws red, not grey like a status line. `.cht-note` came before
  `.cht-sys` in `dashboard/ui/chat/chat.css`, so the muted colour won. The order is swapped.

## v1.331.16 · 2026-11-09

### A review with several inline comments posts each whole

- **Fixed** A review post with more than one inline comment, such as one holding Helm braces `{{ }}`, no longer fails
  with HTTP 422. `gh api` mixed the `-f comments[][…]` fields of the comments up, so GitHub got a comment with no
  `position` or `body`. The review now goes up as one JSON body.

## v1.331.15 · 2026-11-09

### With Fully automatic on, the Jira move after a merge is made with no ask

- **Changed** With Fully automatic on, a merge moves its ticket in Jira by itself, whatever the move's How says in
  Settings › Tickets › Jira moves. There is no "Move it to ...?" question. With the switch off, each How works as before.
- **Fixed** A question asked before the switch was turned on is made as a move at the next check, to the status QA's
  note gives. A move whose row has no status stays unmoved.

## v1.331.14 · 2026-11-09

### The Not ready row shows only when something is open and names who holds the ticket

- **Fixed** A My PRs card with nothing open no longer shows the Not ready row. A comment you closed or answered was
  still counted as open work, so the row offered a fix session with nothing to fix.
- **Changed** While your own session holds the ticket, the row is one line, "<name> holds it", with no button.
  Otherwise it has one button, "Start a fix session", which starts one now.
- **Changed** The row no longer lists your sessions or offers "Give #N to it". That list held another ticket's build
  session. The "Send it there" move of a "not mine" comment is gone with it.

## v1.331.13 · 2026-11-09

### Fixed the day's line after a mid-day switch to auto (daily)
- **Fixed** Nothing changes for the app, only the dev board's Usage card. After a mid-day switch to auto (daily), the
  day's line now starts at what the builds used by then. Builds go on within about an hour, not the next morning.

## v1.331.12 · 2026-11-09

### The review pass map draws each arrow on its own line

- **Fixed** In a teammate PR's Stages popup, the review pass map no longer tangles. Start, pause, resume and "stop, drop"
  are short straight arrows between next-door boxes. Drop goes over the top, "done, stop, hung" under the row and "again"
  under that. Every label sits on its own arrow. Queued has a start dot.
- **Changed** The pass map is placed by hand in `crates/features/cards/src/picture/pass_layout.rs`, drawn and checked like
  the PR and ticket maps through one `Map`. The PR and ticket maps look the same.

## v1.331.11 · 2026-11-09

### A session reads from its own scratchpad folder

- **Fixed** A session can now read a file in its own scratchpad folder, with the Read tool or a reader command such as `cat`. Before, it wrote a file there and was refused when it read it back. A sibling session's scratchpad stays refused.

## v1.331.10 · 2026-11-09

### A plan or build session hands back a subtask with nothing to code
- **Fixed** A subtask that is only a walk or a check by hand is handed back with `prw own <KEY> "<why>"`. My tickets says
  "Your own task · <why>" with no button. PR Watch starts nothing on it, and the 4-hour reminder still comes.
- **Fixed** `prw own` on a story is refused: "own takes a subtask or a lone ticket".

## v1.331.9 · 2026-11-09

### A ticket session may make a script executable, list processes and check a script's syntax
- **Fixed** A ticket session may run `git update-index --chmod=+x <path>`, `pgrep -fl <pattern>` and `bash -n <script>`
  in its own folder. The guard refused them before, and each refusal left an Errors record.

## v1.331.8 · 2026-11-09

### Approved teammate PRs go to Quiet again
- **Fixed** A teammate's PR that is approved on GitHub, with nothing owed by the author, sits in Quiet again. So does a PR
  whose Comments-only pass left nothing open. A new push or a reply puts it back in Your turn.
- **Fixed** A PR that a rule in Settings leaves out sits in Not reviewed again, folded, and is never in Your turn.

## v1.331.7 · 2026-11-09

### The Stages map draws every arrow straight across or down

- **Fixed** In the Stages popup ("Where it is"), every arrow now runs straight across or down. Five ran on a slant.
  Fixing and Your call now have hand-drawn routes. Behind main and Conflicts with main join one arrow to the OPEN
  frame, as the old app drew it.
- **Added** The layout check refuses an arrow on a slant, so a new move between two boxes needs a route.

## v1.331.6 · 2026-11-09

### Fixed a pass lock saying "nothing to fix" with a finding in the review body

- **Fixed** A pass that posts its finding in the review body, with no inline comment, no longer ends its lock with
  "nothing to fix". The lock now counts that finding and shows `1 comment`.

## v1.331.5 · 2026-11-09

### A review session is told its folder is not a git checkout
- **Fixed** Nothing changes for you on screen. A review session now knows at the start that its folder is no git
  checkout. It names the repo in `gh pr view -R <repo>` and reads files with `prw read code` and `prw read pr`. Before,
  it failed on `gh pr view` and `git diff` first.

## v1.331.4 · 2026-11-09

### The review lock no longer shows a red macro box

- **Fixed** The review lock on GitHub no longer shows "The following macros are not allowed: phantom" under Ticket.
  The indent of Ticket's two lines used `\phantom`, which GitHub's math refuses. They are plain Markdown now.
- **Changed** The stepper is back across the top of the lock, six bars with their names and every gap equal. Under it
  an open fold, **How this review works**, lists the six steps as a numbered list.

## v1.331.3 · 2026-11-09

### Replies wait for their fix to be on GitHub

- **Fixed** A reply that speaks of a change is no longer posted when nothing is staged where PR Watch looks. `prw
  fixes-staged` refuses and says where to `git add`; the reply stays written.
- **Fixed** A branch that diverged from origin is refused with the reason, and its replies stay unposted.

## v1.331.2 · 2026-11-09

### Jira moves skip a ticket already at or past the target

- **Fixed** A ticket already at or past a move's target is no longer asked to move back. The board's column order
  decides. An open question goes away once the ticket moves on. A status the board does not list asks as before.
- **Fixed** An asked move reads the QA note again at each check and asks for Closed when QA cannot test it.

## v1.331.1 · 2026-11-09

### Rebase now works from Your call, and says the true state

- **Changed** Rebase now works on a PR in Your call that is behind main and has no staged fixes. It asks as usual,
  moves the PR to Behind main, and rebases it. The state table picks what follows.
- **Fixed** Rebase now no longer says "not behind main" for a PR that is behind. It names the card's state and what to
  wait for.
- **Fixed** The note "Auto-rebase is on: rebased at the next check" shows only where Auto-rebase will do it, never in
  Your call.
- **Added** The Your call row links the first open comment on GitHub, with "and N more" when there are several.

## v1.331.0 · 2026-11-09

### A review reads the PR's own files and all of its diff

- **Fixed** `prw read pr <repo> <n>` no longer cuts a long diff silently: it says "cut at 400 of M lines; read the rest with `prw read pr <repo> <n> diff 401`", and that word reads the next page, to "end of the diff".
- **Added** `prw read pr <repo> <n> file <path>` reads a file at the PR's head, fetched by PR Watch, so a file only the PR has can be read. A private review's first words name both.

## v1.330.2 · 2026-11-09

### A ticket on pr with no PR gets its PR

- **Fixed** `prw pr-staged` now opens the PR for a ticket whose step says pr while no PR is open, instead of answering "its PR is open, no second PR". It still opens none where a PR is open.
- **Fixed** `prw step <KEY> pr` is refused while the ticket has no open PR: "no PR is open; `prw pr-staged` opens it and moves the step".

## v1.330.1 · 2026-11-09

### A description edit is found by its PR number

- **Fixed** A fix session that edits a PR description from a folder other than the PR's own checkout no longer gets "the description is not edited yet" from `prw reply --description`. The edit is now also kept under the PR number given to `gh pr edit`.

## v1.330.0 · 2026-11-09

### Review passes name the mergeable state and the base PR

- **Added** A review session now sees whether GitHub can merge the PR and what became of its base PR. `prw review
  start-pass` and `prw review self-start` print two more lines, `mergeable:` and `base PR:`.
- **Added** The lines come from the picture of the last check, so they make no GitHub call. A picture not read yet
  says `unknown`.

## v1.329.0 · 2026-11-09

### A My PRs card in Your call says the call once, and its Fix step names who holds the ticket

- **Changed** A card in Your call reads "3 of 4 · your call" in its Fix step. The Not ready fold has one row, "2 fix
  sessions ended, 1 comment still open", owner You, that opens to the comment and carries Start a fix session beside the
  ›. "no session", "No session ›" and "Answer it in its box" are gone.
- **Changed** The status box of a teammate's comment reads "Mark", not "Open".
- **Changed** While your own session holds the ticket, the Fix step reads "3 of 5 · with ORD-012-orders", your
  session's full name. Hover on it says which fix session waits: "fix-ORD-012-orders-182 waits; it starts when your
  session lets go".

## v1.328.1 · 2026-11-09

### A ticket someone is on never gets a plan session, by any move

- **Changed** A ticket with a PR on it can no longer be moved into Reading or Planning. That holds for Start, the wait, a click and `prw state move`. The move is parked, and `actions.log` names the step and the rule. Before, only some senders checked.
- **Changed** `door::move_key` is private to core. Every move goes through `Call::send`, and a step can carry a rule that the door asks on each move into it.

## v1.328.0 · 2026-11-09

### The review lock shows one row per step, and PR Watch's own texts pass the writing check

- **Changed** The review lock on GitHub shows one row per step from the start. Each row has its bar, its name and what the step does. A skipped step says why.
- **Changed** The first open question in the lock's fold says `· checking now` after its source, in place of `Checking now:` before it. The writing check flags that colon.
- **Changed** The texts PR Watch posts itself on GitHub and Jira pass the writing check. A test fails when one has a sentence over 25 words. The search line of the fold now reads `Read all 3 changed files, 32 lines, for anything else, and found nothing new.`
- **Changed** The Ticket chat's prompt tells its session once to write by the `writing-std` skill, as the New ticket chat's prompt does.

## v1.327.1 · 2026-11-08

### A PR and a ticket share one machine trait

- **Changed** Nothing changes for you, only the code. A new `Machine` trait in `prw_core::door` holds what `PullRequest` and `Ticket` share. That is the table, the key, the kept row, the version and the door's call.
- **Changed** The two hand-built door calls of a PR and of a ticket are one `Machine::call`. A generic function would have saved no lines, since only these two types share the call.

## v1.327.0 · 2026-11-08

### A ticket is a type, part 2: Ticket holds a ticket's step and its moves as methods

- **Changed** Nothing changes for you. A ticket's step row and its moves now live in one `Ticket` type, not in free functions across eleven files.
- **Changed** The four door calls that write a ticket's step (`advance`, `press`, `move_as`, `wait`) share one `send`, and the Build it mirror is written once.
- **Added** A test builds a `Ticket` from a stored row and checks its key, step and version. It also checks that a click with another version is refused as stale.
- **Added** A test checks that no file outside the tickets crate names a `Step` or reads the step table by a free function.

## v1.326.4 · 2026-11-08

### A pull request is a type in the code

- **Changed** Nothing changes for you, only the code. A new `PullRequest` type holds a PR's key, stored row and
  state, and the actions on a PR are its methods.
- **Changed** `Ctx::row` and `Ctx::advance` are gone, and `flow::pick`, `takes` and `next` and `pr::id` became methods
  of the picture and the state. Six functions are now methods, and `Pr` states are named in no crate outside the
  pr and tickets crates.

## v1.326.3 · 2026-11-08

### A PR's and a ticket's messages are typed
- **Changed** Nothing changes for you. A PR's messages are the enum `PrEvent` and a ticket's are `StepEvent`, so a
  message word that is not in the enum does not compile. The tables, logs and stored rows keep the same words.

## v1.326.2 · 2026-11-08

### A fix session can load its own skill again

- **Fixed** A fix, check, conflict, plan or build session in "don't ask" mode was refused its own skill (pr-fix, pr-check, pr-conflict, pr-implement) and stopped at once. Its permission rule now has the name Claude Code gives the skill, `prw:pr-fix`, and the first message uses that name too.

## v1.326.1 · 2026-11-08

### A PR of yours in Fixing held by your own session is no longer parked

- **Fixed** While your own session holds a PR's ticket, the PR's Fixing says "Fixing · <your session>". It is no longer parked at
  70 minutes and raises no flow alarm. It reminds you after 4 hours, as other waits on you do.
- **Fixed** When your session stays silent for 10 minutes and the fix session takes the PR, the fix session owns Fixing again. Its
  70 minutes count from the take.

### A PR of yours in Fixing held by your own session is no longer parked

- **Fixed** While your own session holds a PR's ticket, the PR's Fixing says "Fixing · <your session>". It is no longer parked at
  70 minutes and raises no flow alarm. It reminds you after 4 hours, as other waits on you do.
- **Fixed** When your session stays silent for 10 minutes and the fix session takes the PR, the fix session owns Fixing again. Its
  70 minutes count from the take.

## v1.326.0 · 2026-11-08

### Docs sweep: the pr-review skill's claim time

- **Fixed** The `pr-review` skill said a claim lasts 2 hours. It now says 3 hours, as it has since v1.319.0.

## v1.325.1 · 2026-11-08

### A private review's end closes an agreed finding the pass no longer finds
- **Fixed** A private review's `self-end` no longer counts an open finding that was agreed before the pass and is not
  found by it. The finding is now done, so a fixed description finding stops holding the card.

### A session's screen opens in a big dialog

- **Changed** A session's screen opens in a dialog over the dimmed page, about 80% of the window, not in the side column. **×**,
  **Esc** or a press on the dimmed page closes it, and focus goes back to the link. The phone keeps the bottom sheet.
- **Changed** The side column and the ticket chat stay while a screen is open.

## v1.325.0 · 2026-11-08

### A session's name on My PRs opens its screen

- **Changed** A session's name on an opened My PRs card is now a link to its screen, view only. The card's sentence, the Not
  ready fold, the owner lines, the strip and a finding's call line all use it. The phone gets the link too.
- **Changed** The name's menu (`Switch to:`, `Stop telling`, `Tell again`) is a small `⌄` beside the name. With no other
  session to switch to, or on the phone, there is no `⌄`.

## v1.324.0 · 2026-11-08

### The plan reads Max 20x

- **Changed** The usage line names the plan with its multiplier from the login, such as "Max 20x", not just "Max".

### Session names start with the ticket

- **Changed** A new session is named from the widest scope to the narrowest, `<ticket>-<repo>-<PR>-<stage>`, such as
  `API-4790-accounts-171-fix` or `orders-202-mine`. Sessions sort by ticket, then repo and PR. Old sessions keep their names.
- **Changed** Build it starts a session of its own, `API-4934-trading-build`. It goes on in the plan's conversation, so it
  knows what the plan read. The plan's session stays, ended.

### Session names start with the ticket

- **Changed** A new session is named from the widest scope to the narrowest, `<ticket>-<repo>-<PR>-<stage>`, such as
  `API-4790-accounts-171-fix` or `orders-202-mine`. Sessions sort by ticket, then repo and PR. Old sessions keep their names.
- **Changed** Build it starts a session of its own, `API-4934-trading-build`. It goes on in the plan's conversation, so it
  knows what the plan read. The plan's session stays, ended.

## v1.323.0 · 2026-11-08

### A review that waits for its PR's session no longer parks the PR

- **Fixed** A PR In review is no longer parked at 10 minutes while its review pass is queued, running or paused.
  Health shows no Late row for it either. A queued pass has no time limit. Running (10 min) and Paused (15 min) keep theirs.
- **Added** A queued pass that nothing holds and whose session fails to start makes one record in Errors after
  10 minutes queued, once per pass.

## v1.322.0 · 2026-11-08

### A subtask's dot in the Stages popup is blue while its session runs

- **Changed** In a story's Stages popup, a started subtask's dot is blue while a plan or build session runs on it.
  A started subtask with no live session stays amber.
- **Added** `/api/map` sends `running` for each subtask.

## v1.321.0 · 2026-11-08

### Backups are kept 7 days

- **Changed** A copy of your Claude settings in the `backups` folder is now deleted once it is 7 days old.
  Before, every copy made before the switch went at the first start after it.
- **Changed** The clean-up looks again at each start, so a backup goes on its 8th day. The actions log names each
  backup it deletes. `prw install --old-files --dry-run` lists them and deletes nothing.

## v1.320.3 · 2026-11-08

### A PR of yours in Fixing with Auto-fix off waits on you

- **Fixed** With Auto-fix off, a PR of yours in Fixing says "Fixing · you". It is no longer parked at 70 minutes and raises
  no flow alarm. It reminds you after 4 hours, like every wait on you.
- **Fixed** Where Auto-fix off leaves open work to you, `actions.log` gets one line for the stay: "Auto-fix is off for
  this PR". It is not repeated at each check.

## v1.320.2 · 2026-11-08

### A PR of yours in Fixing with Auto-fix off leaves Fixing when nothing is open

- **Fixed** A PR of yours in Fixing with Auto-fix off now leaves Fixing at the next check once nothing is open.
  Before, it sat in Fixing until the app parked it at 70 minutes.
- **Fixed** An edit of the title, description, ticket or references on a PR of yours now gets its pass in any
  state. It starts at the next check. Before, a PR whose head was already reviewed got no pass.

## v1.320.1 · 2026-11-08

### Late moves rows name the real fix, and say when checks are Manual or the PR is parked

- **Changed** A Late moves row in Health now has a fix line of its own. While checks are Manual it says
  "Checks are Manual: press Check now in the header." Otherwise it names what moves that state on, for example
  Debating: "Press Check now. The review reads your session's answer at the next check."
- **Added** The row of a parked PR ends with ", parked HH:MM UTC". The park time is kept in a new column,
  `states.parked_at` (schema 12); a move out of the state clears it with the park flag.
- **Fixed** The old line, "Open the card that stays in this state.", named no action. It is gone for these rows.

## v1.320.0 · 2026-11-08

### A test ties the PR and ticket tables to their senders

- **Added** Nothing changes for you, only a test. `table_senders` reads the `pr`, `item`, `step` and `question`
  tables and the code that sends their moves. It names each row with no sender and each sender with no row.
- **Added** It found seven words with no sender, kept in the test's list with a reason: `fixes_staged_push`, `solved`,
  `new_head`, `push_held`, `change_asked`, `late` and `finished_late`.

## v1.319.1 · 2026-11-08

### The Health list no longer shows two false red rows

- **Fixed** After an update, Background reviews no longer turns red. The restarted server now works in its own
  folder, and the login check runs in the state folder.
- **Fixed** A teammate's PR with a failing check no longer gives a "State against the world" row.
- **Changed** The login fix, `Run claude auth login in a terminal.`, shows only when Claude says it is logged out.
  Any other failure shows its own words and `Open Logs.`.
- **Changed** A Health line that began on another day says its date, not only the time.

## v1.319.0 · 2026-11-07

### Docs sweep: using, reviews, install, troubleshooting and settings pages

- **Changed** Nothing changes for you, only the docs. The pages name `prw` where they named the gone script
  `pr-watch-ctl.sh`, for example `prw tables`, `prw events --follow` and `prw queue-order --auto`.
- **Changed** Reviews, Install, Activity, Errors and My PRs now match the app. Sessions run in their own host without
  tmux. `jobs/<id>` replaces the pass worktree. Errors live in `pr-watch.db`. A review claim lasts 3 hours.
- **Changed** The Settings pages use today's labels: `Host`, `Site`, `Model per kind of session`, `Read my plan's usage`
  and `Show What's new`. The `pr-review` skill says a claim lasts 3 hours.
- **Changed** The pictures of these pages and `states.svg` are not retaken here. No picture tool runs on this runner
  since `tests/browser.py` and `install.sh` went, and they are not drawn by hand.

## v1.318.0 · 2026-11-07

### Every text is checked before it is posted or saved

- **Added** Sessions now run `prw writing check <file>` on a text before they post or save it, and fix each sentence
  it flags. A file with older text is checked on the new text only.
- **Changed** The `pr-conflict`, `check-reference` and `diagnose` skills now say to write by the `writing-std` skill.

## v1.317.0 · 2026-11-07

### Docs sweep: Advanced, Configuration, How it works, Phone

- **Changed** Nothing changes for you, only the docs. They no longer mention the State folder or the LaunchAgent name
  in Advanced, which has only Update from branch since v1.273.0.
- **Changed** How it works says `prw serve` checks by itself and the old LaunchAgent is removed. The Phone page names
  `prw`, not Python, in the macOS network question.
- **Changed** The pictures `settings-advanced.png`, `settings-general.png` and `phone.png` are not retaken here.
  No picture tool for them runs on this runner, and they are not drawn by hand.

## v1.316.0 · 2026-11-07

### The page can watch a session, part 2: the viewer

- **Added** In Sessions, a session's name is now a link. It opens the session's screen in the side column, where the ticket chat opens, and on a phone in a sheet over the lower half. It is view only.
- **Added** The screen reads again every 2 s while it shows, in Claude's colors. An ended session shows its last screen greyed. `×`, `Esc` or the same name closes it.
- **Changed** The page loads its vendored `htmx` when the first screen opens. Opening a ticket's chat closes the screen, and the other way round.

## v1.315.0 · 2026-11-07

### The page can draw a session's screen in its colors, part 1: the card

- **Added** Nothing shows in the dashboard yet, the next parts add the viewer. `prw serve` now answers `/session/<id>/screen` with
  the session's screen as HTML, with its colors, bold, dim, italic and underline.
- **Added** The card asks for itself again every 2 s while the page is visible. The phone's address gets it too, and it has no way to type.
- **Added** An ended session's card shows its last screen greyed, with "Ended 14:02 · last screen". The host keeps that screen in
  `sessions/<id>.screen`, and the daily step deletes it after "Keep logs for N days".
- **Changed** `prw screen --json` also gives `ansi`, the screen with its formatting.

### Settings fields: a wash under the pointer, a thick line while you type

- **Changed** A field and a dropdown in Settings get the faint wash the rows have when the pointer is on them. Their
  line stays grey. While you type, the line is thicker and in the theme's accent, with no box. Before, a dark rounded
  box with a green line showed on hover.

### A box that is off greys what it controls

- **Changed** With "Read my plan's usage", "Working hours" or "Resume" off, the figures, names, pickers and time fields
  they control go to half strength and take no click. The "?" still opens its help, and the line that says how to turn
  the read on stays bright. Before, only the pickers dimmed.
- **Fixed** Resume's Gap and "Outside the hours" now wait for their box too. They are greyed while it is off.

### Mark closes a teammate's comment again

- **Fixed** A comment you mark Done or Not relevant in its menu is closed: it leaves the card's open comments and their
  count, and the PR no longer goes back to Fixing for it. Before, the mark was kept and nothing read it.
- **Fixed** A review's own text that only comments (GitHub cannot resolve it) is settled once your session said "not
  changed" and its reply went up. Before, only an approving review's note could be settled so.

### A story's card says each thing once

- **Fixed** A story no longer has a Resume of its own, at the top and again at the bottom. Each subtask keeps its own
  Start or Resume in its line.
- **Fixed** The story's PR line counts a PR that PR Watch merged itself as merged: "6 PRs merged", not "PRs open · 2 of 6
  merged".
- **Changed** The story's top line shows its subtask in work, with the key ("API-24: its session ended. Resume goes on
  from its plan."), and nothing when no subtask is open. It no longer says "No session on it" for a story.
- **Fixed** A closed subtask always says "Nothing left", and no line puts a full stop before the dot of "· 1 comment".

## v1.314.0 · 2026-11-07

### Settings checkboxes have a thin grey line and light up under the pointer

- **Changed** Every checkbox in Settings, ticked or empty, has one thin grey line. Only the tick is green.
- **Added** The row under the pointer gets a faint wash and a hand. On a checkbox row it covers the box, the label and the
  "?". On a repo in Repos it covers the whole row, which opens the repo.

### Read my plan's usage is a checkbox row like the rest

- **Fixed** In Usage, the box "Read my plan's usage" sits left of its own title, with your plan's numbers under it. It
  used to stand alone under the "Spend less" line.
- **Fixed** The "Spend less" line has its "Model per review ›" link again, to the model and effort per kind.

## v1.313.2 · 2026-11-07

### A stopped ticket's Stages no longer runs blue

- **Fixed** In a ticket's own Stages, the "now" box is blue only while a session is on the ticket. When its session
  ended or you stopped it, and My tickets shows Resume, the box no longer says it runs.

### A subtask Jira closed shows Done in Stages

- **Fixed** In a story's Stages, a subtask Jira has closed now shows a green check and "Done", even if PR Watch never
  started it. Before, it read "not started" with an empty ring.

## v1.313.1 · 2026-11-07

### A delivered ticket shows Done as finished

- **Fixed** In Stages, a ticket that reached Done now ends green, with "5 done · Done" and no "now" or "to go". Before,
  its Done step showed amber, as if it still waited.
- **Fixed** In a story's Stages, each delivered subtask has a green check, not an amber dot.

### A red Stale main counts once

- **Fixed** A red Stale main on your PR is now one pill. It no longer adds a second pill, a failed mark after the
  title or a Re-run. A real failing check still shows next to it.

## v1.313.0 · 2026-11-07

### The running review card has one look

- **Changed** A running review on Reviewing now looks calmer. The bar has four sections called Get ready, Read, Find and
  Finish. Each fills as its steps finish, and the running step is blue.
- **Changed** One line of facts sits under the title. It holds the actions, model, session, seen, waited, head and
  checks. **What it did** and **Stop** follow in one row. The title, facts, bar and step list start at one column.
- **Changed** The card uses two weights and three sizes. The byline says just "Reviewing", and the running step says
  "working" with no count.

### Settings: every toggle is a checkbox, in one column
- **Changed** In every Settings section, the toggles are checkboxes like IntelliJ's: a dark box with a green tick, then the label, then the "?". Rows stand closer together, 29 px apart, in one column at any width. This replaces the two-column boxes of the last release. A group title has a thin line running right from it. A click on the label flips the box; the "?" does not. Keys, defaults and saving are as before.
### Settings: a repo opens from its whole row
- **Changed** In Settings › Repos & rules, a click anywhere on a repo's row opens its details, and a chevron at the left shows it. The "..." button is gone. The Auto review switch is still its own control and never opens the card.
- **Fixed** "Stop watching <name>" is a red button on one line under the fields, as it was before the move to Rust. It still waits for Save and asks nothing.
- **Fixed** An error on the Auto-rebase check opens the repo's details, as one on the short name, host or folder does.

## v1.312.1 · 2026-11-07

### Settings: a group's switches are boxes, two to a row on a wide page
- **Changed** In Settings, each group of switches (Automation, Updates) shows every switch as a box. The name and its "?" sit at the left, the switch at the right. On a wide page two boxes sit in a row, left then right; on a narrow one each box takes the whole row. A click anywhere in a box, except the "?", flips its switch.
### Automation: the switches under the fold sit under the same three headings
- **Changed** Under More options, Settings › Automation now has the same three headings as above it. Your tickets: Finish in Jira, Ask for reviewers. Your PRs: Post every reply, Ask again after fixes, Solve conflicts by itself. Teammates' PRs: Suggest conflict fixes, Look into failing checks. No switch, default or word changes.

## v1.312.0 · 2026-11-06

### The Rust source moves from `rust/` to `crates/`
- **Changed** Nothing changes for you. The source now has the usual Rust layout: `Cargo.toml` and `Cargo.lock` at the
  repository's root, and the parts under `crates/`.
- **Changed** The release build, the CI workflow and the docs name the new paths. A test fails when a file outside
  `crates/` names `rust/` again, or when `cargo metadata` at the root does not list the five parts.

## v1.311.0 · 2026-11-06

### The old Python app is gone from the repository

- **Changed** Nothing changes for you. The app has run `prw` since the switch; the repository no longer keeps the Python it replaced, its tests or the old `skills/` folder.
- **Changed** `bin/release.sh` cuts a release without Python. It checks the version and `CHANGELOG.md`, tags, pushes and runs `gh release create`.
  It no longer retakes the README pictures, and its default test is `cargo nextest run` in `rust/`.
- **Changed** The root installers, `launchd/`, and the docs that named them now point to `prw install` and `prw uninstall`. `ARCHITECTURE.md` and `docs/development/README.md` describe the Rust code.
- **Added** `python_gone.rs` fails when a `.py` file outside `dev/`, a `skills/` folder, or a name of a deleted file in the docs comes back.
  `release_cut.rs` tests the release cut, and `page_rules.rs` keeps the page's rules for colours, the server and htm templates.
- **Fixed** `prw serve` no longer lists `ui/updatejobs/updatejobs.css`, a file that does not exist.

## v1.310.5 · 2026-11-06

### My tickets in Rust: the rows, the sprint note and the Start button say what the old ones said

- **Changed** My tickets reads as it did, row by row. A sprint's note counts its subtasks, as in `ends Mon 9 Nov · 3`.
  The story carries the Start button, not its subtasks. Your own rows show your Jira name as assignee.
  A To Do ticket of a future sprint says when it starts by itself.
- **Changed** A sprint's group id is the sprint's number, `active:42`, not the number with its name. Each row's side
  column carries the story's decisions in `side.decisions`. The tab's own `decisions` list is gone, as the page never read it.
- **Fixed** A ticket's `stage` is sent only when it has one, as the old app sent none.

## v1.310.4 · 2026-11-06

### After a push, a card reads as it did in the old app
- **Fixed** A pushed PR's card now says "Reviewed at fe20000" with the head cut to 7 letters, and a new PR that
  waits for a worker says "New PR by <name>", not "Waits for a free worker".
- **Fixed** A review session of another's PR is named `review-<repo>-<PR>`, with no ticket in it, as before.
- **Fixed** A review pass edits its lock twice on GitHub, the first status at once and the final one, then
  dismisses it.

## v1.310.3 · 2026-11-06

### The header's check buttons, the update line and Activity say what the old ones said

- **Changed** The header's check buttons are back, with manual, 1 min, 5 min, 15 min, 30 min and 1 h.
  `/api/summary` sends `interval` and `presets` again.
- **Changed** The update line shows only while a newer release is on offer, as before.
- **Changed** Activity filters by `config`, `guard`, `review` and `update` again. The check's own "checked N repos"
  line is gone from it, and the Settings log's changes are back.

## v1.310.2 · 2026-11-06

### Rust moves a ticket to Pending only after its session opened the PR
- **Fixed** An open PR of yours on a ticket no longer moves the ticket in Jira by itself. The move to Pending
  waits until PR Watch's session on the ticket reports its PR (`step <KEY> pr`), as in the old app. The row asks
  first when Settings › Tickets › Jira moves says Ask me.

## v1.310.1 · 2026-11-06

### Rust starts the private review of a PR of yours it has not met

- **Changed** A PR of yours that PR Watch meets for the first time, a draft too, gets its private review by itself.
  They start one at a time, newest first. The card says "Private review runs", and the merge line says
  "waits for its private review".
- **Fixed** A PR of yours in Fixing or Conflicts with main no longer waits unreviewed. Its review starts once no
  session works on it.

## v1.310.0 · 2026-11-06

### Time worked is logged on Jira subtasks by PR Watch itself
- **Added** A subtask now gets a Jira worklog for each session that worked on it, so the move to Pending works.
  Plan, build, fix, check and conflict sessions all log. The time is the session's span minus every stretch of over
  15 minutes with no turn. A fix session splits its time over the PRs it pushed. A story gets none.
- **Added** `prw jira worklog <KEY> <time> [--comment <text>] [--started <time>] [--dry-run]` logs time by hand. The
  time is `90m`, `1h 30m` or seconds.
- **Changed** A move Jira refuses with a 400 now names the fields it needs, such as "Time spent", in Errors and
  on the command line.

## v1.309.1 · 2026-11-06

### A PR of yours behind main is rebased at the first check and pushed with a lease

- **Fixed** A PR of yours that falls behind main is now rebased and pushed by the next check, with Auto-rebase on.
  Before, `prw` did not see it was behind until its own clone existed, so it pushed nothing.
- **Changed** The trial merge now makes the repo's clone at the first check. It judges only PRs on the default
  branch, as the old app did. A PR on another branch keeps GitHub's answer.
- **Changed** Right after `prw` rebases a PR, a reviewer with a comment still open is asked to review again.
  The old app did the same.

## v1.309.0 · 2026-11-06

### The parity run compares a local git remote

- **Added** Nothing changes for you, only a test tool. A parity scenario can now carry a git repo (`tests/parity_git.py`) with the PRs' branches and a main that moved on. The run lists the remote's refs after each app. A push, a rebase or a force push shows as a difference. The scenario `parity-git-rebase` found two. `prw` does not rebase a PR behind main, and it starts a conflict session where the old app does not.

## v1.308.4 · 2026-11-06

### Health lists the checks the old app listed, with their ids

- **Changed** Health shows a line per repo and per host (`repo:<name>`, `login:<host>`), and `config`, `state`,
  `background` and `updates`. Its answer carries `ok`. The Watcher line is gone, as `prw serve` is the watcher.

## v1.308.3 · 2026-11-06

### The parity run reads the screens, My tickets with a fake Jira and a second check after a push

- **Changed** Nothing changes for you, only the test kit. `tests/parity_run.py` now also compares Settings' data,
  Activity, the panel, Health and My tickets. It runs a second check after a push too.
- **Changed** A fake Jira (`tests/fake-gh/fakejira.py`) answers both apps over HTTP. It lists every call that
  changes Jira. The run found seven groups of differences. Each has a Rust item in the queue.

### A PR rebased by hand leaves Behind main at the next check

- **Fixed** A PR in Behind main or Conflicts with main now leaves it at the next check once GitHub shows it level
  with main. Before, only the rebase job's end freed it. When your own session held the ticket, that job never
  ran, so a PR you rebased yourself stayed parked at Behind main.

## v1.308.2 · 2026-11-06

### A failing-check or conflict pass shows as itself and ends at its end word

- **Fixed** A failing-check or conflict pass on a teammate's PR no longer looks like a review stuck at Get code. Its card
  in Reviewing now has no review bar, and a queued one reads "Investigating its failing checks" (or the conflict
  words).
- **Fixed** `prw review checks-end` and `prw review conflict-end`, also with `--none`, now end the pass at once. The
  card leaves Reviewing now and the worker is free. Before, the pass ran on until its session went idle.
- **Fixed** The log names what closed an idle review window for a short pass: "replaced by the failing-check pass" or
  "replaced by the conflict pass".

## v1.308.1 · 2026-11-06

### A teammate's reply in an old thread is shown and counts as new

- **Fixed** A teammate's reply in a thread we answered is now shown to the fix session with who wrote it and when.
  It is told once, and an old word no longer covers it. `prw open`, the message to a session and the card's Send print the
  first comment and the last three.
- **Fixed** A reply to a comment the session has not read is refused with one line saying so. `prw ack` allows it.
- **Fixed** `prw not-mine` takes a comment's id (or `c<id>`), kept as "not changed" with nothing posted.

## v1.308.0 · 2026-11-06

### Your session that holds a PR is told what waits on it

- **Added** When one of your sessions holds a PR's ticket, it gets each new comment once, with its text. The message
  gives the words to answer: `prw ack`, `prw not-mine` or `prw reply`. The card says "held by <session>, since
  <time>" and "told <time> · no answer".
- **Changed** If the session gives no ack, reply or not-mine for 10 minutes, the fix session takes the PR. It never
  does while your session waits at a prompt.

### A quiet review is slow and stuck at the old times

- **Fixed** A review that goes quiet shows "slow" after 5 minutes and "stuck" after 10 again, not after 2 and 5. A
  card's age turns amber after 3 hours again, not after a day.

### Fix, check and build sessions load the build-and-test rules

- **Added** The shipped skill `prw-verify-changes` holds the general rules for a build or a test run. Run the smallest
  sufficient check once, into a log of its own. Read the log, not the exit code. Start no second run at once.
  An update installs it beside your other skills. Your own `verify-changes` loads it first and keeps what is only true
  for your repos.
- **Changed** The fix, check and build sessions may load `prw-verify-changes` and your `verify-changes`. The pr-fix,
  pr-check and pr-implement skills point their test step at them. Sessions already running keep their old list.

## v1.307.4 · 2026-11-06

### A fix session reads the code-style-rules skill
- **Fixed** A fix session on a Java PR can now read the `code-style-rules` skill. Before, the guard refused it as
  outside the session's folders, so the fix went on without the team's rules. Writes there stay refused.

## v1.307.3 · 2026-11-06

### A running review card shows its step, time and actions again

- **Fixed** The card of a review that runs shows its time, its action count, the model line, the step list and "What it
  did" again, and its heading no longer ends in "step 3 of 6".

### A PR of yours says on its card what the old app said

- **Changed** The merge line on a PR of yours shows only while Merge is on. It says "waits for an approval" before the
  private review, as before the switch.
- **Fixed** A failing check reads "build failed" with the check's name, and an open comment reads "2 comments open". Both
  name you as the owner while Auto-fix is off.

## v1.307.2 · 2026-11-06

### A card names your session on its comment lines while it holds the ticket

- **Fixed** While your own session holds the ticket, the card's comment and finding lines under "Not ready" name that session, for example "ORD-028-orders", with "holds the ticket, this round is its". They named PR Watch's idle fix session before, though that session was told nothing new and the round was not its.

### A subtask's Move and Not now have room under the first row

- **Changed** The question row of a subtask, "You: its PR opened. Move it to Done?", with Move and Not now, no longer sits tight under the line above: the buttons start 7 px under it, as far as the words of any other line.
- **Changed** Every subtask line is now one height, with or without a button, and a cut title keeps 10 px from its status.

### The README pictures are taken again

- **Fixed** Nothing changes in the app. The release's README pictures failed since v1.303.0 and stayed old. The pictures script waited for a PR card that the page now draws as a one-line row. It now waits for the row.
- **Fixed** The `my-tickets` picture waited for a gallery state that was renamed, "a story opened: its subtasks in its card". It now uses the new name.

### Settings › General: one left edge, a bar at the bottom, a line you can see

- **Fixed** The custom minutes field in "Merged PRs stay for" shows the grey example "custom". The bar with Undo last save
  sat mid-pane with empty room under it. It now ends the sheet, and "Config file" names the path above it.
- **Changed** A typed value (Title, minutes, Keep logs) starts where a dropdown's word, the switch and the tiles do. The
  sidebar has one left edge for the chosen section, Take the tour, Re-run setup and Uninstall. Reduce animations' switch is
  level with its name.
- **Changed** A typed field has a thin solid line, a pick keeps its dotted one. The typed line reaches 3:1 against the
  panel in every theme. On hover and focus the line or box takes the theme's accent (green in Spring, amber in
  Steampunk). Both number fields show their arrows only on hover and focus. The title you rename in the header uses
  the same line.
- **Changed** Mode's chosen segment wears the theme's accent, as the sidebar and the tiles do, not blue. The page's fold
  on General is called "More options"; the sidebar keeps "Advanced".

## v1.307.1 · 2026-11-06

### A subtask line gives the title more room, steps in under its story and has a one-line head

- **Changed** The status and button columns of a subtask line fit their content, so a long title shows about 38 characters in the left column, not 28. A line with no button takes no width.
- **Changed** A subtask steps in under its story's key, so the nesting reads.
- **Changed** The head is one line: "Subtasks · 4 · 1 closed". A Jira move's Move and Not now moved to the second row, beside the question they answer.

### A subtask line keeps one row and its buttons at the far right

- **Changed** The buttons of a subtask line now sit at the card's right edge, after the status, not before it. A line with none keeps the column empty.
- **Fixed** In the app's left column a subtask line stacked its status and button under the title. It now keeps one row, with a long title cut by an ellipsis, and stacks only in a card under 420 px.
- **Fixed** The label of a small button (Resume, Start, Build it) sat about 1 px above the middle. It is centred now, in every small button.

### A ticket whose PR merged long ago no longer gets an "Its session ended" record

- **Fixed** A ticket whose PR merged days ago no longer shows "Its session ended", gets no record in Errors and is
  not started again. The ended check only saw PRs PR Watch still keeps, and a merged PR goes after a day.
- **Changed** The check now notes the ticket when it sees one of your PRs merged (`ticket-merged`). Plan by itself and
  Start count that note as a PR, so a delivered ticket is left alone.

## v1.307.0 · 2026-11-06

### The first check releases a hold the old Stale-main guard left standing

- **Added** On its first check of a repo, PR Watch dismisses a change request the old Stale-main guard left standing on a
  teammate's PR ("released: the Stale-main guard left pr-watch"). A teammate's PR is no longer blocked for ever after the switch.
- **Added** The same check folds away a released hold, a released review lock or an old note of the guard. It never touches
  a finding, another reviewer's request, a hold on top of your own change request, or a hold under a running review.

## v1.306.0 · 2026-11-06

### Watcher rules in Rust: the network pause, stuck checks, Errors reports and update looks

- **Added** Nothing changes for you until the Rust app replaces the old one. Then a drop of GitHub or Claude under a minute shows nothing. A longer one shows the pause once.
- **Added** A review pass the network drop cut off is paused as Pause pauses one. It goes on first, in its own session, once GitHub answers.
- **Added** A check that runs past its limit now ends the `gh` and `git` commands it started. The next check starts clean.
- **Added** Five more problems reach the Errors panel. They are a reviewer GitHub would not take, a rogue session, and a missing Claude Code while Automatic review is on. Also a failed reference repo fetch and a step the guard refused a session. The fetch record closes when it works again.
- **Added** Two repos that fail with the same cause, such as gh logged out, send one notification, not two.
- **Added** A repo whose read keeps failing is one line in `actions.log`, said again after 30 minutes. One more line says when it works again.
- **Added** The phone switch writes `phone access on` or `phone access off` to `settings.log`.
- **Added** A quick look every 5 minutes asks GitHub whether the release list changed. A release published minutes after the last look is offered within minutes.
- **Added** A checkout update that finds an edited skill file keeps a copy in `skill-edits/<time>/` and goes on. The Errors panel and a notification say so.
- **Added** A checkout updates from the branch in Settings, `update_branch`. It fetches that branch and installs the releases in its history. Empty, it uses the branch it tracks.
- **Added** Two syncs of the reference repos never run at once. `prw paths` also lists these files. They are `checkouts/tickets/`, `looked-repos.json`, `skill-edits/`, `refs.json.lock` and the database's `-wal` and `-shm` files.
- **Changed** A `config.json` that does not parse leaves the running app on the last good one, not on an empty list of repos.
- **Changed** A repo name such as `api.v2` becomes `api-v2` in a session name, because tmux refuses `.` and `:`.
- **Fixed** Nothing changes for you, only tests. The tests for asking reviewers, a missing Claude Code and the quick release look set up a world that could not pass. Each now sets up what it needs.

## v1.305.2 · 2026-11-06

### A PR with no checks shows no check dot

- **Fixed** A PR with no checks shows no check dot again, as before the switch to `prw`. It showed a green dot.
- **Changed** `prw` now sends the check state in the page's words, `green`, `red`, `running` and `none`, not `success`, `failure` and `pending`.

### A subtask's buttons are one column at the right

- **Changed** The buttons of a subtask line (Resume, Start, Build it, Move, Not now) now sit in one column at the right, just left of the status, the same place on every line. A line with none keeps the column empty.

## v1.305.1 · 2026-11-06

### Your session's answer to a finding wakes the private review

- **Fixed** A finding your session answered stayed in Debating with nobody to read the answer. The PR is now In review first, and a private pass starts. Its start lines name the finding with the answer and ask for the review's verdict.
- **Fixed** The fix session is no longer told a finding that is in Debating again and again. A PR with such a finding is never picked to merge.
- **Changed** A pass that ends without a verdict is not started again for the same answer. The finding stays in Debating, and the card says so.

### A Task under an epic is a lone ticket for Jira moves

- **Fixed** A Task whose parent is an epic was read as a subtask of that epic, so PR Watch wrote nothing to it. Its merge now takes the story row, so it moves, or asks, as Settings says. A ticket whose status comment says QA cannot test it goes to Closed, never Ready to Test.
- **Fixed** The ticket workflow skill now says the same for a ticket that QA cannot test.

### A subtask's own button shows on its line

- **Fixed** Resume, Start and Build it were missing on a subtask of a story. Its row gave the button, but no screen drew it, so a subtask whose session ended could not be resumed.
- **Changed** Each subtask line in the story's card now shows its own button after its words. A press acts on that subtask.

### A finding the review has not settled keeps the card from saying ready

- **Fixed** A PR with an open, asked, debating or agreed finding of the private review read "Ready to merge · all clear". The fold with the finding's mark box stayed shut. The card now counts those findings, reads Not ready and lists them. A finding sent to you counts under your call.
- **Fixed** The Merge step on the card waits for those findings too.

### A double-click renames the title in the header

- **Added** A double-click on the title at the top of the dashboard turns it into a field. It keeps the title's font and size, with a dotted line under it. What you type shows as the title.
- **Added** Enter saves, as Settings › General › Title does, so Undo last save works. A click away saves too. Escape puts the old title back. An empty title changes nothing.

### Every dangerous action asks first

- **Added** Seven buttons now ask before they act, each in one plain line that says what goes and whether it can be undone.
  They are End it on the Sessions sheet, Stop on a My tickets row, Auto-merge and Auto-rebase when turned on, and × on Your instructions.
  The others are Uninstall PR Watch and Delete a preset. Turning a switch off asks nothing.
- **Changed** Uninstall PR Watch is one red button in Settings' sidebar. One press opens the dialog, with Keep my settings in it. The fold is gone.
  Delete and Hide on a preset ask in Settings' own dialog, no longer in the system's.

### Next skips the PRs you have seen, and new ones carry a green New label

- **Changed** After a round ends, Next stays away until two or more PRs are new. A PR a finished round passed is seen, also when you skipped it or it got a new push. One new PR beside seen ones has no Next.
- **Added** Each new PR in Ready for your approval and Your turn has a small green New button by its title. It reads Mark seen under the pointer; a click makes the PR seen and Next's count follows. Before the first round, a PR is new when it was opened in the last 24 hours, whatever was pushed since.

### A fix session does not start or work beside the ticket's own session

- **Fixed** Set aside and Keep on leftover files started a fix session while your own session held the ticket. The review round was done twice. They now clean the copy and move the PR on. The fix session starts once your session is gone. The card's start word still starts one.
- **Fixed** A running fix session kept hearing every new comment of a PR whose ticket your session had taken. It now hears nothing new while your session holds the ticket.
- **Fixed** A teammate's comment your session had already given a word came back to it with every new item. The automatic telling and the reminder now leave it out. The card's Send still sends it.
- **Added** `prw not-mine` takes a comment's id, to hand a teammate's comment back with a reason. Nothing is posted. The fix skill also says a reply on GitHub never names a session.

### A PR of yours first met starts with Auto-fix and Auto-push off

- **Fixed** A PR of yours that PR Watch meets for the first time now has Auto-fix and Auto-push off. Its card shows
  both for you to turn on. Before, the Rust app turned both on, so a fix session could start and push by itself.
- **Changed** A switch you turned on or off by hand is kept. The global Enable Auto-fix stays on by default.

### A ticket Jira shows as deployed or verified is not "Its session ended"

- **Fixed** A ticket in Verified on Dev whose plan session had ended showed "Its session ended" in amber, with Resume. The same held for any status named "deployed" or "verified". Its PR had merged before PR Watch kept PRs, so only the status said it was delivered. Such a ticket now stays quiet, like one in testing.

### A session the ticket board opened holds PR Watch's fix session off its ticket

- **Fixed** PR Watch no longer starts a fix, rebase, conflict or check session on a ticket's PRs while your session
  for that ticket is open. Before, a session named `ORD-028-orders` was missed. Its name carries the story's title
  number and no ticket key. That number now counts. The hold ends when the session closes.

### A PR stuck on leftover files says where to act

- **Changed** A PR in Your call because its fix session could not start, or its rebase stopped, over unsaved leftover files said "Answer it in its box". There is no box.
  Its card now reads "Leftover files block the fix" (or "the rebase"): "Set aside or Keep, in the ⋯ menu". Other reasons keep their words.

### Throw away is now Set aside, asks first, and keeps the files

- **Changed** The card's "Throw away" for leftover changes of an earlier session is now "Set aside". It asks first: "Set aside 3 leftover files of orders#180 and start the fix on a clean copy? They are kept in a git stash until the PR merges." The files are listed in the box.
- **Fixed** Throw away deleted the leftover changes for good. They are now saved first in a git stash in the PR's copy (`pr-watch: orders#180 leftovers <time>`), and dropped when the PR's copy is removed after the merge.

### One-line fields in Settings and setup are a value on a dotted underline

- **Changed** A text, number or hour field has no box and no fill, only a dotted underline like the dropdowns. Hover or click in it and a soft box appears.
  Control text is 14 px again. The search and a box of several lines keep their box.
- **Added** An empty field shows a grey example, such as your-company.atlassian.net for Site. A click anywhere on a row's value side puts the cursor in its field.

## v1.305.0 · 2026-11-06

### A ticket whose session ended is started again once, then yours

- **Fixed** A ticket whose plan or build session ended without your Stop was left with no row words and no button. Its row never said so.
  With Plan by itself on, the check now starts that session again once, in the same conversation.
- **Added** After a second end the row says "Its session ended" in amber and offers Resume, and Errors holds one record naming the ticket.
  Resume goes on from the same conversation, clears the record and gives the session its one start again.
- **Changed** A ticket Jira shows in testing or Done, one that is not yours, and one whose PR merged get none of this: no words, no amber, no record, no start again.

### Review words: verdicts, criteria, rechecks and a report that reaches the story's session

- **Added** Every message to a story's session now carries the state of the story's PRs under it, for example `#167 1 finding`. A report from a private review reaches that session in one line: `ORD-5 review of #167 reported: ... (record <id>)`.
- **Added** The review has a word for its verdict on your session's answer: `prw review settle <repo> <pr> <id> agreed`, `"not a problem"`, `"left as is"`, `round` or `repeated`. The third round, or a position said again, sends the finding to Your call.
- **Added** A private review keeps the ticket criterion by criterion (`acs`), and the My PRs card shows the table. A recheck is told the head the last review read and the range to read (`pass:` and `range:` in `prw review self-start`).
- **Changed** `prw review self-end` refuses a finding whose fix only narrows the problem (`"closes": false`). It also refuses a `fallback` with no full fix or no `stays`, and a criterion partly met or missed that no finding names.
- **Fixed** Two checks at the same moment could tell a session the same work twice. The telling is now claimed in one write before it is sent.

### Ticket rows: a story's PRs and questions, told tickets, question copies and subtask turns

- **Added** A story's row says where its subtasks' PRs stand, such as `PRs open · 1 of 2 merged · #168 in review`. It also shows a question
  its session asked under a subtask's key, and the card lists that question under the subtask's key. Your answer reaches the story's session.
- **Added** The Stages map of a story lists its subtasks, each with its step or "not started". A row whose ticket has a step kept shows its Steps link.
- **Changed** The session that asked for a new ticket now hears more once the ticket exists. It is told the story and that it is assigned
  to you. It is also told to put the key under "Waiting on" in the story's status comment. Before, it heard only that `KEY was created for your ask`.
- **Added** Each question for others shows its kind, title, who decides and when it was asked. Copy and Copy for Jira work again. A question
  whose answer its session has read leaves the list. A block of `nothing` counts as `none`.
- **Changed** An answer longer than 2000 characters goes in `answer.md` in the ticket's folder, or `answer-<id>.md` for a question for others.
  The message names the file. Before, the whole answer went in the message.
- **Changed** A subtask now starts once the one before it has its PR open, not merged. Waiting subtasks go by what each needs first, an open
  "is blocked by" link or the sorting's "after", then by Jira's rank.

## v1.304.0 · 2026-11-06

### Chat files and export

- **Added** A file or pasted text you send with a chat message is kept now, and the session reads it. Before, `prw` dropped them.
  The message names each file, and the session is told its path.
- **Changed** Export on a session saves the turns of its Claude Code log as Markdown. It has your prompts, Claude's answers, and each
  command with its result, folded after six lines. Before, it saved only the terminal screen. Each export keeps its own file in `exports/`.
- **Added** The Sessions list shows the Claude sessions you open yourself, with their name and folder, as it did before the switch.
- **Added** While a session of yours is on a ticket, PR Watch starts no Auto-rebase, conflict session, check session or fix
  session on its PRs. Your session is on it when its name carries the ticket key. It is also on it when its folder has the PR's
  branch checked out. The hold ends with your session.
- **Fixed** Export no longer says "Export failed" after it saved the file. It says "Saved <file>" and shows the file.

### A teammate's PR reads as the old app read it: turn, reason and the lock's own line

- **Changed** A teammate's PR you have not reviewed here now says "New PR by <name>" and waits in your turn, as before the
  switch. Before, `prw` called it "Waits for GitHub" and showed the login (`james`) instead of the name.
- **Changed** A PR with a review lock standing reads "Reviewing · step 4 of 6 · Find" under Reviewing now. Pushes and
  replies after your last pass read "<name> pushed new commits" and "<names> replied".
- **Fixed** The test fake of GitHub gave `prw` no author names, so a name never showed in a test.

### A repo's first look starts no review

- **Added** Adding a repo, or the first check after the switch, starts no review by itself. Each open PR waits for its
  next push, and its card says "from the next push (repo just added)".
- **Changed** `prw` now holds back the first look of a repo as the old app did. A new head, a reply or a review ends
  the wait, and the rules decide as before.

### With background off Rust starts no review session by itself

- **Fixed** With `auto_review.background` off, `prw` starts no review session by itself. The check queues the passes and
  starts none, and a press on Review now still starts one.
- **Fixed** A PR waiting for a pass that cannot start shows as waiting for your review, as in the old app.

## v1.303.0 · 2026-11-06

### The old app and Rust run six scenarios and the differences are queued

- **Changed** Nothing changes for you, only the check of the move to Rust. `tests/parity_run.py <scenario> <prw>` runs the old
  app's check first. A scenario in `tests/fixtures/parity-scenarios.json` is a fixture with its switches.
- **Added** Six scenarios with GitHub history, such as your PRs approved, failing, conflicting and waiting, and a teammate's
  PRs you reviewed before. `dev/specs/rust-parity.md` lists what comes out the same and eight groups of differences. Seven Rust items
  are queued, one per group. The test is `parity_both.rs`.
- **Fixed** The tests' fake `gh` did not answer three reads of `prw` (`gh run list --commit`, `gh api rate_limit` and one PR's
  conversation). It also read a teammate's review thread wrongly. It does now, so a difference is never the fake's gap.

### The Stages maps look as before the switch

- **Fixed** A PR's Stages map is the old hand-placed picture again, with its boxes, the OPEN frame and the bent arrows,
  in the theme's colours. No label sits on another label any more, and every box can be read.
- **Fixed** A teammate's PR shows its review pass (Queued, Running, Paused, Ended), lit by where the pass is. Its popup
  names the repo, the number and the author, and no longer says "Kept from".
- **Changed** A ticket's Stages map shows the ticket's own steps, with a new Stopped box. `/api/map/diagram` serves
  `part=pr` and `part=step` again.

### The old app and Rust can be run on one scenario and compared

- **Changed** Nothing changes for you, only a check of the move to Rust. `tests/parity_run.py <fixture> <prw>` reads one
  fixture with the old app and with `prw` on the same fake `gh`, and names every difference between their screens, both ways.
- **Added** The tests' fake `gh` now answers the two reads of `prw`'s check (`tests/fake-gh/rustreads.py`). It uses the
  fixtures of the old tests, so one fixture feeds both apps. Test: `parity_both.rs`.

### A plan or build session lists its ticket folder

- **Fixed** A plan or build session could not list its ticket's notes folder (`~/.pr-watch/tickets/<KEY>`): Claude Code refused the `ls` as a path outside the session's folders, and one plan session took that for no shell at all and sat stuck until it was closed. The session now starts with that folder added, as a review has `tickets_dir`.
- **Changed** The first prompt of a plan or build session says a refused shell command is one command, not a shut shell, and to try the `prw` word or the Read and Glob tools before it stops.

### A ticket goes to Done when Jira shows a Done status, from any step

- **Fixed** A ticket whose Jira status is of the Done category now reads Closed after the next check, from any step.
  Tickets stuck in test, plan or Not yours under a Closed row are moved, and a closed ticket sends no more Not yours
  reminders.
- **Changed** The move to Done writes nothing to Jira or GitHub and clears a parked mark, as any move does. A ticket
  already in Done, or whose Jira status is not of the Done category, stays as it is.

### PR Watch's session-only skills load only in its own sessions
- **Changed** Four skills no longer show up in your own Claude sessions: `pr-check`, `pr-conflict`, `pr-fix` and `pr-implement`. Only the sessions PR Watch starts load them.
- **Changed** `prw install` keeps their copies in the state folder and links them in `session-skills/`, a plugin folder. Fix, conflict, check, plan and build sessions get it with `--plugin-dir`.
- **Changed** `prw install` and an update remove the old link in `~/.claude/skills` once. A link of your own, or a folder of your own, stays. Your edits stay in the copy.

### The page's two answers keep the old shape

- **Fixed** My tickets no longer shows "undefined undefined" under a subtask with a session, and My PRs groups its PRs under their story again. The ticket's card in the Rust app now says `say`, `owner` and `tone` as before, and `/api/tickets/groups` answers `tickets` as a map by key.
- **Fixed** A story's group card on My PRs shows Stop while a plan or build session lives. That is a session of the story or of one of its subtasks. `running` was always false.

### Fixed the failing-checks pass log command on an Enterprise repo

- **Fixed** A failing-checks pass now prints `gh run view <run> -R <host>/<owner>/<repo> --log-failed`, so the session reads the log on your Enterprise host. Before, the command named no repo and got a 404 from github.com. On github.com it prints `-R <owner>/<repo>`.

### The guard tells a dollar in double quotes from a pipe

- **Fixed** A session's `gh api … --jq '… | …'` read was refused as more than one command in one report. The pipe in
  quotes was already allowed; a `$` or backtick inside double quotes was refused with the "no pipe" text. It now says the
  shell expands it and to use single quotes.

### The side column fits the window when scrolled

- **Fixed** On My tickets and My PRs, the side column now ends 28 px above the window's bottom at any scroll point.
  Before, scrolled down, it kept its height from the top and left an empty band under it.
- **Changed** The column is sized again on scroll and resize, and the page height stays the same while you scroll.

### Small leftovers in Rust, part 3: the story line, the footer and locks left

- **Added** A ticket's own session now shows its PRs' state at the bottom of its window, one line each: "#107 check
  red", "#108 2 findings", "#110 waits on #109", "#112 nothing open", "#113 merged". Each check writes it, so no Claude
  turn is spent.
- **Added** The same lines go under every message PR Watch sends that session. They also go under every prompt typed
  there (`prw event <id> status` and `prw event <id> prompt`, named in the session's launch settings).
- **Added** A reviewing lock that GitHub still refuses to dismiss at the next check is one error in Errors, "reviewing
  lock still on after one more try", with the PR's link. The error works again once the lock is off.
- **Changed** Nothing for the owner clash. Rust keeps one owner per PR in one table, so the parts the old file compared
  cannot disagree. It is left as a question for the maintainer.

### Ticket sessions in Rust: they stay open to the merge, load your instructions, and a foreign story stays untouched

- **Changed** A ticket's plan or build session now keeps running while its PR is open. It ends once the PR merged and
  the Open for questions time (`auto_review.stay_open_minutes`) passed. A session that still owes `step <KEY> done`
  runs on until it says so.
- **Changed** The merge now tells the running session to finish the delivery. A session that already ended is taken up
  again with its memory, as before.
- **Added** A ticket out of the active sprint it was in at its start stops its session before the push. `prw step <KEY>
  pr` refuses with exit 3 and says "out of Sprint 42".
- **Added** A start writes `instructions.md`, `instructions-shared.md` and `skills.md` in the ticket's folder. The
  launch gives `skills.md` to `--append-system-prompt-file`. The first prompt only names `instructions.md`.
- **Changed** An instruction whose file, skill or text is gone now stops the start, and its words say which. Before,
  the start went on without it.
- **Fixed** PR Watch no longer moves a subtask of yours in Jira when its story is someone else's.

### Small leftovers in Rust, part 2: the pull note and the go-on message

- **Added** A Claude you opened on a PR's branch now hears once, at its next prompt, "PR Watch pushed <sha> on <branch>:
  pull before you work", when its checkout lacks the push. The session that held the PR for the push hears nothing.
- **Added** PR Watch's plan or build session on a ticket, on Opus, may sit idle for 2 minutes with steps open. It is
  then told what is open and to go on. It gets two such messages at most a start. It gets none while its question
  waits, its plan is written, or a prompt holds its window.
- **Changed** The push note now keeps the session that held the PR (`own`), so the pull note can skip it.

## v1.302.0 · 2026-11-06

### Session lines on the card in Rust: short live words, the right count, thread words and flow rules

- **Added** Nothing changes for you until the Rust app replaces the old one. Then a check or conflict session says what
  it waits on, like a fix session. Review and chat sessions are not asked. `prw now` is a word of the check and conflict
  sessions.
- **Changed** A session's live words on a card are words, never a path or a command. They are its description, else
  "editing OutboxPurgeJob.java", "reading the code" or "running tests". A call no row knows shows nothing. The card cuts
  them at 60 characters with "…".
- **Fixed** The card's "N left before merge" counts each open comment and each failing check. Four open comments with no
  private review and no approval now say 6 left, not 3.
- **Fixed** A card with Auto-fix on, no session told and nothing open has no "Start a fix session" line. A teammate's
  comment is named by its label, `c1`, as the page reads it. Giving a comment to another session by its label works.
- **Added** A teammate's thread on the card lists its last three comments. A thread resolved on GitHub stays, muted, and
  is not counted. Your session's word on a failing check shows under the check and goes to no review.
- **Added** Health has two new rules. A merged PR whose ticket's step does not finish in 10 minutes is a missed move.
  A kept state that GitHub or Jira contradicts is a truth problem.

### Review comments post on GitHub Enterprise, and a review starts once

- **Fixed** A review with inline comments now posts on GitHub Enterprise. It sent `side` on each comment, which that
  schema refuses with a 422. It leaves `side` out, and GitHub takes the right side by default.
- **Fixed** A private review session now knows its folder is not a git repo. Its prompt says to read the change with
  `prw read code`, not `git show` or `git diff`.
- **Fixed** One pass no longer starts two review sessions. A second start closed the first session while it was
  still starting; now a session that has not yet said a word is never replaced.

### Throw away on a PR in Your call sends it on

- **Fixed** A PR in Your call because its copy held unsaved changes needed two presses after Throw away: nothing
  seemed to happen, and the PR stayed where it was until Fix again or Review again. Throw away now sends it on. After a
  failed fix start the fix session starts at the PR's head. After a blocked rebase the PR goes back to Behind main and
  the next check rebases it.

### A rebase blocked by unsaved changes goes to Your call at once

- **Fixed** A PR behind main whose PR Watch copy still held unsaved changes from an earlier session was tried again
  every 2 minutes for 25 minutes, then parked, with nothing on the card. It is now in Your call at once, with the
  reason and Keep or Throw away on the card, and one line in the actions log. Throw away, then send it on, and the
  rebase runs.

## v1.301.1 · 2026-11-05

### Fixed rows under a repo's old long name that stayed open

- **Fixed** A PR no longer gets two failing-check passes, and `prw review checks-start` is no longer refused for it.
  Rows named `team-orders#173`, without the owner, were left open since v1.287.0, which only folded `acme/team-orders#173`.
  Both forms now fold into the short-name row (`orders#173`) at the next check.

## v1.301.0 · 2026-11-05

### A reply PR Watch posted counts as the answer to a review's text

- **Fixed** A teammate's review text now counts as answered once PR Watch's reply that links it is on the PR. Before,
  only a comment you wrote by hand counted, so the PR stayed in Fixing after its reply was posted.

### A refused push or a fix start that keeps failing goes to Your call with the reason

- **Changed** A PR whose fix session did not start 3 times in a row is now in Your call, with the reason on its card.
  Before, PR Watch tried again every check for hours.
- **Changed** A push that GitHub refuses stops at once. The fixes stay staged, and the PR is in Your call with git's
  text, for example a missing `workflow` scope. A push that fails on the network is still tried again at the next check.
- **Fixed** A reply whose thread you already answered on GitHub is dropped, so it no longer blocks the PR's later
  replies.

### Review news, the plan limit and the quiet wait in Rust

- **Added** Nothing changes for you until the Rust app replaces the old one. Then a reply, a review or a resolved thread
  after your review of a head puts the PR back in your turn. One pass starts for it.
- **Added** That pass is not refused as a duplicate of the head. It is for the words that came after the last pass
  began, so the same words never start a second pass.
- **Added** A pass that meets your Claude plan's limit stops and waits in its queue. No pass starts before the reset,
  Review now included. Errors has one line per reset, marked recovered at the reset. The lock says it goes on after it.
- **Added** A review refuses `gh` reads with `--web` or `-w`, and may fetch the OpenAPI spec pages (`swagger.io`,
  `spec.openapis.org`).
- **Changed** `auto_review.quiet_minutes` is read now. A pass waits while the author works through your open threads.
  A private review waits until the pushes stop. The queue note carries `planUntil`, `waitingSince`, `retried`,
  `quietUntil` and `pushes`, and a running review `endsAt`.

## v1.300.0 · 2026-11-05

### Review pass rules in Rust: edited text, conflict and failing-check passes

- **Added** Nothing changes for you until the Rust app replaces the old one. Then an edit of only the title or
  description of your own PR gets a short pass on that text, not a full review. The card says "title or description
  edited". The code's findings stay as they are.
- **Added** Another person's PR in conflict with main gets a short conflict pass. It posts one comment with a suggestion
  for each file and deletes its earlier one. `suggest_conflicts` turns it off, by rule, repo or for everyone.
- **Added** Another person's PR with a failing required check gets a short pass that reads the logs. It posts one
  comment with a fold for each check. Each fold holds the verdict, what failed and the suggested fix.
  `investigate_checks` turns it off.
- **Changed** A short pass waits behind the full reviews, counts toward the day's limit and marks no head as reviewed.
  A Not reviewed author gets none. The rebase that changed no patch already kept your private review; a test now says so.
- **Fixed** Nothing changes for you, only a test. The Settings test of unread fields listed `review_level` as unread,
  though the rules read it. It now names the call that reads it.

### Rebase in Rust keeps the old app's guards, comment and tell

- **Added** Nothing changes for you until the Rust app replaces the old one. Then Auto-rebase keeps the old guards. It
  skips a branch with someone else's commits or with unpushed work in your own checkout, and runs the repo's
  `auto_rebase.check` before it pushes.
- **Added** Auto-rebase runs only inside the working hours and never pushes while `gh` is logged in as another account.
  A skipped PR shows `not rebased: <why>` and is tried again once its head or main moves.
- **Added** The rebase comment says whether the patches changed. When none did, the private review moves to the new
  head and nobody is asked to review again. The card shows the last result and the last five pushes.
- **Changed** The ticket's session hears one line for each rebase or skip, and one rebase runs at a time. Ask for
  reviewers asks only for the PR of a ticket PR Watch worked on. Ask again follows its switch and the working hours.

### Push words: the review reads a fix first, handed changes close, a fix with no commit

- **Changed** Auto-push now waits until your private review has read the fixes of its own findings. The card shows In review meanwhile,
  then the next check pushes. Stopping the review lifts the wait.
- **Changed** A change that moves the branch (`... onto <sha>`) shows `replaced by h3` once a newer change is handed, and `done in <sha>`
  once the PR's head is that commit. It no longer holds the PR in Fixing.
- **Fixed** A fix that is no commit (files outside the repo, or only the description) ended with `prw fixes-staged` refusing, "nothing is staged".
  PR Watch now posts the replies your session wrote, pushes nothing and marks those findings done.

### A "not changed" reply goes up at once

- **Fixed** With Post every reply on, a reply to a comment your session left unchanged is posted at the next check
  when no push waits. Before, it waited for a push that never came, the comment stayed open and the PR stayed in Fixing.
- **Fixed** Post every reply was a switch no code read. It now decides this; off, the reply waits for Post on the card.

## v1.299.0 · 2026-11-05

### Sessions list: the latest start, plan rows and a button for its own row

- **Fixed** A restarted session shows its latest start in "started", not its first.
- **Added** A plan or build session reads "payouts ABC-5012 · plan session" and has Open terminal (while it
  lives) and Export, like the fix rows. Before, it read "tmux plan-ABC-5012-payouts" with no buttons.
- **Fixed** Open terminal and Export open the session of their own row. Before, Open terminal opened the newest
  session of the PR (the review on a fix row's PR) and Export found no session.
- **Fixed** Export on a PR card's closed session and in the terminal panel saves that session's history. Before,
  it said "nothing to reopen: no session was started for it".

### A claimed ticket's PRs get no rebase, conflict, fix or check session

- **Added** Claim a ticket with `prw claim-ticket <KEY>` and PR Watch starts no Auto-rebase, conflict session, fix
  session or check session on its PRs. A story's claim covers its subtasks' PRs. Reviews go on.
  `prw unclaim-ticket <KEY>` brings them back.
- **Changed** A skipped PR shows no error. The actions log says "left alone" and names the claim.
- **Changed** The `prw-ticket-workflow` skill tells a session to claim the story when it works by hand, and says what
  Rust skips today.

## v1.298.0 · 2026-11-05

### My tickets in Rust: the private review reads your rules and the story's decisions

- **Added** A private review of your PR now reads your rules for the repo, and the story's decisions with their whole
  text, before any finding. It never raises what your rules rule out.
- **Added** A review that finds the architecture against a decision asks the architect once, on the ticket. The PR
  waits for the answer, which becomes a decision that settles the old one.
- **Changed** A decision added after a private review makes it out of date, as an edit of the ticket does. The card
  says "<KEY>'s decisions changed".

### Review now on a busy queue asks its question again, and only when every worker is busy

- **Fixed** Review now, Go first and a drag to the top asked a question with no words and no answers, only "Do this every time" and Cancel. The question reads "All 4 PR-review workers are busy. Start orders #78 now?" with Pause, Add another worker and Wait at the front again. A kept "Add another worker" past 4 workers asks its cost, and a kept "Pause" with no review to pause asks.
- **Fixed** Review now on your own PR no longer moves it In review at the press. A PR in Fixing stays Fixing while its fix session works, so the session's replies are not refused. The PR goes In review when the review session really starts.
- **Fixed** A PR whose own session holds a worker (a fix session, say) no longer asks while a worker is free. It says "queued, waits for <session> to close".

### Push words: the push note is posted, a draft can be dropped, a fix session settles its threads

- **Fixed** A fix session's push now carries its note. `prw fixes-staged <repo> <pr> --note <file>` keeps the text with the staged fixes. The push posts it once as a PR comment, marked as PR Watch's own. A lost lease or Auto-push off keeps it for the push that lands.
- **Added** `prw reply <repo> <pr> <id> --drop` takes back a reply drafted for a teammate's comment. The next push posts nothing for it. A posted reply stays.
- **Added** `prw threads <repo> <pr>` and `prw resolve <repo> <thread id>` for a fix session. After a push, PR Watch tells the session that holds the PR to resolve the fixed threads. PR Watch itself resolves none.
- **Added** The push waits while your own branch of the repo has commits that are not on GitHub, uncommitted changes, or a rebase under way. The card's Push line says why. After a push, your branch follows it when it sat at the old head in a clean checkout.
- **Changed** A fix session that ended twice with work waiting is not started a third time by itself. The PR becomes your call. A ticket's plan or build session no longer hears a PR's findings.
- **Fixed** A plan or build session may write to a subtask that Jira showed after the session began. Each check renews its Jira keys.
- **Fixed** A session reads its own saved tool output and its background command's output with `cat`, `head`, `tail`, `grep` and `rg`. `gh api -X GET` and `gh api search/…` with `-f` now run. `prw read refs grep` and `diff` keep to the path after `--`.

### My tickets in Rust, part 7: sessions in other repos named by the plan

- **Added** A ticket whose plan names another watched repo (`Also in: <repo>: <change>`) now gets PR Watch's own
  session there, beside the ticket's session. It starts once the plan is ready, is told Build it when the ticket
  builds, and ends when its PR opens or the ticket stops. Resume brings it back.
- **Added** A part opens its PR with `prw pr-staged <KEY>@<repo>`. PR Watch makes the branch named after the key,
  commits, pushes and opens the PR ready for review. Its base is the `Base:` line of `notes-<repo>.md`.
- **Added** The plan's `Merges first: <repo>` holds the other repos' open PRs of the ticket until that repo's newest
  PR merges. My PRs says "held: waits for orders #167 to merge".
- **Changed** The `pr-implement` skill's part paragraph names the notes, commit and description files and the
  `prw pr-staged` word of a part.

### A session that takes over a ticket sweeps its threads, and a new PR gets its reviewers checked

- **Changed** When a session takes over work another session did on your ticket, it now resolves the threads that work
  fixed and answered. Threads that still wait on something stay open.
- **Changed** Right after a session opens a PR, it reads the requested reviewers and applies your team's reviewer rules
  from TEAM.md: it removes whom they exclude and adds whom they name.

### A fix session can read the shared rules file of pr-implement

- **Fixed** A fix session now reads `../pr-implement/references/rules.md`, the file its `pr-fix` skill sends it to.
  The guard refused it as outside the session's folders. Only that `references` folder opens to read, nothing else of the skill.

### A PR of yours with its head reviewed no longer stays In review with no pass coming

- **Fixed** A PR of yours could stay In review after a review ended, when a stale read sent it to Behind main and a
  rebase that changed nothing sent it back. It now leaves at the next check, where the picture sends it.
  A teammate's PR leaves the same way. No pass starts.

### My tickets in Rust, part 6: a story's unassigned subtasks sorted and yours assigned to you

- **Added** Nothing changes for you yet, the Rust app is not released. After each read of Jira, one Claude turn sorts
  the unassigned subtasks of a story nobody has worked on. Each is yours, someone else's or unsure.
- **Added** A subtask the turn calls yours is assigned to you with one Jira write, after a look that Jira still has
  nobody on it. Another's row says "For devops". An unsure row says so.
- **Added** The turn reads your instructions for every repo and runs on the planning model. It is asked once per
  subtask and one story per check. It waits while a limit of the Usage tab holds.

### The Rust app's stream toasts new errors and moves a review's lock in place
- **Added** A new error shows as a toast on the page again, as it did before the switch to Rust. The stream sends
  it, and `/api/status` has the last 15 minutes' `notices`.
- **Added** A running review's card follows its steps from the stream, with no full read of the page.
- **Added** Activity's "Models this week" draws again. It has one line per kind of session and model, with its
  passes and its use. New and missed findings are not counted yet.

### Merged list in Rust: who merged it, what its branch allows
- **Added** The Merged list in the Rust app now does what the old app did. Each line shows who merged the PR ("you" for
  your own merges), and "Merged PRs stay for" in Settings is read (Off shows none).
- **Added** A line whose branch is gone, whether deleted by hand or by the repo, shows "branch deleted" and no Delete
  branch. A branch in a fork or with an open PR on it is kept, and "Delete merged branches…" says why.
- **Added** A branch GitHub refuses to delete shows its answer on the line.
- **Changed** A merged PR is read again at each check while its branch is still there, so a branch deleted later is seen.

### Merged list in Rust: who merged it, what its branch allows
- **Added** The Merged list in the Rust app now does what the old app did. Each line shows who merged the PR ("you" for
  your own merges), and "Merged PRs stay for" in Settings is read (Off shows none).
- **Added** A line whose branch is gone, whether deleted by hand or by the repo, shows "branch deleted" and no Delete
  branch. A branch in a fork or with an open PR on it is kept, and "Delete merged branches…" says why.
- **Added** A branch GitHub refuses to delete shows its answer on the line.
- **Changed** A merged PR is read again at each check while its branch is still there, so a branch deleted later is seen.

## v1.297.0 · 2026-11-05

### My tickets in Rust, part 5: the sprint move, waiting texts, Testing statuses and the plan on the card

- **Added** Nothing changes for you yet, since the Rust app is not the one you run. Its Start on a ticket of a future
  sprint now adds it to the board's active sprint. A subtask moves its story. A failed call is in the Errors panel,
  and each check tries again.
- **Added** A ticket that Plan by itself starts next says "Queued · 1st", then "2nd" and on. A ready plan that Build by
  itself takes says "Builds by itself · waiting since" and the time.
- **Added** The Testing statuses setting works. A status with "test" or "QA" in its name counts, and so do the names in
  Settings. A ticket of yours in one stays yours when a tester has it. Its session is not stopped.
- **Added** A ticket's card shows these lines of its `plan.md`, and each criterion with its status. The lines are Repo,
  Why this repo, Also needs and Tests not run here.
- **Fixed** A repo whose branches on origin cannot be read is now in the Errors panel until a check reads it. Before,
  only the check's own lines said so.

## v1.296.0 · 2026-11-05

### Card pills and order, part 5, reminders and kept answers in Rust

- **Added** Nothing changes for you yet, since this fills the last missing card facts in `prw`. A session that has not
  read an item in 10 minutes is reminded once. Its stuck line carries the time (`nudged`).
- **Added** Your answer to a ticket's question stays in the card's box (`unsent`) when the session did not get it. The
  question stays open. A running session's row links to its card on My PRs (`onPrs`).
- **Added** A review map's Running row lists its rounds. Each has when it began, its kind and how it ended (`rounds`).
- **Changed** Send under a question tells the session first and marks the question answered after.

### Red checks in Rust: the dot of main's checks and the red and green notices

- **Added** In the Rust app, each repo on the Repos list has the dot of main's own checks again. It shows green, red since
  when, running, or grey. The check reads main for every repo, not only when one of your PRs is red.
- **Added** The Rust app tells you once when a repo's main goes red, with the failing check and when it failed. A click
  opens that check. It tells you once when main is green again, with how long it was red. A click opens main's commits.
  The green notice replaces the red one.
- **Changed** A read of main that fails keeps the last dot and says so. A first sight of a repo, a run that is still
  going and a run again that fails again tell you nothing.
- **Changed** A red main that stops a rerun of your PR's check now comes from the same read. A check reads main once,
  not twice.

## v1.295.0 · 2026-11-05

### Health in Rust, part 2: pause when Claude is down, review time limit

- **Added** Nothing changes for you yet, the Rust app is not released. `prw serve` pauses the checks while Claude Code
  is logged out and its servers do not answer, and shows "Can't reach Claude · VPN?". It goes on by itself when they answer.
  The servers come from `PRW_CLAUDE_URL`, else `ANTHROPIC_BASE_URL`.
- **Changed** A review's time limit (`session_minutes`) no longer counts the time the Mac slept or PR Watch was paused.

### Health in Rust, part 2: pause when Claude is down, review time limit

- **Added** Nothing changes for you yet, the Rust app is not released. `prw serve` pauses the checks while Claude Code
  is logged out and its servers do not answer, and shows "Can't reach Claude · VPN?". It goes on by itself when they answer.
  The servers come from `PRW_CLAUDE_URL`, else `ANTHROPIC_BASE_URL`.
- **Changed** A review's time limit (`session_minutes`) no longer counts the time the Mac slept or PR Watch was paused.

## v1.294.0 · 2026-11-05

### The rest of the old Settings page is back
- **Changed** The Effort lists of Model per kind of session say the effort Claude Code runs at, such as "Default · High", read from its settings.
- **Added** General shows the theme tiles and a Mode control again. A theme and Reduce animations apply at once, with
  no Save.
- **Added** Groups are a list with Edit and Remove. The Effective settings cells light up on hover or focus and name
  the rule that decided and the one it beat.
- **Added** Undo last save lists what it changes back and asks with a red button. Leaving a section with unsaved
  changes asks "Save changes?".
- **Changed** A new rule stands in its tier as soon as you pick its repo and author. A rule's author has our own list
  of groups and logins. Stopping a repo greys its row with Undo until you Save. Search filters as you type.

### Settings controls work as they did before the redesign
- **Changed** Every choice in Settings and in the first-run setup is our own list. It shows as a word with a dotted
  underline and a small caret, with no box. Arrow keys, Enter, Esc and typing to narrow work as before.
- **Changed** Intervals are a preset, or a number and a unit again. A value with no preset reads Other.
- **Changed** The Jira moves pick their status from the project's statuses, and Usage limits are one grid. Working
  hours are two 24 h fields that step with the arrow keys and grey while the switch is off.
- **Changed** A model and an effort say what runs ("Default · Opus 5.5", "Default · High"). The headings, names,
  fields and help lines each have one size, and a name is never bigger than its heading.

### My tickets in Rust, part 4: Start in my session, and who is on a ticket

- **Added** In the Rust app, a ticket's ⋯ menu offers Start in my session once you pick a skill in Settings. The press
  opens your own session on the ticket, in your folder of its repo, and claims the ticket. Open terminal then reaches that
  session.
- **Added** The check lists the branches on origin that name your tickets. A row with a teammate's open PR or such a branch
  shows who is on it, such as "PR #40 by ana", and hides Start.
- **Changed** Start and Plan by itself refuse a ticket that a teammate's open PR names. Reviews of a teammate's PR no longer
  count as work on the ticket.

### An update merges the ticket skill after its rename

- **Fixed** Since v1.293.0 the update skipped your copy of `prw-ticket-workflow` without a word, because its merge base
  was still stored under `ticket-workflow`. The base now moves to the new name, and the usual merge runs.
- **Fixed** A skill with an installed copy and no merge base is no longer skipped silently: it stays yours, counts in
  "kept as yours" and is named in actions.log.
- **Added** `prw update skills` runs that skills step on its own, for a merge an update skipped.

### Card pills and order, part 4: calls, debates and handed changes

- **Added** Nothing changes for you yet, since the Rust app is not the one you run. Its My PRs cards now fill `calls`,
  `settle`, `handed` and `startsByItself`, which were always empty.
- **Added** `calls` lists a finding gone to you and a teammate's comment your session left to you. Each call is one line
  with its label, who wrote it and why.
- **Added** `settle` has a line per finding for where its debate stands. Its top line is `all agreed · ready to push`
  when nothing else is open.
- **Added** `handed` lists the changes handed to the fix session with `prw change`, done once the fix session said so.
- **Fixed** A `cmp_owned` warning of clippy in `prw-push` (`hide.rs`). Nothing changes for you.

### A handed change keeps its why and shows on the card
- **Fixed** `prw change ... --why <link or a few words>` was ignored. The why now goes into the message to the fix
  session and shows on the change's row on the PR's card, as a link when it is one.
- **Fixed** The card's row of a handed change now also shows who handed it and the finding it is the fix of.

## v1.293.1 · 2026-11-05

### A finished fix session no longer holds a PR from its review
- **Fixed** A fix or conflict session that was idle with its job done held its PR for 30 minutes, and the review
  waited with "Queued · starts next". The review now closes such a session and starts. A session that works, waits for
  an approval or waits for your answer, or has a terminal open, still holds the PR.
- **Fixed** While a session holds the review, the card says whose and since when: "Review waits for fix-x-1 to close
  (working, last heard 15:03)".
- **Fixed** The card's heading said "Ready to merge · all clear" above a review that had not run. It now says "Not
  ready" or "Ready for review" while anything is left.
- **Fixed** A teammate's comment on your PR showed as "name:" with no words. The row now shows its first line; a
  suggestion shows "Suggested change: ..." and code its first line.

### A ticket session can hand the fix of a finding
- **Fixed** `prw change <repo> <pr> "<what>" --finding <id>` was refused as "not a flag of any word". It now keeps
  the link to that open finding, and the finding is done when the change is. A finding that is unknown or closed is refused.

## v1.293.0 · 2026-11-05

### A rebase no longer overwrites your later push
- **Fixed** A conflict that took minutes to solve could push over a commit you pushed meanwhile. The push is now
  allowed only on the head the rebase started from.
- **Fixed** If the PR below it, or main, moved while the conflict was solved, nothing is pushed. The PR waits for the
  next check, which rebases it again. A conflict started before this fix also pushes nothing.

### The ticket-workflow row shows PR Watch's own skill
- **Fixed** Settings › Claude Code › Ticket-workflow skill showed its switch off and "Not installed." while PR Watch's
  `prw-ticket-workflow` was installed. It now looks for that skill, and says your own `ticket-workflow` skill holds the
  team rules (TEAM.md).
- **Fixed** Turning the switch on used to move your own `~/.claude/skills/ticket-workflow` folder aside. It installs only
  `prw-ticket-workflow` now. Your folder is never read, moved or removed, and off takes out only the `prw-` link.
- **Changed** "How it works" on that row had two arrows; it has the one caret. "Open TEAM.md" is gone from the panel.

### Merge in Rust keeps the old app's four guards
- **Added** Nothing changes for you until the Rust app replaces the old one. Then Merge keeps the old guards. It merges
  only inside the working hours, only in a repo this check could read, and one PR per repo at a check.
- **Added** A PR into another branch than the repo's default one shows `not merged: its base is release/1.0` and is
  never merged. Rust reads the default branch with each check. Until it is read, the card says `waits for the next check`.
- **Added** The second ready PR of a repo stays in Merging. The next check compares it with the new main first, so a PR
  then behind main is rebased and not merged.
- **Added** Before a merge, `prw` asks `gh api user`. When gh is logged in as another account, nothing merges and Errors
  names that login. The check is shared (`prw_core::login`), so the other acts that write can use it.

### An update installs at once, also while sessions work
- **Changed** The automatic update and Update now no longer wait for a session that starts or works, and Update no
  longer asks. The session goes on and calls the new `prw`; its words and flags keep their old forms.
- **Changed** An update still waits up to 5 minutes for a running check, and still refuses local changes and commits
  of your own.
- **Added** A test holds every `prw` word and flag the sessions were told to use. A release that removes or renames
  one fails it.

## v1.292.0 · 2026-11-05

### A new review pass hides our older locks and requests
- **Added** When a review pass starts on a PR, our earlier locks and change requests that carry the AI line are hidden
  as outdated, once the new lock is up. Approvals, finding reviews and a person's review stay shown.

### PR Watch hides its own older notes on your PRs
- **Added** A rebase note starts with a hidden line, so PR Watch knows it. At each check, on each of your open PRs,
  every rebase, progress and lock note of yours is hidden as outdated except the newest of its kind. A merge hides
  them all.
- **Added** Comments with no marker are never hidden. Old rebase notes from before the marker are found by their
  first words.
- **Changed** The ticket skill's rebase note starts with the same hidden line.

### A rebase says so once
- **Fixed** A rebased PR got its note twice, the second saying "(was <the same head>)". A review that ended right
  after the rebase sent the PR back to Behind main, and the second rebase replayed nothing but pushed and posted again.
- **Fixed** A rebase that replays nothing pushes nothing and posts no note.

### My PRs cards in Rust, part 3: the ready check's waits and questions, the review's head and a comment's word
- **Added** Nothing changes for you until the Rust app replaces the old one. Then a My PRs card names what it waits
  for. That is a draft, a wait mark, the PR it is built on, or a question that blocks its ticket.
- **Added** The card's review says the head it read, when it ended and which findings are fixed. Each teammate
  comment shows your session's word, its reply and when the reply went up.
- **Changed** `It is a draft` is now point 4 of the ready check, as in the old app. It was point 6.
- **Fixed** A reply whose post timed out is marked `unsure` on the card. The next try still reads the thread first.

### Settings and the first run look as they did before the switch

- **Changed** Each field sits beside its name. Model per review is one row per kind, with Model and Effort side by side.
- **Changed** The sidebar has its line above Advanced and each section its one-line description. The Save bar shows
  Undo last save, the number of changes, Discard and Save.
- **Changed** Repos & rules shows each repo with its switch and ⋯. The rules sit in a timeline with the built-in ones
  locked, then the Effective settings grid and the Groups.
- **Changed** A phone shows the list of sections first, then one section under "‹ Settings".

## v1.291.5 · 2026-11-05

### A PR left on a merged PR's deleted branch is moved onto main

- **Fixed** A PR of yours in Conflicts with main whose base was a merged PR of yours (its branch deleted with the merge)
  now gets main as its base and is rebased with only its own commits. Before, it stayed in Conflicts for good: the trial
  merge and the conflict session failed every check with "couldn't find remote ref".

## v1.291.4 · 2026-11-05

### Settings loads its look again
- **Fixed** Settings and the first run show the dashboard's fonts, spacing, buttons and folds again. The page's security rule
  (`style-src`) now allows `/look.css` from the app's own address with `'self'`.

### A ticket someone is already on never gets a plan session

- **Fixed** A subtask whose sibling is done now goes to Not yours when a PR of yours already names it. Before, it went
  to Planning and its plan session could do nothing. The line names what was found, for example "on it by hand:
  team-repo #138".
- **Fixed** Resume and `prw unclaim-ticket` refuse with the same line when a PR, a branch or a claim shows someone is
  on the ticket. Plan by itself keeps its quiet skip.
- **Changed** A plan session that starts while its ticket is already at Planning is told so in its first brief. It
  skips `prw step <KEY> read`, which was refused.
- **Changed** The `pr-implement` skill says to search the checkout with `grep` or `rg`. It reads origin/main with
  `git show origin/main:<path>` and `git ls-tree`, because `git grep` is refused.

## v1.291.3 · 2026-11-05

### A PR that was a draft is picked up once it is ready, and a fix with nothing left ends

- **Fixed** A teammate's PR first seen as a draft stayed Draft for good, so it was never reviewed. The check now
  moves it out when GitHub says ready, and the review pass takes it from there.
- **Fixed** A PR in Fixing whose comments were all answered, with nothing staged, stayed in Fixing until it parked.
  When its fix session has gone or is idle, PR Watch now ends the fix and the PR goes where its picture says.

### A review that hangs now ends by itself

- **Fixed** A review whose session went idle, or that ran past `auto_review.session_minutes`, now ends. It frees
  its worker, so other reviews start and updates no longer wait on it.
- **Changed** The first stop at the time limit tries the pass once more, last in line. A second stop, or a Stop you
  press, does not. Review now starts another.
- **Fixed** Stop now ends a pass whose PR was merged or closed meanwhile, instead of saying it is not an open PR.

### A pass that ends early says where it stopped on GitHub

- **Fixed** A review that ends early no longer says "Reviewed" on the PR's lock. The lock now says "Stopped at step N · not reviewed". The steps from N on stay grey, not green. This covers `prw review end-pass --no-mark`, `prw review release` and `prw review tidy`. Before, a pass cut short by GitHub timeouts showed "Reviewed 38e4bda · nothing to fix" with no diff read.

## v1.291.2 · 2026-11-05

### A teammate's PR that no rule reviews waits quietly in Waits for GitHub

- **Fixed** A teammate's PR that no rule reviews no longer shows In review and no longer parks there. It waits in
  Waits for GitHub. It is In review only while a pass of it is queued, running or paused.
- **Fixed** A new teammate's PR starts in Waits for GitHub. A rule that reviews it queues the pass, and the PR
  moves to In review with it.

### A test fails on a setting that nothing reads

- **Added** Nothing changes for you, only a test. `every_setting_is_read_by_code_outside_settings_and_pages` fails for a
  Settings field that no code outside `settings/` and `pages/` reads. Five fields are listed as unread and the list can
  only shrink.

### Settings and the first run: grey explaining lines behind a "?"

- **Changed** Every grey explaining line of Settings and the first run now sits behind a "?" after its name. The words
  are the same, and the tooltip stays open while the pointer is on it.
- **Added** A More link ends each tooltip. It opens the section's docs page, and is left out when the copy's GitHub
  place is not known.
- **Changed** A tap opens the tooltip on the phone, and it stays inside the window near an edge. The setup's optional
  rows no longer say their line twice.

### Settings and the first run: grey explaining lines behind a "?"

- **Changed** Every grey explaining line of Settings and the first run now sits behind a "?" after its name. The words
  are the same, and the tooltip stays open while the pointer is on it.
- **Added** A More link ends each tooltip. It opens the section's docs page, and is left out when the copy's GitHub
  place is not known.
- **Changed** A tap opens the tooltip on the phone, and it stays inside the window near an edge. The setup's optional
  rows no longer say their line twice.

## v1.291.1 · 2026-11-05

### Fixed a fix session that could not write to its scratchpad

- **Fixed** A fix session can now write its description and push note in its own scratchpad folder, not only in the worktree.
  The guard refused it before (error `3f7439063366`). Another session's scratchpad stays closed.

### The same Rust tests stop failing in other runs: the fakes are built and started once

- **Fixed** Nothing changes for you, only the tests. No test process runs `cargo build` under nextest any more. It
  linked every fake over again and made "a fake in bin: No such file", a host killed by SIGKILL and waits on cargo's lock.
- **Added** `warm-fakes` starts each fake and `prw` once before the first test. macOS checks a new program at its first
  start. On a loaded Mac that took up to 40 s. The wait no longer falls inside a test's time limit.
- **Added** A test shows that nextest runs no cargo and a plain `cargo test` still does.

### My PRs cards in Rust, part 2: lock, ready time, level, lacks and missing checks

- **Added** Nothing changes for you yet. The Rust app's cards of other people's PRs now carry `liveLock`, `readyAt`,
  `level` and `levelWhy`. Your own cards carry `behindMain.behind`, `forked`, `pr`, `mergeState` and `missingChecks`.
- **Added** A PR that names its Jira key only in its description now gets that ticket.
- **Changed** A blocked PR's Merge line says which checks never ran on it.

## v1.291.0 · 2026-11-04

### Fixed a PR flipping between In review and Waits for GitHub

- **Fixed** A PR of someone else whose review pass ended without posting now stays in Waits for GitHub. It no longer
  flips to In review and back at every check.
- **Changed** A head a pass already ended on counts as reviewed when the app picks the PR's state. A new head still
  goes to In review.
- **Changed** `move_stuck`, which ended the In review job of such a PR at every check, is removed.

### Fixed a plan usage read that waited and stopped the PR checks

- **Fixed** PR checks no longer stop while your plan's usage cannot be read. The read has a limit of 10 s. Past it the
  usage counts as unread, as after any failed read, and the checks go on.
- **Fixed** On macOS the `security` command that reads the Claude login is ended at that limit. A keychain dialog
  nobody answers no longer holds `prw serve`.

### Settings in Rust, part 2: the rows
- **Added** Nothing changes for you yet, the Rust app is not live. Its Settings now lists each repo as a row. A row has
  Auto review, Short name, Host, Local folder and the Auto-rebase check. A search of your GitHub repos adds one.
- **Added** A Model and an Effort list for each of the 10 kinds of session, saved as `auto_review.models.<kind>`.
- **Added** Phone shows its address with Copy, its QR code and what blocks it. The switch acts at once and keeps
  `phone_access` in `config.json`.
- **Changed** The search of the first run and Settings share one list of your repos, asked of GitHub every 5 minutes.

### Health in Rust, part 1: the checks list and the Claude login
- **Added** Nothing changes for you yet, the Rust app is not released. Its Health tab now gets `checks[]` (`id`,
  `level`, `name`, `text`, `fix`), one green line per rule or one red line per problem.
- **Added** A `claude auth status` check, kept 10 minutes and asked only while Automatic review is on. A logged-out
  Claude is one red line with its fix.

## v1.290.16 · 2026-11-04

### Review sessions can search `tickets_dir` again

- **Fixed** A review can again search the ticket folder for the ticket's `WORK.md` record. The Rust launch never gave
  `tickets_dir` to Claude Code with `--add-dir`, so don't-ask mode refused the search. A review now adds it when the
  folder exists.

### My PRs cards in Rust: the Base moved pill, the changes link and the commit count
- **Changed** Nothing changes for you yet, the Rust app is not live. Its My PRs cards now carry `staleMain` (the
  "Base moved" pill), `changesUrl` (the link on "Changes requested") and `commits` (for "2 commits: fold them into one").
- **Added** The check reads the commit count, the repo's own "Stale main" check and each review's page from the one
  GraphQL query. A test runs `prw` with the fake gh and checks all three.

### A review session may run gh repo view on a watched repo

- **Fixed** A review session no longer gets "refused" when the pr-review skill tells it to run `gh repo view <owner/repo>`. The guard now lists `repo view` among a review's `gh` reads.
- **Fixed** A test now covers a review searching the tickets folder with `grep`, `rg` and `find`, and being refused one beside it.

## v1.290.15 · 2026-11-04

### A private review's card stops saying it is reviewing when the review ends

- **Fixed** When a private review of your PR ends, its card shows the result (findings, or Nothing found) at once. Before, it kept "Reviewing" until its session closed.
- **Fixed** `prw review self-end` now ends the pass as `end-pass` does. The worker is free and the pass does not start again for that head.

### Settings looks like the dashboard, with a way back
- **Changed** Settings now has the dashboard's fonts, buttons and fold arrows, and a header with `‹ Dashboard`.
  Before, "Undo last save" and the Advanced arrow were the browser's own.
- **Changed** General shows its name field (Title) at once, not under Advanced.
- **Changed** Claude Code's line in the Settings list says "How Claude works for you: your instructions, and what a
  session you open yourself gets".
- **Fixed** View › Dashboard (⌘1) did nothing on Settings. It now opens the dashboard from any page.

### Settings looks like the dashboard, with a way back
- **Changed** Settings now has the dashboard's fonts, buttons and fold arrows, and a header with `‹ Dashboard`.
  Before, "Undo last save" and the Advanced arrow were the browser's own.
- **Changed** General shows its name field (Title) at once, not under Advanced.
- **Changed** Claude Code's line in the Settings list says "How Claude works for you: your instructions, and what a
  session you open yourself gets".
- **Fixed** View › Dashboard (⌘1) did nothing on Settings. It now opens the dashboard from any page.

### prw through its PATH link is the app, and a refused update check leaves the Update card alone

- **Fixed** `prw update check` through `~/.local/bin/prw` now says "up to date" instead of "neither the app nor a git
  checkout". `Here::find` follows the link before it looks for `VERSION` or `.git`.
- **Fixed** A check refused because this copy is not the app or a checkout is only printed. It no longer writes an
  error into the update status the Update card shows.

### The check's steps show their time bars, seconds and lines again

- **Fixed** The "Last check" panel shows a time bar per repo again, each opening to its calls and PRs. Each step has its own
  start and seconds to one decimal, and they add up to no more than the check took.
- **Fixed** "Act on each PR" lists what each switch did (`Auto-rebase`, `Reviews`, `Auto-merge`, `Auto-push`) and says
  "nothing new" when one did nothing.
- **Fixed** Each PR's line says what moved. It names a push, a check passed or failed, an approval, changes requested,
  a conflict, a PR opened, closed or merged, or "not read" with why. A new repo says "first look".
- **Fixed** The steps now move while a check runs, so "step 2 of 4" advances.

## v1.290.14 · 2026-11-04

### A checkout with unsaved changes offers keep or throw away

- **Added** A card's session menu offers "Keep in a fix session" and "Throw away". They show when the PR's checkout holds changes from an earlier session and no session works in it. Keep moves the changes onto the PR's head, stages them and starts a fix session there. Throw away drops them and moves the checkout to the head.
- **Changed** A clash between the changes and the head shows in the toast. Keep then starts no session and leaves the checkout as it was.

### The Errors sheet's Health answers in time

- **Fixed** The Errors sheet lists its Health checks as soon as it opens. `/api/health` took 12 s and the page said
  "The dashboard did not answer."
- **Changed** `/api/health` now returns the last result at once, with its time in `at`. It runs the checks again only
  on `fresh=1` (Check again), or when there is no result yet.
- **Changed** The `gh` probes of each repo run in parallel, and beside the local checks.

### The Jira sync files a story by its repo's folder and its own Team
- **Fixed** `prw jira sync` no longer files a story of your team under `_external/`. A service counts as ours when it
  is the folder part of a watched repo (`acme-svc-payouts`), not its short name. Otherwise the story's own Team decides,
  never the epic's.
- **Fixed** A second sync from another repo writes into the story folder that exists. It makes no second copy.
- **Added** When a story goes under `_external/`, one line on stderr says why.

## v1.290.13 · 2026-11-04

### A long session line on a PR card is cut with "…"

- **Fixed** A long session line no longer runs out of the card. In the Ready fold the owner cell takes at most half the row, so it no longer covers the title or the name. Under a stepper step the line stays on one line. Both end in "…" and show the full text on hover.

## v1.290.12 · 2026-11-04

### A checkout with unsaved changes and no session says so

- **Changed** Nothing changes on screen yet; the two buttons come in the next part. A checkout with changes behind the
  PR's head now says "Unsaved changes left from an earlier session" when no session works in it. A live session still
  gets "its owner is working there".
- **Added** `prw checkout-keep <repo> <pr>` moves the changes onto the head and stages them. A clash is named and
  leaves the checkout as it was.
- **Added** `prw checkout-throw <repo> <pr>` drops the changes and moves the checkout to the head.

## v1.290.11 · 2026-11-04

### Rust crates with no tests build no test program

- **Changed** Nothing changes for you. A Rust build no longer makes a test program for each of the 17 crates with no
  test. It waits less on macOS's first-start check.
- **Added** `tests/test_rustnotests.py` refuses a crate with no `#[test]` that leaves `test = false` off. It also
  refuses a crate with a `#[test]` that sets it.

## v1.290.10 · 2026-11-04

### A session whose first message a hook blocks is ended and reported

- **Fixed** A review session that a hook in your Claude Code settings blocks at its first message no longer sits
  "running". PR Watch now ends it within a minute and puts the pass back in line once.
- **Fixed** Errors shows one line that names the hook and its words, for example "SonarQube secret scanning is
  inactive: not authenticated". A second blocked session of the same PR adds no second line.

## v1.290.9 · 2026-11-04

### Fixed a new fix session getting comments that were already answered

- **Fixed** A new fix session no longer gets a comment thread whose last word is your reply. Before, it drafted the same replies again, and they waited for a push that never came.

## v1.290.8 · 2026-11-04

### Fixed GitHub's reason hidden when a review post gets HTTP 422

- **Fixed** `prw review post` now shows why GitHub refused a review. It used to print only "HTTP 422", so a session could not tell which comment was refused. Now GitHub's `message` and `errors` follow it.

## v1.290.7 · 2026-11-04

### A conflict row names the session that solves it and the base it conflicts with

- **Changed** A PR with a conflict now says "Conflicts with" its own base, not always `main`. Its row names the conflict
  session while it lives, with what it does now. The red line says the session is on it, and Solve is gone.
- **Fixed** The Rebase now button says "Rebasing…" while a conflict session lives, and the false line "Auto-rebase is
  on: rebased at the next check." is gone. `behindMain.branch`, `solve` and `autoRebase.running` held the wrong values.

## v1.290.6 · 2026-11-04

### Fixed the long dash in the review's triage heading
- **Changed** Nothing changes for you except the heading of each new triage note. It now starts `**Triage: head`, with a colon.
  The pr-review skill prescribed a long dash there, which `prw writing check` refuses.
- **Fixed** The skill's headings and the heading PR Watch writes itself use a colon. A new test runs the writing check over them.

### A worker is one PR's whole review flow

- **Changed** A queued review now waits only for a free worker. A worker is one PR's whole review, fix, conflict and
  check flow, so idle sessions and ticket sessions hold none. The box's "N busy" counts these PRs.
- **Changed** A review that waits for a free worker says "Waits for a free worker" on its row. A new push closes its
  PR's older review session first, unless its terminal is open or you wrote to it.
- **Fixed** The limit of 4 live sessions (`max_sessions`) is gone. It held a review back while idle sessions sat open.
- **Fixed** The plus and minus buttons keep the number you pressed. End session closes a finished review of a merged,
  closed or draft PR. Your PR stuck In review after its pass ended moves on at the next check.

## v1.290.5 · 2026-11-04

### Fixed a private review's end refused after its PR moved on

- **Fixed** A private review of your own PR now keeps its findings when a check moved the PR to Fixing or Waits
  for GitHub meanwhile. Before, `prw review self-end` was refused with "no review runs on" and the findings file
  was lost. It now finds the run by its session.

### Sessions and the self-check in Rust, part 2: sessions that end by themselves, late moves, old folders

- **Added** A fix session that no record knows now ends by itself. Its ticket must be Done in Jira, its PR merged
  or closed, and it must have run an hour with no terminal open. The check says which session it ended.
- **Added** Health names a key that stayed in a state past that state's time limit (`late`), for a day after the
  move, with its owner.
- **Added** Errors names an old state folder under "state folder" with the programs still using it, or with the
  `rm -rf` line when none does. It looks at most every 15 minutes.
- **Changed** A chat's session now waits for the usage limit like every other session, and the thread says which
  limit holds it.
- **Fixed** Health no longer lists a login or repo problem while the network is down; that is a pause, not an error.

## v1.290.4 · 2026-11-04

### Stopped starting a review session for a Not reviewed PR without Review now

- **Fixed** A PR whose review level is Not reviewed no longer starts a review
  session by itself, only when you press Review now (`prw review-now`). Rules
  now match groups with capital letters and full `owner/repo` names. A queued
  pass is also dropped before starting if its PR is Not reviewed.

### Reviews in Rust go out of date as before, part 2: a reference file changed

- **Fixed** A private review in `prw` now goes out of date when a file it read in a reference repo changes.
  The card shows `<repo> changed`, queues a recheck, and tells the recheck the `prw read refs diff` command.

## v1.290.3 · 2026-11-04

### The Stages popup's PR picker works when a ticket has two or more PRs

- **Fixed** Opening Stages on a ticket with two or more PRs stopped the page because the picker split each PR object as text. It now reads `row.pr` and shows every PR of the ticket.

### Parity check, part 3: the later Python, the live bugs and a run of each folder

- **Changed** Nothing changes for you, only tests and a spec. `dev/specs/rust-parity.md` lists the Python commits after the first check. It lists each bug found live since the switch, with its test or item. It also names one `prw` run for each `bin/` folder.
- **Added** The test file `parity_spotcheck.rs` runs `prw` with the fake gh. It covers a red main (no rerun, no check session), the `switches` word and the order of My PRs.
- **Fixed** Nothing is fixed here. The run found one wrong line. My PRs is ordered by when PR Watch's state changed, and the old app used GitHub's last activity. The item `rust-parity-card-recency` is queued and its test is ignored.

## v1.290.2 · 2026-11-04

### Fixed a review session refused for naming its repo in full

- **Fixed** A review session told `team-repo-accounts` was refused and had to guess `accounts`. `prw review` words now take the
  short name, the full repo name or `owner/name`, and all reach the same PR.

### Rebase in Rust: a base that survives the merge is retargeted too
- **Changed** Nothing changes for you yet, the Rust app is not released. A stacked PR of yours gets main as its base
  once the PR under it merged into main. This now holds when that branch is still on origin. An open base, or one by
  someone else, is never changed.

## v1.290.1 · 2026-11-04

### Fixed a review pass that could not read its PR through prw

- **Fixed** A review session can now run `prw read pr`, `prw read prs` and `prw read log`. The guard allowed
  `prw read pr-checks`, which `prw` never had, and refused `prw read pr`.
- **Fixed** A new test checks that every `prw read` form a session may run is one `prw` answers.

### My tickets in Rust: the row's Start and Resume

- **Added** A To Do or In Progress ticket of yours shows Start when nothing is on it. It has no PR, no step and no session.
  A ticket you stopped shows Resume. A story with subtasks, a Done ticket and someone else's ticket show none.
- **Changed** Start on an In Progress ticket is refused when a branch on origin names its key. Nothing moves.
  A branch that cannot be read also refuses it.

### Plan by itself and Start skip a ticket that has a PR

- **Fixed** Plan by itself no longer starts a ticket that has a PR, and Start refuses it. A merged or closed PR
  counts like an open one, as in the old app. Nothing is shown for it, no line and no error.

## v1.290.0 · 2026-11-04

### Each error record carries the release it happened on

- **Added** Nothing changes for you in PR Watch. Each error record now keeps `version`, the release it last happened
  on, and a repeat updates it. `prw errors --json` shows it on each record.
- **Changed** The shape of `prw errors --json` is now `version` 2. The database schema is 11.

### Parity check, part 2: 111 unsure lines settled by running prw

- **Added** Nothing changes for you, only tests and a spec. 101 tests in `rust/prw/tests/testsuite` run `prw` as a program
  and compare it with the old app. 21 pass. 80 are ignored, each naming the item that builds the missing behaviour.
- **Changed** `dev/specs/rust-parity.md` has no unsure line left. Each line says in Rust, missing, different or not a Rust thing,
  with the test that shows it. 27 items are queued for the gaps.

### Parity check, part 2: 111 unsure lines settled by running prw

- **Added** Nothing changes for you, only tests and a spec. 101 tests in `rust/prw/tests/testsuite` run `prw` as a program
  and compare it with the old app. 21 pass. 80 are ignored, each naming the item that builds the missing behaviour.
- **Changed** `dev/specs/rust-parity.md` has no unsure line left. Each line says in Rust, missing, different or not a Rust thing,
  with the test that shows it. 27 items are queued for the gaps.

## v1.289.0 · 2026-11-03

### Rebase in Rust: a PR left on a merged base moves to main, and a rebase leaves one comment
- **Fixed** Nothing changes for you yet, the Rust app is not released. It now sets a PR's base to `main` once the
  PR of yours under it has merged and its branch is gone. Then it rebases only the PR's own commits.
- **Added** Every rebase that PR Watch pushes leaves one short comment on the PR. It names the base, the new head
  and the old head. A base branch that lives on, is still open or is someone else's is never changed.

## v1.288.0 · 2026-11-03

### A ticket's first PR opens from the session's staged word
- **Added** On a ticket you start, the build session stages its change and says `prw pr-staged <KEY>`. PR Watch then
  makes the branch named after the key, commits once, pushes it and opens the PR ready for review, never a draft.
- **Changed** The `pr-implement` skill no longer runs `git switch`, `git push` or `gh pr create`. The guard refused
  them, so no first PR could open. The Branch and PR steps now stage and say the word.
- **Changed** A second word opens no second PR.

### Checked every GitHub write against the old app

- **Added** Nothing changes for you, only tests and a list. `dev/specs/rust-parity.md` now names the run that shows each
  GitHub write. Rust never moves a PR off the branch of a merged PR; `act_base_change.rs` shows it and item
  `rust-parity-base-change` fixes it.

### Findings about the PR description reach the fix session

- **Fixed** Findings about the PR description or title now go to the fix session, which edits them and closes them.
  A finished review session no longer hears fix work and no longer keeps the fix session from starting.
- **Changed** The fix session may run `gh pr edit <pr> --body-file <file>` and `gh pr edit <pr> --title <text>`.
  `--base`, `-B`, `gh pr merge` and `gh pr review` stay refused.
- **Changed** The fix session is told the place, title, problem and fix of each finding, and `prw open` prints them.
- **Fixed** `prw reply <id> <text> --folder` is refused while nothing is staged.
  A finding about the description is closed with `--description` after the `gh pr edit`, with no push.

### A PR in Fixing is rebased once its fix session has ended

- **Fixed** A PR of yours that is behind main and sits in Fixing with no fix session running is now rebased at the
  next check. Before, it waited for ever, as accounts #171 did from 2026-11-02.
- **Changed** A fix session that still runs keeps the PR. Nothing is rebased under it.

## v1.287.0 · 2026-11-03

### My tickets in Rust, part 1: folders, the top switch and the repo pick

- **Changed** A ticket now follows the top Fully automatic switch (`tickets.auto_full`, off by default). It does so
  until its own choice is set in Start's dialog or by its card's switch. A flip of the top switch reaches the open PRs
  of the tickets that follow it, at the next check.
- **Added** Plan and build sessions may write the ticket's folder, `tickets/<KEY>` in PR Watch's state folder, and read
  `~/.claude/skills`. The first prompt names the folder as `$WORK`.
- **Added** Plan by itself also starts an In Progress ticket of yours when nothing is on it. It needs no PR, no
  session, and no branch on origin that names its key.
- **Changed** Start also picks the repo from the story's words, and from the code names the ticket's text uses. Two
  repos, or none, is still no pick.
- **Fixed** The guard refused every call of a session when the setting `tickets_dir` was unset. It now reads that as
  no folder.

### The review's end posts no change request when findings stand

- **Fixed** A review whose comments stand now ends with the lock off, its comments and the triage note. PR Watch no
  longer posts a new "Changes requested" review on top.
- **Changed** `end-pass --verdict request` posts no review. The approval the lock dropped stays gone, and the card
  offers Approve again.

### Parity check, part 1: the guards of every irreversible act

- **Changed** Nothing changes for you, only tests and a list. `dev/specs/rust-parity.md` lists each guard of a merge, a push, a reply, a review, a reviewer request and a Jira write. Each has the run that shows it.
- **Fixed** Nothing changes for you yet. Eight gaps are now ignored tests, each seen failing. Rust merged a PR into a branch other than main, and merged two PRs in one check. It merged and rebased outside the working hours. It acted while `gh` was logged in as another login. It rebased a branch with someone else's commits. It moved a Jira subtask under a story that is not yours. Four queued items build these guards.

### A private review with nothing left to answer gives its place back

- **Fixed** A review of your own PR with nothing left to answer now closes its session at the next check, within a
  minute. Its place is free for the next review.
- **Changed** A review session with findings stays open `stay_open_minutes` from Settings (30 by default) instead of a
  fixed 30. It closes at once when its last finding is marked. An open terminal (`prw attach`) holds it.
- **Added** Each close writes its reason to the action log, such as "closed: nothing to answer".

### One row per PR in Rust

- **Fixed** Your own PR no longer gets two private reviews. A row kept under a repo's old long name (`acme/orders#171`)
  now ends at the next check. It folds into the row under the short name (`orders#171`).
- **Fixed** The old row's queued pass is dropped. Its switches and items move to the short-name row when that row has
  none. A short name changed later in Settings is handled the same way.
- **Fixed** The page files a running review that has no card under the queue the app names. Your own PR never shows
  under PR reviews.

## v1.286.0 · 2026-11-03

### Sessions and the self-check in Rust, part 1: the session's own line and two health rules

- **Added** A session of PR Watch can say what it does and what it waits for, with `prw now <KEY or repo pr> "<doing>" --waits "<what>" --on "<who>"`. The card shows the line.
- **Added** A turn that ends with a run in the background and no line is sent back once, to say what it waits for.
- **Added** The health check names a session that waits on PR Watch for over 30 minutes.
- **Added** It also names an error first seen over an hour ago and seen again in the last 30 minutes.
- **Changed** Each health line now ends with its owner and its rule, and says since when: `session fix-ABC-1-orders-12 waits for PR Watch since 10:00 UTC: the push · app · waits`.
- **Changed** An error shows in the health check only once it is over an hour old and still seen, no longer at once.

### Teammates' comments in Rust: the conversation, named replies, a re-read before posting

- **Added** Your PR's cards now show a teammate's comment in the PR conversation and a review's own text, as they
  do a line comment. A bot, PR Watch's own posts and short notes such as "LGTM" are left out.
- **Added** Your reply in the conversation answers only the comment it names, by its link, its quote or its `@login`.
  The reply starts with a link and a quote of that comment.
- **Added** The thread is read again right before a reply is posted. Nothing goes when a reply of yours is there, the
  thread is resolved, or a teammate commented after the session wrote the reply.
- **Changed** An approving review's note that your session settled with `not changed` no longer counts as an open
  comment. A comment you already answered is not counted either.

### Reviews in Rust: a private review goes out of date when its ticket is edited, part 1

- **Added** Your own PR's private review now goes out of date when its Jira ticket or story is edited or gets a
  new comment. The card says `ABC-123 edited` and the head counts as not reviewed. The next review reads the
  ticket again. Comments PR Watch wrote itself change nothing.

### Rust clones a repo the way gh is set for its host

- **Fixed** Nothing changes for you yet, `prw` is not released. Its first clone failed on a host set to ssh. It now runs `gh repo clone` for the repo's host, so the origin is the address gh gives that host.
- **Changed** A fetch from an https origin that finds no login is tried once more with gh as the credential helper.

## v1.285.0 · 2026-11-03

### prw writing check also finds the AI tells

- **Added** `prw writing check <file>` now also lists the AI tells a program can find, each with its line and the
  rule's id, such as `unslop 13`. It finds long dashes, colons in the middle of a sentence, and arrows and tick marks.
  It also finds the word lists, "not just X, but Y", chatbot phrases, flattery and filler. Title case headings,
  repeated bold labels, emojis and curly quotes are listed too. It skips code, quotes and names in backticks, so a
  rule's own examples pass.
- **Changed** The check exits 1 while a tell is left, as it does for a sentence over 25 words. The `writing-std` skill
  now passes its own check.

## v1.284.0 · 2026-11-03

### A ticket session's round of questions shows as separate questions on My tickets

- **Fixed** A round of questions from a ticket's session shows on My tickets as separate questions again. Each has its
  recommended answer, Accept, Write your own and Accept all. Since the switch to Rust, `prw ask` joined them into one.
- **Added** `prw ask <KEY> "<question>" --recommended "<answer>" --why "<line>" "<next question>"` takes several questions.
  A flag with no question before it, or with no value, is refused with the usage line.
- **Added** Accept sends the round as one message to the session once the last question has an answer. If the send is
  refused, the last answer is not kept, so the next press sends again.

### An update installs the skills new in its release
- **Fixed** After an update, every skill the release ships is installed and linked, and a skill the release dropped is
  gone with its link. Before, `tests` and `diagnose` never arrived after v1.277.0, and `simple-message` stayed.
- **Changed** The update's step line now reads "skills: N merged, M installed, R removed, K kept as yours".
  An optional skill, a folder of your own and a link elsewhere stay as they are.
  An edited copy of a dropped skill is moved aside.

### pr-implement opens its plan with a goal line, ticket-workflow plans a rename in three steps

- **Added** Plans from `pr-implement` now open with `Goal:` and one sentence in the session's own words, so a misread ticket shows in five seconds.
- **Added** `ticket-workflow` plans a rename or removal that another service reads (a column, a REST field, a Kafka field) as three changes: expand, migrate, contract. Each is merged and deployed before the next.
- **Added** `pr-implement`'s `references/rules.md` carries the same three steps in one line, since its sessions do not read `ticket-workflow`.

### A review pass starts a new session; it never reopens the PR's ended one

- **Fixed** A new head or Review now starts a new review session with the whole first prompt. Before, the PR's ended
  review session was reopened and heard only the pass's words, so it could hang with no first words.
- **Changed** Stop now gives the stopped session's claim on the PR back at once, so the next pass can take it.
  Open terminal, a finding, a comment and your own PR's private review still reopen the ended session.

## v1.283.0 · 2026-11-03

### A second review of a PR starts its session with words

- **Fixed** A second review of another person's PR now starts working at once. Its resumed session was typed nothing
  and hung for hours. It now hears the head and `prw review start-pass <repo> <pr>`, as a new session does.
- **Fixed** Review now adds `--full` to those words. A Not reviewed PR gets a Comments only review, and a head reviewed
  before is reviewed again, instead of `start-pass` refusing it.
- **Fixed** Automatic review starts another person's PR only when its level is Full review or Comments only. A repo
  with Auto review off counts as Only when you ask; a rule on that repo wins over it.

### The writing standard holds every rule against AI-sounding text

- **Added** `writing-std` now holds all 28 rules of pstack's unslop, each with its examples, word lists and id
  (for example "unslop 27"). The licence is in `references/unslop/`.
- **Added** A template for the PR body and a pattern for questions to others, with a recommended answer for each.
- **Changed** The rules on long dashes, headings, filler phrases, conclusions and over-compression are now stronger.
  The skill's own text has no long dash left.

### The Rust tests let nothing real out

- **Fixed** Nothing changes for you, only the tests. A test run opened Finder windows and left real `claude` sessions running.
  Every test sandbox now logs the system's opener in `PRW_OPEN_LOG`, finds only the fake `claude`, and ends its session hosts.

### Reading your plan's usage asks for no keychain password

- **Fixed** On macOS, reading your plan's usage no longer asks for your keychain password, after an update too. PR Watch
  reads Claude Code's login through Apple's `/usr/bin/security` command again, as before the switch.
- **Changed** Windows and Linux keep reading the login through the system's secret store.

## v1.282.1 · 2026-11-03

### PR Watch runs the new code after it updates itself

- **Fixed** After "PR Watch updated to vX", `prw serve` now ends and starts again from the new app. It keeps the same
  port and token, even when the app window is closed. Before, the old code ran until a hand restart.
- **Fixed** A window that was open comes back as before; a closed one stays closed. Nothing restarts while a check runs.

### Fixed My tickets showing every ticket as Nobody's

- **Fixed** Your tickets and subtasks show as yours again, and another person's subtask shows their name. In `prw`, the
  Jira search never asked for `assignee`, so every ticket read as unassigned and "not yours".

### The guard's refusal speed test no longer fails when the Mac is busy

- **Fixed** Nothing changes for you, only a test. `a_refusal_answers_in_under_twenty_milliseconds` failed when the Mac
  was loaded, because it held a refusal to a fixed 20 ms.
- **Changed** The test now compares a refusal with `prw version` in the same run. A refusal may cost at most 8 ms more.
  A second test shows a guard that sleeps 20 ms is still caught.

## v1.282.0 · 2026-11-02

### The Rust tests build as one test program

- **Changed** Nothing changes for you, only how fast a Rust check runs. The 70 test files of `rust/prw/tests` were 70
  programs that macOS checked one by one. They are now one program, `rust/prw/tests/testsuite/main.rs`.
- **Added** A test, `no_other_top_level_test_file_beside_the_testsuite_folder`, refuses a new `.rs` file in
  `rust/prw/tests` and names where it belongs.
- **Fixed** The test fakes (fake gh, fake claude) build once before the tests start. On a fresh check the first ten
  tests each waited on that build and ran out of time.

## v1.281.0 · 2026-11-02

### Approve by itself approves a clear review again

- **Fixed** Approve by itself approves a clear review again. The review now reads the switch the way Settings saves it.

## v1.280.0 · 2026-11-02

### The shipped skills load less
- **Changed** Every shipped skill now loads at most about 350 characters of description and trigger words, down from up to 1,074.
  Every phrase you can say to start one still works.
- **Changed** The `simple-message` skill is gone; `writing-std` holds its rules. An install or update removes the old copy
  and its link in `~/.claude/skills`, and says so. A copy you edited is moved to `~/.claude/skill-backups`.

## v1.279.0 · 2026-11-02

### My tickets: Accept the recommended answer

- **Added** A round of questions from PR Watch's session now shows, under each question, its recommended answer, one
  line of why and **Accept**. **Write your own** still opens the answer box. **Accept all** accepts every open question
  that has a recommendation.
- **Changed** Your answers are kept until the last question has one, and you can **Change** them until then. The session
  hears nothing before that. Then the whole round goes as one message, each question with its answer.

## v1.278.0 · 2026-11-02

### pr-implement asks every blocking question in one round

- **Added** A ticket's session now asks every question that blocks it in one round. Each has a recommended answer
  worded so that "yes" accepts it. Before, it could ask one, wait, then ask the next.
- **Added** `prw ask <KEY> "<question>" --recommended "<answer>" --why "<line>" "<next question>"` takes several
  questions. The ticket keeps each question with its answer and why in `questions`.
- **Changed** The session looks facts up in the ticket, the code and the reference repos, and no longer asks them.

### Listed what the old app did that Rust lacks

- **Added** Nothing changes for you, only a list. `dev/specs/rust-parity.md` marks what the old app did as "in Rust" or "missing".
  Sixteen items for the gaps are queued, and nine questions wait for the maintainer.

### Usage follows your plan, part 2: the tools read a plan with no 5-hour limit

- **Changed** Nothing changes for you in the app. `run-queue.sh usage` and the devboard's Usage card now read an
  answer with no `five_hour`. They show only the week, and the card drops its "5-hour window" row.

## v1.277.0 · 2026-11-02

### Sessions share one tests skill and one diagnose skill
- **Added** Sessions that write or fix code now read two shared skills, `tests` and `diagnose`. `tests` holds the
  test-first rules: red first, the two-edit test, mocks only at a boundary. `diagnose` holds how to find a cause.
- **Changed** `pr-implement`, `pr-fix`, `pr-check` and `ticket-workflow` point at them instead of repeating their
  own test-first text. `pr-implement` and `pr-fix` read one rules file, `pr-implement/references/rules.md`.

### Fixed the release zip so the app installs itself

- **Fixed** The app can install a new release by itself again. Before, `bin/build-app.sh` put hidden `._` files into the
  zip, so the updater found a changed app and refused it. The zip is now made with `ditto -c -k --norsrc --noextattr
  --keepParent`.
- **Fixed** A test now checks that the zip has no `._` entries.

## v1.276.1 · 2026-11-02

### Nine tests that failed after the switch pass again
- **Fixed** Nothing changes for you, only tests. Nine tests failed on `dc4c8d4`, and all nine pass from `81392165e` on.
- **Changed** `test_devtree` now checks that the app ships `skills-prw` and no `bin/`. Since the switch, the app carries only what `prw` reads.

## v1.276.0 · 2026-11-01

### Usage follows your plan: a plan with no 5-hour limit reads and shows right

- **Fixed** On a plan with no 5-hour limit, such as Ultra, Settings › Usage now reads your plan. It failed before with "the answer changed" whenever Anthropic's answer had no `five_hour`.
- **Added** The tab's first plan line starts with your plan's name, read from Claude Code's login, for example "Max · Your whole week: 37 % used". Without a name it reads as before.
- **Changed** A plan without a 5-hour limit shows no 5-hour line, and no 5-hour limit holds a pass of PR Watch's.

## v1.275.2 · 2026-11-01

### Updates download from your GitHub host

- **Fixed** Updates now install by themselves on our GitHub host. `gh release download` has no `--hostname` flag, so
  the download failed. The host is now passed with `GH_HOST`; only `gh api` and `gh auth` get `--hostname`.
- **Fixed** When gh fails, the log and the Update card now show gh's own reason, such as "unknown flag: --hostname".
  Before, the reason was empty.

## v1.275.1 · 2026-11-01

### A review of a big PR reads its whole diff

- **Fixed** A session can read the big command output Claude Code saved for it. The guard refused that file as outside
  the session's folders, so a long `gh pr diff` could not be read. Only the session's own `tool-results` folder under
  `~/.claude/projects/` opens, to read; a sibling session's folder and `~/.claude/settings.json` stay closed.

### Review sessions can use the tickets folder again

- **Fixed** A review can again read its earlier records and write the ticket's `WORK.md` in the `tickets_dir` folder.
  Since the switch the guard refused it with "outside your folders". The limits of a review session now name
  `tickets_dir` (`~` expanded) as a folder it may write in. Other kinds of session are not changed.

## v1.275.0 · 2026-11-01

### Rust builds can test on Linux through one command
- **Added** Nothing changes for you, a dev tool only. `run-queue.sh linux-test <folder>` runs `cargo test` of that
  folder's `rust/` on Linux in one Docker container named `prw-linux-test-<lane>`, always removed.
- **Changed** A build session's own `docker run` is now refused by the screen guard, so no unnamed container is left
  running.

### A review that ended moves its PR on

- **Fixed** A PR no longer stays in "In review" after its review ended. Once the comments are posted it moves to the
  author's turn, or to ready when nothing is outstanding. PRs already stuck there move on at the next check, with no
  new review.

### A review that ended moves its PR on

- **Fixed** A PR no longer stays in "In review" after its review ended. Once the comments are posted it moves to the
  author's turn, or to ready when nothing is outstanding. PRs already stuck there move on at the next check, with no
  new review.

### The review's note on the PR comes back whole

- **Fixed** The note a review leaves on the PR says what it said before the switch. The head line gives the result
  ("nothing to fix", "2 comments", "3 steps skipped") and the finish time in UTC and in your own time zone. The six-step
  bar shows each step as done, running, waiting or skipped, while the review runs and when it is finished.
- **Added** The note's fold "What the review checked" lists the review's questions with their answers, the files and
  lines it searched, and what it did not check. "How this review works" under it names the six steps and the main commit
  of each reference repo the review read.
- **Added** A review session writes those facts with `prw review ask`, `answer`, `searched` and `limit`. It names a
  skipped step with `--skip` and what it waits for with `--waiting` on `prw review heartbeat`.

### The review's note on the PR comes back whole

- **Fixed** The note a review leaves on the PR says what it said before the switch. The head line gives the result
  ("nothing to fix", "2 comments", "3 steps skipped") and the finish time in UTC and in your own time zone. The six-step
  bar shows each step as done, running, waiting or skipped, while the review runs and when it is finished.
- **Added** The note's fold "What the review checked" lists the review's questions with their answers, the files and
  lines it searched, and what it did not check. "How this review works" under it names the six steps and the main commit
  of each reference repo the review read.
- **Added** A review session writes those facts with `prw review ask`, `answer`, `searched` and `limit`. It names a
  skipped step with `--skip` and what it waits for with `--waiting` on `prw review heartbeat`.

### The app finds its updates again

- **Added** Check for updates finds the newest release again and installs it. Each release now carries the app archive
  `PR-Watch-vX.zip` and its `.sha256`, the files the updater looks for.
- **Changed** `bin/release.sh` refuses a build that lacks the zip, its `.sha256` or the DMG, so a release no updater
  can take is never cut.

## v1.274.2 · 2026-11-01

### The Rust tests pass on Linux

- **Changed** Nothing changes for you, only tests and the check's log. The Rust suite now passes on Linux. Five tests
  failed there in Docker, from their setup and not from the app.
- **Fixed** The test git remote started on `master` on a machine with no git settings, so a clone had nothing to check
  out. `git_remote` now starts it on `main`.
- **Fixed** The first-run test took the system's own `gh` from `/usr/bin` on Linux. It now sees only git beside the
  sandbox's fake.
- **Fixed** The session-name test read `ps` output that Linux cuts to 15 letters, and one settings test had no git
  identity. Both now fit Linux.
- **Fixed** The cross-system check read a failed job's log after it cancelled a run that Windows had not answered,
  and the log was gone. It now reads the failed job's log first, by its job number.

### Check steps show their time rounded

- **Fixed** Each step of the last check shows its time to one decimal, like "3.2 s", not "3.230586708 s".

## v1.274.1 · 2026-10-31

### Fixed the check failing to read three repos

- **Fixed** The check reads every repo again, and "Last check failed" goes away. Its GitHub query closed one brace
  too many since the switch to `prw serve`, so GitHub refused it.
- **Fixed** A new test counts the braces of the query and checks that each PR sits inside the repository.

## v1.274.0 · 2026-10-31

### The first update after the switch deletes the old app's files

- **Changed** The first update after the switch deletes the old app's files in `~/.pr-watch`: its JSON state, logs, records and leftovers. Going back to the previous release no longer works after it.
- **Changed** It keeps `config.json` and its `.bak`, your skills, instructions, presets, exports, support bundles and the clones in `checkouts/`. A worktree with a change or an unpushed commit stays too.
- **Added** `prw install --old-files` does the same step by hand. With `--dry-run` it lists what it would delete and changes nothing.

## v1.273.0 · 2026-10-31

### The Usage chart, in prw's Settings

- **Added** Settings › Usage draws the chart again: PR Watch's use of the week against its week budget. A dropdown picks Week or Day, and the words under it say where the week runs out.
- **Added** Each check now keeps one point of the week's use every 15 minutes. The chart needs a week budget and two points.
- **Changed** After the switch the chart starts empty and fills in over the first half hour.

### PR Watch runs on prw

- **Changed** PR Watch now runs on `prw`, its new program. The app starts `prw serve`, so it needs no Python and no Apple Command Line Tools.
- **Changed** Settings and the setup are pages of their own. The ⚙ button, Re-run setup and My tickets' Connect Jira open them, and the tour's Settings chapter is two stops at the gear.
- **Changed** The first start takes over from the old app once. It keeps what you set per PR, and the old LaunchAgent goes. Going back to the previous release works until its first update.
- **Changed** Your history starts empty. Older history stays in the old app's logs until the next update deletes them.

## v1.272.0 · 2026-10-31

### The switch's install, in prw

- **Added** Nothing changes for you yet. `prw install --switch` now takes over from the old app, and `prw serve` runs it once at its first start.
- **Added** It boots out the old LaunchAgent `local.pr-watch`, removes its plist and ends the old tmux server once no session works. It puts the release's skills over your old copies and keeps your edits. The hook and the permission rules in Claude's settings name `prw`.
- **Added** It copies what you set per PR once: wait marks, Auto-fix, Auto-push and your final marks on findings. The old files stay where they are, and a second run changes nothing.
- **Changed** An update now removes a skill's helper script that the release no longer ships, when you never edited it.

### The old Settings dialog's last controls, in prw's Settings

- **Added** Nothing changes for you yet. The new app `prw` now has four controls of the old Settings dialog that its Settings page lacked. They are Team presets, Reference repos, Usage numbers and Jira statuses.
- **Added** Team presets has New preset, New from your config, Edit, Duplicate, Delete (Hide for a built-in one) and Restore built-ins. A wrong field says why under it. A change made in another tab is told before it is lost.
- **Added** Reference repos show when each one was fetched and which commit is read. Fetch now fetches them.
- **Added** Usage shows what PR Watch used. With the read on, it also shows your plan's numbers and a row per kind of session.
- **Added** Jira moves list the project's statuses and when they were read. Read again asks Jira now.
- **Changed** Nothing changes for you, only tests. Seven controls each have a test of their own now. They are Wait for someone, a story's Jira comments and Stop. They are also End chat session, taking a link off a new ticket, the rules' check and the Logs folder.

## v1.271.0 · 2026-10-31

### What it did and the run picker, in prw

- **Added** Nothing changes for you yet. The new app `prw` now sends what What it did and its run picker read.
- **Added** A review keeps its steps and every row its session did. `GET /api/runs` lists the passes of a PR, newest first, and gives one with `&at=`. A pass stopped or let go keeps what it did so far and says it stopped.
- **Added** A card whose review runs shows its six steps with the count of each. A finished card whose session has closed shows What it did. A stopped one shows no finished line.

### Approve again and a card's session lines, in prw

- **Added** Nothing changes for you yet. The new app `prw` now sends what Approve again and the session lines of a card of yours read.
- **Added** A review that took your approval offers it back. The card says the approval was dropped and shows Approve again. It stays until GitHub counts an approval of yours again, a review offers Approve, or your change request stands.
- **Changed** Approve now waits while a review runs on the PR, and while your own change request stands. Approving over either would lift it.
- **Added** A card of yours names the session PR Watch tells about it, and what each open finding or comment is doing. An item is sent, on it, waiting at a prompt, stuck after 20 minutes, or waiting for a session. You can switch, stop, tell again or give the PR to a session of yours.

### The Sessions sheet, a card's session lines and Open in my session, in prw

- **Added** Nothing changes for you yet. The new app `prw` now sends what the Sessions sheet, a card's session line and Open in my session read.
- **Added** The Sessions sheet has a row for each session, live ones first, with a page of 50. A row shows what it is and which buttons apply. A session nothing owns shows red, with End it.
- **Added** A card shows the line of the session working on its PR. Once its review session has closed, the card shows that too, with Open terminal, Export and End session.
- **Added** A review that a usage limit holds can be opened in your own session. It starts in your folder of the repo with the line the review would run. The limit does not hold it, and the review stays in line.

### The review queue's parts of the page, in prw

- **Added** Nothing changes for you yet. The new app `prw` now sends what the review queue, the Approve button and a card's Push step read.
- **Added** `/api/status` holds `background`: whether reviews start by themselves, which ones run, and how many workers each queue has. Review now, Go first and the workers' buttons are drawn from it.
- **Added** A PR whose review runs, waits, is paused or offers its approval has the turn `reviewing`, `queued` or `ready`. A queued review has its place in its own queue and your order.
- **Added** A review held by a usage limit names the limit, and the line a session of yours can run. A card's Push step says what was pushed, or why the fixes wait.

## v1.270.0 · 2026-10-31

### The header's parts of the page, in prw

- **Added** Nothing changes for you yet. The new app `prw` now sends what the page's header and switches read. That is the check chip, the interval picker, Power, Auto review, Auto-rebase, Private review and the badges.
- **Added** `/api/status` holds the watcher: when the last check ran, the interval, the after-hours check and since when it is shut down. It also holds the chip's colour and Auto review's limits.
- **Added** Each repo's Automatic review switch, the Errors and Sessions badges, the saved look and What's new come with the status. A page opened on another port shows the same.
- **Changed** Every press on the page is answered with the whole status. That covers Check now, Power, the interval and any switch. The page puts it in place of its own.
- **Fixed** Private review reads its switch from `auto_review.mine.on`, where the page writes it. It read another key and showed on while it was off.

### The controls list of the page, and the controls prw lacked

- **Added** Nothing changes for you yet. The new app `prw` now answers the working hours picker, Solve on a conflict, a card's Auto-push switch and Re-run on a failing check.
- **Added** A card lists its failing required checks, each with its link to GitHub. Re-run runs a check's failed jobs again, once.
- **Added** The working hours picker saves its times and its switch. A wrong time saves nothing.
- **Added** Solve on a conflict starts the conflict session now, even when Solve conflicts by itself is off. A card's Auto-push switch works when its Auto-fix is on.
- **Added** `dev/notes/controls-list.md` lists each control of the page with the request it sends and the test that covers it. A test fails when the page sends something the list lacks.

### The shipped skills in prw's words

- **Added** Nothing changes for you yet. The new app brings its own copy of each shipped skill in `skills-prw/`, which names only commands `prw` has. The old app keeps `skills/`.
- **Added** `prw writing check <file>...` lists each sentence over 25 words and prints the reading grade. It exits 1 while a sentence is too long, and 2 when a file cannot be read.
- **Added** `prw <word> --help` exits 0 for a word of `prw` and 2 for any other.
- **Changed** A session may now run `prw config`, `prw writing check` and a read-only `prw jira`, and `prw step`, `prw now`, `prw chat`, `prw open`, `prw wait` and `prw unwait` where its skills call them.
- **Changed** The pr-review skill follows the pass `prw` runs: `start-pass` locks, `heartbeat` shows progress, `post` sends the findings and `end-pass` gives the verdict. A review session resolves a thread; it cannot reply to or delete a comment.
- **Added** The skills carry the rules found since. "Released" means published and registered, a QA query is run once before it is posted, and write-ticket reads the team's ticket rules.

## v1.269.14 · 2026-10-31

### prw checks for new releases and updates itself

- **Added** Nothing changes for you yet. The old app still updates itself until the switch. `prw` now has its own
  update: `prw update check`, `prw update apply` and `prw update auto`.
- **Added** The update reads the releases with the `gh` login. A release counts once a `.zip` of the app and its
  `.sha256` are attached. A beta counts only with Beta updates on.
- **Added** Update checks the SHA-256 of the download. On a Mac it also checks the signature. It swaps the app between
  two checks. A step that fails changes nothing and goes to Errors.
- **Added** A git checkout moves forward to the newest release tag. Local changes, or commits that are not in the tag,
  stop it with the reason.
- **Added** A session at work holds the update. Update asks first. The automatic update waits and tries again. You can
  also finish, so the session goes on, or stop it first.
- **Added** The installed skills merge with the new release. A file you changed on the same lines stays yours. The
  release's text waits beside it as `<file>.new`, said once in Errors.
- **Added** `GET /api/whatsnew` lists the sections of `CHANGELOG.md`. Each update is one line in `actions.log`.

## v1.269.13 · 2026-10-31

### Settings › Jira and Claude Code in prw

- **Added** Nothing changes for you yet: the old app keeps its own Settings until the switch. In `prw`, Settings › Jira
  has Work email and API token. Test says "Connected as <name>", or why Jira said no. Save keeps the pair where `prw jira
  login` keeps it, readable only by you and never in `config.json`.
- **Added** Settings › Claude Code has four switches: Review skills, Show waiting PRs when you start Claude,
  Ticket-workflow skill and Ticket board. Each does what its `prw install` flag does, and off undoes it. A skill folder of
  your own is kept.
- **Added** Each switch has "How it works ›", which lists the numbered steps of the skill from your copy, else the
  release's. Under Advanced are Your instructions and Permission rules, with "Add them for me".
- **Changed** The phone can look at these pages but cannot press Uninstall, Test, Save, a switch, a rule or an
  instruction. They answer on the Mac only.

## v1.269.12 · 2026-10-31

### A second PR Watch on the same settings folder opens the running one

- **Added** Starting `prw serve` again on the same settings folder starts nothing. It opens the running page and
  prints "PR Watch is already running: opened it."
- **Added** A copy with another `PRW_STATE_DIR` still runs. A lock left by a dead process does not block a start.

### Fixed test servers left running after the tests

- **Fixed** Nothing changes for you, only the tests. The tests' `prw serve` now ends with its test, also after a failed test or a panic, so none is left running.

### Settings' tools in prw: Rules, Effective settings, Team presets and Uninstall

- **Added** Nothing changes for you yet: the old Settings stays until the switch. `prw serve` now draws Rules,
  Effective settings, Team presets, Start in my session and Uninstall in `/settings/repos`, `/settings/tickets` and the frame.
- **Added** A rule is a row: a repo, a login or a group, how its PRs are reviewed and three switches. Drag a row inside its kind.
  Alt and an arrow on its grip move it too. A move across kinds is refused with the reason.
- **Added** Effective settings shows what each repo and author gets. Hover a cell to see the rule that decided it.
  The check under a rule says when it never applies, changes nothing or disagrees with another.
- **Added** Team presets: Use adds the preset's repos, sets their switches and saves. Undo last save puts it back.
  With an unsaved change in the form, it asks you to save first.
- **Added** Start in my session keeps its skill at once. Uninstall in the frame keeps your settings unless you untick Keep my settings.
- **Changed** A link to `/settings/<section>#<setting>` and the tour open the Advanced fold that holds the setting.
  `POST /api/rules/check` now answers the findings and the grid.

## v1.269.11 · 2026-10-31

### Settings' fields in prw, as htmx pages

- **Added** Nothing changes for you yet: the old Settings stays until the switch. `prw serve` now draws the fields of
  29 settings at `/settings/<section>`, a section at a time.
- **Added** Each field is checked as you type with the rules Save applies. Save appears only after a change, and Undo
  last save puts the version before it back.
- **Added** A save that fails opens its Advanced fold and shows the error under the field. It writes nothing.
- **Added** `?find=` keeps the matching settings, opens the fold they sit in and counts the matches per section.
- **Added** Until Jira is connected, Your tickets and Jira moves are one line with a Jira button.

## v1.269.10 · 2026-10-31

### First run in prw, part 3: the setup page at /setup

- **Added** Nothing changes for you until the switch. `prw serve` now serves the first run at `/setup` as HTML with htmx.
  Screen 1, "Before you start", shows only when git, the GitHub CLI or the GitHub sign-in is missing.
  Claude Code and Docker appear there only beside such a blocker.
- **Added** "Sign in to GitHub" runs `gh auth login --web` itself. It shows the one-time code, Copy code and the device link while it waits.
- **Added** Screen 2, "Your repos", ticks the repos where you opened or reviewed a PR in the last 90 days.
  It has a search over all your repos, Add, team presets and Automatic review.
  Start watching saves `config.json` and `config.json.bak`, and installs the review skills when Automatic review is on.
  It then runs the first check and ends with four "Later" rows that open Settings.
- **Changed** The addresses `/api/setup/state`, `fix`, `login`, `readable`, `jira`, `install`, `progress` and `import` are gone in prw.
  `/api/setup/uninstall` and `/api/setup/rules` stay.

### Ask › and the My tickets fold headings are no longer faded

- **Fixed** "Ask ›" and the fold headings of My tickets, such as Done, no longer look faded. A mask meant for cut text
  boxes also covered them. It now takes only a cut text box, which still fades its last lines.

## v1.269.9 · 2026-10-31

### Ask again also asks a teammate who only commented

- **Fixed** A teammate who only commented is now asked to review again. This happens once a push carries the fixes
  of all their comments and each has your reply. Before, only someone whose approval a push lost was asked.
- **Changed** `Ask again after fixes` skips a teammate GitHub already asks, a draft, a bot and you.

## v1.269.8 · 2026-10-31

### A teammate's comment after your PR merged makes the session ask you first

- **Fixed** A teammate's comment that comes after your PR merged, inside its ticket, now makes the session ask you
  first: "New PR on <KEY>" or "New ticket". Before, it asked for a ticket and replied "follow-up ticket" in each thread.
- **Changed** The message for such a comment says the PR is merged. `pr-fix` and `pr-implement` tell the session to
  change nothing and reply in no thread until you answer.

### A teammate's comment after your PR merged makes the session ask you first

- **Fixed** A teammate's comment that comes after your PR merged, inside its ticket, now makes the session ask you
  first: "New PR on <KEY>" or "New ticket". Before, it asked for a ticket and replied "follow-up ticket" in each thread.
- **Changed** The message for such a comment says the PR is merged. `pr-fix` and `pr-implement` tell the session to
  change nothing and reply in no thread until you answer.

## v1.269.7 · 2026-10-31

### Ask for reviewers also asks on a ticket whose story moved on to its next subtask
- **Fixed** A subtask's PR now gets its reviewer even when the story's session has already started the next subtask.
  Before, only the story's last subtask was asked, and the others got nobody until you asked by hand.
- **Changed** Nothing else changes for you. `prSeen` and `reviewersAsked` are kept in the ticket's `session.json`, not
  in the story's start.

## v1.269.6 · 2026-10-31

### A question about a repo move gets an answer, not a move
- **Changed** A session that asks "Move to <repo>?" now moves only on your yes or the name of a watched repo. A
  question like "why would you start it in ops?" gets an answer in the chat and the same ask again.
- **Changed** After a move that worked, the ticket's chat says "Moved to <repo>: its session starts there."
- **Fixed** The ticket's chat no longer says "No session runs for this ticket." while a move starts the new session.

## v1.269.5 · 2026-10-31

### A ticket the New ticket chat creates under your story is yours

- **Fixed** A ticket the New ticket chat creates under your story is now assigned to you. It shows in My tickets, and PR Watch can start it. Under someone else's story it stays unassigned, and the draft says so.
- **Fixed** The chat no longer copies all of the sibling's labels. `prw jira create` keeps a label only when the new text names it, lists the others as left out, and takes `--labels A,B` to choose them.

### prw installs itself: `prw install`, `prw uninstall` and `prw setup`

- **Added** Nothing changes for you yet. `prw install` writes `config.json` from your GitHub sign-in and links the
  review skills as your copy. A second run changes nothing. `--dry-run` writes nothing.
- **Added** `prw install --session-list` adds the waiting-PRs hook to `~/.claude/settings.json` after a backup in the
  state folder's `backups/`. `--ticket-workflow` and `--ticket-board` add the two extras. A skill folder of your own is kept.
- **Added** `prw install --check` lists what is missing with its fix and changes nothing. `--fix <tool>` runs the
  system's installer: brew, winget or your distro's.
- **Added** `prw uninstall [--keep]` ends the sessions and takes out the skill links, the hook and the permission rule. Without
  `--keep` it also removes your settings and the state folder. `prw setup` opens the setup page.

### The pages' plumbing for the new first run and Settings

- **Added** Nothing changes for you yet. `prw serve` serves the base of the new Settings at `/settings`. Its 14
  sections list their settings. The rarely used ones sit under a closed Advanced fold. The fold stays as you left it,
  also on your phone.
- **Added** The pages are minijinja templates. A development build reads them from their folder and reloads the open
  page when one changes. A release serves them packed into the program. A name a template uses that the code does not
  give fails with a message, never a blank.
- **Added** `pr-watch.db` has a small `memory` table for the page's own state, such as which folds are open.

### My tickets opens on the last list

- **Changed** My tickets now shows the last list at once when you open it, with its time ("as of 14:41"). While Jira is read again it says "checking now" and updates the list in place.
- **Changed** "Reading your tickets…" shows only before the first read was ever kept.
- **Fixed** After a failed read the last list stays. The title says "Jira did not answer 14:46 · as of 14:41".

### My tickets opens on the last list

- **Changed** My tickets now shows the last list at once when you open it, with its time ("as of 14:41"). While Jira is read again it says "checking now" and updates the list in place.
- **Changed** "Reading your tickets…" shows only before the first read was ever kept.
- **Fixed** After a failed read the last list stays. The title says "Jira did not answer 14:46 · as of 14:41".

### Chats in prw: the chat part, the read list, the Ticket chat and the New ticket chat

- **Added** Nothing changes for you until the switch. `prw` now runs every chat: each has its own session, started when it opens and ended after 30 idle minutes. Its thread stays after a restart.
- **Added** `prw read list` names every page address a chat can read, and `prw read <address>` gives it with passwords and tokens cut. `prw read pr`, `ticket`, `board`, `prs`, `log` and `code` read GitHub, Jira and the code.
- **Added** `prw sessions <chat> list`, `read` and `tell` let the Ticket chat read the sessions of its card and message the story's. A session at work gets the message when its turn ends. One held by a prompt gets nothing.
- **Added** The Ticket chat has a session of its own, never the ticket's. The plan card drops Build it when the build starts, and says "PR Watch builds it by itself." when it did.
- **Added** The New ticket chat drafts with `prw ticket-draft`. Jira sees nothing before your press of Create, which sends one create with the body converted for Jira. A likely duplicate asks "Create anyway?" first.
- **Added** A story's session closes its own ask for a ticket with `prw ticket-needed-done`. The ask leaves My tickets at once. An ask of another story is refused.
- **Fixed** A new ticket under your story is yours. It keeps only the labels its own text supports, never a sibling's.

### Tickets in prw, part 8: the QA note and a session that did not finish

- **Added** Nothing changes for you yet, the new `prw` is not the app. `prw jira qa <KEY> <file>` puts a ticket's QA note
  under For QA in its story's one status comment, in place, and leaves every other part as it is.
- **Changed** The pr-implement skill's "After the merge" writes the note to a file and runs `prw jira qa`, so PR Watch
  edits the comment itself. A story with no status comment gets nothing.
- **Added** A session that did not say `step <KEY> done` within 2 hours of the merge is one error in Errors, once per
  stay at finishing. Its session ends, and the step stays at finishing.

### Main passes the architecture test again

- **Fixed** Nothing changes for you, only the code's order. The architecture test failed on main since 2026-10-30.
  Ticket keys in the Rust code and its tests are now `ABC-1`, and three files that must name a tool are in its table.
- **Fixed** A ticket start's stop check asks `core/alive.py` whether the process runs, not the process list itself.
  Two files get their rows in `ARCHITECTURE.md`, and ten long files are back at their size limit.

## v1.269.4 · 2026-10-31

### Start picks the repo the ticket names over a parent's sweep results

- **Changed** A ticket whose title starts with a service, or whose text names its deployable such as `orders-orders`, now starts in that service's repo. Before, a parent's merged PRs could win.
- **Fixed** A merged PR that only adds results or docs files, such as a sweep's `results/*.md`, no longer counts as a repo clue. A story a sweep raised started in ops.

## v1.269.3 · 2026-10-31

### A chat message's line breaks show as breaks

- **Fixed** A session's chat message now shows its paragraphs as paragraphs. Before, a message sent with `\n\n`
  between paragraphs showed the characters `\n\n` on the page, as in the New ticket chat.
- **Fixed** Text inside backticks keeps a written `\n`, so code still shows as it was typed.

### Tickets in prw, part 7: the step line, the dialog on the card and drafts under a question
- **Added** Each row on My tickets gets a grey line with its step and whose move it is, for example "Building · working".
  A wait for you that ran long adds "reminded 17:05" in amber.
- **Added** A question Claude Code opens in a ticket's session window shows on the card, with a button for each choice.
  A click presses the keys a person would. A question that takes several choices is answered in the window.
- **Added** A question that names a draft shows it under the question by its file name, with a fold that holds its text.

### Tickets in prw, part 7: the step line, the dialog on the card and drafts under a question
- **Added** Each row on My tickets gets a grey line with its step and whose move it is, for example "Building · working".
  A wait for you that ran long adds "reminded 17:05" in amber.
- **Added** A question Claude Code opens in a ticket's session window shows on the card, with a button for each choice.
  A click presses the keys a person would. A question that takes several choices is answered in the window.
- **Added** A question that names a draft shows it under the question by its file name, with a fold that holds its text.

## v1.269.2 · 2026-10-30

### A ticket QA cannot test goes to Closed when its PR merges

- **Fixed** A ticket whose status comment says "Can QA test it: No" now goes to Closed when its PR merges. Before, it
  went to Ready to Test and QA got a ticket they could not test.
- **Changed** This holds whatever Settings › Tickets › Jira moves says for the merge. The ticket's row says "Closed: QA
  cannot test it". With "Yes", or with no For QA part, the merge moves it as before.

## v1.269.1 · 2026-10-30

### Fixed the divider between the columns running across the repos' row

- **Fixed** The divider between My PRs and the side column now starts at the tabs and links row. It no longer
  runs through the repos' row above, also when that row wraps.

### Tickets in prw, part 6: Plan and Build by themselves, the finishing word, comments, questions for others and decisions

- **Added** Nothing changes for you yet: the new `prw` does these, the app you use still runs the old code.
  With Plan on, `prw` starts the To Do tickets of an active sprint inside the working hours. Build does the same for a ready plan.
- **Added** A merged PR now tells the ticket's session to finish the delivery, once, and only with Finish in Jira on.
  A teammate's Jira comment goes to the session too, once per comment. Your own comments never do.
- **Added** `prw step <KEY> pr` asks Jira first. A ticket that left you or is Done stops the session with exit 3.
- **Added** `POST /api/tickets/auto`, `/question` and `/decision`. The card's Fully automatic switch sets Auto-fix and Auto-push.
  An answer with its link goes to the session and becomes a decision.
- **Fixed** The tab's `versions` were always empty. They now hold each step's version.

### Tickets in prw, part 6: Plan and Build by themselves, the finishing word, comments, questions for others and decisions

- **Added** Nothing changes for you yet: the new `prw` does these, the app you use still runs the old code.
  With Plan on, `prw` starts the To Do tickets of an active sprint inside the working hours. Build does the same for a ready plan.
- **Added** A merged PR now tells the ticket's session to finish the delivery, once, and only with Finish in Jira on.
  A teammate's Jira comment goes to the session too, once per comment. Your own comments never do.
- **Added** `prw step <KEY> pr` asks Jira first. A ticket that left you or is Done stops the session with exit 3.
- **Added** `POST /api/tickets/auto`, `/question` and `/decision`. The card's Fully automatic switch sets Auto-fix and Auto-push.
  An answer with its link goes to the session and becomes a decision.
- **Fixed** The tab's `versions` were always empty. They now hold each step's version.

### Tickets in prw, part 5: your instructions and a session's draft

- **Added** Nothing changes for you yet: the old app still runs until the switch. `prw` now adds, edits and removes your
  instructions, and keeps the skill of Start in my session. Each change is a line in the settings log.
- **Added** `prw` reads a draft a ticket's session wrote by the ticket's key and file name, only from that ticket's folder.

### Settings and Usage in prw, part 2: Settings › Usage
- **Added** Nothing changes for you yet: `prw` now reads your plan's usage and holds its passes, but the old app still runs until the switch. With `usage.read` on, `prw` asks the usage address for your plan's week and 5-hour window. It keeps the reading 5 minutes. `GET /api/usage` gives the tab its lines and rows.
- **Added** PR Watch's share is its sessions' units since the plan's reset over the units one % costs, learned from readings of 10 % or more. A reply counts once.
- **Added** The week budget, the 5-hour window and both stops hold a session of any kind before it starts. A queued review keeps its place and its card says "Waits: week budget"; one notification a day says PR Watch waits.
- **Added** A failed read is tried again after 5 minutes and counted as estimated for an hour. After that the tab says "Can't read your plan since 14:20: <why>" and Errors gets one record. The token is never written.
- **Changed** Turning the read on with no limit set picks week 20 %, no 5-hour cap and both stops at 90 %. Not built yet: the chart and `POST /api/usage/mine`.

### Tickets in prw, part 4: claims, the sibling's plan session and checkouts that go

- **Added** `prw claim-ticket <KEY>` and `prw unclaim-ticket <KEY>` in `prw`. A ticket you claim goes to Not yours, its
  session ends, and its row says "Not yours · you claimed it". A claim on a story reaches your subtasks.
- **Added** A claimed ticket's session gets exit 3 from `prw step`, `prw ask` and `prw question`. Start refuses it, and
  the check does not take it back until you let go.
- **Added** A subtask that goes to plan, because its sibling ended or you let go, gets its plan session at once. The
  conversation it had goes on, else a new plan session starts in a checkout of its own.
- **Added** A ticket's checkout is removed once its step is finishing, over or done and every PR is merged or closed.
  It stays while a session works in it or anything unsaved is in it.
- **Fixed** A resumed ticket session did not know its repo's host, so `gh` could ask the wrong server. It now reads the
  repo from its folder.

### Tickets in prw, part 3: Start, the session's words, Stop, Resume, the answer and Build it

- **Added** Nothing changes for you yet, the old app still runs. `prw` now starts a ticket: `POST /api/tickets/start`
  picks the repo, makes a checkout of its own and starts the plan session.
- **Added** The repo is the one the ticket's title, components or `Deployable:` line names. Only without one, a parent's
  merged PRs that changed code decide.
- **Added** A ticket's session speaks with `prw step`, `prw ask`, `prw unask`, `prw question`, `prw decided`,
  `prw repo` and `prw ticket-needed`. A step the table has no row for is refused with one line.
- **Added** `POST /api/tickets/stop`, `resume`, `answer` and `build` carry the version the page showed. Build it goes on in the
  plan session's conversation. A reply to "Move to <repo>?" moves only on a yes or a repo's name.
- **Added** `GET /api/tickets/instructions` lists your instructions, read in place. The start gives the session the ones
  for its repo.
- **Added** The PRs of a ticket PR Watch started get Auto-fix and Auto-push once.

## v1.269.0 · 2026-10-30

### Settings in prw, part 1: config.json read and saved
- **Added** Nothing changes for you yet: `prw` reads and saves Settings in its own build, and the app still runs on the old code. It keeps the same `config.json` and the same keys.
- **Added** `GET /api/config` and `POST /api/config`: every field is checked and each repo must be readable with gh on its host. A field left out takes its default. `check` stops after the checks. The old file is kept as `config.json.bak`.
- **Added** Undo last save (`GET /api/config/undo`, `POST /api/config/rollback`), the team presets (yours stay in `presets.json`), `POST /api/rules/check` and the reference repos (`GET /api/refs`, `POST /api/refs/fetch`).
- **Added** The words `prw auto-review-on|off [repo]`, `auto-rebase`, `auto-fix`, `auto-push`, `auto-merge`, `mine-review`, `ticket-plan|build|full`, `notify-on|off|test`, `auto-review-hours` and `switches <repo> <pr>`.
- **Added** `prw config <key>`, `prw rules` and `prw read refs` replace the skills' shell scripts. "Add them for me" copies `~/.claude/settings.json` to the `backups` folder before it adds the rules.
- **Changed** A save of a risky key from the phone is refused: change it on the Mac itself.

### Tickets in prw, part 2: a ticket's step kept and moved on events

- **Added** Nothing changes for you yet: this part is built in `prw`, beside the old app, and ships with the switch. Each
  check sends every ticket its whole picture, and the ticket's step moves from it.
- **Added** The last PR of a ticket merged moves it to finishing and takes its build session up again with its memory.
  Every PR closed unmerged makes it over. Jira Done with no PR open makes it done.
- **Added** A subtask that waits for a sibling is in "Waits for a subtask" and says whose turn it waits for. It goes to
  plan, once, when that sibling is done or over.
- **Added** A session of a ticket ends when its PR opens, and a ticket reassigned in Jira is "Not yours" until it is yours again.
- **Added** Build it, sent to `POST /api/tickets/build` with the version the page showed, moves Plan ready to Building. An old
  version is refused with "This ticket changed: reload".
- **Added** A state that waits for you reminds once after `tickets.remind_hours` hours (4 by default, 1 to 168), as a
  notice. The row says "reminded 17:05" beside the state.
- **Changed** A ticket's row reads its open PR while any PR is open ("#172 open · in review"). "after-merge waits" shows
  only once every PR is merged or closed. The grey line is the step's word ("Building · working").

### Tickets in prw, part 1: Jira's adapter, My tickets' reads and moves, and `prw jira`

- **Added** Nothing changes for you yet: this part is built in `prw`, beside the old app, and ships with the switch. `prw`
  now talks to Jira over HTTPS with the site from `config.json` and the login `prw jira login` saves.
- **Added** `prw jira` takes the jira-ticket skill's scripts as words: `login`, `fetch`, `root`, `sync`, `text`, `comment`,
  `create`, `description`, `transition`, `changes`, `attachments` and `render`. With no login each says to run
  `prw jira login`.
- **Added** `prw jira comment` fills a status comment's State column from GitHub at every post or `--update`: "Open",
  "Merged (`<sha>`)" or "Closed". A session never types it.
- **Added** The check reads your Jira tickets as its last step and keeps them. `GET /api/tickets`, `/read`, `/groups`,
  `/comments` and `prw tickets --json` answer from that read.
- **Added** Jira moves work in `prw`: Work starts, Its PR opens, Its PR merges and A story's last subtask merges, by
  itself or Ask me. A move takes the shortest path of transitions that passes no done, Won't Do, Blocked, Closed or
  Reopened status but its target. A status no path reaches moves nothing, and the row says why.
- **Added** A ticket whose status comment says "Can QA test it: No" goes to Closed when its PR merges, never to Ready to Test.
- **Changed** The guard lets a plan or build session read any ticket with `prw jira` and write only with `comment` and
  `transition <KEY> <id>` on its ticket's family. `create`, `description put`, `sync`, `changes --mark` and `login` stay
  refused to every session.

### Tickets in prw, part 1: Jira's adapter, My tickets' reads and moves, and `prw jira`

- **Added** Nothing changes for you yet: this part is built in `prw`, beside the old app, and ships with the switch. `prw`
  now talks to Jira over HTTPS with the site from `config.json` and the login `prw jira login` saves.
- **Added** `prw jira` takes the jira-ticket skill's scripts as words: `login`, `fetch`, `root`, `sync`, `text`, `comment`,
  `create`, `description`, `transition`, `changes`, `attachments` and `render`. With no login each says to run
  `prw jira login`.
- **Added** `prw jira comment` fills a status comment's State column from GitHub at every post or `--update`: "Open",
  "Merged (`<sha>`)" or "Closed". A session never types it.
- **Added** The check reads your Jira tickets as its last step and keeps them. `GET /api/tickets`, `/read`, `/groups`,
  `/comments` and `prw tickets --json` answer from that read.
- **Added** Jira moves work in `prw`: Work starts, Its PR opens, Its PR merges and A story's last subtask merges, by
  itself or Ask me. A move takes the shortest path of transitions that passes no done, Won't Do, Blocked, Closed or
  Reopened status but its target. A status no path reaches moves nothing, and the row says why.
- **Added** A ticket whose status comment says "Can QA test it: No" goes to Closed when its PR merges, never to Ready to Test.
- **Changed** The guard lets a plan or build session read any ticket with `prw jira` and write only with `comment` and
  `transition <KEY> <id>` on its ticket's family. `create`, `description put`, `sync`, `changes --mark` and `login` stay
  refused to every session.

### Reviews in prw, part 3: The private review of your own PR

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now reviews your own PR in private, and nothing goes to GitHub.
- **Added** `prw review-mine <repo> <pr>` (the card's Review now) starts the private review at once. With Private review on
  (`prw mine-review-on`, `mine-review-off` turns it off) a new head starts one by itself. A PR whose state another owner holds waits.
- **Added** `prw review self-start` prints the head, the earlier findings and the staged fixes the review reads before the push.
  `prw review self-end` keeps the findings file as findings of the PR, and its done moves the PR on.
- **Added** Findings show on the card with their place, problem and fix. The box marks them done, not relevant, left as is, open
  again, or picks whose fix settles a call. Each mark is one move through the table.
- **Added** `prw reply <repo> <pr> <ids> "<text>" --diff <file>` says where a fix is, as `--folder` does. Many ids take one answer.
- **Added** Stop telling and Tell again on a card hold back and bring back the work sent to your session.
- **Fixed** A "fixes staged" word handed after its push no longer asks the review to read them again.

### Reviews in prw, part 2: The review session's words

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now has the words a review session runs.
- **Added** `prw review start-pass <repo> <pr>` claims the PR and puts up one lock, a change request that says
  "Reviewing · step N of 6", with "How this review works" in a closed fold. `prw review heartbeat` refreshes it, about
  every minute.
- **Added** `prw review end-pass` gives the lock its final body, dismisses it, and posts the verdict and the triage note.
  The note before is deleted. The head is marked reviewed only when both went up, and the claim is always freed.
- **Added** `end-pass` answers within 30 s and the posting goes on. A post GitHub refuses is exit 1 with one line, never
  "pushed". A lock left on while GitHub was down comes off at the next check, or with `prw review tidy`.
- **Added** `prw review claim | release | threads | resolve | hide | post | status` are the rest of the pass.
  At Comments only (also when no rule answers) `end-pass` refuses an approval or a change request and posts nothing.
- **Added** Every comment `prw` posts ends with `<sub>🤖 Written by AI. It can be wrong.</sub>`. A full review's inline
  comments end with a longer line that tells the author to resolve the thread. An edit keeps one line, and replies carry it.
- **Added** Approve and Approve again (`POST /api/approve`) post your approval once, at the head the last pass offered.
  With Approve by itself off, a pass only offers it.

### `prw open` shows the reply drafted for a teammate's comment

- **Added** `prw open <repo> <pr>` now prints "Your drafted reply: <text>" under a teammate's comment that has a
  drafted reply. It is cut at 300 characters with "…". A comment with no draft shows no such line.
- **Changed** After the push posts the reply, the line is gone.

## v1.268.0 · 2026-10-30

### Reviews in prw, part 1: When passes start, and the queue

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now decides when a review of someone else's PR
  starts and in what order.
- **Added** A PR with a head not reviewed starts one pass inside the working hours when Auto review is on for its repo.
  A PR over `auto_review.max_lines` starts none, and its card says why. `auto_review.max_per_day` holds the rest until midnight.
- **Added** `auto_review.at_once.prs` passes run at once. The others wait in the queue: smallest first, yours first with
  `prw queue-order <repo#pr> ...` (`--auto` forgets it), and a PR that waited `auto_review.max_wait` before the smaller ones.
- **Added** `prw review-now <repo> <pr>` starts a full review at any hour, also with nothing new. It stays within the size
  and daily limits, and says which one stops it. `prw review-stop <repo> <pr>` ends the pass and does not start it again for that head.
- **Added** The page's Review now, Stop, Close, Pause, Resume, the busy question, your order and the workers' number work.
  A higher number of workers asks first. A full queue asks how: pause the last review, add a worker, or wait.
- **Added** A waiting pass keeps one record of what holds it, each reason with its end. The card names the one that ends last.

### What prw does to a PR, part 4: What a PR needs to merge

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now asks for reviewers, runs red checks again and merges.
- **Added** A PR of yours that `prw` sees with nobody asked gets one reviewer, in turn, once. A teammate whose review a
  push left behind is asked again, once per push, when their comments are answered.
- **Added** A red required check runs again once. If it is still red, the check session starts. Its words are `prw
  check-staged` and `prw check-call`. If main's own checks are red, nothing runs again and no session starts.
- **Added** `prw wait` holds the merge of a PR, or of its whole ticket with `--story`, until `prw unwait` or Clear on the card.
  A PR can also merge only after another PR (`--after`).
- **Added** Auto-merge is off until `auto_merge.on` is set, and each card has a switch (`prw switch <repo#pr> auto_merge
  on|off`). A PR that is approved and green is merged with the head `prw` read. A merge GitHub refuses shows GitHub's words.
- **Added** The page's Merged list works: × and Clear all take PRs off the page, and Delete branch removes the branch on GitHub.

### What prw does to a PR, part 3: Behind main and conflicts

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now rebases a PR that is behind main.
- **Added** With Auto-rebase on, a PR behind main is rebased in its worktree and pushed with a lease. Auto-rebase is off
  until `auto_rebase.on` is set, and each card has a switch (`prw switch <repo#pr> auto_rebase on|off`).
- **Added** A PR built on another of yours waits for that one, then moves only its own commits.
- **Added** A rebase waits for staged fixes: the push comes first, then the rebase follows it.
- **Added** A teammate's push after `prw` read the head refuses the rebase. Nothing is pushed and the PR goes back to In
  review.
- **Added** Rebase now (`POST /api/action` with `rebase-now`) rebases the PRs you press it on. With `ask` it only lists
  what it would do.
- **Added** A conflict git cannot replay moves the PR to Conflicts with main and starts the conflict session. Its words
  are `prw conflicts-solved` and `prw conflicts-call`. Solve conflicts is on until `solve_conflicts.on` is off.
- **Added** Each check trial-merges your open PRs into their base, so "behind main" and "conflicts with main" come from
  git and not only from GitHub.

### What prw does to a PR, part 2: Auto-fix and the fix session's words

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now starts the fix session by itself.
- **Added** A PR in Fixing with open findings or teammates' comments gets one fix session after 10 minutes. Auto-fix must
  be on and nobody may hold the PR. Your own session is told first. `prw claim` holds it back, `prw unclaim` gives it back.
- **Added** Auto-fix has a switch for each card (`prw switch <repo#pr> auto_fix on|off`) and the global `auto_fix.on`. The
  card shows its switch.
- **Added** The fix session's words: `prw open`, `prw ack`, `prw not-mine`, `prw reply`, `prw comment`, `prw change`,
  `prw change-done`, `prw now`, `prw net-failed` and `prw post-replies`. Each prints one line, and a refusal is one line.
- **Added** `prw comment` gives a teammate's comment a word and drafts its reply. The reply is posted after the push, or at
  once by the card's Post (`POST /api/teamcomments/post`), and never twice. `POST /api/teamcomments/mark` marks a comment.
- **Added** The card's Send, Auto-fix switch and Tell reach your session (`POST /api/action` with `thread-send`,
  `thread-autofix` and `thread-tell`). A teammate's comment after the merge reaches it marked as merged.
- **Fixed** The guard refused every word of a session that had a PR after it, such as `prw fixes-staged orders 167`.
  It now lets a word take its own arguments.

### The check loop inside prw serve, part 2: Errors, Health, Activity and Logs

- **Added** Nothing changes for you yet: `prw` is not released. `prw serve` now keeps Errors, answers Health and reads the
  logs for the Activity and Logs sheets.
- **Added** `prw report "<what went wrong>" [--pr <repo> <pr>] [--detail <text>]` keeps one error from any session or the
  app. The same cause counts up, tokens are blanked out, and it is announced once. `prw errors [--all]` and
  `prw errors-ack <id>...|--all` list and acknowledge. An acknowledged error that returns after an hour is back.
- **Added** `prw health` says `PR Watch: green` or one line per problem, and exits 1 when it is not green. It looks at
  gh's login per host, each repo, the state folder's size, the config, the last check, the sessions and open errors.
- **Added** `GET /api/errors`, `POST /api/errors/acknowledge`, `POST /api/page-error`, `GET /api/health`,
  `GET /api/activity` and `GET /api/logs` give the page what it shows. A check that runs past its limit is stopped and
  said in Errors.
- **Added** `POST /api/action` knows `reveal-log`, `reveal-logs` and `support-bundle`. `prw logs open events|actions`
  opens a log. The bundle is a zip of the logs, the error records and `config.json` with its tokens blanked out.
- **Added** `prw events --follow` prints each move, error and session event as JSON when it happens.

## v1.267.0 · 2026-10-30

### What prw does to a PR, part 1: the git adapter and Pushing

- **Added** Nothing changes for you yet: `prw` is not released. `prw` now pushes the fixes a session staged.
- **Added** `prw checkout <repo> <pr>` makes the PR's worktree in `checkouts/<repo>-<pr>` and prints its folder. It is
  removed once the PR is merged or closed and no session runs there.
- **Added** `prw fixes-staged <repo> <pr>` ends a fix job. The staged fixes are folded into the PR's one commit, its
  message kept, and pushed with `--force-with-lease` on the head the session read.
- **Added** When someone else pushed first, nothing is pushed and the PR goes back to In review. Each reply written with
  `prw reply` is posted in its thread after the push, as a comment and never as a review.
- **Added** With Auto-push off for a PR (`prw switch <repo#pr> auto_push off`, or `auto_push.on` in `config.json`) the
  fixes stay staged and the card says so. Turned on, the next check pushes them.

### The check loop inside prw serve, part 1: checks, Check now, the power and the events

- **Added** Nothing changes for you yet: `prw` is not released. `prw serve` now runs the checks itself, one at a time.
- **Added** A check starts at once, then `check_interval` seconds after the last one ended. Outside the working hours it
  waits `after_hours_interval`. In Manual (`0`) only Check now checks.
- **Added** `prw status`, `prw run`, `prw shutdown`, `prw power-on` and `prw reopen` press the page's buttons. The same
  words work in `POST /api/action`. Shut down holds after a restart until Power on.
- **Added** When GitHub cannot be reached, nothing is checked and the actions log says `paused: can't reach GitHub`
  once. The checks go on by themselves when it answers.
- **Added** `GET /api/check-steps` gives the four steps of the last check with their seconds and lines. A new comment,
  an approval, a merge, a close or a red check is one line in `events.log` and one notification.
- **Added** Once a day the logs move to the archive and the old rows go, as `prw daily` does.

### Sessions in prw, part 4: hooks, the page's terminal and the hook for your own sessions

- **Added** Nothing changes for you yet: `prw` is not released. Its sessions now tell it what they do through Claude's
  hooks (`prw event`), not by their screen.
- **Added** A session whose owner is done is closed. A new finding or comment for its PR resumes it with
  `claude --resume`, in a new host, under the same id.
- **Added** A session that ends with no done is started again once, then stopped. An idle session ends after 30
  minutes.
- **Added** `prw serve` answers `/api/sessions`, `/api/runs`, `/api/terminal/*` and `/api/action` (`end-rogue`), so the
  page can list sessions and open one in its terminal.
- **Added** `prw session-start` is the hook of a session you open yourself. It lists the PRs that wait for you and
  says the open findings once per head. `prw session-start --install` puts it in `~/.claude/settings.json`.

### Sessions in prw, part 3: sessions by job

- **Added** Nothing changes for you yet: the old app does not use it until the switch. `prw sessions start <kind> --repo <name> --pr <number> --ticket <key>` starts the session of a job, in a host.
- **Added** Every kind of session starts the same way. It gets its environment, its own Docker config with `DOCKER_HOST` from your current context, a trusted folder, the guard, and Claude Code's attribution off.
- **Added** A kind adds only its prompt, its model from Settings, its words and its folder.
- **Added** One record per session in `pr-watch.db` says who owns it. A second job on the same PR starts none, and a subtask's start leaves its story's session as it is. `prw sessions tell <repo#pr> <text>` reaches the session that holds the PR.
- **Added** At most `max_sessions` sessions run at once, 4 by default. A job over the cap waits its turn until a session ends.
- **Fixed** A long state folder no longer stops a session from starting. A socket path too long for a Unix socket is cut to the start of the id and a hash.

### Sessions in prw, part 2: the guard

- **Added** Nothing changes for you yet: the old app does not use it until the switch. `prw guard <limits>` is the hook that checks each tool call of a session before it runs, and answers in a few milliseconds.
- **Added** Each kind of session (review, fix, conflict, check, plan, build, chat) has one table of `prw` words. `prw guard words <kind> [--json]` prints it, as the "Your words" block of the first prompt, and the permission rules come from the same table.
- **Added** A session runs one plain command per call. A push, a merge, a Jira write and a path outside its folders are refused with one line saying what to do instead.
- **Added** A heavy build waits while the computer is loaded. `prw mac-waits [--json]` lists the sessions that wait.

### Sessions in prw, part 1: prw host and prw attach

- **Added** Nothing changes for you yet: the old app does not use them until the switch. `prw host <id> -- <command>` starts a session in a small program of its own, `pr-watch-session`, that keeps running when `prw` ends.
- **Added** `prw attach <id>` shows the session in your terminal; `Ctrl-]` or closing the window detaches and the program goes on.
- **Added** `prw send <id> <text>` types a line into the session. `prw screen <id> [--json]` prints its screen, and `prw sessions [--json]` lists the live ones.
- **Added** The session's socket sits in `sessions/` of the state folder, open to your user only. On Windows it is a named pipe, and the host runs from its own copy in `hosts/<version>/`.

### prw serve fills the cards the page reads

- **Added** Nothing changes for you yet: `prw serve` is not the app. Its cards now send teammates' comments in groups
  per author, a ticket's steps, and the merged PRs of the last day.
- **Added** `GET /api/map?ticket=<KEY>` gives a ticket's map from its kept step, with the PRs it has. A ticket with no
  kept step answers 404.
- **Changed** The check now keeps each teammate's open thread (author, file, line, first comment) in the PR's picture.

### prw serve gives the page and its cards

- **Added** Nothing changes for you yet. `prw serve` serves the page as it is, and `prw cards --json` lists the cards,
  but the Python app still runs until the switch.
- **Added** `prw serve` keeps its port and token, so the phone's address stays the same after a restart.
  `prw quit` stops it.
- **Added** `/api/status`, `/api/summary` and the Stages map are read from the kept states and never call GitHub.

### prw keeps a PR's state, reads GitHub in batches and keeps its items as rows
- **Added** Nothing changes for you yet: nothing calls `prw`. `prw state pictures` takes every PR's whole picture in one call and keeps the latest. Each state acts only on its own facts.
- **Added** `prw state done <key> <outcome> --job <id>` ends a job and starts the next owner once. A conflict, staged fixes, behind main, a change you asked for, a failing check, findings, a review and the merge come in that order.
- **Added** `prw state job <key> <job> take|give` and `prw state change <key>`. While fixes are staged or pushing, no rebase starts, and your own rebase parks the push with one line.
- **Added** `prw check --once [--json]` reads each repo of `config.json` in batches of 10 PRs. A repo that takes over 4 minutes fails alone. `prw state item` and `prw state items` keep a PR's findings, comments and changes as rows.

## v1.266.0 · 2026-10-30

### prw has a core, a testkit and the door for every state
- **Added** Nothing changes for you yet: `prw` is built beside the old app and nothing calls it. It now has `prw version`,
  `prw db`, `prw paths`, `prw tables`, `prw state move|list|moves|forget`, `prw logs rotate` and `prw daily`, with
  `--json` answers that carry a `version`.
- **Added** A PR, a ticket's step, a question, a session, a PR's item and a review pass have state tables. A move no table
  row allows is refused with one line, and the key is parked.
- **Added** `pr-watch.db` keeps the states and the moves, in WAL mode, with one `BEGIN IMMEDIATE` transaction per move.
- **Changed** `prw libfile --find <name>` with no path now exits 2 and names the caches. Put the path first.

## v1.265.34 · 2026-10-30

### Fixed a review's end-pass running past the 120 s Bash limit
- **Fixed** A review no longer reports an error on a big PR when its last step is slow. The `pr-review` skill now
  tells the session to run `end-pass` with a Bash timeout of 600000 ms, so it ends in the foreground.

## v1.265.33 · 2026-10-30

### Fixed a review's end saying "final status pushed" when GitHub refused it
- **Fixed** The lock on a PR could keep "Reviewing · step 2 of 6" after a pass ended, while the log said the final status
  was pushed. `review-status.py --final` ignored a failed `gh api PUT`. It now prints "final status not pushed: <why>" and
  exits with an error, so end-pass reports the failed status step.

## v1.265.32 · 2026-10-29

### end-pass no longer marks a PR it could not post to

- **Fixed** A PR is offered again when GitHub did not answer at the end of a pass. Before, `end-pass` marked the head as
  reviewed although no verdict and no triage note were posted. Now it marks nothing in that case, and still releases the claim.

## v1.265.31 · 2026-10-29

### A frozen repo fails alone, and a lock never waits for itself

- **Fixed** One repo whose read hangs is now stopped after 4 min and fails alone. The other repos are still
  checked and merged. Before, the stop came after 15 min, but the stuck watch restarted the watcher after 10 min,
  so no repo was checked.
- **Fixed** A state file's lock taken again by its own holder no longer waits for itself. A wait for another
  program's lock stops after 2 min with an error that names its pid and command.

## v1.265.30 · 2026-10-29

### Fixed a "ticket is needed" ask that stayed on My tickets

- **Fixed** A "ticket is needed" ask now leaves My tickets when the story's own session puts the work in a PR of the
  same ticket. The session runs `pr-watch-ctl.sh ticket-needed-done <KEY> <id> --why "<line>"`; the ask reads
  "withdrawn" and its why and who go in the action log.
- **Changed** An ask of another story cannot be taken back: the command is refused and the ask stays.
  `ticket-needed` now prints the ask's id, and pr-fix and pr-implement tell their sessions to close the ask in the same step.

## v1.265.29 · 2026-10-29

### The zip library moves to 9.1.3, closing two critical alerts

- **Fixed** Nothing changes for you. `prw libfile` reads jars as before. GitHub's two critical alerts for `zip` 2.6.1 ("Zip Cloaking") close, because `prw` now uses `zip` 9.1.3.
- **Changed** A jar entry whose two name headers disagree is skipped in a listing or a search. `zip` 9 reports it as an error.

## v1.265.28 · 2026-10-29

### A building ticket's row says Building

- **Fixed** A ticket's grey line under its row said "Planning · working" while the session was building. It now names the step, "Building" or "Planning", the same as the line above it.

## v1.265.27 · 2026-10-29

### Fixed tests showing real notifications on the Mac

- **Fixed** Nothing changes for you, only the tests. With `PR_WATCH_NO_SYSTEM_NOTIFIER=1` and no
  `PR_WATCH_NOTIFIER_LOG`, `notify()` still ran `osascript`, so test runs filled Notification Centre. It now shows
  nothing and returns "off".

## v1.265.26 · 2026-10-29

### Answered findings no longer wait as asked

- **Fixed** A finding the review closes leaves "asked" in the state log at once. That covers your mark, the push that
  carries its fix, and a pass that no longer finds it. The flow watch no longer says "Asked 11 min" about an answered finding.
- **Fixed** A merged or closed PR now ends its findings still open, one line each, so the flow watch never counts them.

## v1.265.25 · 2026-10-29

### A test for a second-repo window whose part ended

- **Changed** Nothing changes for you, only a test. A ticket's window in a second repo is held while its part runs
  (fixed in v1.265.24). The new test shows a window whose part ended is still rogue.

## v1.265.24 · 2026-10-29

### Fixed a recheck's verdict counting fixed threads as comments

- **Fixed** A recheck with nothing outstanding now ends with "Reviewed: nothing to add". It said "Reviewed: 2 comments, nothing blocking from me" when two fixed threads were resolved by someone else.
- **Fixed** The count now skips the reviewer's last reply when it starts with `Fixed in`, whoever resolved the thread. Before, it skipped only threads the reviewer resolved itself.

## v1.265.23 · 2026-10-29

### Fixed what several screens forgot after midnight

- **Fixed** After midnight, Auto review, the review map, the timeline, Undo last save, What's new and a switch's "off
  since" still see yesterday's lines. Since the daily move, a log holds only today, so each of them lost what the move
  put in `archive/`. A PR held yesterday by the daily limit is now taken again when its switch goes on. Each reader
  now reads the kept days through `logs.read_days`.
- **Changed** Nothing changes for you here. `bin/autoagain.py` moved to `bin/reviews/autoagain.py`, and the dev flow
  watch reads `state-machine.log` with its kept days.

## v1.265.22 · 2026-10-29

### The state folder's paths each have an owner and a lifetime

- **Added** Nothing changes for you. `bin/statefolder/table.py` lists every path PR Watch writes in `~/.pr-watch`, with
  the code that writes it and how long it stays. A test sandbox that leaves a path the table does not list now
  fails and names it.
- **Added** The table marks the paths that still have no end, such as `backups/` and `checkouts/`. They are known
  leaks, and a new one is refused.

## v1.265.21 · 2026-10-29

### Checks no longer hang on a repo's review file

- **Fixed** Since v1.265.20, the checks of some repos stopped and never finished, and a background review hung while posting its result. Saving a repo's review file waited for a lock its own step already held. Checks and reviews run again.

## v1.265.20 · 2026-10-29

### A merged PR's lines show once in Recent, not twice

- **Fixed** Recent no longer shows a merged PR's lines twice. When a PR merged, "merged or closed, its threads with
  your session dropped" and "the session … ended: its PR is merged or closed" each landed twice in the same second.
- **Fixed** The page and the timer both ran the threads' clean-up at once, and both saw the same merged PR. They now
  take turns with a lock (`bin/oneturn.py`); the one that finds it taken skips, and the other writes each line once.

## v1.265.19 · 2026-10-29

### Fixed a session restart on a new Claude Code breaking

- **Fixed** A fix or ticket session on an older Claude Code is restarted on the installed one again. Each check had
  written the same warning instead, because the check time was read as text, not a date.

## v1.265.18 · 2026-10-29

### The page's refresh list takes each part's own file names

- **Changed** Nothing changes for you. The page's list of files to refresh for (`dashboard/watched.py`) types no
  names. Each part names its own files, and the list collects them.
- **Fixed** Renaming a part's file could stop the page from refreshing for it, with no error. It now follows the
  rename. `bin/reporttell.py` and `bin/planusage/share.py` use the same names.

### The page's refresh list takes each part's own file names

- **Changed** Nothing changes for you. The page's list of files to refresh for (`dashboard/watched.py`) types no
  names. Each part names its own files, and the list collects them.
- **Fixed** Renaming a part's file could stop the page from refreshing for it, with no error. It now follows the
  rename. `bin/reporttell.py` and `bin/planusage/share.py` use the same names.

## v1.265.17 · 2026-10-29

### Raw spacing px in the page's CSS can only go down

- **Added** Nothing changes for you, only a test. `tests/test_architecture.py` now counts the raw `px` in `padding`,
  `margin` and `gap` per style sheet against `raw_spacing` in `tests/architecture.json`.
- **Changed** A new raw value fails the test and names the lines. A value turned into a `var(--space-*)` token lowers
  the kept number with `python3 tests/test_architecture.py --lower`.

## v1.265.16 · 2026-10-29

### Fixed state files written by two things at once

- **Fixed** Nothing changes for you. Four files had their own `.tmp` name when saved: the watcher's state, the follow
  offsets, the review steps and `~/.claude.json`. Two writers could break each other's file. They now use
  `core/files`: a unique temporary name per write and one lock per file.
- **Changed** The review count in `prwatch.py` uses the same lock and writer instead of its own.

## v1.265.15 · 2026-10-29

### A subtask left at its plan starts again once what it needs is done

- **Fixed** A subtask whose session ended at its plan now starts again by itself. This happens when the story's
  session took another subtask, and every subtask it needs is merged or closed. Before, it stayed In Progress with
  "No session on it." and no button, as API-5158 did after API-5159 closed.
- **Fixed** Until then, its row says "it waits for" and the key it needs. The story's row has Start when it could
  start.

## v1.265.14 · 2026-10-29

### PR Watch cleans up after updates and closed PRs

- **Fixed** An update that stopped half way left its download behind. The next update removes it.
- **Fixed** A PR's review folder stayed for good. It now goes once the PR is closed and off the Merged list.
  A new review pass also drops the last pass's check logs.

## v1.265.13 · 2026-10-29

### Jira is asked who you are once per login

- **Fixed** Jira gets fewer calls at every check. Who you are is asked once per login and kept; a new login asks again.
- **Changed** The ticket-change check reads every page of its search, as My tickets does, so both give the same list.

## v1.265.12 · 2026-10-29

### One function says whether and how a session ended

- **Fixed** Nothing changes for you in most cases. A session still running on the old tmux server could read as ended
  in some places, which showed a wrong "rogue" warning. All places now ask `core/tmux.ended()`, which checks every tmux
  server PR Watch uses.
- **Changed** The words "exited with status", "was stopped by signal" and "its window is gone" now live only in
  `core/tmux.py`.

## v1.265.11 · 2026-10-29

### A review pass keeps one record of why it waits, part 1

- **Fixed** A queued review's card now names the hold that ends last. Say Claude's plan limit and a Usage tab limit
  both hold it. The card shows the later one, and the review starts only after it ends. Before, the card always named
  the plan limit.
- **Changed** `background/held.json` now keeps why a pass waits and until when. It replaces `background/usageheld.json`
  and `background/planlimit.json`, which are moved into it once. The network pause, the working hours and Pause
  follow in later releases.

## v1.265.10 · 2026-10-29

### Logs: Keep logs for (days), and the past days after midnight

- **Fixed** Settings, General has a new "Keep logs for (days)" field, 1 to 90, default 7. Save keeps it. Before, a saved value was dropped.
- **Fixed** After midnight, the Logs sheet, Activity and the health check still show the past days. They read them from `archive/`. Before, they went blank when the log moved there.

## v1.265.9 · 2026-10-29

### The PR Watch page reports every error, not only one while it starts

- **Fixed** Nothing changes on screen. An error on the page after it started now lands in Errors, once per message with a count.
  Before, only an error during the start was sent, so a card that broke on a later refresh was told to nobody.
- **Changed** A late error reads "The page hit an error: …" in Errors. The line and Reload stay for a page that cannot start.

## v1.265.8 · 2026-10-29

### Auto-fix starts a fix session again when work is still waiting

- **Fixed** When a fix session ends while its PR still has work waiting, Auto-fix now starts a new one at the next
  check, once. Before, the PR sat still with a staged fix and the ticket asked which session is next.
- **Changed** The new session works in the same worktree, and the PR's card says "started again" with what waits. If it
  also ends within 30 min, or Auto-fix is off for that PR, the ticket asks which session is next, as before.

## v1.265.7 · 2026-10-29

### A waiting state reminds you once after 4 hours
- **Added** A state that waits for you now reminds you once after 4 hours. These are Plan ready, Stopped, Asks you,
  Not yours, Waits for GitHub, Your call, Held and Merge refused. You get one notification, and the state map says
  "reminded 17:05" beside the state.
- **Added** Settings › Tickets has Remind after (`tickets.remind_hours`, 1 to 168 hours, default 4). A state you leave
  sooner never reminds. A notice held back by your working hours or Notifications switch comes at the next check.
- **Changed** The first check after this update reminds every state already waiting longer than the setting, up to 7
  days past it.

## v1.265.6 · 2026-10-29

### A required check that stays red gets its own session

- **Changed** A required check of your PR that fails is now run again once by PR Watch. If it is still red, it gets
  its own session, `check-<ticket>-<repo>-<pr>`, with that check as its one job. It stages the fix and PR Watch
  pushes it. Before, the check was told to the PR's fix session in the middle of its work.
- **Changed** The card no longer says "Judged flaky". It says "PR Watch ran it again at 14:50", then which session
  is on the check. Check pass (`investigate_checks`) switches the rerun and the session. Off, the check waits for you.
- **Added** If the session cannot fix the check, for example a secret or the runner, the card says "needs your call"
  with its reason. The new skill `pr-check` and the words `check-staged` and `check-call` serve this session.

## v1.265.5 · 2026-10-29

### A ticket whose PRs merged or whose Jira is Closed no longer stays in PR open

- **Fixed** A ticket whose session said `step <KEY> done` while it was in PR open now moves on, through Finishing,
  to Done. Before, the word was refused and lost, and the ticket stayed in PR open.
- **Fixed** A ticket in PR open whose Jira status is Done or Closed now moves to Done at the next check, whoever said
  it. Seen on API-4664, which stayed in PR open for eight days.

## v1.265.4 · 2026-10-29

### Logs no longer grow without end

- **Fixed** Each log in the settings folder now holds only today. Past days move to `archive/`, one compressed
  `<name>-<day>.log.gz` per log, and go after 7 days. Read an old day with `zless`.
- **Changed** `errors.log` stays as it is, because it holds the open errors, not a log of days. The Sessions list
  now reads the archive too, so it still shows the last 7 days.

## v1.265.3 · 2026-10-29

### A finished ticket's checkout is removed

- **Fixed** A ticket's checkout in `checkouts/.dev` now goes once all its PRs are merged or closed. Before, only a PR's
  folder went, so old ticket folders piled up and kept the Mac busy.
- **Changed** It stays while a session runs in it or it holds uncommitted work, and says why once. The branch is kept.
  `actions.log` has one line per folder removed.

## v1.265.2 · 2026-10-29

### A session held by a repo part of a ticket is no longer called rogue

- **Fixed** A plan session in a repo part of a story no longer shows as a red rogue row in Sessions. Errors no
  longer warns about it. The rogue check read only the story's own start, not its repo parts (`API-1@repo`). It now
  reads both, and the Sessions sheet uses the same rule.

## v1.265.1 · 2026-10-29

### Drafted replies post after any push the review read

- **Fixed** Your session's drafted replies to a teammate's comments now post after any push the review read, also one
  you made by hand. Before, only a push by PR Watch posted them, so replies stayed unposted and the session kept waiting.
- **Fixed** A comment your session said fixed on an earlier head of the PR still counts. A rebase or another push in
  between no longer keeps its reply from posting.

## v1.265.0 · 2026-10-29

### A subtask whose session went to another subtask says it waits for it

- **Fixed** When the story's session moves on to another subtask, the one it left no longer stays in Planning with no
  session. Its row says "Waits for a subtask", and its plan is kept.
- **Fixed** It goes back to Planning once that other subtask's PR is open. The flow watch no longer counts it as stuck.

## v1.264.0 · 2026-10-29

### PR Watch answers "am I healthy?" itself

- **Added** `pr-watch-ctl.sh health` prints "PR Watch: green" and exits 0, or one line per problem and exits 1.
  `--json` gives the same as a list. Each line says what is wrong, since when, who owns it and which rule found it.
  For example: "session orders#167 waits for PR Watch since 21:10 UTC: replies not posted · app · waits".
- **Added** `GET /api/health` carries the same answer as `green` and `problems`, beside the `checks` lines of the Errors panel.
- **Added** The rules look at the check loop and the logins, a failing step, an error open over an hour and a rogue session.
  They also look at a session that waits for PR Watch over 30 minutes.
  They flag a key past its state's time limit, a step that did not come, and a state that GitHub or Jira contradicts.
- **Changed** `bin/prwatch.py health` now prints this answer, not every line of the health check. Those lines stay in the Errors
  panel's Health section.

## v1.263.4 · 2026-10-29

### The PR table has a row from In review to Pushing

- **Fixed** A PR whose fixes were staged while its review still read now goes on to Pushing. Before, the state check
  refused the move and the fixes stayed unpushed.
- **Changed** The state diagram draws the new arrow from In review to Pushing.

## v1.263.3 · 2026-10-29

### Settled fixes are pushed also after a rebase

- **Fixed** A PR whose findings are all agreed and whose fixes are staged now gets PR Watch's push, also when
  Auto-rebase rebased it first. Before, its card went back to Fixing and nothing was pushed.
- **Fixed** PR Watch's own push of staged fixes no longer waits an hour while Auto-rebase asks for the branch. The job
  that holds the branch keeps it.
- **Fixed** A rebase that changes none of the PR's patches keeps the review's read of your staged fixes. The card says
  Fixes not pushed, not Fixing. If the rebase changed the staged work, the review reads it again.

## v1.263.2 · 2026-10-28

### A change sent under another PR's comment ids no longer waits on its hand-off

- **Fixed** A fix session may send its change under another PR's comment ids while one handed change (`h1`) is
  open. The change now counts as `h1` done, so PR Watch reads it and pushes it.
- **Fixed** The session and the card get one line, such as "c15502, c15503 are not #201's: read as part of h1".
  Before, `h1` stayed open and the push waited with no word.

## v1.263.1 · 2026-10-28

### Fixed a background review's answer with a `$` being refused

- **Fixed** A background review no longer leaves a question open when its answer quotes code. The `pr-review` skill
  now puts text arguments of `review-plan.py` (`answer`, `ask`, `limit`) in single quotes, so a `$` or a backtick
  stays plain text. In double quotes, `${IN_PLAY_ENABLED:false}` was read as a variable and the call was refused.

## v1.263.0 · 2026-10-28

### My PRs: what a push fixed sits in the Push step, one row per fix

- **Changed** The Push step now says "pushed 468f9df · fixed 3 ⌄". The ⌄ opens a small panel under the steps with one
  row for each fix. The loose "pushed … fixed …" line under the card is gone. On a phone the step says "pushed ⌄".
- **Changed** Each row says the fix in the session's own words, with the teammate's first words muted before it. A
  click opens the row's fold: the comment, then the fix, code in monospace as in the chat.
- **Fixed** A row no longer shows the whole comment in a hover box over the cards. A handed change and the comments of
  another PR are listed too.

### My PRs: what a push fixed sits in the Push step, one row per fix

- **Changed** The Push step now says "pushed 468f9df · fixed 3 ⌄". The ⌄ opens a small panel under the steps with one
  row for each fix. The loose "pushed … fixed …" line under the card is gone. On a phone the step says "pushed ⌄".
- **Changed** Each row says the fix in the session's own words, with the teammate's first words muted before it. A
  click opens the row's fold: the comment, then the fix, code in monospace as in the chat.
- **Fixed** A row no longer shows the whole comment in a hover box over the cards. A handed change and the comments of
  another PR are listed too.

## v1.262.0 · 2026-10-28

### Every state has a time limit, so a stuck flow is seen

- **Changed** The ticket states page now shows a time limit for every state that is not an end. Nothing else
  changes for you in the app.
- **Changed** The limit is about three times the state's usual time, or 12 hours where it waits on you or a
  teammate. The dev flow watch reads these limits.

## v1.261.48 · 2026-10-28

### Fixed every switch being stored in its own shape

- **Fixed** Every switch in `config.json` is now kept the same way, as `{"on": …}`. Before, Notifications, Approve when clear, Suggest conflict fixes and Look into failing checks were plain true or false, and Automatic review used `enabled`.
- **Changed** The update moves an older `config.json` once: `.bak` keeps the last version, and `settings.log` gets one `config moved:` line. Your switches keep the values they had.
- **Changed** One reader, `switches.on`, reads every switch. `settings.log` now names Automatic review `auto_review.on`.

## v1.261.47 · 2026-10-28

### A PR rebased but not pushed yet says so, with the fix session as owner
- **Added** A PR the fix session has rebased, with the push still waiting for its build, no longer asks you to fix the
  conflict. The conflict row reads "Conflict solved, not pushed yet" and names the fix session.
- **Added** The Push step reads "rebased <sha> · push waits for the build, ≈ <time>". The time is the rebase's time
  plus the last wait from a change done to its push. With none known, it shows no time.
- **Changed** The state map files such a PR as Staged or Pushing, not "Conflicts with main". Flow watch no longer counts
  the build's wait as a stuck conflict. A push brings both rows back to normal.

## v1.261.46 · 2026-10-28

### A ticket whose PR merged leaves My PRs

- **Fixed** A ticket whose PR merged no longer keeps a card on My PRs that says "No PR yet". A merged PR is done there.
- **Changed** On My tickets, the row now says `#121 merged · after-merge waits · <session>` until the session finishes the delivery.

## v1.261.45 · 2026-10-28

### The PR card and the panel list say the same ready line

- **Fixed** A PR with only a handed change open now says "Not ready · 1 left" on its card. The menu-bar panel no
  longer says "ready" for it.
- **Changed** `bin/myprs/ready.py` now works out the whole line once: the points, the handed changes, a refused
  merge and the approval. The card and the panel only show it.

## v1.261.44 · 2026-10-28

### `now --clear` answers at once

- **Fixed** `pr-watch-ctl.sh now <key> --clear` no longer looks up the session first. It only removes the line, so it answers
  in under a second even when the Mac is busy.
- **Fixed** `pr-watch-ctl.sh now` skips the config reads before it runs. A busy Mac made them the slow part.

## v1.261.43 · 2026-10-28

### A review that reads a handed change is told it owes no reply

- **Fixed** The private review no longer tries to send "ready to push" for a change that was handed to the fix session. That change has no id, so the review used other ids, was refused and reported an error. The message now says the read is all PR Watch waits for.
- **Fixed** The review's standing rules say a message with no id to answer owes no reply.

## v1.261.42 · 2026-10-28

### A message that reached its session is no longer reported as not sent

- **Fixed** A message that arrived but whose send said "failed" now counts as sent. Before, the door typed it into the
  window and reported it lost, with an Errors record, while the session already had it.
- **Fixed** When a message is lost, `actions.log` now keeps what the socket send said.

## v1.261.41 · 2026-10-28

### A story of yours nobody has worked on gets its subtasks sorted at once
- **Changed** A story of yours that nobody has worked on gets its subtasks sorted at once. A subtask for you is
  assigned to you in Jira. One for someone else says who. One PR Watch is unsure of says so on My tickets.
- **Fixed** A story's subtasks now start in the order they need: a tests subtask starts after the code it tests, then
  blockers, then Jira's rank.

## v1.261.40 · 2026-10-28

### A subtask with no repo clue takes its story's

- **Fixed** A subtask with no clue of its own now starts in the repo its story names, not the first repo watched. A story titled "Orders | Pass Player Session Token" sends its subtasks to `orders`.
- **Changed** A title that begins "Name |" counts like "[Name]". The row's reason says "its story's title names orders".

## v1.261.39 · 2026-10-28

### A ticket start whose process died fails at once and says why

- **Fixed** A start on My tickets whose process died now fails at the next check, not after 20 minutes. The row says
  "its start stopped after" the last step it reached, with its error line.
- **Changed** A start's output goes to `start.log` in the ticket's folder, no longer to nowhere.

## v1.261.38 · 2026-10-28

### Each switch has one name and one help text

- **Fixed** Each switch has one name everywhere, and its help says the same in the flow, Settings, the panel, the tour and the log.
  Before, you turned on "Fix" or "Rebase when main moves", and the card and `settings.log` said "Auto-fix" and "Auto-rebase".
- **Changed** Settings › Automation names the switches as the PR card does: Auto-fix, Auto-push, Auto-rebase and Auto-merge.
  Two others are shorter now: Approve when clear and Suggest conflict fixes. The panel's rows are Auto-rebase and Private review.
- **Changed** The flow keeps its short step names: Review, Fix, Push and Merge on My PRs, Plan and Build on My tickets.
- **Changed** `pr-watch-ctl.sh switches --json` gives the step that holds a switch in `held_by`, for example `Push`, not `Enable Auto-push`.
  The field stays. The command's lines and the `settings.log` lines use the new names, for example "Auto-fix on". Old log lines stay as written.

## v1.261.37 · 2026-10-28

### One door for a pause's go on, a nudge, a given-back ticket and your session's message to the review
- **Fixed** Four messages to a session now go through one path. These are a paused review's "continue", a nudge to
  keep going, a dev session told it lost its ticket, and your message to the review. Each is sent once,
  by the session's messages when it takes them, and logged in one line in `actions.log`.
- **Changed** A test (`tests/test_layers.py`) now fails any send to a session, or typing into its window, outside
  `bin/reviews/tell.py`.

## v1.261.36 · 2026-10-28

### Fixed a fix session's worktree not following an amended PR

- **Fixed** You amend and force push a PR. A fix session's worktree still on the old head now moves to the new one.
  It no longer warns "it has commits not on GitHub". Your staged changes are kept.

## v1.261.35 · 2026-10-28

### A conflict with main gets its own session

- **Changed** A PR of yours in conflict with main now gets its own conflict session, `conflict-<ticket>-<repo>-<pr>`.
  PR Watch rebases the branch in its own clone first. A conflict you solved before is replayed and pushed, with no
  session. Any other starts a session whose one job is that conflict. It solves and stages the files, and PR Watch
  pushes with a lease. If it cannot tell which side should win, the card shows a call.
- **Changed** Solve, and Solve conflicts by itself, no longer send the conflict to a session that is working on
  something else. A session on a conflict finishes it, even when main moves again meanwhile.
- **Changed** Your own PRs no longer get a Suggested resolution from a short pass. Other people's PRs still do.
- **Added** `pr-watch-ctl.sh conflicts-solved` and `conflicts-call`, the conflict session's two words, and the
  `pr-conflict` skill it follows.

### A conflict with main gets its own session

- **Changed** A PR of yours in conflict with main now gets its own conflict session, `conflict-<ticket>-<repo>-<pr>`.
  PR Watch rebases the branch in its own clone first. A conflict you solved before is replayed and pushed, with no
  session. Any other starts a session whose one job is that conflict. It solves and stages the files, and PR Watch
  pushes with a lease. If it cannot tell which side should win, the card shows a call.
- **Changed** Solve, and Solve conflicts by itself, no longer send the conflict to a session that is working on
  something else. A session on a conflict finishes it, even when main moves again meanwhile.
- **Changed** Your own PRs no longer get a Suggested resolution from a short pass. Other people's PRs still do.
- **Added** `pr-watch-ctl.sh conflicts-solved` and `conflicts-call`, the conflict session's two words, and the
  `pr-conflict` skill it follows.

## v1.261.34 · 2026-10-28

### PR Watch pushes the fixes your session staged

- **Changed** Your session no longer pushes. It stages its fixes and runs `pr-watch-ctl.sh fixes-staged <repo> <pr>`, and PR Watch pushes them while Auto-push is on.
- **Changed** PR Watch folds the fixes into the PR's one commit in its own clone. It pushes with a lease on the head the review read, then posts the session's note and its replies.
- **Changed** No "push now" word is sent to any session. A change handed with `pr-watch-ctl.sh change` gets none either.
- **Changed** A push refused because someone pushed meanwhile overwrites nothing. The PR goes back to review, and the card says "pushed meanwhile".
- **Added** One job holds a PR's branch at a time, in this order: conflict, rebase, fixes, check, push. A job that waits shows "waits: the rebase job holds the branch". A hold ends after 60 minutes.
- **Fixed** A change sent under another PR's comment ids was refused or left waiting with no line. It is now pushed, and the card names those ids in one line.

## v1.261.33 · 2026-10-28

### Review windows are named like the other sessions

- **Changed** A review window is now named `review-<repo>-<PR>`, and one opened again `review-<repo>-<PR>-2`, like
  your other PR Watch sessions. A review already running keeps its old `pr-watch-<repo>-<PR>` name until it ends.
- **Changed** The card's live line says "Reviewing #12" for a review window, not the window's name.
- **Fixed** A fix or ticket session that fails to start gives its name back. The next start is no longer `-2`.

### Review windows are named like the other sessions

- **Changed** A review window is now named `review-<repo>-<PR>`, and one opened again `review-<repo>-<PR>-2`, like
  your other PR Watch sessions. A review already running keeps its old `pr-watch-<repo>-<PR>` name until it ends.
- **Changed** The card's live line says "Reviewing #12" for a review window, not the window's name.
- **Fixed** A fix or ticket session that fails to start gives its name back. The next start is no longer `-2`.

## v1.261.32 · 2026-10-28

### Sessions are named by their job, ticket, repo and PR

- **Changed** A fix session Auto-fix starts is now named `fix-ABC-4951-team-repo-121`, and the story's session
  `plan-ABC-4951-team-repo` (`build-…` for a start after Build it). That name is its window and its name in Claude Code.
- **Changed** A second session for the same job and PR adds its round: a fix session started again is
  `fix-ABC-4951-team-repo-121-2`. No ticket, no ticket part: `fix-team-repo-201`.
- **Fixed** A message for a PR could reach the session of another PR when two sessions shared a name. It now goes
  to the session named for that PR.
- **Changed** Sessions that already run keep their old names until they end. Review windows keep theirs for now.

## v1.261.31 · 2026-10-27

### Fixed `prw libfile --find` finding nothing inside a package cache

- **Fixed** A review can now run `prw libfile --find RiskTierCreated.json` and get the jar and the entry that hold it. `--find` searched only two folder levels and never looked inside jars.
- **Changed** `--find <name>` with no path searches every known cache, Maven's first. It lists matching folders, files and jar entries as `<jar>!<entry>`.
- **Fixed** A folder inside `~/.m2/repository`, such as a package version, is no longer refused as "not in a package cache".
- **Changed** `prw libfile --help` and the usage line show `--find` and `--grep`. The review prompts and skills say the same.

## v1.261.30 · 2026-10-27

### Start, Resume, Stop and Build it are decided by the table

- **Changed** The table now decides Start, Resume, Stop and Build it. A click it has no row for is refused with one
  line. Nothing starts, stops or is told. Start on a session that runs says "ABC-8's session runs: Stop it first".
  Build it in Building says "ABC-8 is in build: Build it is not a step from there".
- **Changed** A session is kept under its own ticket's key. A subtask's Start no longer touches its story's session,
  and the next subtask gets its own entry.
- **Changed** A click that read an old version is refused in the same call, as before, with "This ticket changed:
  reload". Your answer is checked for its version only.
- **Fixed** A Start or Resume that is refused after the table allowed it, or breaks, goes back to the state it
  came from. Build it that the session did not get goes back to Plan ready.

## v1.261.29 · 2026-10-27

### A fix session or chat that died no longer counts as running

- **Fixed** A fix session or a chat whose Claude Code has died no longer blocks the next step. Before, a stored
  "started" kept takeover, the push and the grants waiting on it. They now ask whether the process runs.
- **Changed** A session whose state cannot be read yet, or that began less than 2 minutes ago, counts as unknown, not
  as dead. `bin/health/running.py` gives the answer: running, not running or unknown.

### A fix session or chat that died no longer counts as running

- **Fixed** A fix session or a chat whose Claude Code has died no longer blocks the next step. Before, a stored
  "started" kept takeover, the push and the grants waiting on it. They now ask whether the process runs.
- **Changed** A session whose state cannot be read yet, or that began less than 2 minutes ago, counts as unknown, not
  as dead. `bin/health/running.py` gives the answer: running, not running or unknown.

## v1.261.28 · 2026-10-27

### The New ticket draft preview shows the body as Jira will

- **Added** The draft card and the chat bubbles show headings, tables and code blocks as Jira will. No raw `##`, `|` or backtick marks stay.
- **Fixed** A word between single stars, like `*finance*`, showed its stars. Jira shows it bold, so the preview now does too.

## v1.261.27 · 2026-10-27

### PR Watch's own chat windows are never called rogue

- **Fixed** A live side chat window no longer shows as a red row on Sessions or in the rogue session warning in Errors.
  End it can no longer close it. The check held only fix and ticket windows. It now holds a live chat's too.
  A chat whose record ended is still rogue.

## v1.261.26 · 2026-10-27

### A new ticket's related tickets become real Jira links
- **Added** In the New ticket chat, each related ticket the session names is now a Jira link with the right type: "is blocked by", "blocks" or "relates to". The preview lists them, and a `×` takes one off before Create.
- **Changed** `ticket-draft set link=…` refuses a link type the site lacks and names the site's types, so the chat asks instead of guessing.
- **Changed** The `write-ticket` skill's Dependencies section and the links name the same tickets.

### A new ticket's related tickets become real Jira links
- **Added** In the New ticket chat, each related ticket the session names is now a Jira link with the right type: "is blocked by", "blocks" or "relates to". The preview lists them, and a `×` takes one off before Create.
- **Changed** `ticket-draft set link=…` refuses a link type the site lacks and names the site's types, so the chat asks instead of guessing.
- **Changed** The `write-ticket` skill's Dependencies section and the links name the same tickets.

## v1.261.25 · 2026-10-27

### A fix session PR Watch started can give its word on a teammate's comment and post its replies again
- **Fixed** A fix, ticket or chat session of PR Watch can again say a teammate's comment is fixed and post the replies.
  Both were refused as if the session were a review's window. Only a review's window is refused now.
- **Fixed** A fix session's reply in a thread and its handed change no longer count as the review's.

## v1.261.24 · 2026-10-27

### A session restarted for a Claude Code update keeps its record

- **Fixed** A session PR Watch restarts for a Claude Code update is no longer called rogue, and Sessions shows no End it for it. Before, the new process had no record and End it would have killed a live fix session.
- **Fixed** A finding that comes while a session restarts is sent once it is back. Before, the session counted as ended meanwhile.
- **Fixed** A session that takes a PR over with `pr-watch-ctl.sh claim` gets that PR's worktree in its guard at once. Before, its guard refused `git fetch` there.

### A session restarted for a Claude Code update keeps its record

- **Fixed** A session PR Watch restarts for a Claude Code update is no longer called rogue, and Sessions shows no End it for it. Before, the new process had no record and End it would have killed a live fix session.
- **Fixed** A finding that comes while a session restarts is sent once it is back. Before, the session counted as ended meanwhile.
- **Fixed** A session that takes a PR over with `pr-watch-ctl.sh claim` gets that PR's worktree in its guard at once. Before, its guard refused `git fetch` there.

## v1.261.23 · 2026-10-27

### The repos sit on their own row, My PRs and My tickets below

- **Fixed** The repos (All and each repo) now fill a row of their own. My PRs and My tickets sit on the row below, over the cards, with the links at the side column's left edge. Before, My tickets could wrap alone to the next line. Under 820 px the links follow the two tabs.

## v1.261.22 · 2026-10-27

### Fixed a recheck's "Fixed in" reply counted as a comment in its verdict
- **Fixed** A recheck whose only comment was fixed now ends with "Reviewed: nothing to add". Before, its own "Fixed in"
  reply in the thread it resolved made it say "Reviewed: 1 comment, nothing blocking from me".
- **Changed** A reply of the reviewer in a thread the author resolved still counts as a comment.

## v1.261.21 · 2026-10-27

### A stuck watcher restarts by itself and says where it was stuck

- **Added** A check that has not finished after 10 minutes awake, with PR Watch not paused, is now ended and started again.
  The watcher first saves where it was stuck to `watcher-stuck-<time>.txt` in the state folder. Actions.log gets one line
  and you get one notice: "Watcher restarted: no check finished for 10 min; stuck in <place>".
- **Changed** A slow check that finishes within 10 minutes is left alone.

## v1.261.20 · 2026-10-27

### A review's report, answer and skill question reach a session once

- **Fixed** A review's report, a review's answer to your session's reply and a skill clash question now go to the session once. One that got no answer in time is not sent again.
- **Changed** Each of these messages writes one line in `actions.log`: what, to whom, how and the result.

## v1.261.19 · 2026-10-27

### A subtask's session has its own name and window

- **Fixed** A subtask you start now gets its own session name and window, such as `API-5169 · Implementing`. Before, it took the name of its story's session and the story's session ended.
- **Fixed** Messages for the story's PRs now reach the story's session, as the subtask's has another name.

## v1.261.18 · 2026-10-27

### A row names the session that has it, and what it does now

- **Fixed** A conflict handed to a fix session is now one row under that session, not a "You" row plus a "No session"
  row.
- **Changed** That session's name on the card says what it does now, such as "rebased · running tests · 6 min".

## v1.261.17 · 2026-10-27

### A PR with no fix session says so, and offers to start one

- **Added** A PR whose fix session ended, was lost or never started now says so on its card. The Fix step reads
  "1 comment waits · no session" in amber. One button, `Start a fix session`, starts the Auto-fix session in the PR's
  worktree with the staged work. The menu of other sessions sits next to it.
- **Changed** The rows of that PR name "No session" where they said "You" or "Nobody yet".

## v1.261.16 · 2026-10-27

### A message to a session arrives once

- **Fixed** A message PR Watch sends a session now arrives once. A send with no answer is no longer sent again or typed in as well.
  The line says "may still arrive" instead of "failed", and the same message is not sent again for 10 minutes.
  On My PRs the session's log settles it two minutes later.
- **Changed** Nothing else changes for you. Every message now goes through one door, `bin/reviews/tell.py`, which writes one line in
  `actions.log` for it: what, to whom, how and the result.

## v1.261.15 · 2026-10-27

### My tickets draws again with a ticket's ask and the side chat open

- **Fixed** My tickets no longer shows the red banner and the "page could not start" toast when it draws again while the
  side column is open. The column was drawn inside the next draw and broke it. It is now drawn right after each draw.

## v1.261.14 · 2026-10-27

### A fix session's GitHub step that fails on the network is tried again by itself

- **Fixed** A fix session whose push, reply posts or description edit fails on the network no longer waits for you.
  It runs `pr-watch-ctl.sh net-failed <repo> <pr> push|replies|description "<error>"`. PR Watch pauses, and when
  GitHub answers again it tells the session once to finish the step.
- **Changed** An error that is not the network, such as a refused push, still goes to you. The `pr-fix` skill says both.

### A fix session's GitHub step that fails on the network is tried again by itself

- **Fixed** A fix session whose push, reply posts or description edit fails on the network no longer waits for you.
  It runs `pr-watch-ctl.sh net-failed <repo> <pr> push|replies|description "<error>"`. PR Watch pauses, and when
  GitHub answers again it tells the session once to finish the step.
- **Changed** An error that is not the network, such as a refused push, still goes to you. The `pr-fix` skill says both.

## v1.261.13 · 2026-10-27

### Fixed fix, ticket and chat sessions missing the shared session setup

- **Fixed** A `gh … --web` in a fix, ticket or chat session no longer opens a page on your screen. These sessions now
  start with `GH_BROWSER=true`.
- **Fixed** A session on an Enterprise repo now reaches that host with a bare `gh api repos/…`, not github.com. It
  starts with `GH_HOST`, and with `PR_WATCH_CONFIG` for a test install.

## v1.261.12 · 2026-10-27

### Every process check follows one rule
- **Changed** Nothing changes for you on screen. `bin/core/alive.py` now says whether a process runs. It must be listed
  by `ps`, started when its record says, and not be exiting. If `ps` fails, the answer is "unknown".
- **Fixed** Five checks answered differently for a zombie, an exiting process, a reused process number and another
  user's process. They are the session list, the Mac wait, the rebase run, the frozen-pass check and the pass loop.
  They now answer the same.

## v1.261.11 · 2026-10-27

### A ticket's start record no longer says "started" with no process

- **Fixed** Resume on a ticket whose session had no process refused with "PR Watch's session is on it already". Now a
  "started" record over 2 minutes old with no live process of its session ends as "no process ran", and Resume starts
  again.
- **Fixed** The check that ends a session's record now also looks at its process, not only its tmux window. A failed
  tmux read, a Claude stuck exiting or a window that went no longer keep the record.

## v1.261.10 · 2026-10-27

### A fix that is only a description edit no longer gets the push word
- **Fixed** A fix session is no longer told to push a fix that is no commit. Before, it still was when the file it
  edited had been deleted by the time pr-watch looked, as with the description of a PR. pr-watch now tells it to apply
  the description and post its replies.

## v1.261.9 · 2026-10-27

### A replaced review session is told at once and gets no more messages

- **Fixed** A message for a PR no longer goes into a reopened review window whose review a newer one replaced. Before,
  your session's message reached that old session, and its first command waited before it was refused.
- **Fixed** `threadread.py start` now checks for a newer review before any `gh` call, so a replaced session is
  refused at once.

## v1.261.8 · 2026-10-27

### A review's verdict no longer counts a finding twice

- **Fixed** A pass with one open comment and a triage note about the same finding now ends with "1 comment", not
  "2 comments". The note counts as one only when no thread or reply is counted.

## v1.261.7 · 2026-10-27

### Fixed the page scrolling past the end of My PRs with a side pane open
- **Fixed** With a ticket's chat open on My PRs, the page no longer scrolls below the list. The side pane keeps one
  height under the header. It covers the chat, the ticket column and the New ticket chat. A short list gives no page scroll.

## v1.261.6 · 2026-10-26

### Fixed sessions passing PR Watch's old folder on

- **Fixed** A session no longer hands its own Docker folder on. Before, Docker Desktop, opened from a session, kept
  that session's `DOCKER_CONFIG` for good, so the folder `~/Workspace/tickets/.pr-watch` could not go.
  A session now gives your Docker config back to what it starts or opens.
- **Fixed** A tmux server that a session started took the session's Docker folder as yours. PR Watch now remembers
  your folder in `PR_WATCH_DOCKER_FROM` and reads it from there.
- **Added** The Errors panel names an old state folder under "state folder". It lists what still uses it, so you
  can quit and reopen those. When nothing uses it, it shows the `rm -rf` line that removes it.

## v1.261.5 · 2026-10-26

### The check panel's time scale fits its width
- **Fixed** The time scale of **Read GitHub** in the check panel no longer runs its labels into each other. It
  takes the smallest step that leaves room: 1, 2, 5, 10, 15, 20, 30 or 60 s, then minutes. It draws again when the
  panel's width changes. Only the last label has the unit, as in "45 s", and it ends inside the scale.

### Fixed a failing test of the ticket skill's PR rules

- **Fixed** Nothing changes for you, only a test. `test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready` failed since v1.236.1 because the skill now tells its session to run `gh pr ready` on a draft of its own. The test now checks that rule: `--draft` is never used, and `gh pr ready` appears once, for a draft of its own.

## v1.261.4 · 2026-10-26

### A ticket's card on My PRs stays once drawn

- **Fixed** A ticket's card on My PRs no longer appears, goes and comes back. A running story stays when one read leaves it out. It goes when the next read lacks it too, or says it stopped.
- **Fixed** A read of the groups that failed or came back empty leaves the cards as they are.
- **Fixed** A press on "My PRs ›" for a card that is not there yet reads the groups at once, not after up to a minute.

### Fixed 17 failing page tests and three small page faults they found
- **Fixed** In the Ocean Breeze theme, the header status now shows a white focus ring when you tab to it. It was blue on the blue band and could not be seen.
- **Fixed** Typing in a word of a Rules line no longer shuts its list when the typed text scrolls inside the field.
- **Fixed** The tour's "Ask about it" stop now works before My tickets was opened. It showed no Chat button and no row to ask about.
- **Changed** The tour shows "Review stages." before "A review's result.", the order they now have on the card.
- **Fixed** Tests only: 17 `test_pages` tests failed since v1.237.2 because the page moved on. They now expect the interval as "1m between", the light background `rgb(238, 240, 243)` and the header's new widths.

## v1.261.3 · 2026-10-26

### My tickets draws once

- **Fixed** My tickets no longer shows a second card, or a "Reading your tickets…" box beside it. The note and the card now each get their own box, and a draw that failed halfway is thrown away.

## v1.261.2 · 2026-10-26

### A busy chat shows a working line

- **Fixed** A chat whose session is busy now ends with a working line. It shows moving dots, then what the session
  does and for how long. For example "Reading the code · 40 s" or "Waiting for a helper: reading the Jira setup ·
  2 min 59 s". Before, a busy session that sent no line left the thread silent.
- **Changed** A busy session with no open call and no run now reads "thinking" on My PRs cards too. A background
  helper reads "waiting for a helper" with its description. The line is gone while the session is idle.

## v1.261.1 · 2026-10-26

### A chat message that fails once is tried again
- **Fixed** Busy Claude servers or a busy session no longer lose a chat message. It is tried again, then typed into the
  session's window, and it arrives once. The line says "Claude's servers were busy; not sent." only when every try failed.
- **Fixed** The line's button says "Send again" while the session runs, and "Start the session and send" only when it is
  gone. A line no longer ends in two dots.
- **Fixed** The box and the attachment row clear at once when you send. A pasted text shows as "pasted text" in the
  bubble. A ticket chat whose session has no process says it waits and sends when the session runs again.

## v1.261.0 · 2026-10-26

### The New ticket chat reads tickets, PRs, checks and code

- **Fixed** The New ticket chat can now look things up. It checked nothing before, because this Claude Code has no
  `Grep` or `Glob` tool and a chat gets no free Bash. It now checks Jira for the same ticket, reads the PR behind a
  failing check and searches the code at main.
- **Added** Read-only words of `pr-watch-ctl.sh` for a chat's session: `code <repo> <pattern> [-- <path>...]` and
  `code <repo> show <path>`, `board open` and `board "<words>"`, `prs all` or `prs <repo>`, `pr-checks <repo> <number>`
  and `refs` (the reference repos). None of them writes to Jira, GitHub or a work tree.
- **Changed** The New ticket chat's list no longer holds `Grep` and `Glob`; the other sessions keep theirs.

## v1.260.3 · 2026-10-26

### A fix session that runs is no longer counted as ended

- **Fixed** A fix or dev session that PR Watch started, and that still runs, keeps getting its items. Since v1.259.15 PR Watch took sessions in `pr-watch+` windows for gone, so it stopped telling them and the card said "nothing open".
- **Fixed** A session whose process runs again loses its "ended" mark at the next check, so the items that waited are told.

## v1.260.2 · 2026-10-26

### Fixed a fix without a commit leaving the PR in Pushing

- **Fixed** A fix that changes no file of the repo, such as a new PR description, no longer leaves the PR on
  "Fixes not pushed" for ever. Once every finding is settled, those findings are done at once. Your session is told
  to apply the description on GitHub itself and post its replies with `post-replies`. A fix with a commit is pushed
  as before.

### Fixed a failing test of a full review's folders

- **Fixed** Nothing changes for you, only a test. `test_a_full_review_has_its_record_folder_as_one_of_its_folders` failed since v1.236.4: a review now has more folders than the record folder, and the test left a folder in the test home. It now looks for the record folder among them and uses a home of its own.

## v1.260.1 · 2026-10-26

### A New ticket draft keeps the headings of its body
- **Fixed** The New ticket draft now keeps headings such as `## User story`. Claude Code refused a quoted body with a
  newline before `#`, so the session had to drop the headings. It now sends the body on one line with `\n` for each
  line break, and `ticket-draft <chat> body` turns them back into line breaks.

## v1.260.0 · 2026-10-26

### The Stages button is a tinted blue word

- **Added** The **Stages** button is blue on a soft blue fill with a blue edge, so it stands out from the other small buttons. It looks the same on a PR card, a teammate's row and a ticket's row.
- **Changed** `ui/button` has a new variant `stages`, with the tokens `--btn-stages-ink`, `--btn-stages-bg`, `--btn-stages-edge` and `--btn-stages-hover`. Every theme keeps 4.5:1 for the word.

## v1.259.22 · 2026-10-26

### The PR table has a row for every move PR Watch really makes

- **Changed** Nothing changes for you except the log. The PR table now has the rows for Pushing to Waits for GitHub
  and Pushing to Fixing. It also has rows from Held to Behind main, Conflicts with main and Check failing, and back.
  The state log no longer says "would refuse" for these moves.

## v1.259.21 · 2026-10-26

### A background review reads the ticket by the skill's real path

- **Fixed** A background review no longer gets refused when it reads a ticket through the folder the skill link points
  into, such as `~/.pr-watch/skills/jira-ticket/jira-fetch.sh`. The review's list now allows that folder, as an
  absolute path and as `~/...`.

## v1.259.20 · 2026-10-26

### A drafted reply posts after a push the review read again

- **Fixed** Your session is now told to post its replies after a push that the private review had to read again. Before, `post-replies` said "none drafted" and the session posted by hand. The comments the push fixed now count as pushed, only when PR Watch had told the session to push.

## v1.259.19 · 2026-10-26

### A PR Watch test run that holds for a ticket session is no build

- **Fixed** A ticket session's wait for a build (`bin/buildwait.py`) no longer waits for a `tests/run.sh` that only holds
  for it. Before, both waited for each other until the wait gave up after 540 s.
- **Changed** A held run leaves a mark in the `machold` folder of the state folder while it holds. A run past its hold
  still counts as a build. The review lock's build line follows the same rule.

## v1.259.18 · 2026-10-26

### The ticket card is drawn with the PR card's parts

- **Changed** A ticket's card on My PRs now looks like a PR's card. Its title is one line, cut with "…" when long, and its text sizes are the PR card's. It keeps its tint.
- **Changed** The state sits beside the title, with its words under it. The line under the title lists the repo, the key's Jira link, the PR count, "fully automatic" and **My tickets ›**.
- **Changed** **My tickets** is a plain link there, no longer a pill. **Chat** and **Open terminal** are blue links and **Stop** is red.
- **Changed** The Read, Plan, Build, Test and PR steps use the PR card's dots and lines. **Plan** is one line like a PR card's **Review**.

## v1.259.17 · 2026-10-26

### A fix with nothing left open goes on to wait for GitHub

- **Fixed** A pull request whose session only answered a comment now goes from Fixing back to Waits for GitHub. Before, the
  flow watch logged "would refuse" for it, and the PR would have stayed in Fixing once the table decides.

## v1.259.16 · 2026-10-26

### A ticket's Open terminal names the session it opens

- **Fixed** The sheet of a ticket's Open terminal is now titled with the session's own name, "API-4822 · Implementing", not "PR Watch's session on it". The line under it is unchanged.

## v1.259.15 · 2026-10-26

### Fixed the live line of a fix session on a My PRs card

- **Fixed** A fix session's card shows what it does again, such as "running tests" or "waits for a build slot". It had
  none since sessions got `pr-watch+` names. A session of your own, `pr-watch+mine-`, still gets no line.

## v1.259.14 · 2026-10-26

### Queues migrated to item files on queue branch

- **Changed** Nothing changes for you, only development tooling. All queues now live as item files in `dev/queue/<lane>/` on the `queue` branch.

## v1.259.13 · 2026-10-26

### Fixed a failing test of the release's file groups

- **Fixed** Nothing changes for you, only a test. `test_every_tracked_file_is_in_exactly_one_group` failed since
  v1.259.11 because `.claude-plugin/marketplace.json` was in no group. `.claude-plugin/` is now an app path.

## v1.259.12 · 2026-10-26

### Opened My PRs card body aligned with the title

- **Fixed** An opened **My PRs** card's body and its folds now start at the card's title column instead of under its top-level chevron.

### Stages on a teammate's PR row's second line

- **Changed** **Stages** now sits at the right end of a teammate's PR row's second line, right under **⋯**. The title line holds the title and **⋯**.

## v1.259.11 · 2026-10-25

### Fixed a failing test of the unit tests' temp folder

- **Fixed** Nothing changes for you, only a test. `test_the_unit_tests_leave_nothing_in_the_temp_folder` failed since v1.259.9 because it runs `test_decisions`, where one test failed. That test is fixed, so this one passes again.

### Fixed a failing test of when a host counts as reached

- **Fixed** Nothing changes for you, only a test. `test_a_host_is_reached_only_when_no_step_failed_to_reach_it` failed since v1.259.9 because it asked `pr_watchd` for `reached_hosts`, which moved to the `health` module. It now asks `health`.

## v1.259.10 · 2026-10-25

### Fixed the Draft to Waits for GitHub arrow in the ticket states picture
- **Fixed** The ticket states picture now draws the move from Draft to Waits for GitHub above the other PR states. It no longer runs through In review and Fixing.
- **Fixed** Two tests of the states page failed since v1.259.4: `test_every_state_has_its_place_and_nothing_crosses_a_box` and `test_the_committed_page_and_picture_are_the_ones_the_tables_draw`. The PR part's own picture now starts a little higher to fit the arrow's words.

### Fixed a failing test of the Auto-push name in a PR's map
- **Fixed** Nothing changes for you, only a test. `test_a_running_state_is_running_and_the_pushing_switch_names_auto_push` failed since v1.259.4. A staged PR now goes straight to In review, so Pushing is no longer on its way to Merged. The test now looks at Pushing from a PR in Reworking.

## v1.259.9 · 2026-10-25

### Fixed a failing test of the page's size

- **Fixed** Nothing changes for you, only a test. `test_the_dashboard_loads_no_more_code_than_before` failed since v1.259.6 because the page grew by 30 bytes. The page now serves CSS without its line indents, and the limit in `tests/architecture.json` goes down to 1103448 bytes.

### Fixed a failing test of My tickets' list of functions
- **Fixed** Nothing changes for you, only a test. `test_pyright_finds_no_fault_in_its_modules` failed since v1.259.4
  because pyright found five type faults in `move.py`, `own.py` and `pick.py`. Each is now typed so pyright is
  quiet, and the code does the same as before.

### Fixed a failing test of the ticket command's decided
- **Fixed** Nothing changes for you, only a test. `test_decided_command` failed since v1.259.4 because it read the
  answer back from the list of questions, which a read question now leaves. It reads `questions.json` instead, and
  checks that the list is empty.

### Fixed a failing test of the switches' help words
- **Fixed** Nothing changes for you, only a test. `test_every_switch_says_what_on_gives_what_off_means_and_its_default`
  and `test_the_default_is_the_config_s_or_the_switch_s_own` failed since v1.259.0 because they did not know the
  new switch `ticket_card_full`. They now list it, off by default.

### Fixed a failing test of the rebase feature's contract
- **Fixed** Nothing changes for you, only a test. `test_it_gives_these_functions_each_typed` failed since v1.259.0
  because `committer` was given by `bin/rebase/api.py` but not listed or typed. It is now in the contract, typed,
  and in the README's table.

### Fixed a failing test of what's new last showed
- **Fixed** Nothing changes for you, only a test. `test_the_release_what_s_new_last_showed_is_the_page_s_look` failed since
  v1.258.1 because `tests/looks.py` took the name of `dashboard/looks.py`. It is now `tests/rawlooks.py`.

### Fixed a queued test that already passes
- **Fixed** Nothing changes for you, only a test. `myprs.test_api.Contract.test_it_gives_these_functions_each_typed` is
  named without its `tests` folder, so it cannot load. The test itself, `myprs.tests.test_api`, passes since a fix in v1.258.1.

### Fixed the size limit test of big files
- **Fixed** Nothing changes for you, only code moved. `test_the_big_files_only_shrink_and_a_new_file_stays_small` failed
  since v1.257.12 because nine files had grown past their limits. Code moved into `bin/health/stepfail.py`,
  `bin/reviews/localgit.py`, `bin/reviews/passverdict.py` and `bin/skills/skilltree.py`, and the chat tests split in two.

### Fixed the app's download going over 5 MB
- **Fixed** The app's download is lighter again. `test_the_bundle_and_its_dmg` failed since v1.257.12 because the DMG was
  5.8 MB, over the 5 MB limit. The app no longer carries each part's own `tests/` folder, and the DMG is packed tighter.

## v1.259.8 · 2026-10-25

### Fixed a failing test of the tickets' read at a check

- **Fixed** Nothing changes for you, only a test. `test_a_check_reads_when_the_last_read_is_61_s_old_…` failed since v1.257.0 because each read now asks Jira who you are (`/rest/api/3/myself`) before your tickets. The test now expects that call in each read.

### Fixed a failing test of the tickets' read

- **Fixed** Nothing changes for you, only a test. `test_get_answers_from_the_kept_read_and_post_reads_jira_when_due` failed since v1.257.0 because a read now also asks Jira who you are (`/rest/api/3/myself`), for your name in the side column. The test now expects five calls.

### Fixed a failing test of a row's side facts

- **Fixed** Nothing changes for you, only a test. `test_a_row_carries_its_side_facts` failed since v1.257.0 because it still expected "You" as the assignee of your own row. Since v1.257.0 the side column shows your Jira name, taken from the row's `me`. The test now gives the row a name.

### Fixed a failing test of what the reviews hook on a save

- **Fixed** Nothing changes for you, only a test. `test_save_on_this_host_tells_the_reviews` failed since v1.256.5 because it counted every feature's hook on `save.done`, and My tickets and the usage gate hook it too. It now counts only the reviews' hooks.

### Fixed a failing test of the compiled modules in a sandbox

- **Fixed** Nothing changes for you, only a test. `test_a_sandbox_process_reads_the_run_s_compiled_modules_and_compiles_none` failed since v1.256.5 because `tests/bytecode.py` left the scripts in `skills/` out of the run's compiled modules, and four of them compiled again. It now compiles `skills/` too.

## v1.259.7 · 2026-10-25

### Fixed a failing test of one component per file
- **Fixed** Nothing changes for you. The My tickets side column now has one component per file. The decisions list and
  the column's pick are plain helpers. `test_one_component_per_file_in_its_own_folder_and_no_shadow_dom` failed since
  v1.256.5.

### Fixed a failing test of a Done row on My tickets
- **Fixed** Nothing changes for you, only a test. `test_no_start_and_no_session_of_pr_watch_s_on_a_done_row` failed since
  v1.255.11 because it still expected a session line on a Done row. It now expects no line, as the release intended.

### Fixed a failing test of files that name no team's ticket
- **Fixed** Nothing changes for you, only a comment. `test_shipped_files_name_no_repo_language_build_tool_or_team_key`
  failed since v1.255.7 because a comment in `bin/devsession/stale.py` named a team's ticket key. It now names `ABC-1`.

### Fixed a failing test of the limits a session's guard grows
- **Fixed** Nothing changes for you. A session's guard no longer moves its folders when its grants file sits outside
  `devgrants` in PR Watch's state folder. `test_the_limits_grow_by_the_worktrees_…` failed since v1.255.7 because the
  move took the temp folder for the old state.

## v1.259.6 · 2026-10-25

### Fixed a failing test of the sidegrip's style layer

- **Fixed** Nothing changes for you, only a test. `test_component_style_sits_in_the_components_layer` failed since v1.254.3 because the rules of `dashboard/ui/sidegrip/sidegrip.css` were not in `@layer components`. They are now, like every other component.

### Fixed two failing tests of review sessions

- **Fixed** Nothing changes for you, only tests. Two tests in `tests/test_sessions.py` failed since v1.252.1 and v1.253.0 because the app changed on purpose and they still expected the old text. The comment verdict now counts the triage note's open item ("Reviewed: 2 comments"). The end-pass line now reads "or the newer head your pass read after a push".

### Fixed a failing test of the cards' golden file

- **Fixed** Nothing changes for you, only a test. `test_cards_are_the_same_as_before` failed since v1.252.0 because every card now carries `approvedTimes` and `tests/fixtures/cards-golden.json` did not. The golden file now has it.

### Fixed a failing test of the timers the rule keeps

- **Fixed** Nothing changes for you, only a test. `test_every_timer_is_in_the_rule_s_kept_list` failed since v1.252.0 because the new `CLAIM` timer in `bin/reviews/reviewfacts.py` was not in the rule's kept list. It reads no remote state, so it is now listed in `DECISIONS.md`.

### Fixed a failing test of a ticket session's pull request

- **Fixed** Nothing changes for you, only a test. `test_it_bases_its_branch_on_an_open_pr_it_needs_else_main_and_never_asks`
  failed since v1.248.2 because it wanted no `--draft` anywhere in the `pr-implement` skill. The skill now says
  "Never `--draft`" on purpose, so the test checks that line and that `--draft` appears only there.

### Fixed two failing tests of dropping reviews

- **Fixed** Nothing changes for you, only tests. `test_minereview.Dropped` failed since v1.244.0. The state folder is
  the config's own now, so the tests looked for the queue in the wrong folder. They now set the folder after the
  config is read.

### Fixed a failing test of copying an install

- **Fixed** Nothing changes for you, only a test. `test_a_copy_is_the_install_with_every_path_moved_to_its_own_folder`
  failed since v1.244.0. It took the last `launchctl` call for the bootstrap. Since then a read (`print`) follows it.
  The test now looks at the last change.

### Fixed two failing tests of test_decisions

- **Fixed** Nothing changes for you, only tests. `test_a_save_names_the_keys_it_changes_and_logs_them` and
  `test_the_interval_and_the_next_check` failed since v1.244.0. The state folder is the config's own now. The tests
  still handed it in as a setting. They now set it the way the app does.

## v1.259.5 · 2026-10-25

### Closed the item for a test that already passes

- **Fixed** Nothing changes for you, only a test. `tickets.tests.test_answer` failed on v1.243.1, and v1.259.4 already fixed it. The module now passes.

### Fixed a failing test of answering a ticket's question

- **Fixed** Nothing changes for you, only a test. `tickets.tests.test_answer` failed since v1.243.1 because it
  expected the row's old words. The row now says "approve your answer in its session." and "it has your answer and
  goes on.", and the step moved into its hover. The test now expects these.

### Fixed the failing test of the page's weight
- **Fixed** The page now loads about 140 KB less. It serves each script without its comment lines, as it already does for styles.
- **Fixed** `test_the_dashboard_loads_no_more_code_than_before` failed since v1.242.3: about 70 small changes had each added a little. Its limit is now `1107396` bytes.

### Fixed 3 failing tests of the My tickets rows

- **Fixed** Nothing changes for you, only tests. Three tests of `test_ticketrows` still looked for a status line on a row and for a subtask that opens. Both moved to the side column. They now check that a subtask line is picked, not opened, and that the status is in the side column.
- **Fixed** The tests could unpick a clicked subtask, because the gallery's other My tickets samples gave the side column their rows late. They are now unmounted first. A fourth test, of a move asked of a subtask, now looks for Move and Not now in the subtask's line.

## v1.259.4 · 2026-10-25

### Every corner takes one of three sizes
- **Changed** Corners are smaller and the same everywhere: 8 px for cards and dialogs, 6 px for buttons and
  fields, 4 px for small badges. Dots, switches and progress bars stay fully round.

## v1.259.3 · 2026-10-25

### Every close mark is a bigger, thicker X
- **Changed** The × that closes a chat, Settings or a message is now one clear X in a larger button. So is the one that
  removes a row.
- **Fixed** The button that removes a rule in Settings showed the word "undefined". It now shows the X.

### Fixed a failing test of a draft's fold on a phone

- **Fixed** Nothing changes for you, only a test. It expected a draft's text as wide as its question, but every
  fold's content now starts after its chevron. It now checks the fold spans the question and nothing scrolls sideways.

## v1.259.2 · 2026-10-25

### A band has no line under its chevron

- **Changed** An open band (Your turn, Reviewing now, Author's turn, Quiet, Not reviewed and My PRs' bands) no longer
  draws a line under its chevron. Its rows stay where they were. A fold inside a card keeps its line.

## v1.259.1 · 2026-10-25

### A question leaves Questions for others once its session read the answer

- **Changed** A question now leaves **Questions for others** when its session has read your answer. An answer not yet read stays, with **Answer again**.
- **Changed** Nothing is deleted. The question and its answer stay in the ticket's chat and history.

### Fixed a failing test of My PRs' list of functions
- **Fixed** Nothing changes for you, only a test. `test_it_gives_these_functions_each_typed` failed since v1.240.1
  because `criteria_label`, `decision_fields` and `set_verdict` were in `myprs/api.py` but not in the test's list.
  They are now in the list and in the plugin's README.

## v1.259.0 · 2026-10-25

### The chat is bubbles, Telegram style
- **Changed** Each message in a chat is a bubble. Yours sits at the right, the session's at the left, each at most 80 %
  wide. The time is inside the bubble, at its bottom right. The round marks and name lines are gone.
  The spacing is tighter: 4 px between one sender's messages less than 5 minutes apart, 14 px between senders.
- **Added** Point at the session's message to see **Copy** and **Quote** on its top edge.
- **Added** A right click on a message opens a menu: **Copy message**, **Quote message** (the session's only) and
  **Select message**. On words you selected, it offers **Copy** and **Quote** of just those words. **Esc** or a click
  outside closes it. On a phone, a long press opens it.

## v1.258.3 · 2026-10-25

### Every button is one shared component
- **Changed** Primary buttons lose their dark edge: the fill stops 1 px inside the outline, as on the other buttons. Small buttons are one size, 26 px high, with the same padding everywhere. A greyed-out Attach in the chat is a little lighter.
- **Changed** Every button's look comes from one file, `dashboard/ui/button/button.css`, and the `--btn-*` tokens in `ui/tokens.css`. A part picks a variant and a size. The darker hover of filled buttons in some themes is one token, `--btn-hover`.
- **Changed** `tests/test_architecture.py` counts the button styling left outside `ui/button/` (`raw_buttons`) and fails when a file adds more.
- **Fixed** The unused `.presets` rules are gone from `dashboard/common.css`.

### writing-std names no other skill again
- **Fixed** Nothing changes for you, only a test. `test_writing_std_names_no_skill_no_outside_script_and_no_config_key`
  failed since v1.237.2 because `writing-std` named the `write-ticket` skill, which now ships. It says "the ticket rule"
  instead.

### A ticket card's Fully automatic "?" sits after its name, as every switch's does
- **Fixed** The "?" of the ticket card's Fully automatic switch now sits after its name, not after the switch.
  `test_every_switch_of_the_dashboard_and_the_panel_has_its_circle` failed since v1.237.2 because of it.
- **Fixed** The test no longer counts Settings' Reduce animations and Usage resume switches, which keep their help
  line, or the setup page's own parts.

## v1.258.2 · 2026-10-25

### Fixed Stages from a My tickets row's "…" menu in the Mac app

- **Fixed** Stages now opens, and stays open, when you click it in a My tickets row's "…" menu in the Mac app. The app
  moved focus to the row on a press, and the menu closed before the click arrived. The menu now stays open when focus
  goes to the row around it. Start in my session and Open terminal in that menu work again too.
- **Fixed** The menu now also closes when you Tab out of it in Chrome. It listened for the wrong event name there.

## v1.258.1 · 2026-10-25

### Stages on a teammate's PR row's title line

- **Changed** **Stages** now sits at the right end of a teammate's PR row, on its title line, in every band. It no longer sits in the opened card.
- **Changed** A row whose card holds nothing else, such as a PR in Quiet, has no chevron and does not open. Its title stays in line with the other rows.

## v1.258.0 · 2026-10-25

### Every list row has the same hover, picked and lit look, with the same corners
- **Changed** Every list row now lights up the same way under the mouse. Ticket rows and subtasks get the 8 px corners
  of the PR rows. The Review queue's, Activity's and log's rows get the PR rows' soft wash instead of a grey fill.
  Opened ticket rows now have the 10 px corners of an opened PR card.
- **Changed** One place sets every row's hover, picked, lit and opened look: `dashboard/ui/rowstate/`, from the tokens
  `--tint-hover`, `--tint-picked`, `--tint-lit`, `--row-corner` and `--row-open-corner` in `ui/tokens.css`. The tokens
  `--wash` and `--picked` are renamed `--tint-hover` and `--tint-picked`.
- **Added** A test refuses a new raw corner size, a new `color-mix` tint, or a row state rule outside `ui/rowstate/`.
  The gallery shows every row kind in every state (`/gallery?only=rowstate`).

## v1.257.13 · 2026-10-25

### On My tickets nothing opens that has nothing in it
- **Changed** A subtask on My tickets no longer opens. A click picks it for the side column and tints its row light
  blue. A ticket opens its card only when the card holds something; with an empty card it has no chevron, and a
  click picks it.
- **Changed** A Jira move asked of you shows **Move** and **Not now** right after its words. **My PRs** and
  **Stages** moved to the top of the side column.

## v1.257.12 · 2026-10-25

### Fixed Stages not opening for a ticket kept with no moves

- **Fixed** Stages now opens from a ticket row's "…" menu and from its own button for every ticket that has Stages.
  Before, a ticket kept with a state and no moves drew no map, because the map's answer failed (`IndexError` in
  `GET /api/map?ticket=`). It now shows where the ticket is and what is left.

## v1.257.11 · 2026-10-25

### Fixed a teammate's PR row not opening again after it was folded
- **Fixed** A row in Author's turn, Queued or Quiet now opens every time you click it. Before, once you had opened
  and folded it, it stayed shut. Its folded row kept the old fold click, which swallowed the next one.

### Fixed five failing tests of the ticket commands

- **Fixed** Nothing changes for you, only tests. They still named the state folder in the config, which PR Watch no
  longer reads. They now keep it in the config's own folder.

## v1.257.10 · 2026-10-25

### Fixed the state block under a narrow row's chevron
- **Fixed** In a narrow row, the state block ("Nothing open", "Ready for review") now starts under the title's
  first letter, not under the chevron. Rows without a chevron and the wide layout do not change.

## v1.257.9 · 2026-10-25

### Stages: the diagram fills its pane and zooms

- **Changed** The diagram in **Stages** now fills its side of the popup, centred, and the legend is one line at the bottom. **−**,
  the percent, **+** and **Fit** sit at the top right. Pinch or **⌘** + scroll zooms around the pointer, up to 400 %. Zoomed
  in, scroll or drag moves the picture, and **Fit** goes back. Each opening, another PR or **‹** starts at **Fit**.
  Under 560 px the diagram stays in its fold, without zoom.

## v1.257.8 · 2026-10-25

### Others' PRs are two-line rows, like GitHub's

- **Changed** Each teammate's PR is now two lines. The first has the title and a green tick or a red cross for its checks.
  The second is grey: repo, number, author, age and what happens next. The ⋯ menu is at the right of the title.
- **Changed** Author's turn, Reviewing now, Queued, Quiet and Not reviewed always show each PR closed, however many there
  are. Click a row to open its card; click it again to close it. Your turn and Ready stay open.
- **Changed** Notes and facts (Stale main, Conflicts, failing checks) moved from the row into the opened card. The state
  words no longer start with the band's name: *"your 2 comments are open"*, not *"Author's turn: your 2 comments are open"*.

### Fixed a failing test of what reviews may import

- **Fixed** Nothing changes for you, only a test. `reviews.test_api.Contract.test_it_imports_no_part_of_the_top`
  failed since v1.236.4 because `bin/reviews/reviewfacts.py` reached into the insides of the cards feature. It now
  imports `cards.api`.
- **Fixed** The list of names in the same test file missed `event_lines` and `map_routes`. They are added.

## v1.257.7 · 2026-10-25

### PR Watch's sessions start without your other servers

- **Fixed** PR Watch's own sessions no longer start the servers from your `~/.claude.json` and plugins, so no session runs `docker run --pull=always` or makes macOS ask "node would like to access data from other apps". Your own terminal sessions are unchanged.
- **Changed** Each session starts with `--strict-mcp-config`. Only the `.mcp.json` of its own folder is passed on.

## v1.257.6 · 2026-10-25

### "Ask ›" turns blue only under the pointer

- **Fixed** "Ask ›" on a criterion or a not-ready row turns blue only when the pointer is on it or it has keyboard
  focus. Before, it turned blue when the pointer was anywhere on its row, and after a click on a file link in the row.

## v1.257.5 · 2026-10-25

### My PRs' rows put their state under the title again in a narrow window

- **Fixed** In a narrow window or card, My PRs' rows show their title again, with the state under it. Since v1.257.2
  only the other bands got the narrow layout. A My PRs row about 415 px wide showed only its number over its state.
  The My PRs band now decides by its own width, as the other bands do.

## v1.257.4 · 2026-10-25

### Folded rows light up evenly and show the app's own tooltip

- **Changed** A folded row's hover box now leaves the same room before its chevron as after its age. Before, it
  sat about 2 px from the chevron.
- **Changed** Hovering a PR's title for half a second shows its full title and line count in the app's own
  tooltip. The browser's grey tooltip on rows and on "Fold this card" is gone.

## v1.257.3 · 2026-10-25

### The column gap is 16 px, and the resize handle's line no longer sticks

- **Changed** The gap between the cards and the side column is 16 px at every width. It was 28 px, or 20 px on narrow windows.
- **Fixed** The resize handle's line stayed lit after you let go outside the window. A drag now also ends when the window loses focus or the pointer is lost.

## v1.257.2 · 2026-10-25

### An opened row in a narrow card keeps its title readable
- **Fixed** An opened PR row in a narrow card, such as one of two panes, no longer breaks its title letter by letter.
  The state now sits under the title, as on a phone, and the title keeps the card's width.
- **Changed** The phone layout of PR rows follows the card's width, under 560 px, and no longer the window's.

### Fixed the failing test_native tests: a hidden window runs no more timers

- **Fixed** The chat, the New ticket preview and the scroll hold no longer run while the window is hidden. They
  used `setInterval` directly. They now use `whileShown`, as the other timers do.
- **Fixed** A failing test of the menu bar, nothing else changes for you. `test_the_menu_bar_has_the_menus_and_keys_of_a_mac_app`
  still looked for "Every 1m" after the menu began to read "1m between checks". It now looks for the new words.

## v1.257.1 · 2026-10-25

### The side column's five links sit at its left edge

- **Changed** The five links above the side column (Logs, Check for updates, Activity, Sessions, Errors) now sit together
  at its left edge. Before, a wide side column spread them over its width with big gaps.

## v1.257.0 · 2026-10-25

### The comments and the details move to the side column

- **Added** On My tickets, the side column now ends with **Comments · N**. It is open and lists the comments of the
  ticket you opened, newest last. Open a subtask and its own comments show there.
- **Changed** The story's card and each subtask line no longer have a Comments fold. A subtask line still says
  "· 2 comments".
- **Changed** A row no longer has the muted line with status, points and priority. They are in the side column.

## v1.256.10 · 2026-10-25

### My tickets' side column names you as Jira does

- **Fixed** The side column of My tickets now shows your own name as Assignee, as Jira does, instead of "You". If Jira
  does not give your name, the field stays empty.

## v1.256.9 · 2026-10-25

### My tickets' side column shows the whole description
- **Fixed** The side column showed a ticket's description cut after six lines, with **Show all** under it. It now shows
  the whole text, and the column scrolls when the text is longer than the window.
- **Fixed** A comment shown in the side column is never cut either, and has no **Show all**.

## v1.256.8 · 2026-10-24

### Add a decision moves to the side column
- **Changed** The side column of My tickets lists the open ticket's decisions under **Decisions**, newest first, each
  with its date and link. **Add a decision** sits under that list and keeps the decision on that ticket's story.
- **Changed** Questions for others shows only when it holds a question. It no longer shows **Add a decision** alone.

## v1.256.7 · 2026-10-24

### The Update button hides while an update installs

- **Fixed** The header no longer shows **Update** while an update installs. The version's tooltip says
  "installing <version> now" instead, so a click can no longer meet "an update is already running".
- **Fixed** With auto-update on, **Update** shows only when the update cannot install by itself. That is when a
  running review holds it, local changes or a diverged copy block it, or its last try failed.

## v1.256.6 · 2026-10-24

### Opened subtasks on My tickets stand apart
- **Changed** On My tickets, two opened subtasks no longer touch. Each opened subtask keeps 8 px of space below its
  surface.

## v1.256.5 · 2026-10-24

### "End chat session" is a small button

- **Changed** The chat's "End chat" link is now a small button named "End chat session", at the left of the ×.
  It does the same as before.

## v1.256.4 · 2026-10-24

### The header's Update button keeps the same space from the version

- **Fixed** The Update button in the header sat 2 px from the version. It now keeps 20 px, the same space the
  version keeps from the coffee. On a phone nothing changes.

## v1.256.3 · 2026-10-24

### Header: readable "between checks", a picker that fits, hover on Ocean
- **Changed** On Ocean, "between checks" is now white like the rest of the header, so you can read it on the blue.
- **Changed** The interval picker is as wide as its value: "1m" is narrow, "manual" wider.
- **Fixed** On Ocean, the sun, bell and Settings buttons no longer lose their icon when you hover them. They get a soft white glow instead.

## v1.256.2 · 2026-10-24

### A fold's content starts after its chevron

- **Fixed** A fold's content now starts after its chevron wherever the fold sits, for example the optional checks opened inside Not ready. Only a fold whose content is only folds keeps the half-width column.

## v1.256.1 · 2026-10-24

### Every lit row has the same rounded corners
- **Fixed** The one-PR ticket that "My PRs ›" lights in My tickets is no longer a square box. Its corners are rounded
  like every other lit row.

## v1.256.0 · 2026-10-24

### My tickets shows the opened ticket in a side column
- **Added** My tickets has a side column that shows the ticket you opened, as Jira does. It has the key, title,
  status, priority, assignee, type, sprint, points, parent and description. Opening a row or a subtask shows it, and a
  2 px blue line marks the row. A long description stops after six lines; **Show all** opens the rest. With nothing opened
  it says "Choose a ticket to see it here."
- **Changed** The New ticket chat now opens in that column, not under the title. Its **×** or **End chat session**
  brings back the ticket shown before. Closing a row leaves the column as it is.

## v1.255.12 · 2026-10-24

### A Stages box's tooltip no longer flashes in the top-left corner

- **Fixed** A Stages box's tooltip now appears only under its box. Before, it showed for a moment in the window's
  top-left corner first. It is now placed before it is drawn.

## v1.255.11 · 2026-10-24

### The Stages diagram keeps its size on hover

- **Fixed** The Stages diagram no longer shrinks and grows when you hover a box. The legend under it is now only its keys, on a line that never changes.
- **Changed** Rest on a box for half a second to see its words in a tooltip under it. Moving to the next box within 0.3 seconds shows its words at once.

### test_app passes again: three tests expect the one ~/.pr-watch folder
- **Fixed** Nothing changes for you, only tests. Three tests of the app expected the setup from before the one
  `~/.pr-watch` folder (v1.244.0). They checked the config path in the watcher's job and the session. One also
  expected a checkout's own state folder. They now expect what the app does.

## v1.255.10 · 2026-10-24

### Fixed the first comment of an opened Comments fold being faded

- **Fixed** The first comment of an opened Comments fold now shows whole. Its avatar and name were faded out under the
  fold's top edge. The fade now shows only once the comments have scrolled.

## v1.255.9 · 2026-10-24

### The chat's message box sits at the bottom with the text on top

- **Changed** The chat's message box is now the chat's bottom section, with no gap around it. Your text runs across the full width, with a plus and a paper plane below it. Longer messages fit better.
- **Changed** Attach is a plus button and Send is a paper plane: grey while there is nothing to send, blue when there is. The "⌘Return sends" hint is now the plane's tooltip.

## v1.255.8 · 2026-10-24

### A closed ticket shows no session line, and a stale session on it ends

- **Fixed** A Done ticket or subtask no longer shows "Your session is on it" on My tickets.
- **Fixed** A PR Watch session with no record can sit on a closed ticket whose PR is merged or closed.
  Idle over an hour, it is now ended by the app, with one line in `actions.log`.

### test_architecture passes again: two comments no longer name one language alone
- **Fixed** Nothing changes for you, only comments. `test_shipped_files_name_no_repo_language_build_tool_or_team_key`
  failed because `bin/buildwait.py` and `dashboard/ui/criteria/criteria.js` each gave an example that names Java.
  Both now use a neutral example.

## v1.255.7 · 2026-10-24

### Every fold's line sits under its chevron

- **Fixed** The thin line inside an opened fold now sits under the middle of its chevron. It was up to 17 px to the left on My tickets' Done fold, tickets, subtasks and comments.
- **Changed** An opened fold is a two-column grid. A column as wide as the chevron holds the line, and the content sits after it. A fold inside a fold gets a column half as wide.
- **Changed** This holds for My tickets, the Comments folds, Merged and the open PR bands. A window whose engine lacks `::details-content` (before Chrome 131 or Safari 18.4) shows no line on a `<details>` fold.

## v1.255.6 · 2026-10-24

### Docs match the app: My tickets buttons and Stages

- **Changed** Nothing changes in the app, only two docs pages. The Using page now says a running ticket's card on
  My tickets has no **Stop** or **Open terminal**: they are on its My PRs card.
- **Fixed** The ticket states page, and its picture, called the button **Map**. It is **Stages**.

## v1.255.5 · 2026-10-24

### My tickets shows when the list was read next to its title
- **Changed** The time of the last Jira read now sits next to the title, muted: "My tickets 7 · read from
  Jira 02:26". The bare line under the title is gone.
- **Changed** A failed read shows "Jira did not answer 02:31" in the same place, in amber.
- **Changed** "Connect Jira to see your tickets." and "No open ticket of yours" keep their own line.

### Fixed two failing tests of a finished review's skipped steps

- **Fixed** Nothing changes for you, only two tests. Since v1.224.1 a finished review skips Comments only when the
  pass posted none. The two tests in `test_decisions.WhatTheReviewDid` never said so, so Comments counted as done.
  They now give the pass's record no open comments, as the pass's end does.

## v1.255.4 · 2026-10-24

### Fixed a session started before the move to ~/.pr-watch losing its folders

- **Fixed** A ticket's session or an Auto-fix session started before PR Watch moved to `~/.pr-watch` could no longer write in its own folders. Its Edit of `tickets/API-4953/notes.md` was refused. It now writes in the same folders under `~/.pr-watch`.
- **Fixed** Such a session got none of the new folders, Jira keys or words PR Watch gives it later. Its guard now reads the grants file in `~/.pr-watch/devgrants`.

### Fixed a failing test of a diff sent with a check's word

- **Fixed** Nothing changes for you, only a test. `test_a_diff_with_a_checks_word_is_not_the_fix_the_review_reads` failed since v1.236.1
  because it expected `None` where `localreview.sent` returns an empty list when no fix was sent. It now expects the empty list.

### Fixed a failing test of a private review's stop

- **Fixed** Nothing changes for you, only a test. `test_a_stop_or_its_time_limit_drops_its_steps` failed since v1.236.1 because its review record had no `session`. It now has one, as a real record does.

### Fixed a failing test of the short passes' list of functions
- **Fixed** Nothing changes for you, only a test. `test_it_gives_these_functions_each_typed` failed since v1.235.2
  because its list lacked `folder_flags`. The list now has it, as the README already did.

## v1.255.3 · 2026-10-24

### A subtask on My tickets closes by its chevron or its title, and every fold's content starts after its chevron

- **Fixed** A subtask on My tickets closes again by its chevron or by its title bar. It stayed open when you
  clicked it once opened. The Jira key still opens Jira and does not fold it.
- **Fixed** An address `#my-tickets/<KEY>/map` no longer opens a closed subtask again on every redraw.
- **Changed** The content of a fold now starts after its chevron, with a thin line down its length. This holds
  for the bands on My PRs, a card's Settled part, a subtask's detail and a sprint's tickets. A fold inside a fold
  steps in once more. A subtask with a Jira move asked of you opens once, and you can close it.

### Fixed a failing test of the ticket rows
- **Fixed** Nothing changes for you, only a test. `test_ticketrows` failed since v1.245.0 on three lines.
  The My tickets changes moved them on purpose. The jump button reads "My PRs". A subtask's detail ends
  with a Comments button. One card part has no heading. The test now expects this.

## v1.255.2 · 2026-10-24

### Fixed the running review light sweep sitting off its words
- **Fixed** The light that sweeps a running review step could sit about 4 px above and left of the words in the app view. The words and the light copy now share one grid cell, so every browser lays them out the same.

## v1.255.1 · 2026-10-24

### Fix every open SonarQube issue once

- **Fixed** Nothing changes for you. SonarQube's open issues in the page and the ticket picker are gone.
  `parseFloat` is now `Number.parseFloat`, and the state map's PR lookup starts as `null`.
- **Fixed** The CamelCase pattern in `bin/tickets/pick.py` can no longer backtrack. It matches the same names as before.

## v1.255.0 · 2026-10-24

### My tickets keeps a ticket's description in Jira's own format

- **Added** Nothing changes for you. Each ticket's row also keeps the description as Jira sends it, in `descriptionDoc`.
  Start still reads the plain text to pick a repo.
- **Changed** A description over 20000 letters is cut after the last whole block that fits, never inside one.

## v1.254.5 · 2026-10-24

### A release goes on when main moved by notes only

- **Fixed** Nothing changes for you, only how releases are cut. `bin/release.sh` stopped with "moved while the tests ran"
  when a commit to `DECISIONS.md`, `WORK.md` or `dev/` landed during the tests or pictures. It now goes on top of
  that commit. Any other move still stops it.

## v1.254.4 · 2026-10-24

### × hides the chat and the chat button brings it back

- **Changed** Ending a chat's session, or 30 idle minutes, no longer ends the chat. Press the chat button again and the
  same thread is there. Your next message starts the session again and goes on in the same conversation.
- **Fixed** If Claude no longer has the old conversation, a new session reads the thread and the chat says so once.
  The New ticket chat still ends when you press **End chat**.

## v1.254.3 · 2026-10-24

### Stages is the same small button everywhere

- **Changed** **Stages** is now one small button on My PRs cards, review cards and Quiet rows, as on My tickets.
  It sits at the end of each card's row of buttons and never wraps.
- **Changed** On a My PRs card it moved from the top right of the step bar to after **Review now**. On a Quiet row it sits at the right, after the state.

## v1.254.2 · 2026-10-24

### End chat closes the New ticket box

- **Fixed** Pressing End chat in the New ticket chat now closes its box. Before, the box stayed open under the My tickets heading with only "This chat has ended.". My tickets looks as it did before you opened the chat.

## v1.254.1 · 2026-10-24

### The side chat keeps a gap and fits the window

- **Fixed** The side chat now stands one column gap (28 px) away from the cards, not touching them.
- **Fixed** The chat always fits the window: it ends one gap above the bottom, so its message field stays in view without scrolling.

## v1.254.0 · 2026-10-24

### The side column has a resize handle

- **Added** You can drag the gap between the cards and the side column to resize it, from 320 px to half the page.
  Double-click the gap for 400 px. The arrow keys move it 16 px when it has focus.
- **Added** This Mac keeps the width in `ui.json` as `sideWidth`, and the page uses it before it paints.
  A width you set also holds on windows under 1100 px.

## v1.253.8 · 2026-10-24

### A background review's find in a skill folder is refused again
- **Fixed** Nothing changes for you beyond the fix already shipped in the commit before this one. A review's `find` in `~/.claude/skills/<skill>` is no longer refused, because the folder each skill link points into is a read folder too. The private passes get it from the same list.

## v1.253.7 · 2026-10-24

### Fixed a background review's find in a skill folder being refused

- **Fixed** A background review can now search a skill's files again. A `find` in `~/.claude/skills/jira-ticket` was
  refused, because each installed skill is a link into `<state_dir>/skills`, and Claude Code checks the real path.
  The review now gets that folder to read too. It still cannot write there.

## v1.253.6 · 2026-10-23

### A story's Stages map shows every subtask key in a calm colour

- **Changed** In a story's Stages map, the subtask keys under the boxes are now grey, not amber. The amber meant "now, waits" in the legend.
- **Fixed** The keys under the lowest box, such as a done subtask under Done, were cut off. The picture now has room for every key.
- **Fixed** The subtask list follows the legend. A done subtask has ✓, a started one an amber dot, and one not started a ring.

## v1.253.5 · 2026-10-23

### A Stages map that starts late says so

- **Fixed** A ticket's Stages map no longer shows the stages before its first kept one as "not on its way". They now
  look done, say "not recorded" in place of a time, and a line says "Kept from <time>: earlier stages were not
  recorded". This was API-4953, kept from "PR open".

## v1.253.4 · 2026-10-23

### Stop in a card's ⋯ menu is red

- **Changed** Stop in a card's ⋯ menu is now red. Before, it was blue like the other entries. The Stop in the card's bar stays as it was.

## v1.253.3 · 2026-10-23

### My tickets starts the work, My PRs runs it

- **Changed** A running ticket's card on My tickets no longer has the Fully automatic switch, Open terminal or Stop.
  They are on its My PRs card.
- **Changed** The buttons at a row's right end keep their places: My PRs, Stages, then the ⋯ menu.
- **Changed** A ticket whose delivery is done sits in its sprint's Done fold with its Jira status, and has no ⋯ menu.
  The Done count now says the rows it shows.
- **Changed** The owner line says "PR #162 is open." and no longer repeats "on My PRs".

## v1.253.2 · 2026-10-23

### The state map's button is called Stages everywhere

- **Changed** The button that opens the state map says **Stages** on My PRs cards and My tickets rows. It does so in a row's ⋯ menu and on a teammate's PR you review too. Before, it said **Map ›** or **Steps**. The My PRs card's button is now a small button, like the row's.
- **Changed** The popup it opens is titled **Stages**. The tour's stops and the docs use the same name.

## v1.253.1 · 2026-10-23

### My tickets: a sprint heading has room under it

- **Changed** A sprint heading on My tickets now has 8 px under it. An opened ticket row no longer touches the heading.

## v1.253.0 · 2026-10-23

### A ticket's own card has a soft wash in your theme's colours
- **Added** A ticket's own card on My PRs has a soft wash of your theme's colour, strongest at the top left. It
  makes a ticket stand apart from its PRs' cards, which keep the plain surface. Every theme has its own colours, and
  the text on the wash keeps its contrast.
- **Changed** The wash is a new token, `--surface-ticket`, in each theme. It replaces the grey lift of `.tgcard`.

## v1.252.4 · 2026-10-23

### Out-of-scope criteria are rows of their own

- **Changed** A My PRs card now lists each out-of-scope criterion as a row under the met ones. It shows the full
  words and "out of scope" at the right. Before, they sat in one grey line cut short.

## v1.252.3 · 2026-10-23

### A review's comment verdict counts replies in resolved threads and open items in its note

- **Fixed** A review no longer ends with "Reviewed: nothing to add." after it replied in a resolved thread. The same
  goes for an open item in its triage note. The verdict now counts both as comments.

## v1.252.2 · 2026-10-23

### A PR with only others left to act says "Ready for review"

- **Changed** A My PRs card whose only open row is a teammate's approval now says `Ready for review · waits for a teammate's approval`, in blue, not `Not ready` in amber. Running checks are named too: `waits for checks and a teammate's approval`.
- **Changed** Any row of yours or PR Watch's still says `Not ready · N left before merge`.

## v1.252.1 · 2026-10-23

### A review that read a push during its pass can end with its comment verdict

- **Fixed** A review that read a push made during its pass can now post its comment verdict at that new head. Before,
  its prompt and the `pr-review` skill told it to end with the head `start-pass` printed, so `end-pass` skipped the
  verdict and exited 1. They now say a pass names the newer head it read, and `end-pass` takes it.

## v1.252.0 · 2026-10-23

### A teammate's PR you review has a map: Map › shows where it is

- **Added** **Map ›** on an opened card in the review bands, and on each one-line row in Quiet, opens **Where it is**
  for a teammate's PR. It lists each state the review went through once, with its count and its rounds. It also
  shows where the PR is now and the way to merged.
- **Added** The map's diagram draws only the review's own states. **Queued** and **Your turn** are two boxes in one
  frame, **Waits for a review**. A Comments-only review with nothing open has its own box in Quiet.
- **Added** The history is read from `events.log`, the runs, the passes' own moves and GitHub's approvals. Nothing new
  is kept. A round from before results were kept says "outcome not kept".
- **Added** `#api/209/map` opens a PR's map once from an address.

## v1.251.7 · 2026-10-23

### The state map's diagram shows its labels whole and fills its pane

- **Fixed** In "Where it is", the diagram's words no longer run past its right edge, and no empty band is left above it.
  The picture's box now takes in every label, and the pane is as tall as the scaled picture, top-aligned.

## v1.251.6 · 2026-10-23

### A failing check that is not required no longer heads a My PRs card

- **Fixed** A My PRs card no longer shows a word like "labeler failed" or "2 checks failing" in amber when the only failing checks are not required. It shows what it shows for a green PR, such as "Nothing found" after a review. The optional fold still lists those checks.

## v1.251.5 · 2026-10-23

### A story moves to done once GitHub and Jira say so, and its card reads that state

- **Fixed** A story PR Watch builds as itself leaves My PRs once every PR is merged or closed and every subtask is
  Done in Jira. Its session ends. Its card says "6 PRs merged" and "the delivery is done" with every step done.
- **Fixed** A subtask that left you, or was closed in Jira with no PR, no longer holds its story open. PR Watch looks
  once for its PR and keeps the number.
- **Fixed** A subtask whose steps ran under the story's key is found merged even when the story said `step pr` again
  after the PR opened.
- **Changed** The card's sentence, step bar and PR count come from the one state in `states.json`, not from the
  newest subtask's `session.json`.

## v1.251.4 · 2026-10-23

### An opened PR card has room above its title row

- **Changed** An opened PR card in My PRs now has the same room above its title row as at its sides. The title and its chevron move down together; a closed row keeps its height.

## v1.251.3 · 2026-10-23

### My PRs keeps a gap under its last row
- **Changed** The last row of My PRs now keeps the same gap under it as at its sides, also when it is grouped by ticket.
  Before, the hover wash ended 1 px above the bottom, and a running ticket's card touched the bottom.

## v1.251.2 · 2026-10-23

### Steampunk's brass line keeps the tabs clear

- **Changed** In the Steampunk theme, the repo tabs now sit 16 px below the brass line under the header. Before, they touched it. Ocean looks the same as before.

## v1.251.1 · 2026-10-23

### Fixed the state map's missing way back to In review
- **Fixed** A PR that waited for GitHub, was staged or needed your call could not go back to In review. That
  happens when a new head comes in. The state map now has those rows, so the move is no longer logged as refused.

## v1.251.0 · 2026-10-23

### Ask › on a My PRs card quotes the row in the ticket's chat

- **Added** On an opened card, **Ask ›** sits under each criterion of the Review. It also sits on each row of the Not ready fold that you or the ticket's session must act on. Press it and the ticket's chat opens with that row quoted above the box. **×** removes the quote. The quote goes with your message.
- **Changed** A criterion's **Ask ›** is always shown, muted. In the fold it shows on hover, on focus, or once the row is opened. The tour has a new stop, "Ask about it.".

## v1.250.1 · 2026-10-23

### Your instructions file says Build it is the word to push

- **Fixed** A ticket's session no longer stops to ask which skill wins on pushing. `instructions.md` now says your
  Build it, or Build by itself on, is the word to push the branch and open its PR, ready.
- **Changed** A step that needs you at your terminal or your IDE is left out. A skill's notes file, such as a
  `WORK.md`, is never written in the tickets folder: the session's `$WORK/plan.md` and `notes.md` stand for it.

## v1.250.0 · 2026-10-23

### My PRs and My tickets jump to each other with a button, and the card you land on lights up
- **Added** On My tickets, a row whose ticket runs on My PRs has a **My PRs** button where **Start** was. It opens that
  ticket's card on My PRs and lights it for a moment. **My tickets** after the key on a My PRs card jumps back the same way.
- **Changed** The map link is now the **Steps** button on the row, and in a subtask's detail. On a phone it moves into the
  row's **⋯** menu. **On My PRs ›** and **Map ›** on the card are gone.
- **Changed** The opened card of a running ticket is two lines: the **Fully automatic** switch, **Open terminal** and
  **Stop**, then **Comments**. **Stop** is now plain, not red.
- **Changed** A ticket's card on My PRs no longer says **PR Watch works**. **Waits for you** stays.

## v1.249.0 · 2026-10-23

### A finding's severity is its mark; a change handed with a finding shows in that finding

- **Changed** A finding's row on a My PRs card no longer shows the word "critical", "major" or "minor". Its mark
  shows it: a red diamond, an amber diamond or a ring. The words show on hover, on focus, or when you tap the mark
  on a phone.
- **Added** `pr-watch-ctl.sh change <repo> <pr> "<what>" --finding <id>` hands a change with an open finding. A
  change that names the finding's criterion ("the AC 9 fix") rides with it too. It shows in that finding's
  details as "Asked by <session>, with this fix", not as a row of its own. A finding that is not open is refused.
- **Fixed** The text of a settled, fixed finding was a little too pale on the light themes. It now reads 4.5:1.

## v1.248.5 · 2026-10-23

### My tickets' "Add a decision" form closes again

- **Fixed** On My tickets, the "Add a decision" form had no way out but a reload. It now has a quiet **Cancel** beside
  **Keep the decision**, and Esc in any of its fields does the same. Nothing is kept and what you typed is dropped.
- **Changed** The form's first line now says what it is for: a decision made outside Jira, which the story's PR reviews read.
- **Fixed** Nothing changes for you, only the component gallery: it stopped drawing at the ticket chat's button, which
  used the page's icons before they existed.

## v1.248.4 · 2026-10-23

### A ticket card's Fully automatic "?" shows one tip

- **Fixed** Hovering the "?" after a ticket card's Fully automatic switch now shows the page's own tip with its words, and no browser tooltip under it. It showed an empty tip and the browser's tooltip.

## v1.248.3 · 2026-10-23

### A ticket with no PR yet shows its steps on the card, with no darker box
- **Fixed** A ticket card with no PR yet now shows its Read to PR steps on the card itself, as a PR card does.
  Before, they sat in a darker rounded box, so the two cards looked different. The dots, names and words stay where they were.

## v1.248.2 · 2026-10-23

### The check interval button holds only the value

- **Changed** The header's check interval button now shows just the value, such as `1m` or `manual`.
  "between checks" sits beside it as plain text that does not change with your pick.
- **Changed** In Manual the words beside the button hide, so it never reads "manual between checks".

## v1.248.1 · 2026-10-23

### The instructions file names the same Jira limit as pr-implement

- **Fixed** A ticket's session now reads that it may write to Jira a comment or a move on its own tickets. Before, its
  `instructions.md` said Jira is written by PR Watch only, which made the session stop and ask which rule wins.

## v1.248.0 · 2026-10-23

### Start moves a ticket of a future sprint into the active sprint

- **Added** Start on a To Do ticket of a future sprint first moves it into the active sprint of its board.
  Then it starts as before. A subtask moves its story. With no active sprint on that board it only starts.
  A failed move shows in Errors, does not hold the start, and is tried again at the next check.
- **Added** The card of a To Do ticket in a future sprint says when Plan would take it: "Starts by itself when Sprint 22
  begins, Wed 28 Oct."

## v1.247.11 · 2026-10-23

### Every session's Stop hook runs again
- **Fixed** Sessions' Stop hook no longer fails with "Permission denied". `bin/nowhook.py` was not executable and had no `#!` line since v1.244.2. It is executable again and starts with `#!/usr/bin/env python3`.

## v1.247.10 · 2026-10-23

### "Where it is" fills the window and draws its diagram at its own size

- **Fixed** The "Where it is" map now fills the window with the same 40 px gap on all four sides. Its diagram is drawn at its own size, no longer shrunk to unreadable text.

## v1.247.9 · 2026-10-23

### Configuration and Troubleshooting pages match the app

- **Changed** Nothing changes for you, only the docs. The Configuration page no longer lists the state folder as a
  setting under Advanced, and the Troubleshooting page says only a new `label` needs **Save**.
- **Changed** The General settings picture is shot again from the current page.

## v1.247.8 · 2026-10-23

### buildwait.py says what it waits for and gives up in time
- **Fixed** A session that waits for other builds before its tests now sees what holds it. `buildwait.py` prints
  one line each time the holder changes, such as `waits for: 4242 java …`, or `waits for: the Mac is busy: load 41`.
- **Changed** `buildwait.py` gives up after 9 min, not 20, so a Bash call's 10 minutes do not end it first. The
  `pr-implement` and `pr-fix` skills now say to run it again while it still names a build.

## v1.247.7 · 2026-10-23

### Long texts from GitHub and Jira read fast

- **Fixed** A very long comment, PR text or Jira ticket no longer slows the dashboard or the ticket reader. The
  text checks that read them now take one pass. Nothing else changes for you.

### A ticket's session opens its PR ready, and PR Watch marks a draft ready itself
- **Fixed** A ticket's PR no longer waits as a draft for you to mark it ready. PR Watch's Build message now says
  "never `--draft`", and so does the `pr-implement` skill. A draft of its session's is marked ready at the next
  check, whatever Ask for reviewers says.
- **Fixed** The flow check no longer reports "no row" when a draft goes straight to "Waits for GitHub".

## v1.247.6 · 2026-10-23

### A My PRs card is calmer, part 3: the Not ready fold

- **Changed** A closed My PRs card now has one line under its title. It says **Not ready · 3 left before merge**, or **Ready to merge · all clear** in green. Opened, that line is a fold under the steps. It has one row for each thing that is not green, with who acts at the right.
- **Changed** A session's name in the fold is its menu. Its hover says when it was told and what it does now. **You** says in its hover what you do.
- **Changed** One muted line under the rows names the points that are clear. Optional checks that failed sit in their own fold, **2 optional checks failed · 7 passed**.
- **Changed** The checklist, the whose-move sentence, the **Open** part and the **Waits**, **Branch**, **Sessions** and **Merge** parts are gone from the card. Anything not green in them is a row of the fold.
- **Fixed** `bin/myprs/ready.py` now names the criterion on a gap item. The fold then shows a criterion once, as the row of the finding that names it.

## v1.247.5 · 2026-10-23

### A private review can search its ticket's session folder

- **Fixed** A private review of a ticket's PR can now search the folder its rules line names, `<state_dir>/tickets/<KEY>/`. Before, a `find` or `grep` there was refused, because the folder was not one of its folders. It still cannot write there.

## v1.247.4 · 2026-10-23

### Fixed Auto-push waiting after a rebase for a title or description fix

- **Fixed** A rebase of your PR no longer drops the review's read of a title or description fix your session sent.
  Before, the carry reopened it, and Auto-push never gave the word. Now the read moves to the new head.

## v1.247.3 · 2026-10-23

### A plan card offers Build it only while its plan waits

- **Fixed** A plan card in a ticket's chat no longer shows Build it after you built it or the session opened its PR.
  Before, pressing it then gave the red note "Its plan is not waiting for Build it". A card now keeps its buttons only
  until a message of yours, a status line or the PR line comes after it.

## v1.247.2 · 2026-10-23

### A ticket's session restarted on a new Claude Code keeps its story's subtasks

- **Fixed** A ticket's session that PR Watch restarts on a new Claude Code can again push a subtask's branch and comment on a subtask. Its guard lost the story's subtasks, because the restart asked Jira through the wrong helper. It now uses the right one.

## v1.247.1 · 2026-10-23

### A session PR Watch starts again no longer stops at the trust question

- **Fixed** A fix or ticket session that PR Watch started again could stop at "Do you trust this folder?" and wait
  for an answer nobody gave. PR Watch now marks the folder trusted at every start and restart.
- **Fixed** A fix session that ended now says so on its card, with its "Start a new fix session". Before, the card kept
  "is fixing" while its window stood at a prompt.

## v1.247.0 · 2026-10-23

### My tickets' flow has a Fully automatic switch

- **Added** The flow at the top of My tickets has a third switch, **Fully automatic**, after **Build**. On, the PRs of the tickets PR Watch starts get **Auto-fix** and **Auto-push** from their first push. It is off by default.
- **Changed** Start's dialog opens on that switch, and a ticket Plan starts follows it. A pick unlike the switch, or the card's **Flow** switch, is the ticket's own and stays when the switch changes.
- **Added** The switch is also in Settings › Automation as **Fully automatic** (`tickets.auto_full`). `pr-watch-ctl.sh ticket-full-on` and `ticket-full-off` turn it.
- **Changed** Turning the switch changes the open PRs of the tickets that follow it. Your last pick in Start's dialog becomes the switch once.

### A background review can search its own folder

- **Fixed** A background review of someone else's PR can now search the files in its own folder, such as a ticket export. Before, `grep` there was refused and the review went on without it. It is a read only, as for a short pass.

### Fixed a failing test of the page's fonts

- **Fixed** Nothing changes for you, only a test. `test_titles_take_ubuntu_sans_the_rest_noto_sans_and_the_panel_the_system_font`
  failed since v1.245.0 because it looked for `14px` and `12px`. The page now takes its sizes from `--size-title` and `--size-small`, and the test looks for those.

### A running review's step title shows once

- **Fixed** A running review's step title, such as "Reading the code", showed twice: a faded blue copy sat a few pixels above the words. The light sweep now follows the step's own padding, so it lies exactly on the words.

## v1.246.0 · 2026-10-23

### Start with no clue looks at merged PRs and the code names before taking the first repo

- **Changed** With two or more repos watched and no tag, component or file name, Start now checks where the parent's and linked tickets are merged. Then it checks which repo holds the names the ticket uses, such as `order_legs`. The first repo comes last.
- **Fixed** A ticket like API-4822, whose text names a table only one repo holds, no longer starts in the first watched repo. A tie, or a failed `gh search`, is no clue.

### Fixed a failing test of the Jira rule in the implement skill
- **Fixed** Nothing changes for you, only a test. `test_it_never_merges_and_writes_to_jira_only_on_its_tickets` failed
  since v1.245.0 because it still looked for the old words "Never move it to In Progress". The skill now says "Never
  move a ticket to any status", since PR Watch makes every move. The test looks for the new words.

### A My PRs card is calmer, part 2: the side chat

- **Changed** A ticket's chat no longer sits inside its card. A **Chat** button in the card's bar opens it beside the card, in the side column's place. **×**, **Esc** or **Chat** again closes it.
- **Added** A blue dot on **Chat** says the session wrote since you last looked. The mark is kept with the chat, so it holds after a reload and on your phone.
- **Added** On a phone the chat opens as a sheet over the lower half, with the card just above it.

### Fixed a failing test of the states list's log path

- **Fixed** Nothing changes for you, only a test. `test_states_json_lists_every_table_with_limits_expects_and_the_logs_path` failed since v1.245.0 because it expected the log in a `state_dir` from the config. The state folder is now the config file's folder, and the test expects that.

### A review searches NuGet's cache with `prw libfile`

- **Fixed** A background review no longer tries a raw `find ~/.nuget`, which was refused. The `pr-review`, `pr-implement` and `pr-fix` skills now name NuGet's `~/.nuget/packages` and the search forms `libfile <cache> --find <name>` and `--grep <text>`. They say a raw `find` or `grep` in a cache is refused.

### A My PRs card is calmer, part 1: one card per one-PR ticket, the steps under the title

- **Changed** A ticket with one PR is now one card on My PRs. The row shows the ticket's title and its key's link.
  The steps sit under it, starting with **Built**. There is no **PRs** row and no **Open in Jira**: the key opens Jira.
  A story keeps its subtasks' cards, full width.
- **Changed** The opened card has a **Review** row. Its count, `AC 8 of 10 met · 1 out of scope`, opens the review, and
  `What it did ›` sits at its right. **Settled · N** is the review's last fold. Each criterion shows its file name and
  line, with the full path on hover.
- **Changed** The step bar has no box of its own. **Open terminal** and **Stop** sit in the **⋯** menu, and **Stop**
  asks first. Links are no longer bold.
- **Changed** The page grows with a wide window, up to 1,600 px. Long texts stop at about 85 characters.

## v1.245.0 · 2026-10-23

### Fixed a failing test of the newer review winning

- **Fixed** Nothing changes for you, only a test. `test_a_newer_review_wins_the_older_session_may_read_but_changes_nothing` failed since v1.245.0
  because the hook now checks changes only in a review window (`PR_WATCH_BACKGROUND`), and the test's calls did not set it. They now do.

### My tickets is calmer, part 3: no Open in Jira, the no-path line on the row

- **Changed** An opened ticket card on My tickets has no **Open in Jira** button any more. The key on the row opens
  the ticket in Jira.
- **Changed** When Jira has no way to the status a move asks, the row's owner line says so in amber: "You: Jira has no
  way from Pending to Ready to Test." Its hover lists what Jira offers. Nothing says "Not moved: …" under the row now.
- **Fixed** The Comments button and the subtask lines no longer reach 8 px past their box. A blue text on an opened
  subtask passes 4.5:1 in every theme. A subtask's status and owner words are no longer cut short.

### My tickets is calmer, part 2: comments as a thread

- **Added** A ticket's card has `› Comments · 4` in place of `Jira comments · 4`. Click it to read everyone's
  comments as a thread, newest last. The time links to the comment in Jira, and a long comment has `Show all`.
- **Changed** The thread shows each comment as Jira shows it, with lists, tables, code and links. It lists
  other people's comments too, not only yours.
- **Added** Each subtask line says `· 2 comments`, and its detail has its own `Comments` spoiler.

### Fixed a failing test of the broken config page

- **Fixed** Nothing changes for you, only a test. `test_the_server_starts_and_the_page_says_what_is_wrong` failed since v1.245.0
  because it looked for `config.json.broken` and `config.json.bak` in the wrong folder. It now reads them next to `config.json`.

### Every font size comes from one shared scale

- **Changed** Nothing changes for you, except that a few odd sizes now round to the scale. Every font size on the page is
  now a `--size-*` token in `ui/tokens.css`, so one change there moves the whole page.
- **Added** A test refuses a raw font size or a raw text colour anywhere on the page.
- **Changed** The page is lighter: the served CSS no longer carries its comments.

### The docs say what the app does today: 13 pages and one tour stop
- **Changed** Only words change. Thirteen docs pages, the Sessions stop of the tour and the generated ticket-states
  page now say what the app does today. For example, the banner says `Can't reach <host> from this Mac`.
- **Fixed** The Settings pages are named as they are today: **Repos & rules**, **Automation** and **1m between checks**.
  The reviews page lists all of pr-fix's words and all ten kinds of session.

### Fixed five failing tests of Start in my session

- **Fixed** Nothing changes for you, only tests. Five `test_ticketmine.Open` tests failed since v1.236.4 with a `TypeError`. The test's stand-in for `background.pane_path` took one argument, but the code now passes the state folder too. The stand-in takes it.

### Fixed a failing test of the Automation rows

- **Fixed** Nothing changes for you, only a test. `test_every_stepper_key_is_an_automation_row` failed since v1.235.2
  because it still counted 17 rows. Settings › Automation lost two rows on purpose (`tickets.in_progress_at_start`
  and `auto_fix.new_prs`), so the test now counts 16.

### A ticket's Map opens its own map

- **Added** A ticket's card on My tickets has **Map ›** at its top right, and a subtask's detail has it too. It opens
  **Where it is** for the ticket. It shows only the ticket's steps, Reading to Done: what is done, now and to go.
  `#my-tickets/<KEY>/map` opens it.
- **Added** The **PR open** row lists the ticket's PRs. Each one opens that PR's map in the same window, and **‹** goes
  back. A story's Map lists its subtasks with their steps, and a tap opens a subtask's map.

### A row's "+2 more" checks open on a click

- **Changed** A row with more than 3 failing checks still shows 3, then **+2 more**. A click on it now shows every
  failing check, each still opening its **Details** on GitHub. **Show less** folds them back to 3.
- **Changed** Neither click opens or folds the row. An opened line stays open while the page refreshes, until
  **Show less** or a reload.

### Fixed two failing tests of the reviews contract

- **Fixed** Nothing changes for you, only tests. `test_it_gives_these_names_each_function_typed` did not list the names
  and constants the reviews API gained later. The lists now match.
- **Fixed** `test_pyright_finds_no_fault_in_its_modules` failed on `usagehold.keep`, which took a narrower type than
  it is given. It now accepts any mapping.

### Closed a failing test of the errors plugin's hook points

- **Fixed** Nothing changes for you, only a test. `test_it_hooks_errors_check_routes_and_settings` failed on v1.235.2 because its list of hook points was out of date. Later commits updated the list, and it passes now.

### The architecture check can no longer be raised

- **Changed** Nothing changes for you, only the tests. `tests/test_architecture.py` no longer has `--raise`, so no
  count can go up. `--lower` stays, and the dashboard size message now says to move code out.

### Fixed a failing test of the ticket session's Jira rule

- **Fixed** Nothing changes for you, only a test. `test_it_never_merges_and_writes_to_jira_only_on_its_tickets` failed
  since v1.205.1 because it looked for an old sentence. The skill now says PR Watch makes every Jira move. The test checks that.

### The architecture check can no longer be raised

- **Changed** Nothing changes for you, only the tests. `tests/test_architecture.py` no longer has `--raise`, so no
  count can go up. `--lower` stays, and the dashboard size message now says to move code out.

### Fixed five tests of the review sessions

- **Fixed** Nothing changes for you, only tests and one line of the `pr-review` skill. Five tests in `test_sessions`
  failed since v1.236.4.
- **Fixed** Three tests assumed web is read after api's look. Repos are now read side by side, so they hold web's reads
  until the pass has started or is queued.
- **Fixed** `test_a_private_pass_may_list_its_record_folder` read only the first `--add-dir`. It now looks at all of them,
  as the project folder comes first.
- **Fixed** The skill's `[<earlier comments, one line>]` is now `[<earlier-comments>]`, so a step with a placeholder
  is one plain command again.

### Plugins can offer hook points of their own and name the plugins they need
- **Changed** Nothing changes for you. A plugin's `api.py` can now offer hook points of its own (`POINTS`, named
  `<plugin>.<x>`) and name the plugins it needs (`NEEDS`). The host takes the points when it plugs the plugin, plugs
  plugins in need order, and skips one whose need is not plugged.
- **Changed** `rebase.done` moved from the host's points to `bin/rebase/api.py`. Its name and its hooks are the same.
- **Added** The layers test (`tests/layers.py`) holds three rules for add-ons. They import and hook only what they
  need. Needs go two levels deep at most. Needs never go round.

### test_pushfixes fails on v1.236.4: 42 tests

- **Fixed** Nothing changes for you, only tests. The push tests now hand each reply to the review over at once, as the app does. The review's read of the local fix sees those replies again.

### Fixed a failing test of the two sessions' shared rules

- **Fixed** Nothing changes for you, only a test. `test_both_skills_hold_the_same_rules_word_for_word` failed since
  v1.205.1 because `pr-implement` now holds extra steps (a ticket to open, a question for someone else). It now
  compares only the shared rules, up to where each session's own steps begin.

### Fixed two failing tests of the review session's prompt and the lock's count

- **Fixed** Nothing changes for you, only tests. One expected the session's prompt to list three scripts, but `review-plan.py` joined them, and the session may now run `mkdir` in the review record folder. The other expected the lock on GitHub to say "working, 3 actions so far", but the lock shows a stepper and the count lives on the card. Both tests now check what is shown today.

### Fixes from a code scan

- **Fixed** When the dashboard does not answer, a chat, New ticket, Copy or the review panel no longer leaves an
  error in the browser's console. Nothing else changes for you.

### Fixed two failing tests of the rebase line told to a ticket's session

- **Fixed** Nothing changes for you, only tests. `test_a_push_tells_the_tickets_session_once_in_one_line_with_no_answer_asked` and `test_a_skip_tells_why_and_a_new_pair_is_told_again` failed since v1.205.1 because every message to a session now ends with a `(message <id>)` mark. The tests now read the line without the mark.

### A skill link into the old state folder is re-pointed to the copy

- **Fixed** Background reviews start again when a skill link points to a folder that is gone. A link in
  `~/.claude/skills` to a missing `skills/<name>` now points to the copy in `~/.pr-watch` at the next sync.
- **Fixed** The message for such a link names the missing path, with no hint to re-run setup.

### Fixed a failing test of the pr-implement skill's After the merge part
- **Fixed** Nothing changes for you, only a test. `test_skill_holds_after_the_merge` failed since v1.205.1 because it still looked for the session's own Jira moves. The skill now leaves the move to PR Watch, so the test looks for that.

## v1.244.2 · 2026-10-23

### Background reviews start again

- **Fixed** Since v1.244.0 no background review started: each said "not started" in the Errors panel. They start again.

### Move-out: 49 files into their plugins

- **Changed** Nothing changes for you. 49 files of the code moved into the plugins they belong to: Activity, cards,
  the dev session, skills and the terminal are plugins of their own now. ARCHITECTURE.md says what is left and why.

## v1.244.1 · 2026-10-23

### Fixed Stop staying greyed after a refusal, and the My tickets tests

- **Fixed** On My PRs, a ticket card's Stop came back live after the server refused it ("This ticket changed: reload"). It stayed greyed until the card changed. The tests of My tickets follow a running ticket's card to My PRs.

## v1.244.0 · 2026-10-23

### PR Watch keeps its settings and its state in ~/.pr-watch (part 1)

- **Changed** A new install keeps its settings and its state together in `~/.pr-watch`, in the app and in a git checkout. An install that already runs keeps working where it is.
- **Changed** The state folder is no longer a setting. Settings has no State folder field, and a `state_dir` in `config.json` is ignored once the install is on `~/.pr-watch`.
- **Changed** `PR_WATCH_CONFIG` only overrides the place: its file is the config and its folder is the state. The LaunchAgent and the sessions carry a config only when it is not `~/.pr-watch/config.json`.
- **Added** `pr-watch-ctl.sh paths` and `prwatch.py paths` print the config file and the state folder, one per line.
- **Changed** A missing state folder shows a red line in Health, "The state folder <path> is missing". Check now makes it.
- **Changed** `uninstall.sh --purge` removes `~/.pr-watch`, and `install.sh` makes no Application Support folder.

## v1.243.4 · 2026-10-23

### A finished ticket's row says done

- **Fixed** On My tickets, a ticket whose PR merged now says "the delivery is done" with no button. Before, PR Watch's own end of the session made the row say "Its session ended" with Resume.
- **Changed** `bin/tickets/situation.py` now puts "done" before the start rules. A session that stopped before its step reached done keeps Resume.

## v1.243.3 · 2026-10-23

### A wait on you says what you do and where, once
- **Fixed** A My PRs card that waits on you now says **Your go**, never your own name. Its row, its Merge step and
  its Waits row say it. What you do shows once: under the folded row, and in the opened card's sentence, "Yours: …".
- **Changed** Merge says "held: your go" for such a PR. A wait counts as yours when its who is "you", your GitHub
  login, your GitHub name or that name's first word.
- **Changed** The pr-fix and pr-implement skills now write a wait on you as your move. It says where, what to do,
  then what happens: "In session api-ops-77, say push. When that ops PR merges, press Clear."

## v1.243.2 · 2026-10-22

### Fixed the architecture tests: the map's PR pick is PR Watch's own list

- **Fixed** The PR pick in "Where it is" is now PR Watch's own dropdown, not the system's list. It opens and looks like the other dropdowns.
- **Fixed** Nothing else changes for you. Five `test_architecture` tests failed since v1.235.2. No team's ticket key or `.java` name is left in shipped files.
- **Fixed** Three scripts (`bin/branchholder.py`, `bin/autoagain.py`, `bin/core/checkround.py`) now turn Python's cache off before they import our code.
- **Changed** Some parts of the questions list, the map diagram and the ticket tab follow the house rules for components now. Nothing changes for you.

## v1.243.1 · 2026-10-22

### A second fix on the same head gets its own push word

- **Fixed** A second fix your session sent after the review's read got no push word. The review took the first read as enough. It now refuses "fixed locally" until it reads again, and the new read gets its own push word.

## v1.243.0 · 2026-10-22

### My tickets is calmer, part 1: one click opens one card, the story's, with its subtasks inside
- **Changed** A click on any row of My tickets, except its key, opens one card under the row. A story's subtasks are
  a part of that card, `Subtasks · N`, and no longer rows under the story.
- **Changed** Each row has two lines. The first is the key, the title and the button. The second says who acts, `You:`
  in amber or `Nothing for you now:`, and what is going on. The muted status line beside it is the ticket's own status
  in Jira, such as `To Do in Jira · 3 pts · ↑ High`. `Its move.` and `Yours to answer.` are gone.
- **Changed** The card is one rounded surface with the row as its top. Each part has its name as a small heading above
  it, with no label column. `Its PRs` is now `Flow`, with a `?` for what off means.
- **Changed** My PRs' ticket groups and a move Jira asks of you say the same owner line, for example
  `You: its last subtask merged. Move it to Ready to Test?`.
- **Changed** A move Jira asks of a subtask shows open on its line in the story's card, with `Move` and `Not now`. A move
  that could not be done still says so under the row.
- **Added** The tour has three new stops on My tickets: `A ticket.`, `Who acts.` and `Subtasks.`.

## v1.242.5 · 2026-10-22

### A teammate's comment whose fix is already pushed gets its reply

- **Fixed** A comment your session said fixed just before a push now gets its reply posted. Before, the push left
  it out. PR Watch then asked for a push there was nothing to make, and the card said the fix was yours. A push now
  marks every comment said fixed as pushed, and a fixed word said again keeps that.

## v1.242.4 · 2026-10-22

### Fixed a failing test of the features' addresses and settings

- **Fixed** Nothing changes for you, only a test. `test_the_errors_feature_is_plugged_in` failed since v1.205.1
  because it did not list the usage feature's addresses and settings block. It now lists them.

## v1.242.3 · 2026-10-22

### Closed a failing test of the page's size that already passes

- **Fixed** Nothing changes for you, only a test. `test_the_dashboard_loads_no_more_code_than_before` failed on v1.205.1 because the page had grown past the saved size. Later releases raised the saved size in `tests/architecture.json`, so it passes now.

## v1.242.2 · 2026-10-22

### Fixed a failing test of the server's memory
- **Fixed** Nothing changes for you, only a test. `test_the_server_and_the_page_stay_light` failed since v1.205.1 because the server uses 67 MB, not the 18 MB measured on 2026-10-03.
  It now allows 80 MB, as the server imports 760 modules, 32 MB of the total.

## v1.242.1 · 2026-10-22

### The review table has a second pass at a head already reviewed, and every review's start is logged

- **Fixed** Nothing changes for you, only the log. A text pass or a recheck at a head that already ended was logged `would refuse … ended → running`. The review table now has that move, and the text pass says `text only`.
- **Fixed** `start-pass` now logs the start of a review (`none → running by session`), as `claim` did. A teammate's review start was never logged.

## v1.242.0 · 2026-10-22

### Where it is opens over the page and shows the PR's states only

- **Fixed** Map › on a card now opens Where it is as a popup in the same frame as What the review did. Before, it opened as a strip under the card, cut by the window's edge.
- **Fixed** Done now counts the steps the card shows done. A PR whose review, fix and push were done before the kept states began said "0 done"; it now lists them as "from the card, before the kept states".
- **Fixed** The map and its diagram show the PR's states only. The story's session and the ticket's steps are gone, so the diagram fits its pane without scrolling. A merged PR's Now is Merged.
- **Changed** `GET /api/map/diagram` takes `?part=pr` and draws that one part at its own size.

### Fixed a failing test of the layers

- **Fixed** Nothing changes for you, only a test. `test_the_code_keeps_the_layers` failed because
  `bin/tickets/tests/test_decisions.py` reached into the insides of My PRs. It now goes through `myprs.api`, which
  gives `decision_fields` for it.

### Fixed the component tests

- **Fixed** A click on an opened card's row folds it to a line again. Since v1.235.1 the line opened it right back.
- **Fixed** In "Where it is", the words of the row you are on read in every theme.
- **Fixed** Nothing else changes for you, only tests. A tall card gets room for its menu. "Where it is" is drawn at the page's width. A deliberate "…" is no longer counted as a cut.

### Queued is its own band
- **Added** A **Queued** band after Reviewing now. It lists every PR of a teammate that waits in the review queue, in
  queue order, with its place. Your turn keeps only what you must move on.
- **Changed** A Comments-only review that leaves nothing open now puts its PR in Quiet, not Author's turn. The card
  says *Reviewed · comments only · nothing open*.

## v1.241.6 · 2026-10-22

### The PR table has the moves a check really sees

- **Fixed** Nothing changes for you on screen, only the log. The flow watch no longer logs "would refuse" for `Fixing` to `Pushing`, `Pushing` to `Staged` and `Fixing` to `In review`.
- **Fixed** A PR merged or closed on GitHub from any state is no longer logged as "would refuse". It is not drawn as an arrow, so the map's "Where it is" still goes through `Merging`.

## v1.241.5 · 2026-10-22

### The review reads a fix your session named while its pass ran

- **Fixed** A fix your session names while the review is still reading the new head is now read too. Before, the review dropped that reply and asked again where the fix is. The review now remembers when its pass began (`passStartedAt`) and reads every reply sent after that.

## v1.241.4 · 2026-10-22

### An opened card in the review bands is calmer

- **Changed** An opened card of someone else's PR in Reviewing now, Author's turn and Not reviewed is one rounded
  surface with its title in full. It has one review line, "Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps,
  26 actions", and one row of links: **Review now**, **What it did ›** and ⋯.
- **Changed** "comments only" shows once, in the review line. The button says only **Review now**.
- **Changed** The owner line reads "Author must update the branch", without ": main moved". On a phone it starts
  under the title text.

## v1.241.3 · 2026-10-22

### A page opened during an update no longer fails to start

- **Fixed** A page opened while PR Watch updated could fail with "The page could not start". The dashboard still ran its old file list but read the new files. It now shows "PR Watch is updating" and reloads by itself until the new dashboard takes over.

## v1.241.2 · 2026-10-22

### A comment written while a review runs gets a recheck
- **Fixed** A comment, a change request or a resolved thread that a teammate wrote while a review ran is no longer
  lost. Before, the review's mark took the time the pass ended, so the card could go to Approved with no recheck. The
  mark now takes the pass's start when something landed during it, and the recheck runs.

## v1.241.1 · 2026-10-22

### A session's name menu lists only sessions you started in the PR's repo
- **Fixed** A card's session name now lists only your own sessions in a clone of the PR's repo, the ticket's first.
  It no longer offers a session PR Watch started, or one in another repo.
- **Changed** With no session to switch to, the name is plain text. Stop telling, Tell again and Start a new fix
  session move to the card's ⋯ menu.
- **Changed** A switch asks first, for example "Send #120's 2 findings to API-7 instead of API-12?". Cancel sends nothing.

## v1.241.0 · 2026-10-22

### A story keeps its decisions
- **Added** Each answer to a question for others is kept as a decision of the story, with its link. **Add a
  decision**, under the list on My tickets, keeps an agreement that answers no question.
- **Added** The private review of each PR of the story reads every decision, and a new one starts a recheck.
- **Added** When the ticket, the architecture and a decision disagree, the newest wins. A decision newer than the
  architecture keeps the PR ready, with a heads-up on its Ready line.
- **Added** An architecture change newer than a decision and against it makes the PR not ready. Questions for others
  then asks the architect which holds, and their answer replaces the old decision.
- **Changed** A ticket's row shows its own steps, such as **Build it**, before "Waits for a decision". The count of
  Questions for others counts only open ones.

### My tickets lists questions for others
- **Added** "Questions for others" at the top of My tickets: what a ticket's session needs someone else, such as the
  architect, to decide. Each row shows the ticket, whether it blocks the build, the question, who decides and its age.
- **Added** An opened question shows its parts: the case, each rule with its link and what the code does today. Then
  the choices, one per line, and the session's pick. **Copy** gives the short form, **Copy for Jira** all of it.
- **Added** Paste their answer with the **Link to where it was decided**. Send refuses an answer without a link. The
  session then says what it read under the question, with **Answer again**.
- **Added** Only a question that blocks stops its ticket: its row says "Waits for a decision · architect", and the PR's
  Ready line counts it at point 5. The others are built as the ticket says.
- **Added** Sessions ask with `pr-watch-ctl.sh question <KEY> --for <role> --blocks <what|none> --file <json>`, and
  say what they read with `pr-watch-ctl.sh decided`. A part with a sentence over 25 words comes back with why.

## v1.240.3 · 2026-10-22

### Fixed the release tests
- **Fixed** Nothing changes for you, only tests. 13 release tests failed since v1.205.1: the release build now needs Rust, and the tests had none. They use a stand-in now, and check that each release also carries PR Watch's own commands.

## v1.240.2 · 2026-10-22

### A card says what a session fixes in words, not ids
- **Fixed** A card now says what a session fixes in words, not ids. It reads "is fixing 6 comments from Lena ›",
  not "is fixing c15190, c15191, …".
- **Fixed** The push line names what the push fixed: "pushed aa8e194 · fixed “AC 9 line lost” and 1 handed
  change ›".
- **Changed** The › lists each item's first line. Hover a row, or click it, to read the whole text.
- **Changed** The button under an item a session refused says "Send these 2 there", not "Send f1, f2 there".
- **Changed** PR Watch reads each teammate's GitHub name, so a card can say "from Lena".

## v1.240.1 · 2026-10-22

### Fixed the layers test: each feature is reached only through its api

- **Fixed** Nothing changes for you, only the code's layout. `test_the_code_keeps_the_layers` failed because 20 imports
  reached into a feature's insides, or a feature's code imported the top.
- **Changed** The top now takes what it needs through each feature's `api.py`. The private review's record path
  and reader moved into `bin/reviews/privaterecord.py`. Tests that need the top's commands moved to `tests/`.

### Fixed the layers test: each feature is reached only through its api

- **Fixed** Nothing changes for you, only the code's layout. `test_the_code_keeps_the_layers` failed because 20 imports
  reached into a feature's insides, or a feature's code imported the top.
- **Changed** The top now takes what it needs through each feature's `api.py`. The private review's record path
  and reader moved into `bin/reviews/privaterecord.py`. Tests that need the top's commands moved to `tests/`.

## v1.240.0 · 2026-10-22

### A ticket that needs a second repo gets PR Watch's own session there
- **Changed** When a ticket's plan needs a change in a second repo PR Watch watches, PR Watch starts its own session
  there. Before, the session asked for a new ticket and sent the work to your own session.
- **Added** The plan names the repo in an `Also in: <repo>: <change>` line. At the planned step, a session named
  `ABC-12 · Implementing · web` starts in that repo, for the same ticket.
- **Added** Build it, Stop and Resume act on both sessions. The second one ends with the first, or once its own PR
  merged.
- **Added** With `Merges first: <repo>`, the other PR waits for that repo's PR. My PRs says "Waits for web #45 to
  merge", and Merge holds it.
- **Added** The wait goes by itself at the check that sees #45 merged. If #45 closes unmerged, the card says so and
  has **Clear**.
- **Changed** A repo PR Watch does not watch still goes in `Also needs:`, with a ticket asked for.

## v1.239.9 · 2026-10-22

### Fixed a failing test of the words PR Watch's fixer may run

- **Fixed** Nothing changes for you, only a test. `test_the_words_on_the_list_are_the_ones_the_skill_runs` failed since v1.203.2: the `pr-fix` skill told its session to run `wait` and `unwait`, and the fixer's list of `pr-watch-ctl.sh` words lacked both. The fixer's session could not set the wait mark. Both words are on the list now.

## v1.239.8 · 2026-10-22

### Fixed a failing test of a question that names a draft
- **Fixed** Nothing changes for you, only a test. `test_a_question_naming_a_draft_shows_its_text_in_a_fold_with_copy` failed since the card began to read the Jira comments too (`/api/tickets/comments`). It now checks only the draft reads.

## v1.239.7 · 2026-10-22

### Fixed a failing test of what the app ships
- **Fixed** A missing Rust compiler now points you to https://rustup.rs. The installer, the release and the app build named `dev/setup.sh rust`, which the app does not ship.
- **Fixed** `test_install_the_release_and_the_update_name_neither_folder` failed since v1.203.2 because of those messages. It also lets the app ship the ticket board's plugin, which Setup › Extras installs since v1.237.0.

## v1.239.6 · 2026-10-22

### A check judged infra is run again, as a flaky one is
- **Fixed** A failing check of your PR judged infra is now run again by PR Watch, once per head, as a flaky one is.
  Before, it went to the fix session, which may not run it again, so it stayed red.

## v1.239.5 · 2026-10-22

### `pr-watch-ctl.sh` from a checkout shows what really runs

- **Fixed** `bin/pr-watch-ctl.sh status` run from a checkout no longer says "Watcher: stopped" while the app's
  watcher runs. It now reads the config of the loaded watcher that writes the same state folder, so "Auto-merge" and
  the other switches say what is on. The line names where the watcher runs: "Watcher: running (…) · from <app>".
  With no watcher loaded, it still says "stopped" and reads the checkout's own `config.json`. `PR_WATCH_CONFIG` still wins.

## v1.239.4 · 2026-10-22

### A My PRs card whose fix session is at work opens again, and the tour shows My tickets' new parts

- **Fixed** An opened My PRs card whose fix session is at work no longer fails to draw. Its stages
  threw "reading 'span'" and the card stayed empty.
- **Fixed** The tour's "Who has it." stop lights again. It pointed at a group that is never first on its card.
- **Changed** The tour shows an example for New ticket, a session's ask for a ticket and Jira comments.
  It shows one for the ticket groups and a ticket's chat too.
- **Changed** The "Themes." stop is shorter. Three docs pages no longer say "line" for a queue, a prompt or a title.

## v1.239.3 · 2026-10-22

### A failed release keeps the whole log of its README pictures

- **Fixed** A release whose README pictures fail now prints their whole log, so the first error can be read. Before, it
  kept only the last 5 lines and named a temp file that could be gone minutes later. A log over 240 lines shows its
  first 200 and last 40. The retry rule is unchanged.

## v1.239.2 · 2026-10-22

### When Auto review comes back on, the PRs it now takes that wait in Your turn are queued at once

- **Changed** A PR can wait in Your turn because Auto review was off, a rule held it, or a limit was reached. The
  limit is its size or the daily limit. Once nothing holds it, the next check queues it. Before, it waited for its
  next push or comment.
- **Changed** The PRs go in smallest first, and each one counts toward `max_per_day`. A PR whose pass you stopped and
  a repo's first look are not queued this way.

## v1.239.1 · 2026-10-22

### A criterion whose findings are all fixed no longer asks you to act, and each point of yours says what to do

- **Fixed** A criterion whose findings are all fixed no longer reads "AC 9 partly · you". It reads "AC 9 fixed in aa8e194 · the
  next review confirms", grey, and nobody has to act.
- **Changed** Each point on a card that is yours now says what you do after "you". It reads Send to my session,
  Push, Re-run, Rebase now, Mark it ready on GitHub, or Answer it in its box.
- **Changed** When the review marks a finding about a criterion `done` or `fixed locally`, it must give that criterion's
  verdict again with `selfmark.py … --ac met|partly|missed`. The command refuses without it.

## v1.239.0 · 2026-10-22

### Sessions PR Watch starts show no suggested prompts

- **Added** A session PR Watch starts no longer shows a faint suggested prompt in its prompt box. Before, "check CI on
  team-repo 120" could read as a line someone typed. Your own sessions keep your setting.

## v1.238.1 · 2026-10-22

### A failing check GitHub does not require no longer holds the merge
- **Fixed** A PR whose only failing checks GitHub does not require, such as a size labeler, now merges. Before, Merge
  said "waits: a check failed" and left it unmerged.
- **Fixed** The card says "then Merge merges it" while only required checks run, also when a check not required has failed.

## v1.238.0 · 2026-10-22

### Reduce animations

- **Added** A switch "Reduce animations" in Settings › General, under Theme. On, the page is still: nothing pulses,
  sweeps or spins, and a spinner is a still "…". Not set, it follows macOS's Reduce motion. The clocks still tick.
- **Changed** The review's moving light and the step line's drifting dashes are drawn by the graphics chip, so
  scrolling stays smooth while they run. They look the same.
- **Changed** The page's clock writes an age only when its text changed.

### A story's card says one thing, and a delivered story leaves My PRs
- **Fixed** A story whose subtask PRs all merged now leaves My PRs. Its session ends once nothing is asked and no
  delivery is owed, and its row on My tickets says "3 PRs merged".
- **Fixed** A story's card says "1 open · 2 merged" for its PRs, and no longer says "The delivery is done. Its move.".
  The top-right word shows only while its session works.
- **Fixed** A finished story's Plan lists the criteria of all its subtasks. It says "11 met · 1 partly" when the review
  found a criterion partly met.
- **Fixed** The card's sentence follows the PR rows: "Yours: 2 findings" or "Waits for Lena." when a row is amber.
  A row is never amber "Nothing open"; it says "Not ready" or "labeler failed".
- **Fixed** A PR is called a draft only when GitHub says so. A wait mark's reason shows as one short line on the row.

## v1.237.3 · 2026-10-22

### Fixed two failing architecture tests
- **Fixed** Nothing changes for you, only two tests. Since v1.203.2, items shipped bigger files and new files with no
  place in `ARCHITECTURE.md`, without a raise.
- **Fixed** Thirteen loose files now have their row in `ARCHITECTURE.md`, and a broken row there is whole again.
- **Fixed** `tests/architecture.json` holds the files at the size they shipped, so they can only shrink from here.

## v1.237.2 · 2026-10-22

### Fixed a failing test of reviews importing nothing from the top

- **Fixed** Nothing changes for you, only a test. `reviews.test_api.Contract.test_it_imports_no_part_of_the_top`
  failed since v1.203.2 because `bin/reviews/messages.py` imported `bin/storyfooter.py`, a file of the top. The
  story footer now lives in `bin/reviews/storyfooter.py`, and the hook script reads it through `story_footer`.

## v1.237.1 · 2026-10-22

### Fixed a failing test of the README pictures

- **Fixed** Nothing changes for you, only a test. `test_the_readme_pictures_are_taken_each_at_its_size` failed since v1.182.0. It expected 8 pictures with the version in the header and none of the ticket pictures. It now expects 9 and checks the four ticket pictures.

## v1.237.0 · 2026-10-22

### Setup's Extras install ticket-workflow and the ticket board, and every skill shows how it works
- **Added** Setup › Extras has two new switches, off by default: **Install the ticket-workflow skill** and **Install the ticket board**. The skill takes a Jira ticket from plan to merge in your own Claude session. The board is a Claude Code pane with your stories, their PRs and checks.
- **Added** The board's switch turns the skill's on too, and its row shows a small picture of the pane. A click opens it full size. A board linked from your own copy shows on and is left alone.
- **Added** `TEAM.md`, beside the installed ticket-workflow skill, holds your team's details: the Jira site, repos, people and dev environment. Updates never touch it. If you already have a ticket-workflow folder, switching the skill on keeps its `TEAM.md`.
- **Added** **How it works ›** on every skill row of Extras. It opens a panel with the skill's numbered steps, each with a one-line gist, and the rules that apply throughout. Click a step or press ↑ ↓.
- **Added** `./install.sh --ticket-workflow`, `--ticket-board` and `--no-ticket-board`. `./install.sh --check` lists both as optional.
- **Changed** Every numbered step of the shipped skills now opens with a one-line gist.

## v1.236.4 · 2026-10-22

### A Jira move walks the shortest path to its status, and a story whose PR opened still reaches its last-subtask move

- **Fixed** A ticket now reaches its status when Jira offers it only in several steps. A ticket in Pending moves to Ready to Test through Deployed on DEV. Before, it stayed put with "Jira offers no move".
- **Changed** PR Watch takes the fewest steps. It never passes through a done, Won't Do, Blocked, Closed or Reopened status. When no path exists, the row says "Not moved: no way from Pending to Ready to Test; Jira offers …" and names what Jira offers.
- **Fixed** A story built as itself, whose own PR step already gave it an entry, now gets its last subtask's merge. Before, its last-subtask move never came, and its row showed the last subtask's Jira status instead of its own.

## v1.236.3 · 2026-10-22

### A PR's first state at a check is no longer logged as a move with no row

- **Fixed** Nothing changes for you on screen. The first time a check saw a PR, `state-machine.log` wrote "would refuse … no row from none to <state>", and the flow watch passed that on as a false "Flow:" alert. A check seeing a PR for the first time now logs a plain move. A session or the app starting a state with no row is still logged.

## v1.236.2 · 2026-10-22

### A My PRs row keeps its chevron where it is when it opens

- **Fixed** The chevron and title of a My PRs row no longer jump when you open it. They moved 6 px right and 11 px down;
  now they stay exactly where they were.

## v1.236.1 · 2026-10-22

### A session finds tools from your login shell

- **Fixed** A session PR Watch starts now also gets the `PATH` of your login shell, so a tool in `/usr/local/bin`, such as `docker`, is found. Before, it had only the `PATH` PR Watch gives it.

## v1.236.0 · 2026-10-22

### Every ticket and PR move is a line in state-machine.log, with time limits and next steps in its tables

- **Added** Nothing changes on screen. Stacked PRs, reviews of one head, short passes, findings, Jira moves and session questions now log one line per move in `state-machine.log`.
- **Added** Each state table can carry `limits` (minutes a state may last) and `expects` (the move that must follow). A PR in `Merged` expects its ticket in `finishing` within 10 minutes.
- **Added** `pr-watch-ctl.sh states [--json]` prints every state table with its limits and expected next steps, and the path of the log.
- **Changed** A move to `Merged` names the PR's ticket in its line, so a watch can link the two.

## v1.235.4 · 2026-10-22

### Fixed a failing test of the Everyone rule's note on a phone
- **Fixed** On a phone, the note of the Everyone rule ("Automatic review switch · Settings › Reviews") ran past the row's right edge. It now wraps under the sentence. `test_on_a_phone_every_part_of_each_rule_row_ends_inside_the_row` failed since v1.182.0 because of it.

## v1.235.3 · 2026-10-22

### Your scroll stays yours, part 2: the page holds still

- **Changed** A card above what you read that is added, grows or moves to another band no longer moves the page. The ticking times do not either. At the very top, news still arrives as before.
- **Changed** An update waits until you stop scrolling or typing, then reloads and puts you back: the scroll and the cards you opened.

## v1.235.2 · 2026-10-22

### Fixed a failing test of the model boxes' open lists

- **Fixed** Nothing changes for you, only a test. `test_every_box_and_menu_opens_our_own_list` failed since v1.181.0 because it expected each row of the open list to be a choice's name only. Rows of "Model per review" also show a line after the name. The test now expects the name and its line.

## v1.235.1 · 2026-10-22

### Your scroll stays yours: a redraw updates the cards in place
- **Fixed** Scroll boxes in cards and in the menu-bar panel keep their place while news comes in. A redraw used to write every card again. A long CI log or a Jira comment list jumped back to its top every few seconds. Now a card that did not change is left alone, and a changed one is updated where it stands. The page itself still moves in some cases; that comes next.

## v1.235.0 · 2026-10-22

### "Where it is" shows the ticket's diagram

- **Added** Under **Map**, "Where it is" now shows the ticket's diagram beside the list. The boxes this PR went through
  and the arrows it took are green with a ✓. The box it is in is amber with "now" while it waits, blue while a session
  or PR Watch works on it. What is still to go is grey and dashed; everything else is faint.
- **Added** Hover a box to read its when, who moved it and why. Click a box to open its row in the list.
  **› The story's session** adds the session's part above.
- **Changed** Under 560 px the diagram sits in **› The diagram** under the list and scrolls sideways inside its own
  frame. A PR with no ticket shows only the PR's part.

## v1.234.0 · 2026-10-22

### A My PRs card's steps have a Map link that opens "Where it is"
- **Added** An opened card on My PRs shows **Map ›** at the top right of its steps. It opens **Where it is**. It lists what
  the PR went through, where it waits now, and what is still to go. Tap a row for its when and why. `#my-prs/<repo>/<number>/map` opens it too.
- **Changed** A step that waits is amber and one that runs is blue, in the card's **Merge** step and in the map. Before,
  **Merge** showed blue while it waited for checks or an approval.
- **Fixed** The map no longer says a fix or a push runs while **Auto-fix** or **Auto-push** is off for that PR.

### A PR's states are kept at each check, with each one's last 20 moves, for the state map

- **Added** Nothing changes for you yet. At each check, PR Watch keeps the state of each PR of yours, such as
  In review, Fixing, Staged or Merged. Each one keeps its last 20 moves in `myprs/states.json` in the state folder.
- **Added** `GET /api/map?repo=<name>&number=<n>` answers what the PR went through, where it is now and what is left
  on the way to Merged. The state map will draw it.
- **Changed** Each kept state of a ticket's step now also keeps its last 20 moves, and a move can carry its own time.

## v1.233.0 · 2026-10-22

### A PR's states are kept at each check, with each one's last 20 moves, for the state map

- **Added** Nothing changes for you yet. At each check, PR Watch keeps the state of each PR of yours, such as
  In review, Fixing, Staged or Merged. Each one keeps its last 20 moves in `myprs/states.json` in the state folder.
- **Added** `GET /api/map?repo=<name>&number=<n>` answers what the PR went through, where it is now and what is left
  on the way to Merged. The state map will draw it.
- **Changed** Each kept state of a ticket's step now also keeps its last 20 moves, and a move can carry its own time.

## v1.232.9 · 2026-10-22

### Fixed 6 failing tests of the pages

- **Fixed** Nothing changes for you, only tests. They expected what the page did before.
  The changes were Review now's press number, the model lists' lines and Undo last save in the Save bar.
  Others were Enable Auto-fix on by default, Merge's waiting words on a card, and a Rules list with no room under its word.

## v1.232.8 · 2026-10-22

### Fixed a failing test of the plan reader on the skill's example

- **Fixed** Nothing changes for you, only a test. `test_the_skills_own_example_reads_whole` failed since v1.180.0
  because the example in the `pr-implement` skill gained a third criterion, `[done]`. The test now expects all three.

## v1.232.7 · 2026-10-22

### Fixed 2 failing tests of the network pause

- **Fixed** Nothing changes for you, only tests. `test_a_failure_is_logged_once_and_its_recovery_once` and
  `test_no_network_pauses_and_green_goes_on_with_a_check_at_once` failed since v1.180.0. A drop under a minute
  shows nothing now, so they looked for a record that was not written yet. They now run one start two minutes on.

## v1.232.6 · 2026-10-22

### Fixed a failing test of the tickets' turn after each check

- **Fixed** Nothing changes for you, only a test. `test_register_gives_the_watcher_s_check_the_tickets_turn` failed since v1.180.0 because `ticketstart.register()` now also adds the session grants' turn, and the test expected two. It now reads three, and gives the stamp as text, as the watcher does.

## v1.232.5 · 2026-10-22

### The light themes get values of their own
- **Changed** Light, GitHub Light, Ocean Breeze and Spring draw a thin edge round each part and lose the glows. Their
  greys and switches are easier to read. The dark themes look as before.
- **Changed** A switch that is on is solid green, one that is off an outlined track with a grey knob. The lit flow line,
  the running step and the running dot lose their blur.
- **Changed** Reviewing now shows a 3 px blue top edge instead of the blue wash. Titles are darker than the text. The
  amber of Light and GitHub Light is a little darker, so it reads 4.5:1 on the stage strip.

## v1.232.4 · 2026-10-22

### A fix session waits for its PR's checks

- **Fixed** A fix session can now wait for its PR's checks. The `pr-fix` skill tells the background agent to run
  `gh pr checks $PR --watch` with a long Bash timeout, again until it ends. Monitor and sleep loops stay refused.
- **Fixed** A test now checks that the skill names this command and that the fix session's list lets it through.

## v1.232.3 · 2026-10-22

### A failing-check pass starts when the review's pass ends

- **Fixed** A failing-check pass no longer waits for the review's 30 minutes of questions. Its PR's idle review window now closes at the next turn. The pass starts in the same turn. A window you have open, one that owes your session an answer, or one your session wrote to stays open.
- **Changed** The review queue says why a short pass waits: "you have the review's window open", "the review owes your session an answer" or "your session wrote to the review's window". `actions.log` says "window closed: a failing-check pass waits (nothing asked)".

## v1.232.2 · 2026-10-22

### The check interval reads "1m between checks", not "every 1m"

- **Changed** The picker in the header now says `1m between checks` instead of `every 1m`. PR Watch waits from the end
  of one check, so "every" promised a steady beat it does not keep. The menu-bar panel says `1m between`, and the full
  words stay in its hover.
- **Changed** The picker's menu heading reads "Time between checks" instead of "Check every". Settings, the
  status chip, the pause note, the Mac app's menu, the tour and the docs use the same words.
- **Changed** The picker in the header is wider (`180px`), so the longer words fit on one line.

## v1.232.1 · 2026-10-22

### Auto-fix can start on a PR whose branch the story's session still held

- **Changed** Auto-fix no longer fails on "branch already used by worktree" for a story that builds by itself.
  Before it makes the PR's worktree, it steps a clean session worktree off the branch (`git switch --detach`) and says
  so in `actions.log`.
- **Changed** `pr-implement` now tells the session to step off its branch once its PR is open.
- **Fixed** A branch held by your own checkout or by a worktree with uncommitted changes is left alone. The card now
  says who must step off it, instead of git's raw message.

## v1.232.0 · 2026-10-22

### A My PRs card shows its fix session at work

- **Added** A step whose session works now moves: its dot breathes and the line to the next step drifts. A muted line
  under the step says what the session does, such as "running tests · 2 min", "pushing" or "rebasing". An idle
  session leaves its step still.
- **Added** A step that waits on a teammate, an approval or asked changes, is a still hollow blue dot.
- **Changed** The "on it" times on a card tick each second without drawing the card again. With reduced motion on,
  nothing moves and the times still tick.
- **Changed** The tour's stop "Where it stands." says "Green is done; a breathing dot is at work, a still one
  waits." Its example card has a busy fix session.

## v1.231.0 · 2026-10-22

### Jib's Docker login lookups in sessions stay off Docker Desktop

- **Added** Sessions PR Watch starts no longer make macOS ask "tmux would like to access data from other apps" when
  Jib builds an image. Each session's `PATH` starts with a stand-in `docker-credential-desktop` that passes the
  lookup to `docker-credential-osxkeychain`. Saved logins keep working.
- **Changed** Jib reads `~/.docker/config.json` whatever `DOCKER_CONFIG` says, so the session's own Docker config
  was not enough. `~/.docker` is never changed.

## v1.230.0 · 2026-10-22

### Read GitHub reads 4 repos at once, one query per repo

- **Changed** A check reads up to 4 repos at once, where it read them one after another: 9 repos took 81 s. Nothing else
  changes in the cards or in what the check reports.
- **Changed** Each repo's reviews, conversation and checks are one GraphQL query for ten PRs, in place of three reads
  for each PR. A query GitHub refuses falls back to the old PR-by-PR reads. The review threads are still asked only
  where a mark needs them.
- **Added** The check panel's **Read GitHub** step has a row per repo with a bar where its read ran, on one time scale.
  A click opens it: its gh calls with their seconds (**retried twice** in amber), then the repo's PRs and what changed.
  A repo or a call that ran far over the others is amber. `check-steps.json` keeps each call's name, start, end and tries.
- **Changed** The **each PR** fold of that step is gone. Each repo holds its own PRs. A PR that changed shows under
  its shut row.

## v1.229.0 · 2026-10-22

### Earlier review runs in What the review did
- **Added** The header of **What the review did** is now a dropdown of every run of the PR, with its time, head and outcome.
  A run that found something is amber. It opens on the newest run with findings, or on **now · running** while a
  review runs. On a phone it is a plain select.
- **Added** Picking a run shows its summary, steps and rows. The card's ✓ line stays the latest run. Each run is saved
  once, when its pass ends or is stopped, as `runs/<repo>/<pr>/<end time>.json` in the state folder.
- **Changed** A PR keeps up to 200 runs, the oldest without findings dropped first. They go when the PR is closed and off
  the Merged list. Runs from before this release are not there.

## v1.228.5 · 2026-10-21

### One row per PR in the Review queue

- **Changed** A PR now has one row in the Review queue. A job that waits behind it shows as a grey line under its
  row, such as "Next: failing checks investigation, after this pass". Before, the same PR showed twice.
- **Changed** The queue numbers count PRs, with no gap where a job was folded. The menu-bar panel's Queued list
  also has one row per PR and names the job behind it in the row's tooltip.

## v1.228.4 · 2026-10-21

### My tickets keeps the switches
- **Changed** A ticket whose PR Watch session runs now says **On My PRs ›** on My tickets, a link to its card there.
  Its question, plan, steps and **Stop** are only on My PRs, and **Build it** is in its chat.
- **Changed** Its short card on My tickets keeps **Fully automatic**, **Jira comments** and **Open in Jira**.

## v1.228.3 · 2026-10-21

### Start-pass names both tickets when the branch and the title differ

- **Changed** When a PR's branch and title name different tickets, the start line now names both, for example
  `ticket: API-3011 (named in the branch); the title names API-3013: read both and say in the review which one the
  change serves`. Before, it named only the branch's and the review could read the wrong ticket. The ticket kept for
  the card and the record is unchanged.

## v1.228.2 · 2026-10-21

### A reference repo short pass names only the read files that changed
- **Fixed** The short pass for a changed reference repo no longer lists every file the review read. On team-repo PR 118
  it listed about 90 paths with no change, and the session took the list for the change. It now names only the read
  files that changed since the review's commit.

## v1.228.1 · 2026-10-21

### A fix session's worktree on a twin of the old head follows the rebase

- **Fixed** A fix session's worktree no longer stays behind after PR Watch rebases its PR when its commit is a
  twin of the old head. A twin has the same files and message and another sha, for example after a message was
  amended and undone. It now moves to the new head, with no warning in Errors.
- **Fixed** A worktree whose commit differs from the old head in files or message is still left as it is and
  told.

## v1.228.0 · 2026-10-21

### A ticket in progress is a card on My PRs
- **Added** A ticket whose PR Watch session runs is now a card on My PRs. It says who is up: **Waits for you** or
  **PR Watch works**. It shows the **Read**, **Plan**, **Build**, **Test** and **PR** steps with their words. Under
  them are the rows **PRs**, **Chat** and **Plan**, then **Open terminal**, **Open in Jira** and **Stop**.
- **Changed** Each PR's card of that ticket now shows once, in its **PRs** row. Other groups and **No ticket** look as
  before, and My tickets keeps its switches.
- **Changed** **Stop** on the card sends the ticket's version, as **Stop** on My tickets does, so a stale page is refused.
  Stopping keeps the branch, worktree and plan.

## v1.227.6 · 2026-10-21

### Fixed the message to an idle ticket session breaking after every check

- **Fixed** PR Watch's ticket session, idle with its steps open, is now told to go on. Each check failed before with
  "unsupported operand type(s) for -: 'str' and 'datetime.timedelta'". `bin/ticketgoon.py` took the check's time as
  text. It now reads it as a date.

## v1.227.5 · 2026-10-21

### Retry on the "Can't reach GitHub" cover shows it is checking

- **Fixed** Pressing Retry on the "Can't reach GitHub" cover now shows "Checking…" with the spinner at once, and
  hides the button. Before, nothing changed on the page.
- **Fixed** A red answer says "still can't reach it" with the time of that health check, and shows Retry again. With
  no answer in 30 seconds, it says the same with the time of the press. A green answer closes the cover when the
  cards come.

## v1.227.4 · 2026-10-21

### Fixed a short pause before a sleep showing as a long outage

- **Fixed** A network drop just before the Mac sleeps no longer shows as "Can't reach GitHub" for the whole sleep.
  The pause now counts only the time the Mac was awake, so a drop of 3 s at sleep is 3 s old on wake.
- **Fixed** After the Mac wakes, the health check runs at once, then every 5 s for 2 min. The pause lifts when the
  network and the VPN are back, not up to 30 s later.
- **Fixed** A pause that began under 30 s before a sleep and ended after the wake logs "went on after the Mac woke"
  in `actions.log`. It no longer shows a "paused since" time from before the sleep.

## v1.227.3 · 2026-10-21

### A story built by its one session now finishes when its last subtask merges

- **Fixed** A story whose one session builds all its subtasks now gets `step <STORY> done` accepted once every
  subtask's PR has merged. Before, its key stayed in "pr" and the command was refused.
- **Fixed** The story's Jira move (Ready to Test) now follows that merge, and its session is told to finish the
  delivery.

## v1.227.2 · 2026-10-21

### self-end names the ids of the findings it recorded

- **Changed** The private review's last step now lists the ids of the findings it recorded, for example
  `recorded 2 findings (f1, f2) for api PR 5`. Before, it gave only the count.
- **Fixed** The review no longer guesses an id (`f1` when it was `f2`), so `threadreply`, `settlefinding` and
  `selfmark` no longer fail once on it.

## v1.227.1 · 2026-10-21

### The review's local read leaves out a reply it was not handed yet

- **Fixed** The review's `localreview.py read` no longer shows the fix of a reply that has not reached the review yet.
  It reads only replies the review was handed, so it never reads a fix for a finding it has not been told about. A
  waiting reply is read on the next read, once it is handed over.

## v1.227.0 · 2026-10-21

### A ticket's chat on My PRs
- **Added** Each ticket group on My PRs has a **Chat** row. Open it to ask the ticket's own session anything about the
  ticket. Closed, it shows what waits for you in amber, or else the last thing said.
- **Added** When the session asks a question, type the answer in the chat. It goes to the session as **Send** on My
  tickets sends it, so an answer is sent once.
- **Added** The session's question, its plan (with **Build it**) and a ticket it says is needed show in the chat.
  The ticket's draft PR shows there too.
- **Changed** With no session running for the ticket, the chat's box says "No session runs for this ticket" and **Send** is off.
- **Added** The chat never starts or ends the ticket's session: it has no **End chat** and no **Stop**.

## v1.226.2 · 2026-10-21

### Resume shows where Stop was on a ticket's card
- **Changed** After you press Stop on a ticket's card, Resume shows in Stop's place, the same size. You no longer move
  the mouse up to the row. Stop now comes first in the card's buttons.
- **Fixed** Nothing changes for you, only a test. The card test expected no "Its PRs" part. It now lists it.

## v1.226.1 · 2026-10-21

### A subtask built under its story's key can say done after its merge
- **Changed** `step <SUBTASK> done` is now accepted after the subtask's PR merged, even when the story's session
  said all its steps under the story's key.
- **Fixed** A merged subtask with no step of its own was never followed, so `done` was refused with "has no step yet".
  PR Watch now follows its PR while the story's step is `pr`, and tells the session when it merges.

## v1.226.0 · 2026-10-21

### `prw libfile` finds a package or a file in a package cache

- **Added** A review or fix session can now search a package cache, not only read a path it already knows.
  `prw libfile <cache or folder> --find <name>` lists the package folders whose name holds `<name>`, in any case.
  `prw libfile <cache, folder or jar> --grep <text> [--include <glob>]` lists the files that hold `<text>`.
- **Added** Jars are searched by entry name and by text. A search shows at most 100 names and reads at most 3000 files,
  and says so when it stops. It stays inside the same caches: a `..` or a link out of them is refused.

## v1.225.3 · 2026-10-21

### A fix session can change its own PR's title

- **Fixed** A fix session can now change its PR's title. The short pass raises findings about the title, but the fix
  session could only edit the description, so it could not fix them. It may now run `gh pr edit <n> --title "<title>"`.
  The base option stays refused.

## v1.225.2 · 2026-10-21

### A stacked PR in conflict after the PR below merged is PR Watch's

- **Fixed** With Auto-rebase on, a PR whose base PR merged and that conflicts now shows PR Watch as the owner, not you.
  Its card says "PR Watch moves it onto main after the PR below merged." and lists the conflict under a PR Watch group.
- **Fixed** The Checks row now names the branch the conflict is with, for example "Conflicts with feature/API-4816",
  the same as the card's line. It said "Conflicts with main" whatever the base.

## v1.225.1 · 2026-10-21

### A message told to a session keeps the new head in the log

- **Changed** A line in `actions.log` and on the card about a told rebase now keeps the new head. Before, a long
  worktree path came first and the cut dropped the head.
- **Changed** The rebase message to a session now starts "pr-watch rebased #110 to 7c0d0a9: your worktree … is on it".
- **Fixed** A summary cut short now ends at a word with "…", not in the middle of one.

## v1.225.0 · 2026-10-21

### My PRs groups your PRs by ticket
- **Added** My PRs now groups your PRs by ticket. A group has a title line, the ticket's Jira link and how many PRs it holds, then who must act. A story shows its subtasks' PRs under one line. PRs with no ticket come last, under "No ticket".
- **Added** A ticket PR Watch works on has its group from Start on, before any PR exists. One that waits for you comes first. The new address `GET /api/tickets/groups` gives the groups.
- **Changed** The tour has a stop, "Grouped by ticket.", and the My PRs docs page describes the groups.

## v1.224.4 · 2026-10-21

### Fixed a session's status comment marking your PRs out of date

- **Fixed** Editing the story's status comment no longer queues a new private review recheck of your PRs. The ticket check
  counted every Jira comment, so a session's own note read as a change and started a recheck that found nothing.
- **Changed** The check now leaves out the story's `Status` comment of your account and each comment `jira-comment.py`
  posts or edits, which it records in `~/.config/jira/own-comments`. A teammate's comment, your other comments and a
  description edit still mark the review.

## v1.224.3 · 2026-10-21

### Replies on findings a recheck already closed no longer ask the review to mark or settle them

- **Fixed** A reply from your session on a finding a recheck had closed now reaches the review with the line
  "already closed by the pass at <head>". The review answers with the reply only. Before, it was told to mark and
  settle the finding, and `selfmark.py` and `settlefinding.py` refused: "no finding f1 in its private review".
  A reply on a finding still open keeps the marks and the settle command.

## v1.224.2 · 2026-10-21

### Fixed the gap under the last row's hover wash in My PRs

- **Fixed** The last folded row of My PRs now keeps a gap under its hover wash, 6 px as at its sides. Before, the
  wash ended 1 px from the bottom of the band.
- **Fixed** Reviewing now keeps the same 6 px under its last row when it is lit.

## v1.224.1 · 2026-10-21

### A finished lock no longer greys steps the session did

- **Fixed** A finished review's lock no longer marks Code and Comments as skipped when the session's status jumped from
  `2` to `4` to `6`. A step before one the session reached counts as done.
- **Fixed** Comments shows "nothing posted" only when the pass posted no comment. A pass that posted 2 comments says
  "2 comments" with no skipped step.

## v1.224.0 · 2026-10-21

### A ticket's session says a ticket is needed; you open it from My tickets
- **Added** A ticket's session no longer drafts a ticket. When one is needed it runs `pr-watch-ctl.sh ticket-needed <KEY> --what "<line>" --why "<line>"`
  and goes on with its own work. My tickets shows "A ticket is needed" under the story's row, with the what, the why and
  who asked.
- **Added** **Open a ticket…** opens the New ticket chat, which drafts at once. **Chat about it** opens the same chat, which
  talks first. **Not needed** drops the ask. A second ask for the same thing shows "asked again" on one card.
- **Added** The draft starts as a subtask of the story, assigned to you. A change in another repo then starts from My
  tickets in its own repo. You can change any of it in the chat.
- **Added** Once you create the ticket, the asking session hears its key in one line and puts it in the story's status
  comment. `pr-implement` and `pr-fix` say so in their rules.

### A fix session's push note no longer answers a teammate's comment

- **Fixed** A teammate's comment that a fix session fixed now stays open after the push note, so the drafted reply goes up. The `pr-fix` skill's step 5 starts the note with `<!-- pr-watch:push-note -->`, PR Watch's own mark, so the note answers nobody. Before, a note that named nobody was read as the answer to the comment before it.

## v1.223.5 · 2026-10-21

### Fixed a stray "1" under "Searched broadly" on the lock

- **Fixed** The lock's "Searched broadly" no longer shows a lone number on its own line. `review-plan.py searched`
  took a bare number as the line about earlier comments. It now refuses a number there and the `pr-review` skill
  says the last argument is optional words.

## v1.223.4 · 2026-10-21

### A test run's fake review loop no longer holds the app's update

- **Fixed** The Update dialog no longer says "installs by itself when a review run by hand ends" while only a
  test run is going. A review status loop now counts only when its script is in this install's `bin/` or its
  `state/jobs/` folder. A copy in a test sandbox never holds an update.

## v1.223.3 · 2026-10-21

### Fixed the check panel showing "Read Jira" as running when no read runs

- **Fixed** The check panel's "Read Jira" row no longer shows a blue dot for up to 2 minutes after a check that started no read. It says "kept the last read" at once. A check that starts a read still shows it running until it ends.

## v1.223.2 · 2026-10-21

### A story's My tickets row says where its PRs stand

- **Fixed** A story's row no longer says "Building · opening the PR" once its PRs are open. It now says, for example,
  "PRs open · 2 of 5 merged". A story with no PR yet still says it opens one.

## v1.223.1 · 2026-10-21

### A fix session's push note no longer answers a teammate's comment

- **Fixed** A teammate's comment that a fix session fixed now stays open after the push note, so the drafted reply goes up. The `pr-fix` skill's step 5 starts the note with `<!-- pr-watch:push-note -->`, PR Watch's own mark, so the note answers nobody. Before, a note that named nobody was read as the answer to the comment before it.

## v1.223.0 · 2026-10-21

### A failing-check pass may grep the log it saved

- **Added** A failing-check pass can now `grep` and `rg` the whole log it saved with `checks-log --whole`. Before, those steps were refused and the pass went on without them.
- **Fixed** Every short pass (failing-check, conflict and the rest) now starts with its own folder as one of its folders (`--add-dir`). Writes stay as they were.

## v1.222.0 · 2026-10-21

### New ticket: a chat on My tickets drafts a Jira ticket and creates it when you press
- **Added** A **New ticket** button at the right of My tickets' title opens a chat. Paste or attach a thread, notes or
  a log. Its session reads your board, the open PRs and the code. It names a ticket that may be the same, asks what it
  is unsure of, and drafts a Task with no assignee and no sprint. Ask for changes in the chat: each answer shows one
  "Changed" line with Undo.
- **Added** The draft's card has **Create in Jira…**. It opens a preview above the reply box. The preview shows the
  summary, what is copied from the newest ticket of the epic, and the body in a fold. **Create it** is the only thing that writes to
  Jira. "Rewrite ABC-12 with this" shows the summary and description before and after. **Update** changes that ticket
  after reading it again.
- **Added** The session's tools for it: `pr-watch-ctl.sh ticket-draft <chat> set`, `body`, `edit`, `needs` and `show`.
  Only that chat's session may run them. Secrets in a paste or a text file are cut before the session reads them, and
  the chat says so.
- **Changed** A ticket made here is not started by My tickets' flow; Start is yours. The write-ticket skill has a part
  for this chat.

## v1.221.0 · 2026-10-21

### A ticket session's wait for the Mac counts sleep and leaves a mark

- **Fixed** A session's wait for builds (`bin/buildwait.py`) now counts the time the Mac slept, so a 60 min limit ends after 60 min. It counted `time.monotonic`, which stops during sleep: one wait counted 19 of its 60 min.
- **Added** While it waits, `bin/buildwait.py` leaves a mark in `<state_dir>/macwait/<pid>.json`. The mark is removed when the wait ends, gives up or is stopped. `pr-watch-ctl.sh mac-waits [--json]` lists live marks.
- **Changed** `tests/run.sh` holds at its start while a session waits for the Mac, at most 20 min, and says who it waits for. The other waits on `time.monotonic` last seconds and stay.

## v1.220.4 · 2026-10-21

### The review's fold lists six steps, not seven
- **Fixed** The "How this review works" fold on a lock now lists the review's six steps, as the stepper does. Before, it
  showed a seventh step, "Sources".
- **Fixed** The reference repos, each at its commit, are now the last sentence of step 2, Ticket. With none set, it says
  "No reference repos set; reads sibling services for house style."

## v1.220.3 · 2026-10-21

### A second rebase hand builds from the branch after the first hand

- **Fixed** A second "rebase on main" hand on a PR no longer names a commit the first hand's rebase already rewrote.
  When the fix session holds an unpushed rebase, the new `git rebase --onto` command starts from its branch. It
  replays only the PR's own commits (team-repo #111, error `3b6524f5903b`).

## v1.220.2 · 2026-10-21

### Fixed the local read showing only the newest fix

- **Fixed** The private review now reads every fix your session sent since the review, not only the newest one.
  Before, two comments fixed seconds apart showed the review only the second diff.
- **Changed** `localreview.py read <repo> <pr> [<id>]` shows one diff per reply, each with its comment id. With an id
  it shows only the replies that name it.

## v1.220.1 · 2026-10-21

### An opened item wraps inside its card, and a handed conflict lists its files as names

- **Fixed** On a My PRs card, an opened item's text now wraps inside the card. A long path no longer runs over the Recent panel.
- **Changed** A conflict Solve handed to a session shows "conflicts in 20 files" with the file names in a fold, the full path on hover. The command to run is on its own line, with short shas.

## v1.220.0 · 2026-10-21

### write-ticket ships with PR Watch: Claude writes a Jira ticket in one plain layout; a write-ticket of your own stays and is used

- **Added** Claude can now write a Jira ticket body in one plain layout, from what you give it. It creates or edits the
  ticket through `jira-ticket` only when you ask. The skill is `write-ticket`, made general, with a worked example on a
  made-up shop.
- **Changed** A `write-ticket` folder you already have in `~/.claude/skills` stays yours and is used in place of PR
  Watch's. An install or an update never moves it, even with `--force-skills`. Setup says so in one line.

## v1.219.1 · 2026-10-21

### Fixed a fix session in the middle of a rebase being warned and given the wrong base
- **Fixed** Nothing changes for you except fewer wrong warnings. While a fix session ran a handed rebase, each check
  said its worktree was "on no branch". It also set the PR's old head as the base its push must sit on. A merge or
  rebase not finished is now left alone: no word, no base.
- **Fixed** A worktree left as it is, for example on another branch, is still told once for each push. The guard no
  longer takes the pushed head as its base then.

## v1.219.0 · 2026-10-21

### A background pass reads its own saved tool output

- **Added** A background review or short pass can now `grep` or read the file where Claude Code saved one of its own long outputs. It no longer stops with a refused step.
- **Fixed** The pass gets its own folder under `~/.claude/projects/` as a folder to read, and no write rule names it. A reopened review gets it too.

## v1.218.0 · 2026-10-21

### A reusable chat part, the base of New ticket

- **Added** Nothing changes for you yet: no button opens a chat. PR Watch has one chat part that later uses
  drive with a spec in code. Each chat has its own Claude session. It ends when you close the chat or after
  30 idle minutes. The thread is kept, so a restart or your phone shows it as it was.
- **Added** The session shows messages only through a fixed list of tools. Every chat has `say`, `ask`, `changed`
  and `working`, then the kinds a use adds. `pr-watch-ctl.sh chat` refuses any other kind.
- **Added** The box takes Return for a new line and ⌘Return to send. `+ Attach` adds a file, or a text kept out
  of the message. A paste over 500 characters becomes a text row. A Usage tab limit holds the session, and the
  thread says which limit and when.

## v1.217.3 · 2026-10-21

### The lock's dismissal is checked and tried again after a timeout

- **Fixed** A review lock no longer stays on when GitHub is slow to answer the end of a pass. A dismissal that timed
  out after 60 s is now checked on GitHub, and sent once more when the lock is still there.

## v1.217.2 · 2026-10-21

### A merged subtask is finished when one session builds the whole story

- **Fixed** A story that one session builds with all its subtasks now gets the word "merged" for each subtask's PR,
  and Jira moves the subtask. Before, the merge was never seen and the subtasks stayed in Pending.

## v1.217.1 · 2026-10-21

### A recheck after the base PR merged sees the PR's own patches unchanged

- **Fixed** A recheck of a PR stacked on another PR no longer asks for a full review when only the base's commit
  changed. After that base merged into main, `git range-diff` listed its commit as dropped. A commit the new base
  already holds is now left out of the comparison.

## v1.217.0 · 2026-10-21

### Settings › Usage draws PR Watch's week
- **Added** With a week budget set, Settings › Usage draws PR Watch's use of the week, as Week or Day. It shows the budget
  line, the go-on line, the use so far, and the pace PR Watch usually uses.
- **Added** The chart says where PR Watch runs out at that pace, and when it would pause and go on. It also says where the
  budget line catches up, if PR Watch uses nothing more.

### A held review offers your own session
- **Added** A review a Usage limit holds has Copy as prompt and Open in my session. Copy as prompt gives the line that starts
  the review in a session of yours. Open in my session opens one on the PR in your folder, started with that line.
- **Changed** Review now says which limit holds the review and when it starts, for example "waits for its week budget and
  starts about Tue 23:30". The card, the Review queue and My PRs say the same.

### Settings › Usage limits what PR Watch uses of your plan
- **Added** With the read on, Settings › Usage has "PR Watch may use" and "Stop PR Watch when I'm at": a 5-hour window and a
  week each. Turning the read on picks a week share of 20 % and both stops at 90 %.
- **Added** A pass of PR Watch's own starts only if it fits under each limit. That covers reviews, private reviews, Auto-fix,
  ticket sessions and the review answering your session. Your own sessions are never held.
- **Added** A resume row picks how the week's share holds. On: passes stop at the budget line and go on under the
  resume line. Off: a pass starts only if it fits.
- **Changed** A queued review, a ticket's start and Build it that a limit holds wait, and say which limit and until when.
  PR Watch notifies once a day that it waits.

## v1.216.1 · 2026-10-21

### Fixed a pass on a stacked PR approving it

- **Fixed** A review of a PR into another branch than the default one no longer approves it. Before, the pass's verdict line
  allowed `--verdict approve`, so auth PR 258 (into API-4680) was approved.
- **Fixed** `start-pass` now tells such a pass to end with `--verdict comment`, and `end-pass` refuses `--verdict approve`
  there. The comment review it posts no longer says the PR is ready for approval.

## v1.216.0 · 2026-10-21

### A My PRs card names its open points in order

- **Added** The line at the top of a My PRs card names every open point in the checklist's order, for example
  "Waits for #109 to merge, then a teammate's approval". The Merge step names the first one, "after #109", then
  "an approval" once #109 has merged.
- **Changed** While a card is "Not ready", its Merge step is amber, not blue. Blue stays for a step that runs.
- **Fixed** A step's text under Review, Fix, Push and Merge is no longer cut with "…". It wraps to a second line.

## v1.215.14 · 2026-10-21

### A review may make a ticket's folder in tickets_dir

- **Fixed** A review can now run `mkdir -p` for a ticket's folder in `tickets_dir`. Before, it was refused in
  don't-ask mode, though the review may write there and the jira-ticket skill lists `mkdir`. Other folders stay refused.

## v1.215.13 · 2026-10-21

### A My PRs card opens in four calm parts
- **Changed** An opened card now shows its four steps joined by a line, then **Open**, then a closed **Settled** fold.
  The Push step and the card's second line say which commit was pushed, for example `pushed a03f047`.
- **Changed** **Open** says how many items block, for example "Open · nothing that blocks". A failing check that is not
  required is a grey ✕ row there, with "not required" at its end.
- **Changed** **Settled** holds every finding, comment and change that is done, counted by kind. Opened, each kind has
  a heading and a row with a green ✓. A finding opens to what it found, how it was settled and where.
- **Changed** The separate **Checks** part is gone. Ready's Checks row and the Open rows say it. **Merge** shows only
  when it is held, refused, blocked by GitHub or on another base.

## v1.215.12 · 2026-10-21

### A session PR Watch starts finds the docker command

- **Fixed** A session PR Watch starts can now build the repo's Docker image, so its full test run includes the component tests. The session's `PATH` now has the folder of `docker` (`/usr/local/bin` with Docker Desktop) right after the folders of `claude` and `gh`. Before, that folder came last and jib's `dockerBuild` could not find the command.

## v1.215.11 · 2026-10-21

### A review can raise a finding on a file your local work deletes

- **Fixed** A finding about a file your local work deletes is now accepted. `localreview.py add` used to answer "none in that file", because the read's "lines changed" left out deleted files. A deleted file now counts as changed under its old name, on line 1. `pushfixes.py` reads the same list, so it also sees the deletion.

## v1.215.10 · 2026-10-21

### A fix session can delete and move files

- **Fixed** A fix session can now remove and move files. `git rm` and `git mv` are on its list, next to `git add`. Before, `git rm` was refused in don't-ask mode, so a teammate's request to delete a test class could not be done.

## v1.215.9 · 2026-10-21

### A fix session has Open terminal on its card again

- **Fixed** A fix session that PR Watch started has **Open terminal** on the line that names it in a My PRs card. Before, the card gave no way to watch that session or type into it. It shows on this Mac's page only.

## v1.215.8 · 2026-10-21

### A My PRs card opens with Ready or Not ready and a checklist of its points
- **Changed** An opened card of your PR now starts with **Ready** in green or **Not ready** in amber. Below it is
  one row for each point: Review, Comments, Criteria, Waits, Questions, Checks, Your call and Approval. Each row has
  a mark, its words and who acts.
- **Changed** A green dot means done and an amber dot means someone must act. An amber spinner means a required check runs,
  with since when. A grey ring means waiting.
- **Changed** The plain "Not ready: …" line is gone. The sentence under the checklist no longer repeats what a row
  already says.

## v1.215.7 · 2026-10-21

### A fix session with nothing open gives up its place

- **Fixed** Auto-fix no longer refuses a stack's fourth PR while the fix sessions of the first three sit idle. A start
  that finds all three places taken now ends one idle session with nothing left (its worktree stays) and starts.
  Sessions in the middle of a step or with work left keep their place.

## v1.215.6 · 2026-10-21

### A PR with nothing open is not called stuck when its fix session is gone
- **Fixed** A story's session no longer hears "stuck" for a PR that has nothing left to do. Before, a PR whose fix
  session had ended got that line even when every finding was done and it only waited for a teammate. Now the line
  comes only while the PR has work left for a session.

## v1.215.5 · 2026-10-21

### A private review can search the skills' files with grep, rg and find

- **Fixed** A private review's `grep` of a skill file, such as `~/.claude/skills/ticket-workflow/SKILL.md`, is no longer
  refused. `~/.claude/skills` is now one of the folders every review and private pass may read, when it exists.
- **Changed** Writing stays only in the review records folder and the session's own folder. No rule lets a pass edit a skill.

## v1.215.4 · 2026-10-21

### Auto-rebase waits for a fix session's unpushed move

- **Fixed** A PR whose fix session already holds the move to the new base, not yet pushed, is no longer rebased again.
  Before, Auto-rebase hit conflicts the session had settled, said "yours to do" and handed the same move twice. Now
  the card says "waits for its push", and nothing is handed or told. After the push it looks again as usual.

## v1.215.3 · 2026-10-20

### A running review's card opens "What it did" in the panel

- **Changed** A review that is running now shows **What it did** at the end of its step list, like a finished one.
  It opens the same panel, titled **What the review is doing**, on the running step. The table "What the review did ·
  N actions" is gone from the card.
- **Changed** The open panel adds new rows as the review runs. When the review ends, it becomes **What the review
  did**. PR Watch's own rows stay faint.

## v1.215.2 · 2026-10-20

### The review no longer answers a handed change

- **Fixed** Only the fix session says a handed change is done, with `change-done`. The review's answer that
  v1.199.1 let it give, such as `threadreply.py <repo> <pr> h3 "<text>"`, is now refused like any unknown id.
- **Changed** A handed change done with new code still waits for the review to read that code before Auto-push
  goes. One done with no new code still does not wait.

## v1.215.1 · 2026-10-20

### A page error says it is one, not "Dashboard server stopped"

- **Fixed** When the page itself hit an error while drawing, it said "Dashboard server stopped. Open the app again"
  although the server ran. It now says "This page hit an error: <message>. Errors has it" and adds the error to Errors.
  A read that fails still says the server stopped.

## v1.215.0 · 2026-10-20

### Click the header's status to see the check's steps and what changed on each PR

- **Added** The header's status now opens a panel when you click it (it has a small ▾). While a check runs it says
  `checking now · step 2 of 4`. The panel has a row per step: Read GitHub, Write the cards, Act on each PR and Read
  Jira. Each row shows its seconds and what it did. Amber marks what needs a look: a switch that waits, a repo that failed.
- **Added** "each PR" in the panel lists every PR with what changed since the last check, such as `pushed 399ed57`,
  `unit failed` or `no change`. After a check the panel stays as "Last check", with the next check's time and Check
  now. Esc or a click outside closes it.
- **Added** The watcher writes the steps to `check-steps.json` in the state folder as it goes. The page reads it
  with its existing poll: no new timer.

## v1.214.5 · 2026-10-20

### The wait for a build counts PR Watch's own test runs and a busy Mac
- **Fixed** A session that waits for the Mac to be free no longer starts its tests in the middle of another test run. `buildwait.py` now sees Python's `unittest` and PR Watch's own suite (`tests/run.sh`, `tests/parallel.py`).
- **Fixed** It also waits while the 1-minute load is above twice the cores, and says so: "the Mac is busy: load 151".

## v1.214.4 · 2026-10-20

### My tickets' "Started, outside this sprint" heading
- **Fixed** A ticket that has a sprint, one that has not started yet, no longer sits under a heading that says "Started, no sprint". The heading now says "Started, outside this sprint".

## v1.214.3 · 2026-10-20

### A queued failing-check pass says what it waits for
- **Fixed** A failing-check pass that waited for the review's open window showed no reason. Its line in the Review queue now says "waits for the review's window to close". `test_a_pass_in_line_names_the_open_review_window_it_waits_for` covers it.

## v1.214.2 · 2026-10-20

### A My PRs card says what its fix session is doing and what it waits for

- **Changed** A My PRs card now starts with its fix session's own words while the session lives: "Fixing #109 · what it does", then "waits for who: what", with Open terminal.
- **Fixed** Comments the session fixed and staged no longer read "open · you". They say "fixed, wait for the push", and a live fix session owns the rest instead of "you".

## v1.214.1 · 2026-10-20

### The fix session's own push no longer counts as someone else's

- **Fixed** A push your fix session makes from the PR's worktree no longer writes a guard base or tells the session
  "#109 is now at 831ba50 (pushed by you)". GitHub names your login for it. PR Watch took it for another push, and
  the guard then refused the session's next push as undoing a rebase. PR Watch now sees that the worktree made the
  commit itself. Its own rebase push still writes a base.

## v1.214.0 · 2026-10-20

### The review's "How this review works" names its sources
- **Added** The fold on a reviewed PR now has a step 3, "Sources". It names each reference repo the review fetched, at
  its commit (for example "architecture at a1b2c3d"), and says the review reads sibling services for house style.
- **Changed** A repo that failed to fetch shows "not fetched" with the reason, and the commit read instead. With no
  reference repos set, the step says "no reference repos set". The steps after it move down: Code is 4, Verdict 7.

## v1.213.0 · 2026-10-20

### Start finds the repo a ticket's description names
- **Added** Start now picks the repo that the ticket's description names by its full name or a GitHub link, such as
  `acme/web` or `https://github.com/acme/web/blob/main/A.java`. Before, it took the first repo and said "no clue in
  the ticket".
- **Added** When the description names two watched repos, Start takes the first in Settings' order and says "two repos
  named: …; it checks and asks you".

## v1.212.5 · 2026-10-20

### Ticket state machine, step 2: the table decides the session's step words, and every click carries the page's version

- **Changed** PR Watch's own session on a ticket can no longer say a step the table has no row for. `pr-watch-ctl.sh step`
  and `ask` answer with one line, for example "ABC-1 is in build: plan is not a step from there", exit 2, and keep nothing.
  The refusal is logged as `refused` in `state-machine.log`; `unask` is never refused.
- **Changed** Start, Build it, Stop, Resume and Send on My tickets send the version of the ticket the page showed. A ticket
  that moved since says "This ticket changed: reload" and the page draws it again.
- **Changed** The `pr-implement` skill tells the session what to do after a refused step. It goes on from the state
  named and never repeats the refused word.

## v1.212.4 · 2026-10-20

### A handed rebase is allowed with the PR's branch at its end

- **Fixed** A session that was handed `git rebase --onto A B` can now run it with the PR's own branch as the last word, as the hand's text says. Before, the guard refused it and the session closed the hand as not allowed.
- **Fixed** A lent rebase or cherry-pick matches a full or a short commit id (7 characters or more) of the one lent. Any other branch or id is still refused.

## v1.212.3 · 2026-10-20

### A session started after a hand gets the hand's commands

- **Fixed** A fix session that PR Watch starts after a hand can now run the rebase it was handed. Before, a hand
  lent its commands only to sessions already running, so the new session was refused `git rebase --onto` and stopped.
  Now the session gets the open hands' commands, with `--continue` and `--abort`, before its first prompt. A closed
  hand lends nothing.

## v1.212.2 · 2026-10-20

### A retarget no longer writes a guard base or tells a worktree it moved

- **Fixed** A fix session's push is no longer refused after PR Watch retargets its PR to main. The check took the
  unchanged head for a push by someone else, wrote a guard base and told the session "is now at …".
- **Fixed** The check now keeps the head it read for each PR (`fixmove-seen.json`). A head it read before moves
  nothing, writes no base and sends no message.

## v1.212.1 · 2026-10-20

### Solve's handed rebase of a stacked PR starts from the merged PR's old head

- **Fixed** A PR built on a PR of yours that squash-merged now gets a handed rebase that replays only its own commits. Solve used to start from the merge base with main, which replays the merged PRs' old copies and conflicts on them. It now starts from the newest old head of a merged PR of yours that the PR sits on. A PR on main alone still starts from its merge base.

## v1.212.0 · 2026-10-20

### A ticket's states are drawn in the docs, and PR Watch logs the moves it would refuse
- **Added** Nothing changes on your screen. The docs have a new page, `A ticket's states`, in `docs/how-it-works/ticket-states/`.
  Its picture shows the story's session, each ticket's steps and a PR's states. The code's own tables draw it.
- **Added** PR Watch logs each move of a ticket's step and of a story's session in `state-machine.log` in the state folder.
  A move its table has no row for is logged as `would refuse`. Nothing is refused yet.
- **Added** Errors shows one warning, source `state machine`, when two parts disagree about who owns a PR's next step.
  The card may say you while the fix session runs. A handed change may name a command the session is not lent. The guard
  may keep a base after a rebase was handed away. It clears when the parts agree.

## v1.211.3 · 2026-10-20

### Merge counts an approval whose commit GitHub leaves empty

- **Fixed** Merge now merges a PR whose approval GitHub's `latestReviews` lists with no commit. On the Enterprise host,
  the card said "Approved, nothing open" over "Merge: waits for an approval" and nothing merged. The commit now
  comes from that reviewer's newest approval in the PR's `reviews`. With no commit in either, the PR waits as before.

## v1.211.2 · 2026-10-20

### Replies are asked for after any push of the session
- **Fixed** When the fix session pushed a commit rebased or folded after the offer, PR Watch now still tells it to post its replies. Before, they stayed unposted and the threads open.

## v1.211.1 · 2026-10-20

### A rebase handed to the fix session no longer blocks its push

- **Fixed** A fix session's push of a rebase PR Watch handed it is no longer refused with "built on an older base".
  Handing a rebase (`git rebase --onto`) now drops the guard's old base for that branch. Before, the session waited
  hours for a move that never came.

## v1.211.0 · 2026-10-20

### A My PRs card shows its working fix session, and no longer says "ready to push" over open comments

- **Changed** A My PRs card no longer says "all agreed · ready to push" while teammates' comments, handed changes or a
  conflict are still open.
- **Changed** With Auto-push on and a fix session on the PR, "Fixes not pushed" names that session instead of you.
- **Changed** The line for a session Auto-fix started names the session PR Watch told, and "Not ready" names each
  owner once.
- **Fixed** A fix session that still runs keeps its line and Open terminal on the card, also when the story's own
  session has ended.
- **Added** Settings' Sessions list shows each fix session Auto-fix started, with Open terminal.

## v1.210.1 · 2026-10-20

### A fix session's worktree on the newest commit is no longer warned

- **Fixed** A fix session whose worktree is already on the PR's newest commit no longer hears "left as it is: it has
  commits not on GitHub". After PR Watch rebased a PR, the next check used the older head and took the worktree for
  ahead of GitHub. The check now reads the branch's head from GitHub first.
- **Fixed** A worktree the session rebased by hand to the same change as GitHub's new head now moves to that head. It
  was left with the same warning before.

## v1.210.0 · 2026-10-20

### Every check reads your PRs' comments and tries failed steps again; no timer of its own
- **Changed** Every check now reads the teammates' comments on every open PR of yours. A resolved thread shows at the
  next check, not up to 10 min later.
- **Changed** The comments of up to 10 PRs come in one GitHub query. For 3 PRs that is 1 query a check. Before, it
  was 0 to 3, each PR at most every 10 min.
- **Changed** A step that failed is tried again at the next check. Before, an Auto-fix start waited 10 min, and a
  review lock left on a PR waited 2 min. Plan's start and Jira's answer for a ticket's story waited 1 hour.
- **Added** A test fails on a new timer that is not in the rule's list of kept timers, each with its reason.

## v1.209.8 · 2026-10-20

### Fixed Resume on a story whose session ended

- **Fixed** Resume on a story whose session ended now brings that session back, also when every subtask already has
  its PR. Before, API-4664 answered "has no subtask of yours to start" and its PRs' cards waited for a session nobody
  could bring back.

## v1.209.7 · 2026-10-20

### Ask again waits for a review with no commit and for unread comments
- **Fixed** PR Watch no longer asks a teammate to review again right after they approved, with no push between.
  A review with no commit in what it read is not counted as lost. Nobody is asked while the teammates' comments
  were read before the PR's last update. A dismissed review is still asked again.

## v1.209.6 · 2026-10-20

### Solve hands the exact rebase command

- **Fixed** A fix session can now rebase a conflicting PR that Solve hands it. Before, the hand said only "rebase on main", nothing was lent, and the session was refused `git rebase`. The hand now ends with `Run exactly: git rebase --onto <main sha> <old base sha>`, with main fetched first, and the session may run it with `--continue` and `--abort`.

## v1.209.5 · 2026-10-20

### An open item on a My PRs card shows its text once

- **Changed** An open item's row on a My PRs card is now one line, cut with "…" at the row's width. Before, a long
  teammate's comment filled the row and showed again when you opened it. Open the row to read the full text, once.

## v1.209.4 · 2026-10-20

### localreview.py read reads the session's worktree after a later "read again"
- **Fixed** After a reply with only a diff, a later word from your session ("staged, read again") makes `localreview.py read` read its worktree. Before, it kept reading the older diff. A diff is read only while it is the newest word.

## v1.209.3 · 2026-10-20

### My tickets sessions come back after the Mac restarts

- **Changed** After the Mac restarts, PR Watch starts again every ticket session the restart ended, also one it resumed
  before. A crash within the same start of the Mac still resumes once.
- **Changed** A fix session that Auto-fix started and the restart ended starts again while its PR has work waiting.

## v1.209.2 · 2026-10-20

### A fix of the PR description alone can be marked fixed locally

- **Fixed** A session that fixes only the PR description and sends it with `reply --diff` is now read as a change. `localreview.py read` keeps a patch id for it, and `selfmark.py <id> "fixed locally"` works for the description finding before the push.

## v1.209.1 · 2026-10-20

### A session My tickets starts again is the ticket's session at once

- **Fixed** When PR Watch starts a ticket's session again after the old one ended, for example after a restart, that
  session is now the ticket's. Before, `open` on its own PR answered "claim it first" and Auto-fix started a second
  session. Auto-fix also starts nothing for a story whose My tickets start is still under way.

## v1.209.0 · 2026-10-20

### A fix session that ended starts again when new work comes

- **Added** With Fully automatic on, a PR whose fix session ended gets a new one by itself when new work comes. New work is a finding, a teammate's comment, a failing check or a handed change that the old session did not take. The new session starts in the PR's worktree with its staged work.
- **Added** On any other PR whose fix session ended, "Pick the next session" now starts with "Start a new fix session". Picking it starts one at the next check.
- **Changed** That menu lists only live sessions of the ticket's story. Sessions of other stories and PR Watch's own dev sessions are gone from it.

## v1.208.0 · 2026-10-20

### A review reads a .NET package's files

- **Added** A review of a .NET repo can now read the files of a package it pins. `prw libfile` reads
  `~/.nuget/packages` too, as it does Maven's, Gradle's, Go's and Cargo's caches.

## v1.207.0 · 2026-10-20

### Start on a ticket asks how far PR Watch goes

- **Added** Start on My tickets opens a dialog: "Build it, then I decide" or "Fully automatic". With "Fully
  automatic", the ticket's PRs get Auto-fix and Auto-push on from their first push, and a fix session starts at once.
  The dialog opens on your last choice, and a ticket Plan starts by itself takes it.
- **Added** The row says "· fully automatic", and the opened ticket has an "Its PRs" switch that changes it later,
  also for the PRs already open.
- **Changed** Every PR of yours on My PRs shows its Auto-fix and Auto-push switches, also with nothing open. Both start
  off for a new PR, unless its ticket is fully automatic. Auto-push is greyed while Auto-fix is off.
- **Changed** Settings › Automation loses "New PRs start with Fix on" (`auto_fix.new_prs`). Your settings file drops
  the key at its next save.

## v1.206.0 · 2026-10-20

### The test suite copies files as APFS clones

- **Changed** Nothing changes for you, only the tests. A full test run copies installs and repos with `cp -c`. Copies
  share their data on disk until written, so the run writes far less.
- **Added** `tests/clone.py` copies a file or a folder as a clone, and falls back to a plain copy when the volume
  cannot clone. `tests/test_clone.py` tests it. The test copies of an install, a repo, the update test's source and
  the harness test's `bin` use it. A file that names a sandbox is still rewritten.

## v1.205.1 · 2026-10-20

### My PRs opens again when a PR has a handed change and no session

- **Fixed** My PRs showed "Dashboard server stopped" and stayed blank when a PR had a handed change but no session
  had ever been told about it. The page now shows that change under "Nobody yet", in amber like any item waiting
  for a session.

## v1.205.0 · 2026-10-19

### Settings has a Usage tab: your plan's numbers and PR Watch's share by kind

- **Added** Settings has a new Usage tab after Reviews. Turn on "Read my plan's usage from Anthropic" and it shows
  what `/usage` shows: the week's %, when it resets and the 5-hour window's %. It also shows PR Watch's share of your
  plan in %, one row per kind of session with its passes and model.
- **Added** The read is off on a new install and PR Watch asks first, in the setup's Options and in the tab. It uses
  your Claude Code login on this Mac, only reads, and keeps only the numbers. With it off, the tab shows what PR Watch
  used in the last 7 days.
- **Added** A failed read counts on from the last reading for up to an hour, marked estimated. After that the tab says
  "Can't read your plan since 14:20" and why, and Errors gets one line until a read works again. The new config key is
  `usage.read`.
- **Changed** Activity's Models this week no longer says PR Watch cannot read your plan's window. It points to
  Settings › Usage.

## v1.204.0 · 2026-10-19

### The review's lock shows its questions, its broad search and its limits

- **Added** The review's lock on a PR now has one closed fold under its line and stepper, `What the review checked`.
  It holds what the review checked on purpose, each question with its answer, what it read for anything else, and
  what it did not check. The session writes them with the new `bin/review-plan.py`.
- **Changed** The list of the review's actions is no longer on the PR. The card keeps it under "What it did".

## v1.203.2 · 2026-10-19

### A handed change already on the PR says "done, on the PR"

- **Fixed** A change handed to a fix session, closed with `change-done` while the session's worktree holds nothing
  beyond the PR's head, now answers "done, on the PR at <head>". It no longer says "staged" or that the review reads
  your local work again.

## v1.203.1 · 2026-10-19

### A message that timed out twice goes again

- **Changed** A message to a session that gets no answer in time now goes again up to three times, each time the
  session is idle. Before, it went once and then showed as unsent until you pressed Tell again.

## v1.203.0 · 2026-10-19

### Settings › Tickets › Jira moves: each point of a ticket's work moves it in Jira, by itself or asked

- **Added** Settings › Tickets has a new part, **Jira moves**, under Your instructions. Four rows: Work starts, Its PR
  opens, Its PR merges, A story's last subtask merges. Each has a Jira status and **By itself** or **Ask me**.
- **Added** The statuses to pick from are your project's own, read from Jira. **Read again** reads them now. **— (no
  move)** moves nothing. The setting is `tickets.jira_moves`; a new install starts with In Progress, Pending and
  Closed by itself, and Ready to Test asked.
- **Added** A move set to Ask me shows on the ticket's row in My tickets: "Its last subtask merged. Move ABC-4664 to
  Ready to Test in Jira?", with **Move** and **Not now**. A status Jira cannot reach says why on the row and moves
  nothing. A failed move shows in Errors and is tried again at the next check.
- **Changed** The session no longer moves a ticket in Jira. PR Watch's own code makes every move, one transition each.
  The `pr-implement` skill says so.
- **Changed** The switch In Progress when it starts is gone: its move is the first row. A config with it off keeps
  Work starts at no move until you save. A merge is now seen whatever Finish in Jira says, so a move follows it.

## v1.202.0 · 2026-10-19

### Each PR Watch session knows the sessions it reaches

- **Changed** A story's session now hands each PR's rebase, test run and push to that PR's fix session. Before, it did them itself while the fix session sat idle.
- **Changed** A fix session and a private review now answer to the story's session. Their first prompt names it, and the `pr-fix` and `pr-review` skills say so in "Who you work with".
- **Changed** A private review's report now reaches its story's session only. In the automatic flow that is the implementing session, not the PR's fix session.
- **Added** A text in Settings › Tickets › Your instructions can be for the story's session only. The private reviews read a copy of your instructions without it, `instructions-shared.md`.
- **Added** The story's session hears when a fix session starts, and the `pr-implement` skill says how to hand it the PR with `pr-watch-ctl.sh change`.

## v1.201.0 · 2026-10-19

### Shipped code, skills and docs name no repo language, build tool or team; a test keeps it so

- **Added** Nothing changes for you, only a guard test. `tests/test_architecture.py` now fails when shipped code, skills
  or docs name one repo's language or build tool alone, or a team's ticket key.
- **Changed** Examples in the pr-review, pr-fix and pr-implement skills, the docs and the sample pages now come in
  more than one language, or none. A session's wait is no longer worded around Maven.

## v1.200.0 · 2026-10-19

### A My PRs card says Ready only when nothing is left
- **Added** A card of your PR now starts with "Ready." in green when nothing is left, or "Not ready:" and each missing point with who acts. Ready means seven things hold on the head. The review leaves nothing open and comments are answered. Criteria are met and nothing is waited for. No question is open. Checks are green, not behind main. Nothing waits for your call. The closed row and the menu-bar panel say "ready" or the first missing point.
- **Changed** A missing point a session is on names that session, never "Your move". A conflict names who resolves it, and a bare time no longer stands in for it.
- **Fixed** A row no longer says "Your move · 1 failing check" while the PR's fix session works on it.

## v1.199.2 · 2026-10-19

### A release takes its README pictures again when Chrome stops answering

- **Fixed** Nothing changes for you. A release no longer stops when Chrome misses one call on a busy Mac.
  `bin/release.sh` now runs the pictures command once more when its log ends in "Chrome did not answer in time" or "Chrome stopped answering". Any other failure, or a second timeout, still stops the release.

## v1.199.1 · 2026-10-19

### Handed changes done with no new code no longer hold Auto-push

- **Fixed** Auto-push no longer waits for the review to read a handed change done with no new code. It used to wait
  for a read of work that had not changed.
- **Fixed** The review can now answer a handed change by its id, such as `h3`, with `threadreply.py`. Its answer
  counts as the read.

## v1.199.0 · 2026-10-19

### A session reads its PR's open list word for word

- **Added** A Claude session PR Watch started for a PR can now read that PR's open items in full. `pr-watch-ctl.sh open <repo> <pr>` prints each open finding, teammate's comment and handed change with its id, owner, state and full text. It changes nothing.
- **Fixed** A message that timed out left a session guessing from a summary. It now reads the item itself. The pr-fix and pr-implement skills say to do so before a reply or an ack. A session PR Watch did not tell about the PR is refused.

## v1.198.0 · 2026-10-19

### Each PR Watch session shows live on its card what it does and what it waits for
- **Added** Each PR Watch session now has one line. It is on its PR's opened card, in a new **Sessions** part, and under its row on My tickets. It says working or idle, what the session waits for and since when, and its background runs with how long each has run. For example "Implementing · idle · waits for Fixing #108's test run · since 13:45". PR Watch reads it each check from Claude Code's session list, the session's log and the line the session set with `pr-watch-ctl.sh now`. A session that set no line says only what is read.
- **Fixed** A review that is working no longer shows "may be waiting for your answer". The card shows it only while the review's window holds a prompt.

### A handed change is no longer put to the review to answer

- **Fixed** The review no longer tries to answer a change another session handed to the fix session. Before, the
  message to the review named the change by id (`h3`), so the review ran its reply command on it and was refused.
  The message now names no id and says only the fix session answers it with `change-done`.

## v1.197.1 · 2026-10-19

### A failed Dependabot job no longer turns a repo's main red

- **Fixed** A repo's dot on the Repos list no longer turns red when a Dependabot job fails. Those jobs are dependency
  upkeep, not main's build. "Main went red" and "red since" follow the build checks only.

## v1.197.0 · 2026-10-19

### A reference repo change after the private review makes the PR not ready, and a short pass checks it
- **Added** A change to a file of your reference repos that the private review read now makes the review out of date. The card says "Changed since its private review: architecture changed", named by the repo's own name. A change to other files changes nothing. With no reference repos, nothing is kept or checked.
- **Added** The review's session notes the reference-repo files it read with `refs.py show` and `refs.py grep`, and the commit it read them at. Each check fetches those repos while a PR of yours holds such reads.
- **Added** A short pass then checks only that change, with the new `refs.py diff <repo> <commit> -- <path>...`, and asks one thing: does it contradict the PR? Earlier findings, criteria and summary stay. A pass that reads the PR anyway gets the same ask.

## v1.196.5 · 2026-10-19

### Open terminal after a refused findings sentence
- **Fixed** A session PR Watch started that did not get the findings now has Open terminal after the sentence "did not get the findings". Before, you could not watch it from the card. Tell again stays in the session name's menu.

## v1.196.4 · 2026-10-19

### An idle session on an older Claude Code restarts on the installed one
- **Fixed** A session PR Watch started now restarts on the installed Claude Code when it is idle and runs an older
  one. Its conversation is kept (`--resume`). One on `2.1.301` refused every message while sessions on `2.1.303`
  took theirs.
- **Changed** It never restarts a session that works or waits on a prompt, and only once per version. Review sessions
  are not restarted yet.

## v1.196.3 · 2026-10-19

### A refused answer names the PR's handed changes

- **Fixed** A session told "known: none" while a handed change was open on its PR. It now sees the open change, for example "known: h2".
- **Fixed** `pr-watch-ctl.sh change-done` was never refused for such a change. The list was wrong, not the command.

## v1.196.2 · 2026-10-19

### A message that timed out goes again by itself

- **Fixed** A message to a session that got "no answer in 120 s" now goes again by itself once that session is idle.
  Before, it waited until you pressed Tell again, and the PR showed as stuck. It goes once more only: a second
  timeout waits for Tell again. A busy or gone session, and any other failure, stay as they were.

## v1.196.1 · 2026-10-19

### Fixed old moves staying open on a PR's card
- **Fixed** A handed move a newer one replaces, or a push already did, now leaves the card's open list. Before, the
  card of #108 showed three moves open when only the last was real. Now the older ones fold under settled as "replaced
  by h3", or "done in <sha>" when the PR already has that head.

## v1.196.0 · 2026-10-19

### A session reads a pinned library's own files from any package cache
- **Added** A review or a fix session can now read the files of the library version a repo pins, whatever the repo is
  written in. It reads from Maven's and Gradle's caches, this checkout's `node_modules` and `.venv`, Go's cache and
  Cargo's cache, and only there. It does this with `prw libfile`, PR Watch's first command written in Rust. Before,
  only Maven's jars could be read.
- **Changed** `bin/prw` comes with the app and is built in by `bin/build-app.sh`. A checkout builds it with `cargo`
  (`dev/setup.sh rust`), or downloads it from the release, during `./install.sh`. `bin/jarentry.py` is gone.

## v1.195.0 · 2026-10-19

### A handed rebase and a release's new command reach sessions already running

- **Added** A fix session that PR Watch handed a rebase can now run it. A hand that names `git rebase --onto <sha> <sha>` lets that session run it in the PR's worktree, with `git rebase --continue` and `--abort`. A hand that names `git cherry-pick <sha>` lets it run that one, with its `--continue` and `--abort`.
- **Fixed** A session started before a release no longer refuses a command that release added, such as `pr-watch-ctl.sh now`. The guard now tells Claude Code it may run, because a session's permission list is fixed at its launch.
- **Changed** A conflicting stacked move is now handed as "Rebase this branch yourself onto <sha>: PR Watch cannot, it conflicts in <files>", with the `git rebase --onto` command in the text.

## v1.194.0 · 2026-10-19

### A fix session's worktree follows a push by anyone

- **Added** A push to your PR by another session, or by you, now moves its fix session's worktree to the new head.
  This happens at the next check. What the session had staged and changed is kept. It hears "#107 moved to e1e208d
  (pushed by <who>); your changes are kept."
- **Fixed** Before, only PR Watch's own rebase moved the worktree. A fix session then stayed on the old commit and
  could not move on its own. A change that conflicts stays in the stash and the files are named. A worktree with a
  commit of its own is left and told once for each head.

## v1.193.3 · 2026-10-19

### A review whose Claude Code froze starts again

- **Fixed** A review whose Claude Code froze no longer sits until it wakes by itself. If its window shows the same
  spinner for 10 min and its transcript does not grow, PR Watch ends it. Errors says "Claude Code froze in the
  review of <repo> #<number>; started again", and the review goes back in line once.
- **Fixed** A second freeze of the same review stays stopped and is said in Errors. A frozen window gets no "go on"
  message any more.

## v1.193.2 · 2026-10-19

### My PRs' tab badge counts the PRs that need you

- **Fixed** The My PRs tab's number and the menu-bar panel's count now match the card's "need you" count. Before, the tab
  counted only PRs with open findings, so it said 2 while the card said 3 with a failing check and conflicts.

## v1.193.1 · 2026-10-19

### A review that is still working is not shown as waiting for your answer
- **Fixed** A review that is busy no longer shows "May be waiting for your answer" 3 minutes after its start. PR Watch
  now reads the review's window first: while Claude Code shows its spinner (`esc to interrupt`), it is not asking.
  A window that is idle or shows a question still gives the message.

## v1.193.0 · 2026-10-19

### A ticket edit or a new Jira comment after the private review makes the PR not ready and starts a recheck by itself
- **Added** The private review of your PR now keeps what it read of the ticket and its story. An edit of either, or a
  new Jira comment, makes the review out of date.
- **Added** The card then says *"Changed since its private review: API-4816 edited"*, and the PR is not ready.
- **Added** The next check starts a recheck by itself, with no wait for your pushes. It reads the ticket again first
  and checks each criterion again.
- **Changed** This runs with My tickets' Jira read, so it needs your Jira login. A Jira that fails shows in the
  Errors panel and marks nothing.

## v1.192.11 · 2026-10-19

### Fixed two failing tests of the ticket session's skill

- **Fixed** Nothing changes for you, only tests. Two `test_ticketctl.Skill` tests failed since v1.180.0 because they still
  expected `gh pr create --draft`. The skill opens its PR ready for review since then. The tests now expect that.

## v1.192.10 · 2026-10-19

### Fixed a failing test of a click on a ticket's row

- **Fixed** Nothing changes for you, only a test. `test_a_click_on_a_row_pr_watchs_session_holds_opens_its_card_and_stop_ends_its_session` failed since v1.180.0
  because it expected the old text of a failed send. It now expects the text the app shows.

## v1.192.9 · 2026-10-19

### Fixed a failing test of the private review's jar line

- **Fixed** Nothing changes for you, only a test. `test_both_prompts_name_it_as_the_list_spells_it` failed since
  v1.180.0 because the private review's prompt says "a file in a jar" and the test still looked for the older words.
  It now looks for the words the prompt has.

## v1.192.8 · 2026-10-19

### Fixed a failing test of the architecture counts

- **Fixed** Nothing changes for you, only a test. `test_architecture` failed since v1.180.0 because files and the
  page had grown past their counts, and new files had no row or count. The counts in `tests/architecture.json` and the rows in `ARCHITECTURE.md` now match.

## v1.192.7 · 2026-10-19

### Fixed a failing test: the release named a dev tools folder
- **Fixed** Nothing changes for you. `bin/release.sh` ran a script from the `dev/` folder, which the app never names.
  `test_devtree.DevTree.test_install_the_release_and_the_update_name_neither_folder` failed since v1.177.2.
- **Changed** `bin/release.sh` now runs the command in `git config prwatch.afterRelease` after each release, if one is set.
  A failure only warns.

## v1.192.6 · 2026-10-19

### Fixed a failing test of the memory notes' word check
- **Fixed** Nothing changes for you, only a test. The three `test_devmemory` tests failed since v1.177.2 because they
  read the company-word pattern from `tests/run.sh`, and it moved to `tests/strings.sh`. They now read it there.

## v1.192.5 · 2026-10-19

### Fixed a failing test of the conflict pass's tool list

- **Fixed** Nothing changes for you, only a test. `test_conflicts` failed since v1.177.2 because it still imported
  `gitreads` from `bin/`, where it no longer lives. It now reads git's lists through `guard.api`, and the list
  check also expects the `grep`, `rg` and `find` searches the pass is allowed.

## v1.192.4 · 2026-10-19

### Fixed a failing test of the Python cache in the ticket order

- **Fixed** Nothing changes for you, only a test. `test_every_script_turns_the_cache_off_before_it_imports_ours` failed
  because `bin/tickets/order.py` imported our code before it set `sys.dont_write_bytecode = True`. It now sets it first.

## v1.192.3 · 2026-10-19

### Fixed a failing test of a background review inside the app

- **Fixed** Nothing changes for you, only a test. `test_a_background_review_runs_from_inside_the_app` failed since
  v1.177.2 because it looked for the allowed script in the launch command. Those rules now live in the session's
  `--settings` file, so the test reads them there.

## v1.192.2 · 2026-10-19

### Fixed a failing test of a feature's whole numbers
- **Fixed** Nothing changes for you, only a test. `test_a_feature_s_whole_numbers_take_its_defaults_and_say_their_rules` failed since v1.177.2. It expected a block without its switch `auto_plan`, and no `auto_merge` block. Saving gives every key its default, and `auto_merge` is a block now. The test says so.

## v1.192.1 · 2026-10-19

### Fixed a failing type-check test of the reviews modules
- **Fixed** Nothing changes for you, only a test. `test_pyright_finds_no_fault_in_its_modules` failed since v1.177.2
  because `searchcalls.py` declared three types in one comment. Each now has its own annotation.

## v1.192.0 · 2026-10-19

### A story's session hears only what is its own job

- **Added** A story's session now gets one message when a PR of the story merges or closes. It also gets one when the review finds a criterion missed or partly met. A PR stuck with nobody able to act on it sends one too. Each message says what to do, for example "api #113 merged: start the next subtask if it waits on it." Each state is sent once.
- **Added** Nothing is sent for findings, checks that are not required or rebases that went fine. Nothing goes to a session you stopped telling, or that said a PR is not its own. Code decides this at each check with no Claude turn. It keeps its marks in `prs-told.json` in the ticket's folder.

## v1.191.1 · 2026-10-19

### Fixed three failing tests in test_server

- **Fixed** Nothing changes for you, only tests. Three `test_server` tests failed since v1.177.2 because features had changed.
- **Fixed** `test_support_details_come_from_support_json` failed alone: setup's `gh` call saves a Python cache in the sandbox. The read-only check now ignores that cache.
- **Fixed** The Auto-fix card test now turns Enable Auto-fix off first, as it is on by default. It reads only its own PR's key in `autofix.json`.
- **Fixed** The repo-down test now ages the pause past one minute, as a shorter drop shows nothing.

## v1.191.0 · 2026-10-19

### PR Watch sees a build of any tool, and its sessions wait for one safely

- **Added** PR Watch now sees a running build of Maven, Gradle, npm, yarn, pnpm, Go, Cargo, pytest or tox, not only
  Maven. The review lock's "Updated" time refreshes more slowly while any of them runs.
- **Added** `bin/buildwait.py` waits until no build runs. It never counts itself or the shell that calls it. It gives
  up after 20 minutes with a line naming the build. The `pr-implement` and `pr-fix` skills wait with it before a
  repo's full test run, and `pr-fix` may run it.
- **Fixed** A session's own `while pgrep` loop matched its own shell and waited 40 minutes for no build. It now
  waits with `buildwait.py`, which cannot do that.

## v1.190.0 · 2026-10-19

### A session says what it waits for, and a hook makes it say so

- **Added** PR Watch's own sessions can now say what they do and what they wait for. `pr-watch-ctl.sh now <KEY or repo pr> "<doing>" --waits "<what>" --on "<who>"` keeps one line per ticket or PR, with its time; `now <KEY or repo pr> --clear` drops it. The pr-implement and pr-fix skills tell their session to set it whenever a turn ends with work going or waiting.
- **Added** A Stop hook in the launch settings of these sessions. A turn that ends with a background run going and no line set in that turn is sent back once with "Say what you wait for before you stop". It never blocks a second time, and never when a line is set or nothing runs.
- **Changed** Nothing shows on the page yet: the card reads these lines in a later release.

## v1.189.0 · 2026-10-19

### A ticket's own session may mark a handed change done after an update

- **Added** A session you started on a ticket can now run `pr-watch-ctl.sh change-done` for a change handed to it. It was refused with "only with ack, report…" under v1.182.0.
- **Fixed** PR Watch gave a ticket's session only its Jira keys after an update, not the `pr-watch-ctl.sh` words. It now gives it both at each check.

## v1.188.1 · 2026-10-19

### A finding told to a busy session is sent again

- **Fixed** A finding told to a session whose send timed out was sent once, so the findings stayed unsent until you pressed Tell again. PR Watch now sends it again after 20 seconds, unless the session's log already holds it, and then types it into the session's window. Only when all fail does Errors get a warning.

## v1.188.0 · 2026-10-19

### PR Watch's sessions set a wait mark when they ask someone outside GitHub

- **Added** A session that asks the architect, or anyone on Slack or Jira, now marks its PR as waiting. It clears the
  mark when the answer is in.
- **Changed** The `pr-implement` and `pr-fix` skills carry the rule, with `$CTL wait` and `$CTL unwait`.

## v1.187.1 · 2026-10-19

### A failing-check pass leaves the queue when its checks go green

- **Fixed** A failing-check pass no longer waits in line after its checks are green. It sat for over an hour behind another window of the same PR, because `take_next()` asked `still_due()` only when it picked the pass. It now asks while it holds the pass, and `checkpass.look()` takes the pass off the line at the check where its checks go green.

## v1.187.0 · 2026-10-19

### A story's session sees its PRs' state with every message

- **Added** Every message a story's session gets now carries its PRs' state as of now, such as `#107 check red`,
  under "Your story's PRs now:". It covers messages PR Watch sends and prompts you type there.
- **Added** The session never has to be asked to check, and no extra turn runs. A hook in its launch settings
  (`bin/storyfooter.py`) adds the lines.

## v1.186.1 · 2026-10-19

### A change PR Watch hands for a PR waits for its fix session

- **Fixed** A change PR Watch hands for a PR of a story that builds by itself is no longer lost. Before, a change
  handed with no fix session yet was dropped. Now it waits and goes to the fix session once that runs. The story's
  implementing session never gets it.

## v1.186.0 · 2026-10-19

### A story's session shows its PRs' state at the bottom of its window

- **Added** A story's session now has a status line at the bottom of its window. It has one line per PR of the story,
  such as `#107 check red`, `#108 2 findings`, `#110 waits on #109` or `#113 merged`. PR Watch's code writes it at
  each check to `prs-status.txt` in the ticket's folder, with no Claude turn.

## v1.185.2 · 2026-10-19

### A My PRs card's "You" lists only what is yours
- **Changed** On a My PRs card, "You" no longer holds a failing check that is not required. Those go in one closed
  fold, "2 not required". With nothing left for you, the "You" heading is gone.
- **Fixed** An item whose send to a session failed now stays under that session. Its line says when PR Watch sends
  again. Before, it landed under "You".

## v1.185.1 · 2026-10-19

### Sessions leave the code they touch a bit cleaner

- **Changed** The implementing and fixing sessions now follow the boy-scout rule. Near their change, they may fix a stale
  comment, remove an unused import, make a name clear, or turn a second copy into one helper. Behaviour stays the same,
  and the PR's description names the cleanup in one line.
- **Changed** The review no longer raises such a cleanup as out of scope. It raises one only when it changes behaviour
  or reaches far past the change.

### The out-of-scope fold stays open

- **Fixed** On a My PRs card, the `out of scope` fold you open stays open. Before, it closed again each time the
  page read the status, about every few seconds.

### A fix session's worktree follows PR Watch's rebase of its PR

- **Fixed** After PR Watch rebases a PR its own fix session is working on, the session's worktree now moves to the new
  head. What it had staged and changed is kept, and the session is told. Before, the worktree stayed on the old head,
  and the session's push with `--force-with-lease` would have undone the rebase.
- **Changed** A change that conflicts on the new head waits in a stash named "pr-watch: before the rebase to <head>",
  and the message names the files. PR Watch leaves a worktree it cannot move as it is, and tells the session. The
  session's guard then refuses a push of that branch until it is built on the new head.

## v1.185.0 · 2026-10-19

### A card's criteria hide the out-of-scope ones

- **Added** On a My PRs card, the criteria in the Review fold no longer list the out-of-scope ones. They wait at the
  end under a closed fold, for example `3 out of scope`, that opens them in place.
- **Changed** The summary line stays the same. With every criterion out of scope, the fold is still closed. The tour's
  Review stop names the fold.

## v1.184.0 · 2026-10-19

### After its PR merges, PR Watch's session finishes the delivery in Jira

- **Added** After a ticket's PR merges, PR Watch tells its session to finish the delivery. The session makes the PR's
  description true. It writes what QA can test in the story's one status comment. It moves the ticket in Jira and says
  `step <KEY> done`. A session that had ended is started again once for it.
- **Added** The ticket's row says "PR #199 merged · finishing the delivery". Then it says "Closed in Jira · nothing
  for QA" or "Ready to Test in Jira".
- **Added** A switch **Finish in Jira** in Settings › Automation, on by default. Off: the session writes nothing to
  Jira after the merge, and no status comment.
- **Changed** The session stays open until it says done, for two hours at most. The story's next subtask waits for
  done when it would start at the merge. After two hours, one error says the session did not finish, and it ends as
  before.
- **Changed** The pr-implement skill keeps one status comment per story. It is posted at the first PR and edited in
  place. It holds Summary, Pull requests, Differs from the ticket, Not changed, Waiting on and For QA.
  `jira-desc-rest.sh` now prints each comment's id.

## v1.183.0 · 2026-10-19

### A story's opened card lists the Jira comments you posted on it and its subtasks

- **Added** A story's opened card on My tickets has a part "Jira comments · N", closed at first. It lists the comments
  your Jira account posted on the story and its subtasks, newest first. Each row has the time, the ticket's key, the
  first line and ↗ to the comment in Jira.
- **Added** A changed comment says "edited" with the time. With none, the part says "No comments posted yet." When
  Jira cannot be read, it says "Can't read Jira comments:" and why.
- **Added** `GET /api/tickets/comments` reads the comments from Jira when the card opens. It writes nothing to Jira.

## v1.182.1 · 2026-10-19

### The header's theme button shows the mode, and Settings is a cog

- **Changed** The theme button in the header shows a sun for Light, a moon for Dark and a half moon for Auto, in every family. GitHub's button was the app's own pull-request glyph. The theme menu is unchanged.
- **Changed** Settings in the header, and in the activity list, is now a cog with teeth. It no longer looks like the Light sun.

### The README says what PR Watch does

- **Changed** The README says what PR Watch is and what it does, in five short groups. Its picture is the main
  page in Spring Night; the themes picture is on the Themes page of the docs.

## v1.182.0 · 2026-10-19

### Settings has an Automation tab: every step PR Watch takes by itself, in the order it happens, each with its switch
- **Added** Settings has a new tab, **Automation**, after Checking. It lists every step PR Watch takes by itself.
  Three groups follow the order things happen: Your tickets, Your PRs and Teammates' PRs. Each row has its switch and
  one line of what it does; More shows the rest. The switches on My tickets and My PRs stay and turn the same keys.
- **Added** Five switches show in Settings for the first time. They are **Plan by itself** (`tickets.auto_plan`),
  **Build by itself** (`tickets.auto_build`), **Fix** (`auto_fix.on`), **Push the fixes** (`auto_push.on`) and
  **Merge when approved** (`auto_merge.on`). Each is the same switch as its step in the flows.
- **Changed** The switches that sat in Reviews, My PRs and Tickets moved to Automation. Their keys and values are
  unchanged. Numbers and lists stay where they were. Reviews lost Automatic review, Approve when nothing is
  outstanding, Suggest how to resolve conflicts, Look into failing checks, Rebase when main moves and Private review.
  My PRs lost New PRs start with Fix on, Solve conflicts by itself, Ask again after fixes and Post every reply.
  Tickets lost In Progress when it starts and Ask for reviewers.
- **Changed** The flow at the top of My tickets now says where it stops, such as `· stops at Merge: off`. It names
  the first switch that is off, from Plan to Merge.

## v1.181.0 · 2026-10-19

### Settings' model lists show what /model shows: Default, Opus, Fable, Sonnet, Haiku, each with its version and its line

- **Added** Every "Model per review" list now offers Default (recommended), Opus, Fable, Sonnet and Haiku, in the
  order `/model` lists them. The box shows the name. The open list adds each model's version and line, for example
  "Opus · Opus 5.5 · Best for everyday, complex tasks".
- **Changed** A version comes from a session PR Watch started on that model. Else it comes from Claude Code's own
  cache in `~/.claude.json`, else from a table shipped with each release. Nothing is fetched from the network.

## v1.180.0 · 2026-10-17

### Settings has a GitHub tab; Save and Undo last save keep Settings open

- **Added** Settings has a GitHub tab. It holds GitHub host, Your login and **Check GitHub access**, with its answer beside the button.
  A search for "login", "host" or "access", and the links `#settings/me` and `#settings/github_host`, open it.
- **Changed** Save and Undo last save keep Settings open. After Save the form shows what was saved with no changes counted, and the bar
  says "Saved at 14:05" and what applied, until your next change. Closing stays the ✕ and Esc.
- **Changed** The bar holds only what saves: Undo last save on the left, then the count, Discard and Save, on one row on a phone.
  General no longer holds the host and the login. The tour has stops for the new tab.

## v1.179.1 · 2026-10-17

### PR Watch's session on a ticket opens its PR ready for review

- **Changed** Its PR is no longer a draft, so your repo's reviewers are asked at once. The Ready switch is gone from My tickets.
- **Changed** Ask for reviewers now runs at the check after the session's PR is first seen. It no longer waits for Ready.
- **Changed** The `pr-implement` skill runs `gh pr create` without `--draft`, and the tour says "Plan and Build".
- **Fixed** A draft opened before this update stays a draft. Nobody marks it ready, and its row keeps "Draft PR #201 · private review".

## v1.179.0 · 2026-10-17

### A Not reviewed card has Review now; a press runs Comments only

- **Added** A PR under Not reviewed now has Review now. A press runs a Comments only review: findings as comments,
  never an approval or a change request. Nothing starts by itself on it, and the card stays folded under Not reviewed.

## v1.178.0 · 2026-10-17

### With the flow on, a session that stopped is started again once, and a conflict with main is solved by itself
- **Added** With Plan on, a ticket session that ended by itself, such as a crash or a restart of the Mac, is started
  again once. A second end, a session you stopped and one whose PR merged stay yours to Resume.
- **Added** A new switch, Solve conflicts by itself (`solve_conflicts.on`, Settings → My PRs, on by default). A PR of
  yours in conflict with main goes to its session as Solve does, once per main and PR head. Off: a conflict waits for
  your Solve.
- **Changed** With that switch on, Auto-rebase's skip for a conflict with main tells the session no rebase line.
  Solve's message already says it.

## v1.177.4 · 2026-10-17

### Docker in PR Watch's sessions asks nothing
- **Fixed** macOS no longer asks "tmux would like to access data from other apps" when a PR Watch session runs Docker.
  Each session now gets its own Docker settings, a copy of yours in `<state_dir>/docker` without `credsStore: desktop`.
  Your `~/.docker` is not changed, and the containers start as before.
- **Fixed** Logins you saved in Docker Desktop still work in the sessions. They are read from the macOS keychain with
  `osxkeychain`. With no Docker installed, nothing changes.

## v1.177.3 · 2026-10-17

### A group in Settings is removed with a red Remove, not an ×
- **Changed** The × beside a group's Edit looked like it closed Edit, and removed the whole group. It is now a red **Remove**.

## v1.177.2 · 2026-10-17

### A PR's number, "#97 ↗", sits in its own column right after the title, on every PR row and card. A ticket's key link has the same blue ↗
- **Changed** A PR's link, "#97 ↗", now comes right after its title, in a column of its own on every row and card.
- **Changed** On one-line rows the order is the title, the number, the repo, the state and the time. The numbers line up
  down the page.
- **Changed** On My PRs' rows and opened cards, the number sits on the title's line. The line under the title keeps
  the repo and the rest: "ledger · 332 lines".
- **Changed** On a phone, a one-line row shows the title first, then the number, and no repo.
- **Changed** In My tickets, the key's ↗ is now blue and small, like a PR link's.

## v1.177.1 · 2026-10-17

### Settings: Reference repos move to "Repos & rules"; "Jira & references" becomes "Jira"
- **Changed** Reference repos are now in Settings › Repos & rules, under the repos you watch, with their
  "fetched … · main at …" lines and **Fetch now**.
- **Changed** Settings › Jira holds only the Jira site, the Jira team and the tickets folder. Its docs page moved to
  `docs/configuration/jira/`.

## v1.177.0 · 2026-10-17

### A PR's one-line row starts with its number, "#97 ↗", in a column of its own; the repo's name follows the title, whole
- **Changed** In a long band, a PR's one-line row starts with its link, "#97 ↗", in a column of its own. The numbers
  line up down the page in every band.
- **Changed** The repo's name follows the title in its own column, whole for most names. A name is cut with "…" only
  past 84 px.
- **Changed** A narrow band, on a phone or in a two-column window, now shows the number before the title. It still
  leaves the repo out.

### A conflict's row on a My PRs card has Solve: your session on the PR's ticket, or PR Watch's own, rebases and fixes it
- **Added** A conflict's row on a My PRs card has **Solve**. It hands the conflict to your session on the PR's
  ticket as a change. The change says: rebase on main, fix the conflicts, run the tests, push with a lease. It names
  the files and the conflict pass's notes.
- **Added** With no session of yours on the ticket, Solve turns the PR's Auto-fix on, and PR Watch's own session
  starts at once. Its push follows the PR's Auto-push.
- **Changed** The row then says who has it: "API-12 is on it". A second press hands nothing until main or the
  PR's head moves.

## v1.176.0 · 2026-10-17

### A failing check's row on a My PRs card has Re-run: it runs the check's failed jobs again on GitHub.
- **Added** On a card of yours, a failing check that is a GitHub Actions run has Re-run. It runs that run's
  failed jobs again with `gh run rerun <run> --failed`.
- **Added** The row then says "re-running · started 01:20" until the check reports. A second press meanwhile does
  nothing.
- **Added** A check of another CI has no Re-run.

### On My tickets, the key "API-3937 ↗" is the Jira link; a click anywhere else on a story's row shows or folds its subtasks.
- **Changed** On My tickets, the key, such as "API-7 ↗", is now a row's one link to Jira.
- **Changed** A click anywhere else on a story's row shows or folds its subtasks. Enter or Space does the same.
  You no longer need to hit the small caret.
- **Changed** A ticket's title is no longer a link. Its hover still shows the whole title.
  A row PR Watch's session holds still opens its card.

## v1.175.2 · 2026-10-17

### Fixed Review now presses going in line in the wrong order

- **Fixed** Pressing Review now on two cards within a moment could put the second card first in line. The page now
  numbers its presses and the server holds a press, up to 1 second, for the one sent before it. The test
  `test_review_now_on_several_cards_at_once` failed on this since v1.172.7.

## v1.175.1 · 2026-10-17

### Shut down with a review running answers again
- **Fixed** **Shut down** with **Stop it** now says which review it stopped. Before, it stopped the review but the
  dashboard dropped the request with no answer.
- **Fixed** The dashboard's server reused the name of its own helper for Review now's answer. A later Shut down then
  failed on that name.

### A test of a held push names the folder as git does
- **Fixed** Nothing changes for you, only a test. `test_a_checkout_on_another_branch_holds_it` failed on the Mac. It
  expected the checkout's path as the test made it, under `/var/folders`.
- **Changed** The message names the folder git reports, under `/private/var/folders`. The test now expects that real
  path.

### Four tests of pausing a review pass again
- **Fixed** Nothing changes for you, only tests. Four tests of `test_pausepass.Paused` failed: after a pause, the next
  PR never started.
- **Fixed** Their repo had no commit, so no pass got a folder of its own, and every pass shared PR Watch's copy. A
  paused pass keeps its folder, so the next PR waited for it. On a real repo each pass has its own folder.
- **Changed** The tests' repo now has a first commit, so they run as on a real repo. Their checks are unchanged.

### A test of the carets reads the review fold's own caret
- **Fixed** Nothing changes for you, only a test. `test_every_fold_has_the_one_caret_before_its_words` failed since
  the review fold on My PRs drew its caret before "The review", after the criteria. The test waited for a caret that
  fold hides.
- **Changed** The test now waits for the fold's own caret to turn down once the fold opens.

### A test of the menu bar panel's Escape reads the page's new line
- **Fixed** Nothing changes for you, only a test. `test_the_panel_opens_over_a_full_screen_app_without_leaving_its_space`
  failed since Escape began folding the card opened last. It looked for the page's old Escape line.
- **Changed** The test now checks the new line: Escape that folds a card keeps the panel open, and with nothing to
  fold the panel closes.

### My PRs' opened card keeps "Open terminal" after its sentence
- **Fixed** When a card's sentence got shorter, **Open terminal** could land in its middle, as in "this PR's session
  Open terminal is on it." It now always comes after the words.
- **Fixed** Nothing else changes for you: the line between two stages under a card now starts at the stage after it.
  The gallery's check took the old line for a cut text in each stage but Merge.
- **Fixed** Two tests of the card expected what an older version showed. One wanted five parts on a phone; the card
  has four now. One wanted the session's last message time under the sentence; it now heads the session's group.

### A test of Auto-fix's limit of three sessions passes again
- **Fixed** Nothing changes for you, only a test. `test_three_running_or_starting_are_the_limit_and_a_reason` failed
  since PR Watch closes a session Auto-fix started once its work is done. The test's three sessions had no ticket
  and no work, so the close crashed on them.
- **Changed** The test's sessions now name their ticket and are busy in Claude Code's list, as real ones are. The
  limit and its reason are checked as before.
- **Fixed** `test_the_skill_it_follows_ships_with_pr_watch_neutral_and_names_each_part_it_may_write` passes on
  `main` already, with no change.

### A My tickets test no longer depends on the tests run before it
- **Fixed** Nothing changes for you, only a test. `test_rows_under_their_sprint_your_pr_first_the_others_folded`
  failed when another test of its class ran first in the same process. That test left Jira's status names, which
  are kept a day, so the status read it counts never came.
- **Changed** Each test of the class now starts without the kept status names, as it already did for the tickets and
  the fields.

### Two failing tests fixed: the Tickets settings page and a reply's diff
- **Fixed** Settings › Tickets' page now explains **Testing statuses** (`tickets.testing_statuses`), with its key and
  default. `test_every_settings_field_is_on_its_sections_page_once_with_its_default_and_rule` failed without it.
- **Fixed** `test_the_command_takes_a_diff_as_a_file_or_from_stdin_and_the_other_side_reads_it_whole` failed when a
  Claude session ran the tests. The reply took that session as its sender. The test now runs it as a terminal does.

### A test of the conflict pass checks git's reads, not "no git"
- **Fixed** Nothing changes for you, only a test. `test_a_conflict_gets_one_pass_and_one_comment_…` failed since
  v1.173.2, which gave a conflict pass git's reads. It still said the pass has no git at all.
- **Changed** The test now checks the pass gets exactly git's reads and refuses their unsafe options. It still checks
  the pass has no `gh` and cannot push, commit, reset or check out.

### check.temp-folders fails on v1.172.7
- **Fixed** Nothing changes for you, only the tests. A page test left its sandbox folder behind.
- **Fixed** The dashboard had started `threadcarry.py run` in a session of its own. It outlived the test, and its
  clone wrote the sandbox folder again after the test deleted it. A sandbox now stops every process its dashboard
  and its jobs started before it deletes its folder.

### updates.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.172.7
- **Fixed** Nothing changes for you, only a test. The test wanted a group for every file in the repo, also the dev
  tools in `dev/` and the ticket board in `plugins/`. No release holds those two folders, so the test now leaves them
  out.

### tickets.test_api.Contract.test_pyright_finds_no_fault_in_its_modules fails on v1.172.4
- **Fixed** Nothing changes for you. `pyright` found four faults in My tickets' code, and now finds none.
- **Fixed** Ready's turn now skips a ticket with no PR of yours before it asks or marks anything. It did nothing for
  such a ticket before too, but the types did not say so.
- **Fixed** `work.stop()` always gives a record now, as its type says.

### test_writingstd fails on v1.172.4: 3 tests
- **Fixed** Nothing changes for you, only three tests of the `writing-std` skill.
- **Fixed** The setup's line for each skill moved from `bin/setup.py` to `bin/skillfiles.py`, so the test reads it
  there.
- **Fixed** A rule of the skill now wraps onto two lines, so the test reads the skill's text with the line breaks
  taken out.
- **Fixed** Two rules taken from `simple-message` got new words in later learned rules. Slack is "compact and
  plain" now, and a decision links its source, not only a Slack message. The test checks the new words.

### test_watcher.Tidy.test_the_watcher_sweeps_once_after_an_update fails on v1.172.4
- **Fixed** Nothing changes for you, only a test. The test counts the watcher's GitHub reads to see that the sweep
  runs once. It also counted the read of teammates' comments, which reads a PR at each check when its card has no
  updated time. The count now leaves that read out, as it does the cards' checks.

### test_ticketsession.TicketSession.test_the_hook_tells_only_the_tickets_session fails on v1.172.4
- **Fixed** Nothing changes for you. At a prompt, the hook asks Jira for a PR's story at the time of the rest of its
  look. It used the real clock there, so the test passed only on the day it was written.

### test_threadread.RecordsThePushItReads.test_a_push_of_work_read_before_it_moves_the_review_first_and_the_reading_is_of_the_text fails on v1.172.4
- **Fixed** Nothing changes for you, only a test. `localreview.record_at()` takes a `fetch` argument now, but the
  test's stand-in for it did not. The stand-in takes `fetch` too, so the test checks the reading again.

### test_pages fails on v1.168.1: 10 tests
- **Fixed** In the menu-bar panel's tour, the Switches stop's card no longer covers the switches. The panel grows
  just enough to hold the card under them, until the next stop.
- **Fixed** With no PR of yours opened, the tour's My PRs chapter now shows its example's Open, Checks and Review
  parts. Before, those stops lit nothing and the tour skipped them.
- **Changed** The tour's More actions stop now says "Waits for someone… keeps this PR, those on it or the story
  unmerged until cleared."
- **Changed** The docs now call the line under a PR row "the line under the row", never "the review line".
- **Fixed** The page tests that failed since v1.167.8 pass again. Most checked an older page: the card's ⋯ menu,
  the owner groups on My PRs, the Repos heading's switch, new settings and themes. `test_the_desktop_app_updates_…`
  used a name that no longer existed.

### test_components.Components.test_an_approving_note_your_session_left_as_is_is_settled_with_its_why_and_keeps_post fails on v1.172.3
- **Fixed** Nothing changes for you, only a test. Its card held only a settled comment, so nothing needed you and the
  card stayed folded. A folded card draws none of its parts, so the test found no comment. It now opens the card first.

### test_takeover.Takeover.test_pr_watchs_own_fixer_is_never_told_to_run_wait_or_unwait fails on v1.172.4
- **Fixed** Nothing changes for you, only a test. Since v1.168.2 a story's session is kept per repo, as
  `ABC-120 in api`. The test, written after that, still read it as `ABC-120`, and now reads it per repo.

### test_sessions fails on v1.172.4: 2 tests
- **Fixed** Nothing changes for you, only two tests. One pushed a PR never reviewed, whose push is no news. It now
  marks the PR reviewed first, as its sibling test does.
- **Fixed** The other expected a PR's settings without `pass_level`. Since v1.119.0 they name it, and Automatic
  review's reason follows the level that wins.

### test_sessionprotocol.Protocol.test_a_reply_names_the_session_that_ran_it_never_the_one_told fails on v1.172.4
- **Fixed** Nothing changes for you, only a test. It still passed the session's name as `name=`, which became
  `session=` on 2026-10-08. It now passes the session the way a reply gets it.

### test_server fails on v1.172.3: 3 tests
- **Fixed** Save fills in a feature's settings left out, empty or blank in `config.json` with their defaults. Before, a
  blank `auto_merge` broke Save, and Merge's or My tickets' left-out switches stayed missing.
- **Fixed** Two tests expected words from before. The reviewing card's "by session" line moved to its own part in
  v1.113.0. Merge's method and Tickets' number got their own field rules since.

### test_layers.Layers.test_the_code_keeps_the_layers fails on v1.172.3
- **Fixed** Nothing changes for you, only where code and tests live. The layer guard named nine imports that break
  the map in `ARCHITECTURE.md`.
- **Changed** The lists of git's reads and of the searches move into the guard, as `bin/guard/gitreads.py` and
  `bin/guard/searchreads.py`. The conflict pass and the other launches take them through the guard's api.
- **Changed** `bin/ticketread.py` reads Jira through My tickets' api, `read_claimed()`. Three tests that read the top
  move to `tests/`: `test_teammerge.py` and `test_ticketrules.py`.

### test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in fails on v1.172.3
- **Fixed** Nothing changes for you, only a test. It listed the host's addresses and settings from before three
  features added theirs.
- **Fixed** It now expects `GET /api/whatsnew`, `POST /api/page-error` and My tickets' three newer settings. Its
  sibling `test_the_hook_points_are_the_written_ones` now expects the `report.filed` point.

### test_changed fails on v1.172.3: 2 tests
- **Fixed** Nothing changes for you, only a test. Two `test_changed` tests failed since v1.170.2, which took
  `test_plugin` for the errors feature's only tests file.
- **Fixed** The errors move-out added `test_ctl` and `test_pagestart` there. The tests now read that folder for its
  files.

### test_architecture fails on v1.167.7: 2 tests
- **Fixed** Nothing changes for you, only the code's layout and a test's words.
  `test_the_big_files_only_shrink_and_a_new_file_stays_small` failed: five files had grown past their limits.
- **Changed** `bin/selfreview.py`'s tool lists move to `bin/selftools.py`, and `bin/localreview.py`'s diff reader to
  `bin/difflines.py`.
- **Changed** `bin/watch-prs.py`'s waiting list is three lines shorter. The guard's Jira tests move to
  `test_jirarules.py`, and Build it's tests to `test_buildit.py`.
- **Fixed** `test_no_word_of_a_part_taken_out_is_left` failed on a word of the second-screen page left in
  `tests/test_native.py`. That line now calls it the second-screen page.

## v1.175.0 · 2026-10-17

### A question on My tickets that names a draft shows the draft's text in a fold, with Copy
- **Added** A question on a ticket's card that names a draft, such as `jira-comment-ABC-1.md`, now shows a fold under
  it: "Draft · <file name>". Open, it shows the draft's text and **Copy**.
- **Changed** The question names the draft by its file name, not by its path. A draft that is gone says "Draft not
  found".
- **Added** `GET /api/tickets/draft` gives a draft's text, only from inside that ticket's folder.

### Your answer on My tickets reaches a live, idle ticket session: a send that times out is tried again, and never lost
- **Fixed** Your answer on a ticket's card now reaches its session even when the first send times out. PR Watch tries
  again after 20 s, then types it into the session's window.
- **Fixed** One answer arrives once. Before, a send that timed out could still land, so pressing **Send** again gave
  the session the same answer up to three times.
- **Fixed** PR Watch's prompt hook (`bin/threadhint.py`) now ends within 4 s. Before, a stalled read held the prompt
  for minutes.
- **Changed** An answer that did not go stays in the box, also after a reload. A session that is gone says to press
  **Resume**, and Errors records each failed send with its socket and wait.

### A private review can search the ticket in tickets_dir: its folders include tickets_dir, not only its record folder
- **Fixed** A private review's passes can now run `rg`, `grep` and `find` on the ticket in `tickets_dir`. Before,
  don't-ask mode refused them, because only the pass's record folder was one of its folders.
- **Changed** A private pass now gets `tickets_dir` with `--add-dir` when the folder exists, as the public review
  does. It still cannot write there.

### A running ticket session gets the guard's new rights after an update, without a restart
- **Fixed** A ticket's session that started before an update can now comment on and move its ticket, its story and
  the story's subtasks in Jira. Before, its guard kept the Jira keys of its launch, often none.
- **Changed** At each check, PR Watch writes the ticket's family keys into the session's grants file. The family
  comes from the subtasks its start kept and from My tickets' last Jira read.

### A running fix session gets the new pr-watch-ctl words after an update, without a restart
- **Fixed** A fix session that started before an update now runs the `pr-watch-ctl.sh` words the update adds, such as
  `change-done`. Before, its guard kept the words of its launch and refused the new ones.
- **Changed** At each check, PR Watch writes the words of the running release into the session's grants file
  (`<state_dir>/devgrants/<session>.json`). Its guard reads them at each call.

## v1.174.13 · 2026-10-17

### A reply that changes nothing posts itself after the push, and Merge waits for that teammate
- **Added** A new setting, **Post every reply**, in Settings › My PRs (`post_every_reply.on`, on by default). Your
  session's "not changed" reply to a teammate's comment now goes up by itself, as a fix's reply does. It goes up
  after the push of the fixes, or at once when no push is due.
- **Changed** Such a comment now holds **Merge** until its author reads your reply. They read it by replying,
  resolving the thread, or approving the PR after your reply. The card says "waits for lena to read your reply", and
  so does the Merge step.
- **Changed** An approving review's note still holds nothing, even with a reply posted.
- **Changed** With the setting off, a "not changed" reply waits for your **Post**, as before.
- **Changed** Each PR of yours is read once more after the update, to learn when each teammate last approved it.

## v1.174.12 · 2026-10-16

### A stack follows a push by PR Watch's own fix session
- **Fixed** PR Watch's own fix session may push a PR on Auto-push's word. Your PRs built on it now move
  with it at the next check. Before, they stayed on its old head, and nothing said so.
- **Changed** A PR built on another that cannot move says why on its card and in `actions.log`, for example
  "conflicts with #107's new head 1d428fc: A.java". With its Auto-fix on, PR Watch hands the conflict to the
  PR's session as a change to make, once per new head.
- **Changed** The comment on a PR that moved this way says "Rebased on #107's new head `1d428fc`."

## v1.174.11 · 2026-10-16

### PR Watch's sessions search with grep and find in Bash
- **Fixed** PR Watch's sessions can search the code again on Claude Code 2.1.301, which has no Grep or Glob
  tool. Each review, failing-check pass, conflict pass and Auto-fix session may run `grep`, `rg` and `find` in Bash.
  A full review may also search its review records there.
- **Changed** Options that run a command or write a file stay refused: `find -exec`, `-delete` and `-fprint`, and
  `grep --pre` or `--filter`.
- **Changed** A refused `grep` or `find` now shows in Errors as a warning that asks for the step, not as info.
- **Changed** Activity tells a search in Bash as it told the tools: "searched the code for …" or "looked for files
  named …".

## v1.174.10 · 2026-10-16

### A change the ticket's session hands a fix session gets PR Watch's push word
- **Added** A ticket's session can hand a PR's fix session a change through PR Watch:
  `pr-watch-ctl.sh change <repo> <pr> "<what>" [--why <link>]`. The fix session is told at once, with Auto-fix on
  or off.
- **Added** The change shows on the PR's My PRs card as an open item of that session, `h1 … handed`. It counts in
  Open and folds with the settled ones once done.
- **Added** The fix session says it is done with
  `pr-watch-ctl.sh change-done <repo> <pr> <h-id> "<what it did>" [--folder <path>]`. The review then reads its
  worktree, as for a teammate's comment fixed.
- **Fixed** A fix session that staged a change from the ticket's session waited for a push word that never came.
  Auto-push now holds while a handed change is not done, then gives the same word to push, also with no finding
  fixed.

## v1.174.9 · 2026-10-16

### Auto-fix starts its session however many repos you watch
- **Fixed** Auto-fix no longer fails with "tmux: command too long". With many watched repos, the list of commands
  its session may run grew past what tmux takes in one command. That list now goes in the session's settings file.
- **Changed** The same holds for every review session PR Watch starts.

### An approval with optional comments: your session does the small ones
- **Changed** When a teammate approves your PR and leaves an optional comment, your session now does it if it is
  small and inside the ticket. The comment says "nit", "optional", "could" or "consider".
- **Changed** The fix goes into the PR's one commit and is pushed. Ask again then asks the reviewer to approve
  again, and Merge waits for that approval.
- **Changed** An optional comment that is too big or outside the ticket gets a reply that says why and names the
  follow-up. The approval stands. Your session never skips one without a reply.

### A wait holds the PR it names and the PRs stacked on it; `--story` holds the whole story
- **Changed** `pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>"` now holds only that PR and your open PRs stacked on it.
  The story's other PRs go on: no "Waits for Lena", and Merge may merge them.
- **Added** `wait … --story` holds every PR of the story, as `wait` did before.
- **Added** The card's wait form asks what it holds: **This PR and the ones on it** (the default) or **The whole story**.
- **Changed** A mark set before this release still holds the whole story. A stack mark goes once the PR it names closes.

### PR Watch's sessions settle what rules can answer and ask only what blocks
- **Changed** A ticket's session and a fix session ask you less. They settle most choices by one shared list of
  rules, and say each choice with its reason in `plan.md`, the reply or the PR.
- **Changed** They ask only what no rule answers and what blocks: a wrong guess would change an API, data or money.
- **Changed** A decision record or a contract that differs from the ticket no longer stops the plan. The ticket
  wins, and the session flags the conflict in `plan.md` and the PR, then goes on.
- **Changed** An unclear criterion is read as the reference repos support, else in its narrower reading. The PR
  says which.
- **Changed** A ticket's session no longer asks about the repo Start picked by its order. It asks only when the
  ticket points to another repo, or when Start had no clue.
- **Changed** Work another ticket owns gets a `TODO(<its key>)`, and work blocked on one gets a safe placeholder.
  A teammate's comment outside the ticket gets "not in this PR", and a harmless style ask is followed.
- **Changed** Before a third round with the review, the fix session answers with the rule that settles it and its
  source. What the review still disputes after 3 rounds becomes your call, as before.

## v1.174.8 · 2026-10-16

### Merge sees an approval GitHub Enterprise leaves out of its latest reviews
- **Fixed** A PR approved at its head no longer waits for an approval it has. GitHub Enterprise can leave a PR's
  latest reviews empty while its reviews hold the approval. PR Watch now reads both, so Merge goes on and Ready no
  longer asks the reviewer again.

### A test class that only reads starts its dashboard once
- **Changed** Nothing changes for you, only the tests. A test class whose tests only read now shares one sandbox
  and one dashboard (`ReadOnly`, `tests/readonly.py`). `tests/run.sh` runs that class as one part.
- **Changed** After each test of such a class, the sandbox's files and the changes asked of the fakes must be as
  they were. A test that writes fails and names each change, such as `made: state/ui.json` or
  `mutations.log: POST repos/acme/api/issues/209/comments`.
- **Changed** `test_carets.Carets`, `test_components.Components`, `test_native.Page` and `test_server.Dashboard`
  are such classes now. Their four tests that write moved to classes with a sandbox per test.

## v1.174.7 · 2026-10-16

### Ready asks a reviewer, and a push asks again whoever it lost
- **Added** Ask for reviewers: when GitHub asked nobody on a PR Ready marked ready, PR Watch asks one recent reviewer.
  Reviewers of the repo's last 30 days take turns. A bot or you is never asked.
- **Added** Ask again after fixes: a push that loses someone's approval or change request asks them to review again.
  It asks once per push, after their comments are answered. A push that only rebased loses nothing.
- **Added** Both are on by default: `tickets.ask_reviewers` in Settings › Tickets, `ask_again.on` in Settings › My PRs.
- **Changed** PR Watch's fix session says "rebase only, same changes" in the push note of a push that only rebased.

### A Jira comment about a subtask goes on its story
- **Changed** A Jira comment that your answer asks a ticket's session for goes on the story when the ticket is a
  subtask. Its first words name the subtask, as in "ABC-12: …". Only developers read subtasks.
- **Changed** pr-implement's rule 6 writes it to `jira-comment-<story key>.md`, and `## Posted` in `plan.md` names
  the story. A ticket with no story keeps its own key.

### `pr-watch-ctl.sh switches` prints one PR's switches
- **Added** `pr-watch-ctl.sh switches <repo> <pr>` prints one line per switch of your PR: Auto-review, Auto-fix,
  Auto-push, Auto-merge and Auto-rebase.
- **Added** Each line gives the PR's own value. A switch held by its Enable switch says so, as in "Auto-push on, but
  Enable Auto-push is off".
- **Added** `--json` prints the same as one object for a script. A PR that is not yours or not open gets one line
  why, and exit 1.
- **Added** `pr-watch-ctl.sh status` has one line for My PRs: "My PRs: Auto-fix on · Auto-push on · Auto-merge on ·
  Auto-rebase on".

### A ticket's session takes back a question answered elsewhere
- **Added** A ticket's session can take back its question once it was answered elsewhere:
  `pr-watch-ctl.sh unask <KEY> "<why>"`. The question leaves the card, and the log says
  "<KEY> took back its question: <why>". With no open question, `unask` says so.
- **Fixed** A step the session reports no longer drops a question you have not answered. Before, any
  `step` cleared it, so a session could wipe its own question with `step <KEY> pr`.
- **Changed** The pr-implement and pr-fix skills name `unask` for a question answered elsewhere; a fix session PR
  Watch starts may run it.

### In the automatic flow each PR gets a fix session of its own, named by its ticket; the ticket's session only builds
- **Changed** With Build by itself on, each PR of a story PR Watch builds gets a fix session of its own, named like
  `ABC-121 · Fixing #199`. Its findings, teammates' comments and failing checks go there, never to the story's
  implementing session.
- **Changed** The implementing session only builds, and hears one line on each push. A fix session starts once
  its PR has work, with no 10-minute wait, and ends when the PR merges. With Build by itself off, nothing changes.
- **Changed** PR Watch's messengers are named by the session they tell, like `PR Watch · to ABC-120`.
- **Changed** `pr-fix` and `pr-implement` send a long wait to a background agent, so a message lands at once.

## v1.174.6 · 2026-10-16

### PR Watch's session on a ticket picks its own base and never asks you
- **Changed** PR Watch's session on a ticket picks its base itself and never asks you. It stacks on an open PR's
  branch whose code the change or a test needs. Otherwise it starts from `main`.
- **Changed** The plan's `Base:` line says the base and why. Its draft opens with `--base` on that branch, and it
  still pushes only its own branch.
- **Changed** A decision handed to the session, in `notes.md` or a message, is checked against the code first. A wrong
  reason is said in `notes.md` and the PR, and the facts win.
- **Fixed** A draft that moves to another base now changes its base first, then pushes, so the repo's CI runs.

### Build by itself builds every ready plan: no points cap
- **Changed** With **Build** on in My tickets, every ready plan is built by itself, inside the working hours, whatever
  its points. A ticket with no points no longer waits for your **Build it**. A ticket you claimed still waits.
- **Changed** Settings › Tickets no longer has "Build by itself up to (points)". A `config.json` that still has
  `tickets.build_max_points` loads as before, and the key goes at the next save.

### New PRs of yours start with Fix and Push on, so the flow does not stall after the draft PR
- **Added** A new PR of yours now gets its own Auto-fix on the moment PR Watch first sees it. Its findings,
  comments and failing checks reach its session with nobody pressing anything.
- **Added** **New PRs start with Fix on** in Settings › My PRs (`auto_fix.new_prs`), on by default. Off, a new PR's
  Auto-fix waits for you, as before.
- **Changed** **Enable Auto-fix** (`auto_fix.on`) is now on by default. A PR you turn off on its card stays off.
- **Changed** The PRs open when you update keep what they had: the update turns nothing on by itself.

### PR Watch's messages to its own sessions are never held for approval in their window
- **Changed** PR Watch's Build it, your answer and its findings now reach a session PR Watch started without a click in
  its window. Before, Claude Code could hold such a message for your approval, so the ticket's flow waited on you.
- **Changed** Claude Code holds a message only when the two sessions run in different permission modes. So PR Watch's
  messenger now runs in the mode it started the session in: `auto` for a ticket's session, `dontAsk` for its own fixer.
  PR Watch keeps that mode in `<state_dir>/sessionmodes/` and removes it when the session ends.
- **Changed** A message to a session you opened works as before, so Claude Code may still hold it for your approval.

### PR Watch's session on a ticket writes each criterion's test first and sees it fail before the change
- **Changed** A ticket's session now builds test first. For each criterion it writes the test, runs it alone and
  sees it fail. Then it makes the smallest change and sees that test pass.
- **Changed** `test written` on a ticket's card now means the test ran alone and failed before the change.
- **Added** A test that cannot fail first, such as a race, says why in `plan.md` and in the PR.
- **Changed** The pr-implement skill names the lines the card reads. A long test run goes in the background as one
  plain command, and many runs of a race go in one command.

### Merge needs a person's approval of the PR's current commit
- **Changed** Merge now merges only code a person approved. A teammate's approval counts at the PR's current
  commit, or at an earlier one when every push since only rebased it.
- **Changed** After a push of new code, the card says "waits for an approval of the new commit", also when GitHub
  still says approved.
- **Changed** An approval PR Watch gave by itself on a teammate's side no longer lets Merge merge.

### A drop under a minute shows nothing
- **Changed** A network drop shorter than a minute no longer shows "Can't reach GitHub". Opening the lid or switching
  to a hotspot often drops the VPN for 30 to 45 s, and PR Watch goes on by itself.
- **Changed** The header's "Paused · can't reach GitHub since 12:36" now shows once the drop has lasted a minute.
  So do the amber banner, the cover, the menu-bar panel's line and the menu-bar icon.
- **Changed** The pause's info record in Errors is also written only once the drop has lasted a minute. A shorter
  drop leaves only its two lines in `actions.log`.
- **Changed** Checks, reviews, rebases and the update check still wait from the first failure, as before. The page
  keeps its last cards meanwhile.

### PR Watch's Opus sessions that run alone keep going when a turn ends with work still owed
- **Changed** A review or ticket session on Opus now stops less often to report while work is still open. You find
  fewer sessions sitting idle halfway through.
- **Added** Its first prompt ends with Anthropic's standing paragraph on how turns end, word for word. This covers a
  full review, a recheck, your private review and its recheck, and PR Watch's session on a ticket.
- **Added** If such a session sits idle for 2 minutes with steps still open, PR Watch types one message into its
  window. The message names what is open and asks it to go on, or to say what blocks it.
- **Changed** PR Watch sends at most two such messages a task. It sends none while the session waits for your
  answer, for a prompt, or for a task running in the background. Sessions on Sonnet are unchanged.

### With Build by itself on, a ready plan has no Build it, and a long wait turns amber
- **Changed** With Build by itself on, a ready plan it takes has no Build it on My tickets. Its row says
  "Builds by itself · waiting since 20:31".
- **Added** After 10 minutes of waiting inside the working hours, the row turns amber: "Builds by itself · waiting
  12 min, longer than usual". One Errors record names the ticket and why it waits.
- **Added** That record goes once the build starts. Outside the working hours the row never turns amber.
- **Changed** With Build by itself off, or for a ticket over its points, Build it shows as before.

### My tickets reads Jira at every check, so a new ticket shows within a minute
- **Fixed** A new ticket assigned to you now shows on My tickets within a minute. Before, Jira was read at most every
  5 minutes, so a ticket could take about 6 minutes to show.
- **Changed** Each check reads Jira in a process of its own, so the check never waits for Jira. One read runs at a
  time: a check that finds a read still running leaves it alone. After 2 minutes, a later check takes it over.
- **Changed** Two checks within 30 seconds read Jira once. Opening the tab reads Jira when the last read is older
  than one check.

### A story's next subtask starts once the PR before it is open
- **Changed** The next subtask of yours now starts as soon as the one before has its draft PR open. Before, it
  waited for that PR to merge or close, so each subtask waited for its own review.
- **Changed** Each subtask starts in a worktree of its own, `<repo>-<KEY>`. It bases its branch on the open PR's
  branch when it needs that code, else on main.
- **Added** A Jira "depends on" or "is blocked by" link between the two settles the base. Without one, PR Watch's
  session checks whether its change needs code only that PR has, and never asks you.
- **Changed** While the session before still builds, the next one waits, as before. Still one session per story
  runs at a time. Once the base PR merges, Auto-rebase moves the stacked PR onto main, as for any PR built on
  another.

### PR Watch's sessions may write in their own Claude Code memory folder
- **Fixed** PR Watch's own sessions may now keep their memory where Claude Code tells them to. Before, the guard
  refused writes to `~/.claude/projects/<project>/memory`, so a ticket's session kept its lessons in `notes.md`.
- **Changed** The guard lets a session write in the memory folder of the folder it starts in. Another project's
  memory folder and the rest of `~/.claude`, such as `settings.json`, stay refused.

### A private review's report reaches its ticket's session by itself
- **Added** When a private review files `pr-watch-ctl.sh report`, PR Watch sends it to the PR's ticket's session.
  The line reads "API-12 review of #107 reported: <what it said> (record <id>)".
- **Added** A session named `pr-watch-dev` gets the same line when one runs. It also says to answer the ticket's
  session, because a review ends with its pass.
- **Changed** Nobody relays a review's report by hand any more. A report from any other session stays a record in
  Errors, as before. So does a review's report on a PR whose ticket has no session.

### A private review of a ticket's PR reads your rules for that ticket first
- **Fixed** A private review of a PR that PR Watch's session made for a ticket now reads your rules for that ticket
  first. Its start names the session's `instructions.md`, and a finding never asks for what those rules rule out.
- **Fixed** Before, the review read neither the file nor the skills it names. So it could flag a PR title that
  follows your ticket rule, and one round went to settling it.

### A clean private review asks your session for nothing
- **Fixed** A private review that leaves nothing open now tells your session one plain line, with no ack asked and no
  answer clock.
- **Fixed** A second private review at the same head with nothing new, fixed or open tells your session nothing.
  `actions.log` still says it ran.
- **Fixed** `pr-watch-ctl.sh ack` with nothing open now exits 0 and says no ack is needed.

### My tickets lists every subtask of a ticket of yours, whoever has it; PR Watch builds only those assigned to you, one at a time
- **Changed** My tickets now shows every subtask under each ticket of yours, with its assignee and its status. A
  subtask nobody has says `Nobody`.
- **Changed** PR Watch builds only the subtasks assigned to you, one at a time, blockers first. Each one gets its own
  session and its own PR.
- **Changed** PR Watch starts nothing on a teammate's or nobody's subtask, and writes nothing to it in Jira. To have
  one built, assign it to yourself in Jira. Once it is in an active sprint, a check in your working hours takes it
  after the subtask before it.
- **Changed** A story whose subtasks are all someone else's, or done, starts nothing. Its row says
  `No subtask of yours`. A ticket with no subtasks still starts as itself.
- **Changed** A story someone else has is theirs. PR Watch starts and moves nothing of it, and your subtasks of it say
  `Story is <name>'s`. A subtask whose session already runs goes on to its draft PR.
- **Added** A ticket of yours in testing stays yours, whoever tests it. It stays on My tickets, and its session is not
  stopped as reassigned.
- **Added** Settings › Tickets has `Testing statuses`. A status with `test` or `QA` in its name counts as testing.
  Name other statuses there, split by commas.
- **Fixed** A story with no subtask of yours no longer starts as one session for all its subtasks. On a story with
  seven unassigned subtasks, PR Watch opened one PR for all of them.
- **Changed** Once a subtask's PR merged, its session stays open while another subtask of yours waits to come next.
  That one takes it over. With nothing of yours to come next, the session ends.

### A ticket's session ends once its PR merged
- **Fixed** PR Watch's session on a ticket now ends once its PR merged. Before, it ran on, and its row
  said "Implementing" for days.
- **Changed** It ends after the stay-open time of a review pass, `auto_review.stay_open_minutes` (30 by default).
  Activity says "ABC-11: PR #201 merged: PR Watch's session on it ended".

### Before the push, a subtask that was never yours is not "reassigned"
- **Fixed** A story's session may now open the PR of a subtask its owner keeps, as your rule for infra work says.
  `pr-watch-ctl.sh step <KEY> pr` said "Stop: reassigned" for any subtask not assigned to you, even one never yours.
- **Fixed** A story's start keeps its subtasks that were not yours then (`theirs` in `starts.json`). Before their
  push, PR Watch asks whether the story is still yours. Done or out of the sprint still stop them.
- **Fixed** A subtask yours at the start and reassigned since still stops. A stop kept by the old check goes with
  the next `step <KEY> pr` that passes.
- **Changed** A session started before this fix learns its subtasks' owners at its next Resume.

### A conflict pass may run its trial merge
- **Fixed** A conflict pass no longer stops on "a step was refused" in Errors when it checks which files clash.
  Its `git merge-tree --write-tree` was missing from its list of git reads.
- **Fixed** `git merge-tree` is now on that list for every pass with git's reads. It writes only git objects, never
  a branch or a file. The options that run a command or write a file stay refused.

### A ticket's session posts its Jira comments and moves its own tickets
- **Changed** PR Watch's session on a ticket may now comment on and move its ticket, the ticket's story and the
  story's subtasks. Before, the guard refused every Jira write, so you posted its questions by hand.
- **Changed** It uses the jira-ticket skill's `jira-comment.py` and `jira-transition.py`, and only when your answer
  asks for it. A comment or a move on any other key is refused.
- **Changed** `jira-create.py`, `jira-description.py put`, `jira-sync.sh`, `acli` changes and `curl` or `wget` writes
  stay refused. Auto-fix and the reviews still never write to Jira.

### A background pass reads the ticket whole when a hook of yours has rtk shorten command output
- **Fixed** A private review now reads the whole ticket when rtk's hook is on. Before, rtk cut the ticket's
  description lines to `...`, so the review could not read the criteria.
- **Changed** The review now reads the ticket with `rtk bypass ~/.claude/skills/jira-ticket/jira-fetch.sh <KEY>`.
  Each Bash rule of a pass also allows its `rtk bypass` form, and each refused rule refuses it too.

### PR Watch's guard knows a path set earlier in the same command
- **Fixed** A session may now write to a path such as `"${TMPDIR:-/tmp}/b.log"`, or to a name set to it earlier.
  The guard reads `${NAME:-default}` and `${NAME-default}` as Bash does, when it knows `NAME`.
- **Changed** `LOG=/tmp/b.log; mvn verify > "$LOG"` already passed, and now has a test. `LOG=/tmp/b.log echo y` sets
  the name for that one command only, so the guard still cannot tell where `$LOG` is after it.

### A story's row shows its subtasks' questions and steps, and the card answers Claude Code's question dialog
- **Fixed** A story's row on My tickets now shows the step of the subtask its session works on, such as
  "ABC-12 · Plan". Before, it showed the story's own old step, such as "Building · opening the draft PR", for hours.
- **Fixed** A question the session asks under a subtask's key now shows on the story's card, under that key, with an
  answer box. Your answer goes to the story's session. With a question open, the row says "Waits for you · 2" in amber.
- **Fixed** A question stays when the session starts again and takes its next step. Before, that step dropped it
  unanswered.
- **Added** When PR Watch's session opens Claude Code's own question dialog in its window, the ticket's card shows
  the question with a button per choice. A click picks that choice in the window, and the row says "Waits for you".
- **Changed** The `pr-implement` skill says that `ask` takes one question of at most 500 characters.

## v1.174.5 · 2026-10-16

### A hook of yours that rewrites Bash commands no longer stops a background pass from using git

- **Fixed** A background pass runs `git` and the ticket read again when your settings hold a Bash hook that rewrites commands, such as rtk's `rtk hook claude`. The hook turned `git log` into `rtk git log`, and Claude Code refused it.
- **Changed** At each start, PR Watch asks each Bash hook in your settings what it puts in front of a command. It adds every Bash rule of the pass's lists once more with that prefix, so `Bash(git *)` and `Bash(rtk git *)` both hold.
- **Changed** A refused step stays refused behind the prefix: the denied list gets the same twins, so `rtk gh pr view 7 --web` is refused as `gh pr view 7 --web` is.

## v1.174.4 · 2026-10-15

### Two tests that read the action log too early now wait for its line

- **Fixed** Nothing changes for you, only tests. Two `test_sessions.PrivateReview` tests failed about 1 run in 3 on a busy Mac. They read `actions.log` before the private review wrote its line there.
- **Fixed** The tests now wait for the line, up to a few seconds. The review's code stays as it was.

## v1.174.3 · 2026-10-15

### Fixed a reply on an Enterprise PR failing with 404 in a background pass

- **Fixed** A review pass on an Enterprise repo now replies to comments and reads the PR's branch on the PR's own host.
  Before, its `gh api repos/…` commands went to github.com and failed with 404.
- **Changed** A session PR Watch starts for a repo with a `host` now has `GH_HOST` set to it. A github.com repo gets
  none. This holds for passes, reopened sessions and the sessions that answer your thread.

## v1.174.2 · 2026-10-15

### One PR waiting has no Next, and the round's end says All seen while one waits

- **Fixed** With one PR waiting, its card no longer shows "1 of 1" or Next ›. Before, Next on it ended the round at
  once and said "Nothing left" while that PR still waited.
- **Changed** The round's end says "All seen" while a skipped PR waits. It says "Nothing left" only when Ready for
  your approval and Your turn are both empty. A round of two or more PRs works as before.

## v1.174.1 · 2026-10-15

### Your own skills load at a session's start and win over PR Watch's
- **Changed** The skills you add under Settings › Tickets › Your instructions are now in the ticket session's
  context from its first message. So are the code and test skills they point to. Before, the session had to
  remember to call them, and often did not.
- **Changed** Your instructions now win over `pr-implement`, a skill too. That covers the branch's name, the
  commits, the PR's title and description, the scope and the order of the work. Only PR Watch's limits stay above
  them: your folder, its own branch, no merge, and Jira written by PR Watch only.
- **Changed** Say a skill asks you to wait for your word, and a switch of PR Watch's is on for that step. The
  switches are Build by itself, Merge and a Jira move set to by itself. The switch wins then. With the switch
  off, the session asks on the ticket's row.

## v1.174.0 · 2026-10-15

### Settings › Model per review: Planning a ticket and Building a ticket

- **Changed** In Settings › Reviews › Model per review, the row "Implementing a ticket" is now two rows, "Planning a ticket" and "Building a ticket". Each has its own model and effort. A new install has both on Default. A config saved with `implementing` reads as both rows holding that choice. Save writes the two rows out.
- **Added** The session PR Watch starts on a ticket now plans on the planning row's model. Say Build it by hand or by itself, and the building row may name another model or effort. Then the session's window starts again in the same conversation (`claude --resume`) on that model, with Build it as its first message. The plan, your answers and what it read stay. Rows that match send only the word, as before.
- **Fixed** A Resume after Build it now starts on the building row's model, not the planning row's.

## v1.173.3 · 2026-10-15

### Fixed Claude Code's own line in PRs and commits of PR Watch's sessions
- **Fixed** PRs and commits made by sessions that PR Watch starts no longer end with "🤖 Generated with Claude Code"
  or a `Co-Authored-By: Claude` trailer.
- **Changed** Each of those sessions now starts with Claude Code's `attribution` setting off, so no skill has to
  remember it. `pr-implement` and `pr-fix` also say it at their commit and PR steps.

## v1.173.2 · 2026-10-15

### Fixed the conflict pass being refused a git read

- **Fixed** A conflict pass can now read what main changed with git, and a `git diff` in its own folder is no
  longer refused. Before, it landed in Errors as a warning: "a step was refused". The pass now has git's reads
  (`diff`, `log`, `show`, `blame` and the like) and the same refused options as the other passes. Its prompt says
  git runs in its folder, no `git -C`.

## v1.173.1 · 2026-10-15

### Two automatic updates no longer run at once

- **Fixed** Nothing changes for you but a false error in Errors. While one update installed, the watcher started a second `update.py auto`. It met half-copied files and Errors said "Automatic update failed: list index out of range".
- **Fixed** The watcher's update step now leaves the update to the one that installs, whoever started it. A step that meets the app swapped under it ends quietly, like a watcher check.
- **Fixed** A step whose update breaks for another reason now reports the update's own last error line, or its exit code when it printed nothing.

## v1.173.0 · 2026-10-15

### A ticket moves to In Progress when PR Watch's session starts on it
- **Changed** Your ticket now moves from To Do to In Progress once PR Watch's session on it starts, not at
  **Build it**. Your team sees it taken while the session plans.
- **Changed** The move comes at the next check, after your **Start** or after **Plan**. It moves a ticket only from
  To Do, and only once. **Build it**, **Stop** and **Resume** move nothing.
- **Changed** A session that already runs when you update moves its ticket at the first check after the update.
- **Changed** When Jira does not answer, the Errors panel says so and the next check tries again.
- **Added** A switch in Settings › Tickets, **In Progress when it starts**, on by default. Off, PR Watch never moves a
  ticket. Its key is `tickets.in_progress_at_start`.

## v1.172.13 · 2026-10-15

### A ticket session does what your answer on My tickets asks, a GitHub or Jira comment included

- **Changed** Your answer now steers PR Watch's session on a ticket. A PR comment your answer asks for, it posts:
  exactly that, nothing more. It notes each one in its plan.
- **Changed** A Jira comment your answer asks for waits in a file in the ticket's folder, for you to post. PR Watch
  still writes nothing to Jira but the move to In Progress.

## v1.172.12 · 2026-10-15

### Move-out: the review queue and the starts

- **Changed** Nothing changes for you. The review queue, the start step and the sessions' turn moved into the
  reviews plugin. So did one session's start in tmux, a pass's folder and a pass's end.
- **Changed** What they need of the rest of PR Watch comes in through the same adapter as before. Its new parts are
  in `bin/queuetop.py`.
- **Changed** `bin/background.py` keeps the old names for the code that calls them. It went from 2062 lines to 906.

## v1.172.11 · 2026-10-15

### A story's session may push the branch of a subtask of that story

- **Fixed** PR Watch's session on a story built as itself may now push a branch named for one of the story's
  subtasks. PR Watch reads them from Jira when the session starts. A branch of any other ticket is still refused.
- **Changed** Every session on a ticket now starts with a file of what PR Watch gives it later. So PR Watch can widen
  its limits while it runs. A session started before this release keeps its old limits: press Stop, then Resume.

## v1.172.10 · 2026-10-15

### Move-out: the sessions' files

- **Changed** Nothing changes for you. The code behind the review sessions moved into the reviews plugin. That is
  the running jobs, a first prompt, what a running review reads and a start between two checks. A finished window's
  end and the rogue sessions moved too.
- **Changed** What these files need of the rest of PR Watch now comes in through one adapter, `bin/reviewstop.py`.
  Their old names stay at the top for the code that calls them.
- **Changed** `bin/jobwait.py retry` keeps its path, because an older install starts it by that path.

## v1.172.9 · 2026-10-15

### Move-out: Save and Claude Code's defaults

- **Changed** Nothing changes for you. Save now lives in the settings plugin, `bin/settings/save.py`. It writes
  `config.json`, puts each change in `settings.log`, then tells the other plugins.
- **Changed** Two new hook points carry that news: `save.compare` and `save.done`. The reviews plugin hooks both. It
  compares each kind of review by its model and effort, and it drops what a switch turned off stops.
- **Changed** Claude Code's own model and effort, which Settings shows as "Default (…)", moved into the reviews plugin
  as `claudedefaults.py`.

## v1.172.8 · 2026-10-15

### Move-out: tmux and Claude Code in core

- **Changed** Nothing changes for you. PR Watch's tmux calls, and where it finds tmux and Claude Code, now live in
  `bin/core/`: `tmux.py` and `tools.py`. Tests use a stand-in tmux, `fakes.Tmux`.
- **Changed** The messenger, the typing into a session's window and a session's environment moved into `bin/core/`
  too. The session list and the model they need now come in from outside, and `reviews.send` sends a message.

## v1.172.7 · 2026-10-15

### Fixed three failing tests of the finished review lock

- **Fixed** Nothing changes for you, only tests. They failed since the lock's new first line in `v1.154.2`.
- **Fixed** `test_final_is_an_argument_and_final_1_still_works` cut the finish time out of the lock, then asked if it
  was still a lock. It now puts a fixed time in its place.
- **Fixed** `test_the_finished_body_is_one_line_with_the_rest_folded` read the fold where the stepper is. It now splits
  the lock at its blank lines.
- **Fixed** `test_the_unit_tests_leave_nothing_in_the_temp_folder` failed only because of the first test. It passes
  again.

## v1.172.6 · 2026-10-15

### Fixed the type check of the reviews feature

- **Fixed** Nothing changes for you, only a test. `reviews.tests.test_api.Contract.test_pyright_finds_no_fault_in_its_modules`
  failed since v1.168.0.
- **Fixed** In `bin/reviews/passmark.py`, `carried()` looked up a mark made by hand in a table that has no entry for it.
  It now returns nothing for that mark first, as its text says.

## v1.172.5 · 2026-10-15

### Fixed a failing test of My tickets on a phone

- **Fixed** Nothing changes for you, only a test.
  `test_a_phone_keeps_key_title_and_what_happens_now` failed since v1.156.0.
  That release put each ticket's title in a box with its subtasks' fold, and the test still looked for the title alone.
  It now checks the box, and that the title in it shows.

## v1.172.4 · 2026-10-14

### Move-out: the reference repos

- **Changed** Nothing changes for you. The reference repos' fetch, what a review reads of them and Settings' Fetch
  now moved into a plugin of their own, `bin/refs/`.
- **Changed** `bin/refs.py` stays the command that review sessions and the skills run, with the same words. It now
  runs the plugin's command.

## v1.172.3 · 2026-10-14

### Open on your phone moves into a plugin
- **Changed** Nothing changes for you, only where the code lives. Open on your phone is now a plugin, `bin/phone/`:
  the network, the second listener, the QR code and the cleanup of the old rule.
- **Changed** Settings' switch and its answer, `GET` and `POST /api/phone`, now come from the plugin. The dashboard
  gives it a `Top` of its own parts.
- **Changed** `bin/phone.py`, `bin/qr.py` and `bin/phone_legacy.py` are gone. The uninstall now runs
  `bin/phonectl.py off` to turn phone access off.

## v1.172.2 · 2026-10-14

### The conflict pass moves into the rebase plugin
- **Changed** Nothing changes for you, only where the code lives. The conflict pass is now part of the rebase
  plugin, in `bin/rebase/conflictpass.py`. `bin/conflictpass.py` is gone.
- **Changed** The pass gets the host and the short passes' `Top` from `bin/shortpass.py`, which registers it.
- **Changed** The rebase plugin now gives `conflict_pass(host, top)`. The five names only the pass used left its api.

## v1.172.1 · 2026-10-14

### The short passes' frame moves into a plugin
- **Changed** Nothing changes for you, only where the code lives. The short passes' frame is now a plugin,
  `bin/shortpasses/`: the kinds' table, their commands, the decision as an event and the looks.
- **Changed** Each kind registers in the table and runs its own commands. The conflict pass and the failing-check
  pass stay at the top for now, and `bin/shortpass.py` registers them.
- **Changed** `bin/shortcommands.py`, `bin/shortevent.py` and `bin/shortlooks.py` are gone. What the plugin takes of
  the top reaches it through its `Top`, `bin/shorttop.py`.

## v1.172.0 · 2026-10-14

### When you name another repo, PR Watch's session on a ticket moves there
- **Fixed** A ticket's session that asked which repo can now move. Name a repo PR Watch watches in your answer, and
  the session moves there.
- **Changed** PR Watch ends the old session and starts a new one in that repo, at origin's main. The new session
  reads the old one's notes first. Its plan and question go, as they were for the old repo.
- **Changed** The card's repo then says "you named web", for a repo named `web`. The old worktree goes when it has
  no work of its own.
- **Added** `pr-watch-ctl.sh repo <KEY> <repo>`, the command the session runs once you named the repo. A repo PR
  Watch does not watch, the same repo, or a ticket with an open draft PR is refused, with why.
- **Changed** The `pr-implement` skill: when you name a repo, the session writes its notes, runs `repo` and stops.

## v1.171.2 · 2026-10-14

### Main's own CI moves into the main-red feature

- **Changed** Nothing changes for you, only where the code lives. `bin/mainci.py` is now `bin/mainred/mainci.py`,
  typed, with its own fast tests.
- **Changed** The cards' read gets main's CI through the feature's `main_ci`. The name of the `Stale main` check now
  comes from core, for every reader.

## v1.171.1 · 2026-10-14

### Your answer on a ticket's card leaves the box at once

- **Fixed** Your answer on a ticket's card leaves the box the moment you press ⌘Return or **Send**. In its place the
  card says *"Your answer: … · sending…"* until its session has it, even if you fold the card meanwhile.
- **Changed** Then the card shows your answer alone. While Claude Code holds it, the card adds *"approve it in its
  session"*.
- **Fixed** If your answer did not go, the box comes back with your words in it and the reason under it, in red.
- **Changed** The answer box grows with what you write or paste, up to about 12 lines, and then scrolls. Return adds
  a line.
- **Changed** An answer can now have up to 20000 characters, not 2000, so a pasted Slack or Jira thread fits as it is.
  An answer over 2000 characters reaches its session as a file in the ticket's folder.

## v1.171.0 · 2026-10-14

### Six more adapters move into core
- **Changed** Nothing changes for you, only where the code lives. Six modules move from `bin/` into `bin/core/`:
  `ghreads.py`, `sidebyside.py`, `checkstate.py`, `reviewdecision.py`, `sessionfile.py` and `caller.py`.
- **Changed** Core now imports only core. `ghreads.py` gets the state folder from the app, and `caller.py` gets
  Claude Code's session list.
- **Changed** `bin/filelock.py` is gone. Its callers import `locked` from `core.files`.
- **Added** A test checks that the six have types and that pyright finds no fault in them. A check's state in one
  word has its own test now.

## v1.170.7 · 2026-10-13

### PR Watch's guard refuses launchctl load and bootstrap

- **Fixed** A PR Watch session can no longer run `launchctl load` or `launchctl bootstrap`. Both start the program a
  plist names, and the guard never reads it. So a session could write a plist that runs `gh pr merge 12` and load it.
  The guard now refuses both, in the same words as `launchctl debug`. `launchctl list` and `print` still run.

## v1.170.6 · 2026-10-13

### PR Watch's guard sees the files launchd writes for launchctl

- **Fixed** PR Watch's own sessions can no longer write outside their folders through the files `launchctl` names.
  `launchctl submit -l x -o ~/.zshrc -- echo hi` had launchd write `~/.zshrc`, and the guard let it pass.
- **Fixed** The guard now reads `submit`'s `-o` and `-e` as writes, from `/`, because launchd opens them there.
- **Fixed** It reads `launchctl debug`'s `--stdout` and `--stderr` as writes too. It cannot know their folder, so it
  refuses a path that does not start with `/`. It still refuses `debug` itself.
- **Fixed** A redirect after `launchctl submit`, such as `> notes.txt`, is read from your session's folder. The shell
  opens that file, not launchd, so the guard no longer reads it from `/`.

## v1.170.5 · 2026-10-13

### What's new moved into the updates feature
- **Changed** Nothing changes for you. What's new's release notes and the release it last showed now live in the
  updates feature, in `bin/updates/whatsnew.py`.
- **Changed** `GET /api/whatsnew` is now the updates feature's own address on the host. `dashboard/whatsnew.py` is
  gone, and `dashboard/server.py` lost its branch.
- **Changed** The release last shown, kept in `ui.json`, reaches the feature through its `Top`, as `whats_new_seen`.
  Its tests run on the test kit in seconds.

## v1.170.4 · 2026-10-13

### A PR GitHub blocks says why on its card, also when its checks look green
- **Fixed** When GitHub blocks the merge but nothing on your card holds it, Merge's line now says why, in amber.
  Before, the card showed all checks green and nothing waiting, so you could not tell what held the merge.
- **Changed** The line names the checks that another open PR into the same base ran and yours never ran: "GitHub
  blocks the merge: test, Code Quality never ran on this PR". With nothing to compare, it says "GitHub blocks the
  merge: a rule of the repo PR Watch cannot read".
- **Changed** Merge no longer tries a PR that GitHub blocks, and the card's Merge step says "blocked", yours to act on.
- **Changed** While GitHub blocks it, the Checks line counts only what ran and names what never ran: "✓ 3 passed ·
  test, Code Quality never ran". A PR GitHub does not block shows as before.

## v1.170.3 · 2026-10-13

### An approving review's note that your session left unchanged no longer holds Merge
- **Fixed** **Merge** no longer waits on a note in an approving review that your session said "not changed" of.
  GitHub cannot resolve such a note, and no reply goes under it, so it stayed open for good.
- **Changed** On the card, that note now shows "not changed" with your session's why. It is muted, not counted, and
  has no owner.
- **Changed** A reply your session drafted for it still waits with **Post**. A note in a review that asks for changes,
  or only comments, stays open as before.

## v1.170.2 · 2026-10-13

### The error commands and a page's start error move into the errors plugin
- **Changed** Nothing changes for you, only where the code lives. `pr-watch-ctl.sh errors`, `errors-ack` and
  `report` now run in the errors plugin, `bin/errors/ctl.py`. `bin/errorsctl.py` is only their command line.
- **Changed** A page that could not start still leaves one record in Errors. Its address, `POST /api/page-error`, is
  now the errors plugin's own, in `bin/errors/pagestart.py`.

## v1.170.1 · 2026-10-13

### Ready by itself waits for a PR into main whose checks passed
- **Fixed** My tickets' Ready no longer marks a draft PR ready while it is stacked on another PR or its CI never ran.
  It now waits until the PR is into main, and its checks ran and passed.
- **Changed** While Ready is on, a draft PR's row on My tickets says what it waits for, such as "waits for CI to run"
  or "waits until its base is main".
- **Changed** `Tests not run here:` in the plan no longer holds Ready once CI passed. The session lists the tests CI
  does not run in the plan's `Not run by CI:` line and in the PR's description, and those still hold Ready.

## v1.170.0 · 2026-10-13

### PR Watch's session on a ticket runs in Claude Code's auto mode
- **Changed** PR Watch's session on a ticket no longer stops to ask at each step. It runs in Claude Code's auto mode,
  with `pr-implement`, `pr-fix`, `check-reference`, `writing-std` and PR Watch's own command allowed.
- **Changed** PR Watch's guard stays on top: no merge, a push only to its own branch, and no Jira write. Auto-fix and
  the reviews keep their fixed lists.
- **Added** When a step still needs your yes, the ticket's row says "Approve in its session" in amber. Press Open
  terminal on its card to answer it.

## v1.169.3 · 2026-10-13

### A map of where each file goes
- **Changed** Nothing changes for you, only the notes for those who build PR Watch. `ARCHITECTURE.md` has a new
  table, "Where each file goes". It names each loose Python file in `bin/` and `dashboard/`, the part it belongs to,
  and the move-out that takes it there.
- **Changed** 26 new move-outs are in the queue, one per plugin. The 26 parked ones stay parked, because each is
  built or a queued item covers it.
- **Changed** `tests/test_architecture.py` fails a new loose file that has no row in the table, and a row whose file
  is gone.

## v1.169.2 · 2026-10-13

### Start picks the repo a ticket names in its title, its component or a file
- **Fixed** Start on a ticket with no PR of its parent yet now picks the repo the ticket points to. Before, it took
  your first watched repo, and the session stopped to ask.
- **Changed** The order is: the parent's PRs and branches, then the title's leading `[Tag]`, then the Jira component,
  case ignored. Then the one repo whose clone holds a file the title names, such as `OrderServiceTest`. Else your first
  repo, as before.
- **Changed** The ticket's card says why, such as "the title names trading" or "trading holds OrderServiceTest.java".
- **Changed** The Jira read now asks for each ticket's `components`.

## v1.169.1 · 2026-10-13

### A running row's blue dot shows its full round glow
- **Fixed** A running row's blue dot on My tickets, and on a one-line row of My PRs, shows its full round glow.
  Its line cut the glow, so a dark square showed beside the dot. Long words still end in "…", and the rows keep
  their height.

## v1.169.0 · 2026-10-13

### Your PR's session hears each rebase and skip by PR Watch
- **Added** Your PR's ticket's session now hears in one line when PR Watch rebases its PR, moves it or skips it. It
  no longer rebases the same branch at the same time and loses its push.
- **Added** A push says what the PR moved onto, its new head and whether the patches changed: "rebased onto main
  `a718468`, new head `9f8e7d6`, patches unchanged". A skip says why and whose it is: "not rebased: conflicts with
  main in `app.txt`, yours to do".
- **Added** The line goes only with the PR's **Auto-fix** on, once per head of main and of the PR, and asks no
  answer. Auto-rebase, **Rebase now**, a PR built on another and a new base after the PR below merged all tell it.
  PR Watch's own session hears no skip, since its skill never rebases on main.

## v1.168.6 · 2026-10-13

### PR Watch's guard reads the command that launchctl runs

- **Fixed** PR Watch's own sessions can no longer merge a PR, or run a `pr-watch-ctl.sh` word they were not given,
  through `launchctl`. Setup's "Add them for me" allows `launchctl` with every word, so
  `launchctl submit -l x -- gh pr merge 12` got past the guard.
- **Fixed** The guard now reads the command that `launchctl submit`, `bsexec` and `asuser` run, as it reads one after
  `env` or `nohup`. It refuses `launchctl debug`, because it cannot read what that makes a service run.
- **Fixed** launchd runs a submitted command in `/`, so the guard reads that command's paths from `/`.
- **Fixed** The guard follows a `cd` or `export` only where the shell runs it itself. After `nohup` or
  `launchctl asuser`, they run in another process and change nothing for the next commands.
- **Fixed** `C=/bin/true nohup` no longer changes `$C` for the next commands in the guard's eyes. Bash sets `C` for
  `nohup` only, and the guard now does the same.

## v1.168.5 · 2026-10-13

### Messages to PR Watch's own fixer no longer offer `wait` and `unwait`
- **Fixed** PR Watch's own fixer was told it could run `pr-watch-ctl.sh wait` and `unwait`. It may not run them, so
  each try was refused and left a line in Errors. Its messages now leave both out. Your own sessions still get them.

## v1.168.4 · 2026-10-13

### A review of someone else's PR never asks about its description

- **Changed** A review of someone else's PR no longer asks about its description, empty or not.
- **Changed** A merge risk the description leaves out is raised as itself. It goes on the line that makes it, or
  as an ask in the triage note.
- **Changed** An ask on the title still holds nothing. The note's first line then says "One ask on the title.",
  and the pass approves or says "ready for approval".
- **Changed** An edit of only the title or description of someone else's PR starts no pass. Your own PRs are
  unchanged: their private review still reads the description against the code.

## v1.168.3 · 2026-10-13

### Your reply in a PR's conversation answers only the comment it names

- **Fixed** A second reply drafted for a comment in a PR's conversation now posts. Before, one reply marked every
  earlier comment answered, so the next Post was refused.
- **Changed** Your reply answers only the comment it names: by its link, its quote, or its author's `@login`. A reply
  that names nothing answers only the latest comment before it.
- **Changed** Post starts a reply in the conversation with the comment's link and first line. An example is
  `> [lena](…): Rename the flag.` So the reply answers that comment, whatever came after it.
- **Changed** Each of your PRs is read once more after the update. A comment that an earlier reply did not name shows
  open again.

## v1.168.2 · 2026-10-13

### A claim takes the story's PRs in its own repo only

- **Fixed** A claim in one repo no longer takes the story's PRs in your other repos. Before, two sessions passed each
  other's messages back and forth.
- **Changed** A story with PRs in several repos has one session per repo. A claim, **Give #N to it** and PR Watch's
  pick act in that repo only.
- **Changed** PR Watch picks a session in a clone of the PR's repo first. It drops its pick of a session elsewhere once
  one in the repo works on the story.
- **Changed** Auto-fix starts one session per repo of a story.
- **Changed** The first message to a session names the repo, as in "#12 is ABC-122, part of ABC-120, the story you
  are on in web".
- **Changed** An answer on a merged PR lists the story's open items in that repo only.
- **Changed** A session kept for a whole story before this release moves by itself to the repo it worked in.

## v1.168.1 · 2026-10-13

### PR Watch's own fixer runs only the pr-watch-ctl.sh words pr-fix needs
- **Fixed** A teammate's comment can no longer make PR Watch's own fixer turn on Auto-merge or shut PR Watch down.
- **Changed** The fixer runs `pr-watch-ctl.sh` only with `ack`, `not-mine`, `reply`, `comment`, `claim`, `unclaim`,
  `post-replies` and `report`. Each word is its own rule, and its list refuses the rest.
- **Changed** PR Watch's guard refuses the other words too, even where your settings allow every word. A refused
  word is one line in Errors, as before.
- **Changed** Review sessions still run only `report`, and a session on a ticket still runs every word.

## v1.168.0 · 2026-10-13

### A review with findings that stand says it dropped your approval, and offers Approve again
- **Added** A review can take away your approval of a commit and leave findings that stand. The card then says so
  in amber: "Your approval of `2150000` was dropped by this review: its findings stand".
- **Added** The card has **Approve again**. It posts your approval of that commit, but only when you press it.
- **Changed** PR Watch never puts that approval back by itself, because findings stand. A new push removes the line
  and the button, and so does an approval of yours on GitHub.
- **Added** The tour has a stop for Approve again.

## v1.167.9 · 2026-10-13

### A switch's "?" help no longer shows by itself after the app restarts
- **Fixed** After the app restarted, for example after an update, Automatic review's "?" help showed with nobody pointing at it. Now a "?" shows its help only when you move the mouse onto it, press Tab to reach it, or tap it.
- **Fixed** The window gave the page's first "?" the focus as if you had pressed Tab. Now the window focuses only the page, so nothing on it is picked by itself.

## v1.167.8 · 2026-10-13

### A review that meets your Claude plan's limit ends and waits for the reset
- **Fixed** A review that meets your Claude plan's limit no longer sits with the PR locked "Reviewing". It ends at
  once, and its lock comes off. The lock's note says when it goes on, in UTC.
- **Changed** That review goes back in the queue at its place, with no try counted. No review starts until the reset
  Claude Code named, or for 1 h when it named none.
- **Changed** Its card and its row in the Review queue say "waits: your plan's limit · goes on about 03:00".
  **Errors** has one line per reset, not one per review.

## v1.167.7 · 2026-10-13

### The pictures in tests/looks/ show no real names
- **Fixed** Nothing changes for you, only pictures kept in the repo. 24 pictures in `tests/looks/` showed real ticket
  keys, repo names or a teammate's login.
- **Fixed** Their mockup half is drawn again with neutral names, by `side-by-side.py --redraw`. In 11 of them the built
  half was shot from real data, so those words are blurred.

## v1.167.6 · 2026-10-13

### My tickets colours each status by its kind and each priority by Jira's arrow
- **Changed** My tickets puts a dot before each status, both in the colour of its kind. To do is grey, started blue,
  in review purple, blocked red and done green.
- **Changed** The colour follows Jira's own kind of status, so your team's names work too. A done ticket, such as
  "Closed" or "Verified", is green, and its title turns grey.
- **Changed** Each priority shows Jira's arrow: "⇈ Highest" in red, "↑ High" in amber, "= Medium" plain, "↓ Low"
  and "⇊ Lowest" in grey.
- **Changed** A ticket of someone else's stays grey. The phone shows the same as before.

## v1.167.5 · 2026-10-13

### A criterion named by a word on a My PRs card keeps its word whole
- **Fixed** A criterion the ticket names by a word, such as "Metric" or "WARN log", now stays on one line.
  It broke letter by letter before, as "M / et / ric".
- **Changed** The criteria in a card's fold share one label column, as wide as the widest label. Their texts
  start at the same place. A fold of numbers looks as before.

## v1.167.4 · 2026-10-13

### A new install runs every session on Claude Code's own model and effort
- **Changed** A new install no longer puts every session on Opus. Each kind of session starts on Default: the model
  and effort your Claude Code uses when you open it.
- **Changed** A config never saved since Model per review came moves to Default too. A config you saved keeps the
  models it holds.
- **Changed** Settings → Reviews → Model per review shows Default on every row, with what it is, such as
  "Default (Opus 5.5)".
- **Changed** The Sonnet trial of your private recheck ends, and its line under that row goes. If you saved Settings
  before, that row stays on Sonnet until you change it.
- **Changed** The old `auto_review.model` and `auto_review.effort` still count where set. Activity's Models this week
  stays.

## v1.167.3 · 2026-10-13

### A teammate's comment made before an update now shows on your PR's card

- **Fixed** A teammate's comment in your PR's conversation, made before `v1.161.1`, now shows under From reviewers.
  With Auto-fix on, your session is told about it.
- **Fixed** Before, a PR read by an older version was read again only after it changed. Its comment then never showed.
  Now each of your PRs is read once after the update.

## v1.167.2 · 2026-10-13

### My PRs' closed row says whose move it is
- **Changed** A closed row on My PRs now says whose move it is, as the opened card's first sentence does.
- **Changed** A required check that fails with nobody on it is your move. The row says "Your move · 1 failing check"
  in amber, with who is on the rest under it: "API-7 on 2 items".
  Before, the same row said "2 findings" in red, with "waits for API-7" under it.
- **Changed** Other moves of yours also say "Your move" on the row, with the reason under it. These are your calls,
  an approval a session waits for, and a session that did not get the findings.
- **Changed** A stuck row stays red and counts what was not answered. When the review is the one stuck, it says
  "waits for the review".
- **Fixed** A card you folded opens again when its row's word changes. It no longer opens each minute while a
  finding stays stuck.

## v1.167.1 · 2026-10-13

### Settings says the effort Claude Code really runs at
- **Fixed** Model per review now says the effort Claude Code uses. With Opus 5.5 at Extra high, the effort said
  "Default (high)". It now says "Default (Extra high)".
- **Fixed** Each row's Default effort follows the model picked on that row. Claude Code keeps an effort per model in
  `modelSettings` in its `settings.json`, and that one wins for its model.
- **Fixed** A model name such as `opus` in Claude Code's `settings.json` now finds that model's own effort.
- **Fixed** Undo last save names a Default effort as its row says it.
- **Changed** The Default effort uses the list's words, so "Default (high)" is now "Default (High)".

## v1.167.0 · 2026-10-13

### The tour shows who has each item on your PR's card
- **Added** The tour's My PRs chapter has two new stops in the Open part of your PR's card. "Who has it." shows
  the first group of items and its owner. "Settled." shows the line that folds the items already done.
- **Fixed** The Review stage under a card no longer starts with a stray "·" when the review has no time. It shows
  the count alone, such as "2 found".
- **Changed** The component gallery (`/gallery`) shows whose move it is, where the PR stands and the Open part, each
  in the same five states. These are one session stuck, three owners, a review running, clean and approved, and a
  conflict.
- **Changed** The My PRs picture in the docs opens one finding again, so its replies show.

## v1.166.1 · 2026-10-13

### My PRs' rows show a short title for each finding
- **Changed** Each row in the Open part of My PRs now shows a short title. The private review writes one for each
  finding, in up to 8 words, such as "AC 3 not met: empty cap still refused".
- **Changed** A finding from an older review shows its first sentence. A long title takes a second line and is never
  cut with "…". The mark, name, place and caret stay on its first line.
- **Changed** A failing check's row names the test that failed, as "build failed: TierUsageIT". The check's reading
  now names that test first, in its "What failed" line.

## v1.166.0 · 2026-10-12

### My PRs' opened rows show the item in full, its replies and its fix
- **Changed** A row in the Open part of My PRs now opens to the whole item. You see what is wrong in full, who is on
  it and the newest 3 replies. Older replies sit behind "2 earlier replies".
- **Changed** Under that, one row holds the actions. Where it is and **Send to my session** are on the left, its
  mark and **Copy as prompt** on the right.
- **Changed** The fix comes last, behind **The fix**, or **The suggested words** for the PR's description. A
  finding with no fix has no fold.
- **Changed** A teammate's comment opens the same way. Its first comment shows in full, then the newest 3 replies.
- **Changed** Where shows the file's whole path and line, and it links to the line on GitHub.
- **Added** You can open a row from the keyboard. Press Tab to reach its arrow, then press Enter.
- **Changed** On a phone, each stage of Review, Fix, Push and Merge shows one word, such as "done" or "stuck".

## v1.165.7 · 2026-10-12

### Ocean Breeze shows a white focus ring on every control in its blue header
- **Fixed** In Ocean Breeze, some focus rings were as blue as the header, so you could not see them. These were Check now, the check picker, the bell, Needs you and the owner line's link. They are now white, as on the other buttons.
- **Fixed** `test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header` failed since `v1.151.2`. The Pulse link it caught went with the Pulse page. It now checks each new ring, and reads a PR row's white from its list, as rows have no fill of their own.

## v1.165.6 · 2026-10-12

### My PRs' opened card lists the open items by who has them
- **Changed** An opened card on My PRs now lists every open item in its Open part, one row each. That is the
  review's findings, your teammates' comments, the failing checks and a conflict with main.
- **Changed** Each row shows a mark, a name such as `f1`, the severity, a short title and where it is. A click on
  the row opens the whole item under it.
- **Changed** The rows are grouped by who has them: a session by its name, You, The review or Nobody yet. Red
  groups come first, then amber, then blue.
- **Changed** A row whose time differs from its group's says its own, such as "stuck 22 min".
- **Changed** How the session got the PR, and when it was told, now head its group. The other sessions on the
  ticket sit behind a fold there.
- **Changed** Settled items fold into one line that names each: "2 settled: f5 fixed, f6 not relevant".
- **Changed** Checks now say it in one line, such as "✕ 1 failed · 9 of 10 passed".
- **Changed** Review now says the criteria in one line. The summary, the criteria and the review's steps open from
  "The review: summary, criteria, what it did".
- **Changed** On a phone, where an item is goes under its title.

## v1.165.5 · 2026-10-12

### Fixed a failing test of a finding sent to your session

- **Fixed** Nothing changes for you, only a test. `test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted`
  failed from the day it was written; the tests job found it on v1.151.2.
- **Fixed** The test sent the finding on a fixed day long past. The answer clock then marked it stuck after 20 min.
  So the line read `Stuck`, not `Sent to your session`. The test now sends it 2 min before it looks.

## v1.165.4 · 2026-10-12

### Fixed a failing test of Undo last save
- **Fixed** Nothing changes for you, only a test. `test_undo_last_save_lists_only_what_it_changes` failed since
  `v1.116.0`. Settings checks its rules 250 ms after it opens, and the test counted that check as part of the undo.
  It now lets that check through and counts only what the undo sends.

## v1.165.3 · 2026-10-12

### Fixed a failing test of Go first on My PRs
- **Fixed** Nothing changes for you, only a test. `test_go_first_sends_a_card_in_line_to_the_front` failed since `v1.113.0`.
  That release moved a card's buttons onto the opened card, and the test looked on the folded row. It now opens the
  card first.

## v1.165.2 · 2026-10-12

### A header on two rows stays so while a check runs

- **Fixed** On a narrow window, the header's buttons no longer jump up to the first row while a check runs. Since
  `v1.132.12` the check's shorter status let them move up, then back down when it ended. The room those words leave
  now stays after the status. `test_a_check_drops_its_status_tail_before_any_button_moves` passes again.

## v1.165.1 · 2026-10-12

### Fixed a long author name in a rule on a narrow window

- **Fixed** A rule's author name now stays inside its row on a narrow window, and a longer name scrolls in its
  field. Before, a long name ran past the right edge of Settings, so the page scrolled sideways.
- **Fixed** A rule's problem now shows on a line under the rule. Before, it sat beside the rule and squeezed it.
- **Fixed** `test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice` failed on v1.151.2. The
  test was right, so it stays, with two more checks.

## v1.165.0 · 2026-10-12

### My PRs' opened card says whose move it is and where the PR stands
- **Added** An opened card on My PRs now starts with one sentence that says whose move it is. The session's name
  is its menu, and the one action follows it, such as "Open terminal".
- **Added** Under the sentence, a strip shows where the PR stands: Review, Fix, Push and Merge. Each stage has a
  dot and one fact, such as "0 of 4 · stuck" in red.
- **Changed** The sentence and the strip take the place of the card's Session part. How the session got the PR,
  and when it was told, show small under the sentence.
- **Changed** The other sessions on the ticket now sit behind a fold under the sentence: "2 others on this ticket
  get nothing".
- **Changed** A stuck item's red line now ends with "switch the session above", because the session's name is in
  the sentence.

## v1.164.7 · 2026-10-12

### Fixed a failing test of the session name's menu

- **Fixed** Nothing changes for you, only a test.
  `test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions` failed since v1.151.1. It
  expected no hover on Stop telling in the menu. That row keeps its old button's hover on purpose, so the test now
  expects it.

## v1.164.6 · 2026-10-12

### Fixed a failing test of the Activity tab's colours
- **Fixed** Nothing changes for you, only a test. `test_the_activity_panel_is_readable_in_every_theme` failed on
  `v1.150.0`. The tests read a mixed colour (`color-mix()`) as black, so the pager's current page read black on black.
  Every colour test now reads it right, the Errors panel's too.

## v1.164.5 · 2026-10-12

### Fixed a failing test of Review now on My PRs
- **Fixed** Nothing changes for you, only a test.
  `test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks` failed on v1.150.0.
  It looked for Review now on a folded card. Since v1.113.0 only an opened card shows its buttons, on its last line.
  The test now opens the card first, as a click on its row does.
- **Fixed** The same test wanted ` · ` before the words for an edited title or description. Those words now start
  the review's line, since the PR's size moved to its row.

## v1.164.4 · 2026-10-12

### Fixed the time fields' lists in Settings
- **Fixed** Nothing changes for you, only a test. From v1.150.0 a time field's two lists in Settings had lost their
  edge, fill and colours, and in Steampunk their text was white. v1.164.2 made them PR Watch's own list, which looks
  like the number. A test now checks that both lists look like their number.

## v1.164.3 · 2026-10-12

### Fixed a failing test of the panel's questions
- **Fixed** Nothing changes for you, only a test. `test_the_panel_s_questions_are_menu_rows_under_line_one` still
  looked for the running review in the muted line under Shut down's question. Since v1.108.0 that question shows
  rows instead, and the review is named in its Running row. The test now reads `api #215` there.

## v1.164.2 · 2026-10-12

### The time fields and the setup page open PR Watch's own list
- **Changed** Every time field, such as "Check PRs every", now opens PR Watch's own list for its presets and its
  unit. It no longer opens the system's list.
- **Changed** A time field's list shows "Other" only while you use a number that no preset has.
- **Changed** The setup page's "GitHub host" and "Your team" open the same list. Up, Down and Enter pick, and Esc
  closes the list but not the setup.
- **Changed** No list on the dashboard or the setup page is the system's any more. The menu bar's own menu stays
  as it is.

## v1.164.1 · 2026-10-12

### Fixed a failing test of a card's age in weeks
- **Fixed** Nothing changes for you, only a test. `test_every_span_reads_s_min_h_d_then_weeks` still expected a dot
  before a card's age, as in `· 18 w`. Since v1.122.13 the age stands alone at the end of the row, with no dot. The
  test now expects `18 w` there.

## v1.164.0 · 2026-10-12

### Fixed two failing tests of the page's switches
- **Fixed** Nothing changes for you, only tests. `test_automatic_review_sits_on_the_repos_heading_…` and
  `test_the_bell_turns_notifications_off_and_on_at_once` failed since v1.108.0.
- **Fixed** Their test class named two helpers `ANSWER`, so Python kept only the second one, for Check now. The
  switches' helper is now `SWITCH_ANSWER`.
- **Fixed** The Repos heading test now reads the heading's word without the repo count beside it. It also expects
  the `wordsfirst` look of the switch, as each repo's switch has had since v1.122.16.
- **Added** A new test, `test_testnames`, fails when a test class gives two things the same name.

## v1.163.2 · 2026-10-12

### Fixed a failing test of the Logs sheet on a hidden page
- **Fixed** Nothing changes for you, and no code changed.
  `test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows` failed from `v1.125.0`.
- **Fixed** The pulse page came in `v1.125.0`. Its 15 s timer kept running while the window was hidden.
  That page went in `v1.154.0`, and the test passes in every full run since.
- **Fixed** The test that fails when page code calls `setInterval` itself, not through `whileShown`, now catches this.

## v1.163.1 · 2026-10-12

### Fixed a failing test of a page that opens hidden
- **Fixed** Nothing changes for you, and no code changed.
  `test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows` failed from v1.125.0.
- **Fixed** The pulse page came in v1.125.0. It started a 15 s timer at load, also in a window not yet on screen.
  That page went in v1.154.0, and the test passes in every full run since.
- **Fixed** The test added with the fix before this one now catches this. It fails when page code calls `setInterval`
  itself, not through `whileShown`.

## v1.163.0 · 2026-10-12

### Fixed a failing test of a hidden page that runs nothing
- **Fixed** The Sessions sheet and the tour now pause their timers while the window is hidden, as the rest of the page does.
- **Fixed** `test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again` failed from v1.125.0.
  The pulse page came then, and it redrew every 15 s, also while hidden. That page went in v1.154.0.
- **Added** A test fails when page code calls `setInterval` itself. Every repeating timer now goes through `whileShown`
  in `dashboard/native.js`, which waits while the page is hidden.

## v1.162.0 · 2026-10-12

### One caret for every fold, and a click anywhere on a PR's row opens or folds its card
- **Changed** Every fold now has the same caret before its words. It points right when folded and down when open.
  This holds for the bands' headings, every PR row, the folds in a card, Merged, Errors, Commits, Log, Activity and
  My tickets.
- **Changed** A click anywhere on a long band's line, its opened card or a My PRs row opens or folds it. That
  includes its title.
- **Changed** A PR's title is now plain words. Its number with ↗ after the repo opens it on GitHub, as in
  `api #97 ↗`.
- **Added** Escape folds the card you opened last, unless you are typing in a field.

## v1.161.8 · 2026-10-12

### Fixed a failing test of what a switch turned off takes off the review queue
- **Fixed** Nothing changes for you, only a test. `test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all`
  failed on v1.148.0 with `KeyError: 'host'`.
- **Fixed** The test gave the code a bare config with no switch off in it. It now gives the full config the app
  passes after a save.
- **Changed** Since v1.119.0 a Review now stays in line when you turn Automatic review off. The test now expects
  that, under its new name `test_a_repo_s_auto_review_off_and_automatic_review_off_both_keep_review_now`.

## v1.161.7 · 2026-10-12

### Fixed a failing test of the code's layers
- **Fixed** Nothing changes for you, only how the code is laid out. `test_layers.Layers.test_the_code_keeps_the_layers`
  failed since v1.145.0. `bin/ticketstart.py` read four inner files of My tickets, which the layers rule forbids. It
  now asks My tickets' `api.py` for them.

## v1.161.6 · 2026-10-12

### Fixed a failing test of which config the app's copy reads
- **Fixed** Nothing changes for you, only a test. `test_the_config_is_the_one_the_started_copy_reads` failed since
  `v1.146.5`. It linked a pretend app to this code, so Python loaded the code from the real folder. The test then
  read the wrong config. It now copies the code into the pretend app.

## v1.161.5 · 2026-10-12

### A ticket's card shows its coloured words darker in the light themes
- **Fixed** On My tickets, an opened ticket card shows whose move it is and its steps in darker colours in the
  light themes. They were too faint: 4.24 to 1 in GitHub light, under the 4.5 the pages need.
  In the dark themes they are a little paler.
- **Fixed** `test_the_gallery_shows_every_state_of_every_component_in_every_theme` failed since v1.148.0 on these
  colours. It passes again, and its checks stay the same.

## v1.161.4 · 2026-10-12

### Fixed a failing test of which tests run for a changed file
- **Fixed** Nothing changes for you, only the test runner. Since `v1.146.5`, a change to `bin/updates/swap.py` no
  longer ran `test_update` or `test_app`. That release made `updates` a feature, and a feature's file skipped the
  tests that read its folder. It now runs them.

## v1.161.3 · 2026-10-12

### Fixed a failing test of health's list of functions

- **Fixed** Nothing changes for you, only a test. `test_it_gives_few_functions_each_typed` failed since v1.146.2.
  That release added `once` to health on purpose, but not to the test's list. The list now has it.

## v1.161.2 · 2026-10-12

### A Claude session in a watched repo starts in a few seconds
- **Fixed** A Claude session you open in a watched repo starts in a few seconds, not after about 28 s. To list
  the PRs waiting for a review, its start read your repos one after another. It now reads them all at once, beside
  its other steps. On a slow network the session no longer starts without the list.

## v1.161.1 · 2026-10-12

### A teammate's comment in your PR's conversation shows under From reviewers
- **Fixed** A teammate's comment in your PR's conversation now shows on its My PRs card under **From reviewers**, like
  a comment on a line. So does a review's own text, unless it says only a few words, such as "LGTM".
- **Changed** Such a comment says "in the conversation" or "in a review" in place of a file and line. Its text shows
  whole and folds past 6 lines.
- **Changed** GitHub cannot resolve it, so **Done** or **Not relevant** in its menu closes it here. A comment of yours
  after it answers it, and **Post** puts its reply in the conversation.
- **Changed** With **Auto-fix** on, your session is told each new one once. Bots, hidden comments and PR Watch's own
  notes stay out.

## v1.161.0 · 2026-10-12

### With no dev session, PR Watch's own session fixes and pushes, part 4: it waits for your work, tells you to pull, and ends
- **Added** PR Watch's own session no longer starts or pushes while your Local folder has work on the PR's branch
  that is not on GitHub. That means commits not pushed, or changes not committed. The card asks for your call:
  "Not fixed by PR Watch: your local branch … has commits not on GitHub". It starts at the next check once you push
  or put the work away.
- **Added** After its push, a session of yours that opens on the branch hears once: "PR Watch pushed 4a1b2c3 on
  feature/…: pull before you work".
- **Added** PR Watch's own session ends once nothing is left for it, and its window closes when it next pauses. That
  means no open finding, comment, failing check or fix waiting for its push, and its replies posted. A new finding or
  comment starts one again.
- **Added** You can give the PR to a session of yours on the card. PR Watch's own session is then told the PR is no
  longer its. Its claims and answers are refused, and its window closes.
- **Fixed** Auto-rebase's look at your Local folder no longer fetches a missing commit from GitHub. A commit PR
  Watch's clone lacks is not on the branch, so the answer is the same.

## v1.160.7 · 2026-10-12

### A stopped review no longer drops your earlier approval
- **Fixed** Your approval at the PR's head counts again after you stop a review. Before, Stop took the review's
  lock off, and the PR asked for a review again.
- **Fixed** The same holds for a review session that died or ran out of time.
- **Fixed** It also holds when a later check takes off a lock that the review's end could not. A review whose
  findings stand still puts nothing back.
- **Fixed** It also holds when a review could not start but its lock still landed on the PR.
- **Changed** When your approval cannot go back, the Errors panel says so and asks you to approve the PR again.

## v1.160.6 · 2026-10-12

### The README fits on one screen; its table of tasks is a How do I… page
- **Changed** The README is now about 300 words: what PR Watch does, how to install it, and where the docs are.
- **Changed** Its table of 31 tasks moved to How do I… (`docs/using/how-do-i/README.md`). Each task has one or two
  lines and a link to the page that tells the rest.
- **Changed** The few details only the table had are now on My PRs and Using the dashboard. "Why PR Watch is light"
  moved to How it works.
- **Fixed** Using the dashboard called a ticket's row "the line" three times, which the docs' word check refuses. It
  now says "its row".

## v1.160.5 · 2026-10-12

### A teammate's comment your session fixed says where the fix is
- **Fixed** The review now reads a fix your session made for a teammate's comment. Before, `comment … fixed` named
  no place, so a round with only a comment fixed was never read. The review asked where the fix was, and your
  session had no reply to answer with.
- **Changed** `pr-watch-ctl.sh comment … fixed` names the fix as a finding's reply does. It takes
  `--folder <path>` or `--diff <file>`, and with neither it names the folder it runs in.
- **Changed** A folder that cannot hold the fix is refused at once, and nothing is kept. Your session sees "Say where
  the fix is: --folder <your worktree> or --diff <file>".

## v1.160.4 · 2026-10-12

### With no dev session, PR Watch's own session fixes and pushes, part 3: it runs only a list of commands fixed at its start
- **Changed** The session Auto-fix starts on a PR never stops on a permission prompt now. It runs in don't-ask
  mode with a list fixed at its start, as a review does.
- **Changed** On the list: the build and test commands of its repos, read from their build files. For example
  `./mvnw`, `mvn`, `./gradlew`, `npm test` or `make`. A step that deploys, publishes or releases stays refused.
- **Changed** Also on it: git's reads, `git add`, `git commit --amend`, and the push with a lease to its own
  branch. Also gh's reads of the PR, and its description and push note from a file.
- **Changed** It reads and resolves the PR's threads with `watch-prs.py threads` and `resolve`. It prints the
  ticket with the jira-ticket fetch. Only the pr-fix, check-reference and writing-std skills load.
- **Changed** A command it needs and is refused, it reports in Errors. Allow rules in your settings still add to
  its list. The session on a ticket still runs as a session you open.

## v1.160.3 · 2026-10-12

### A review keeps the approval you gave before it
- **Fixed** A review no longer takes away your approval. Its "reviewing" lock came after your approval at the same
  commit. So taking the lock off left the PR asking for a review again. Now `end-pass` posts your approval again,
  before the triage note.
- **Fixed** This holds for Comments only, for `--verdict none`, and while the branch must be updated first. A review
  whose findings stand (`--verdict request`) puts nothing back. An approval of an older commit stays gone.
- **Changed** When the approval cannot go back, the Errors panel says so. It asks you to approve again, or to look on
  the PR when the PR or its reviews could not be read.

## v1.160.2 · 2026-10-12

### The review reads only the fix your session's reply names

- **Changed** The review reads your session's fix before the push only where its reply says. A reply names the fix
  with `--folder <path>` or `--diff <file>`. A reply that says fixed with neither names the folder it runs in.
- **Changed** Your session's reply is refused at once if its folder cannot hold the fix, and nothing reaches the
  review. Such a folder is not a clone or worktree of the PR's repo, is on another branch, or is behind the head
  reviewed. Your session sees "Say where the fix is: --folder <your worktree> or --diff <file>".
- **Fixed** "The review cannot find your session's local fix" came 6 times since 2026-10-08. Each time the fix sat in
  a new place, and PR Watch guessed the folder and missed. PR Watch no longer guesses, because the session that made
  the fix says where it is.
- **Changed** The `pr-fix` skill names the PR's worktree with `--folder` in each reply.

## v1.160.1 · 2026-10-12

### Reviews leave comments only by default
- **Changed** Reviews now leave comments only by default. To let PR Watch approve, add a rule for a repo or a person
  with Full review, or set the last rule to Full review.
- **Changed** If you ever saved Settings, your config still says Full review and keeps approving. To stop that, set
  the last rule in Settings → Rules to Comments only.
- **Changed** On the last rule, Only when you ask after Not reviewed now sets Comments only, not Full review.
- **Changed** Setup, Settings → Reviews, the tour and the team presets' notes say Comments only is the default.
  `config.example.json` now has `"review_level": "comments"`.

## v1.160.0 · 2026-10-12

### A click on a green or blue main dot opens its checks
- **Added** On the Repos list, a click on a green or blue dot opens the checks of main's newest commit on GitHub.
  While the dot is blue, you can watch them run.
- **Changed** The dot's words now say so: "its checks still run · click the dot for its checks". On a phone, a
  second tap opens them.
- **Changed** A red dot still opens the failing check. A grey dot opens nothing.

## v1.159.1 · 2026-10-12

### A check GitHub does not require gets no failing-check pass
- **Fixed** A failing check that GitHub does not require, such as a PR size labeler, now gets no failing-check
  pass. Before, the pass read it and twice suggested splitting a PR to turn the labeler green.
- **Changed** The Failing checks section of a triage note lists only the checks GitHub requires. A fold left from
  an older pass goes at the next check.
- **Changed** No pass suggests splitting a PR, whatever the check fails on. A session given such a check on the
  card is told the same.
- **Changed** For such a check, the event line says `no failing-check pass (not required)`.

## v1.159.0 · 2026-10-12

### A running review's step line has a light sweeping across it
- **Added** A running review's large step line now has a soft light moving across its words. A pale blue band
  crosses them from left to right every 2.6 s.
- **Added** You see it on Reviewing now's card and under a row of My PRs whose review runs.
- **Added** When the card is drawn again, the light goes on from where it was. It never jumps back to the start.
- **Changed** A slow, paused or stuck review's line stays still, like its bar. With reduce motion it stays still too.
- **Changed** On macOS 13.0, whose Safari cannot mix colours, the line stays still instead of losing its words.

## v1.158.0 · 2026-10-12

### Your session can say its word on a failing check
- **Fixed** Your session can now answer a failing check with `pr-watch-ctl.sh reply <repo> <pr> check:<name> "<text>"`.
  Before, the command refused a check, so it could not say "noted, no change".
- **Changed** A message about failing checks alone no longer says "Answer each finding". It ends with the check's own
  answer, then the usual `ack` and `not-mine` words.
- **Added** The word shows under the check on its **My PRs** card. It goes to no review, so it waits for nobody, and
  the check's owner line stays as it was.
- **Fixed** A new failure of the same check starts with no words under it. A check that does not fail now is refused,
  and the command lists the ones that do.

## v1.157.0 · 2026-10-12

### A story can wait for someone: its PRs turn amber and Merge holds them
- **Added** You can mark a story that waits for an answer outside GitHub. Every PR of the story turns amber on
  My PRs: "Waits for Lena", with what for and the link under it.
- **Added** Set it on the card: its `⋯` menu, **Waits for someone…**, opens a small form for who, what and a link.
  **Clear** on the card takes it off, also from your phone.
- **Added** Sessions can set it too, with `pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>" [--link <url>]` and
  `pr-watch-ctl.sh unwait <repo> <pr>`. PR Watch's messages to sessions name both commands.
- **Changed** Merge never merges a PR whose story waits for someone. Its card says "held: waits for Lena". Review,
  Fix and Push go on.
- **Added** The mark goes once no open PR of yours is on the story. While PR Watch still asks Jira for a story, the
  commands ask you to try again in a minute.

## v1.156.3 · 2026-10-12

### A recheck after a rewritten push measures the change and shows its diff
- **Fixed** A push that rewrites your PR now gets a full review when 40 % or more of its lines changed since
  its last full review. Before, a rewrite was "not measured" and always stayed a recheck.
- **Fixed** The recheck's range line now runs `git range-diff --creation-factor=100`, so a commit whose patch
  changed a lot is paired with its old self. Before, git paired nothing and the pass saw no patch diff.
- **Changed** The pass line of a rewrite gives its share, for example "39 % of the PR's lines differ from its
  diff then". The line after PR Watch's own rebase pairs its commits the same way.

## v1.156.2 · 2026-10-12

### A failing-check pass lists a scan report's findings without python3

- **Fixed** A failing-check pass no longer tries `python3` to read a scan report, so Errors stops asking you to allow
  it. `python3` stays off the pass's list, because inline code can do anything.
- **Changed** `checks-artifact` now lists each finding of a Trivy report it downloads, one line each. A line gives the
  severity, ID, package, versions and target, and the highest severity comes first. Any other file still shows only
  its path and size.

## v1.156.1 · 2026-10-12

### A review's history search no longer breaks when git tidies PR Watch's clone
- **Fixed** A review that searches a repo's history (`git log -S`, `git blame`) no longer stops with "is in the
  commit graph file but not in the object database". git tidied PR Watch's clone in the middle of the search.
- **Changed** git no longer tidies PR Watch's clones by itself (`gc.auto 0`, `maintenance.auto false` in each).
  PR Watch tidies a clone when a review starts and nothing else uses that clone.
- **Changed** If the tidy-up fails, you see a warning in Errors. PR Watch tries again at the repo's next review.

## v1.156.0 · 2026-10-12

### My tickets groups subtasks under their story, and Start takes the story

- **Changed** My tickets shows each story with its subtasks under it, indented. The caret before the story's title
  folds them: open in an active sprint, folded elsewhere.
- **Added** A story or a subtask someone else has shows grey, with whose it is. PR Watch skips their subtasks.
- **Changed** Start, Resume and Start in my session sit on the story's line, never on a subtask's. Start runs the
  story's one session, which takes your subtasks one at a time, blockers first.
- **Changed** Plan starts the story, not each subtask, and Sessions at once counts stories. A story with no open
  subtask of yours is built as itself.
- **Added** The Jira read asks once more for the stories of your open subtasks and their other subtasks. If that
  fails, your tickets still show, and a warning goes to the Errors panel.

## v1.155.3 · 2026-10-12

### A DMG that will not open is never released, and the app no longer blames the disk for one
- **Fixed** A release can no longer carry a DMG that will not open. `bin/build-app.sh` now checks the DMG with
  `hdiutil verify` after its last change. A broken one stops the build, so `bin/release.sh` and the release
  workflow attach nothing.
- **Fixed** When an update's DMG will not open, the Errors panel now says the release's file is broken. It no
  longer tells you to check the free disk space. The DMG of `v1.152.2` was broken this way, and the releases
  after it replace it.

## v1.155.2 · 2026-10-12

### An update covers the page only right before its swap
- **Fixed** The page is no longer hidden behind "Updating to …" while an update downloads, checks the download or
  waits for running reviews. The cover now shows only right before the app is swapped, and goes once the update ends.
  Before, an automatic update that then waited for reviews covered the page, and nothing restarted.
- **Fixed** A cover left by an update that stopped half-way no longer shows during the next update's download.

## v1.155.1 · 2026-10-12

### PR Watch's first message to your session says why the PR is yours

- **Fixed** PR Watch's first message to your session about a PR now says why the PR is yours. It names the PR's
  ticket, its story and the story's label.
- **Fixed** The message also says how your session got the PR. It claimed it, you gave it on the card, or PR Watch
  picked it as the first session on it.
- **Fixed** If your session's checkout is on another branch, the message says to fix the PR in a worktree of its
  branch. Your checkout stays as it is.
- **Fixed** Before, a session on another branch of the same story could answer "not mine" to its own PR. Later
  messages to the same session and PR Watch's own sessions stay as they were.

## v1.155.0 · 2026-10-12

### My tickets groups your tickets by where the work is
- **Changed** My tickets shows every ticket of yours, Done ones too, grouped by where the work is. The Later fold is
  gone, and a started ticket is never folded away.
- **Added** Each active sprint folds its Done tickets under its rows, in "Done · 33". "Started, no sprint" lists the
  tickets outside an active sprint that you or PR Watch began.
- **Added** Each future sprint and each past sprint has its own fold, and so do "Backlog" and "Done, no sprint". A fold
  you open stays open while the page stays loaded.
- **Changed** A Done row has no **Start**, no **⋯** menu and no line from PR Watch's session. Plan, Build and Start
  still take only the tickets not done.

## v1.154.4 · 2026-10-12

### A review that cannot start names the real cause in its Fix

- **Fixed** A review whose start command is too long for tmux now has its own Fix in the Errors panel and
  the Health row. It names the PR and says this is a fault in PR Watch, so you have nothing to fix.
- **Fixed** Before, the Fix said "Check that tmux starts a session" while tmux worked. Other tmux errors
  keep that Fix.

## v1.154.3 · 2026-10-12

### "Background reviews not starting" opens Errors when Setup cannot fix the cause
- **Fixed** A click on "Background reviews not starting" in the header opens the Errors panel when Setup cannot fix
  the cause. Its Health row says what failed and what to do.
- **Fixed** Setup opens only when Claude Code is not logged in, the one cause Setup's Check fixes. Before, every cause
  opened Setup, also tmux's "command too long", which Setup has nothing for.
- **Changed** The link's hover ends with where the click takes you: Setup or Errors.

## v1.154.2 · 2026-10-12

### The lock on GitHub opens with one line of words and a row of six steps
- **Changed** The review's lock on a PR now opens with one line of plain words, such as "Reviewing · step 3 of 6 ·
  reading the code · 4 min". A skipped step adds why, such as "Ticket skipped: no ticket".
- **Changed** Under that line, six bars show the steps. Green is done, blue is now, and amber means the review waits
  for someone. Grey is a step to come or a skipped one.
- **Changed** The table of the six steps is gone, because the bars say the same. "What the review did" stays folded
  under them, with each step's count.
- **Changed** The finished lock names the commit it reviewed and its open comments, such as "Reviewed 4600d2e · 1
  comment · finished 09:06 UTC". With none open, it says "nothing to fix".

## v1.154.1 · 2026-10-12

### A review that cannot start holds back only its own PR
- **Fixed** When one PR's review cannot start, only that PR waits. The other PRs start in the same check.
  Before, one failed start stopped them all: on 2026-10-09 one PR held back another all night.
- **Changed** The header says which PR waits, such as "Review can't start: api #220", and its hover says why.
  The PR's card and the Health row say it too.
- **Changed** When a second PR fails the same way in one check, no PR starts until the next check, as before.
  A failed Claude Code login check stops every PR at once.

## v1.154.0 · 2026-10-12

### A dot shows main's CI before each repo, and the pulse page is gone
- **Added** A dot before each repo on the Repos list shows main's own checks. Dim green: they passed. Red with a
  halo: one failed. Blue: they still run. A grey ring: not read yet, or main has no checks.
- **Added** The dot's hover says what it means, such as "main red since 14:02 · build (ubuntu-latest) failed". A
  click on a red dot opens the failing check. On a phone, a tap shows the words.
- **Added** A notification says "trading: main went red", with the check and the time. Another says "trading: main
  is green again", with how long it was red. Both follow the Notifications switch. None comes while checks run.
- **Changed** The pulse page is gone, with the Pulse link in the header and its tour stop. Recent and the logs show
  the rest of what it showed. PR Watch no longer writes `pulse.log`, and each check asks GitHub for less.

## v1.153.1 · 2026-10-12

### The review reads a fix your session sent as a diff
- **Fixed** Your session may fix a PR in a copy that PR Watch does not know. The review now reads the diff it sent
  with `reply … --diff`, so it can mark findings "fixed locally".
- **Fixed** A push of exactly that diff needs no new review. PR Watch checks it in its own clone when none of your
  folders has the push. The My PRs page never fetches for this.
- **Fixed** A folder your session worked in and removed since now shows as "gone", not as "not a clone".

## v1.153.0 · 2026-10-12

### The card names the ticket's criteria as the ticket does, and says when it has none

- **Changed** The criteria fold on a My PRs card now uses the ticket's own heading. You see "AC 2 of 3 met" for
  acceptance criteria and "Definition of done: 2 of 2 met" for another heading.
- **Changed** Each row shows the ticket's own words, with its verdict on the right. Numbers show only when the
  ticket has them, so each row of an unnumbered list has a bullet.
- **Changed** Under each row you see the file and line, then the test or "no test". A missed criterion with no code
  says "Not in the change".
- **Added** The fold ends with where the criteria came from, for example "From ABC-12 · Acceptance criteria".
- **Added** A ticket with no criteria says so: "ABC-12 has no acceptance criteria · checked against the
  description". The review no longer makes up criteria from the description.
- **Changed** A recheck keeps the heading the first review found, because only a review that reads the ticket may
  change it. If the ticket can't be read, the next review tries again.
- **Changed** The `pr-review` skill asks its private review for the same: the ticket's words, its heading, its key
  and whether it numbers them.

## v1.152.2 · 2026-10-12

### A review or a message from your session starts even when its text is long
- **Fixed** A long message from your session now reaches the review, and a review with a long prompt now
  starts. Before, tmux refused any text over about 16 KB as `command too long`, so nobody answered and no
  review started.
- **Changed** PR Watch now hands each new session its first text through a file, so tmux gets only a short
  command. The session still gets the whole text as its first message. This covers reviews, the review's
  answers to your session, Auto-fix and Start in my session.

## v1.152.1 · 2026-10-12

### Session lists show only live sessions, and two of one name show their folder
- **Fixed** A closed terminal tab's session no longer shows on a card as "on this ticket too", or in the session menu.
  Its Claude process stayed in its exit, and PR Watch still counted it as running.
- **Changed** Two live sessions with one name now show their folder, as in `API-12 · api-2`. In one folder, they
  also show when each opened.

## v1.152.0 · 2026-10-12

### The Everyone rule keeps to one line in a narrow Settings window
- **Changed** In Settings › Repos & rules, the Everyone rule now keeps to one line in a narrow window. Below about
  600 px of room, its note "Automatic review switch · Settings › Reviews" moves under the rule, at the right. Before,
  the rule squeezed into 3 lines beside it in a 760 px window. In a wider window nothing changes.
- **Added** A test: in a 760 px window, the Everyone rule takes one line and its note sits under it, at the right.

## v1.151.4 · 2026-10-12

### A skill in Your instructions only adds checks
- **Changed** A skill you add under Settings › Tickets › Your instructions now only adds checks, such as code and
  test style. PR Watch's own steps still hold: the plan, its questions to you, the branch, the push, the draft PR and
  Jira.
- **Fixed** A skill such as `ticket-workflow` that says "never push" no longer stops the draft PR. A decision record
  that differs from the ticket is still asked to you first.
- **Changed** A file or a text you add keeps its order: where two differ, the later one wins.

## v1.151.3 · 2026-10-12

### In Manual the status reads like every mode's: the last check's result and its age
- **Changed** In Manual the header's status now says the last check's result and its age, as every mode does:
  "OK · 14 h ago", or "no check yet". It no longer says "Manual · press Check now · last check …". The still hand
  stays in place of the ring, in the status's colour. The interval button says the mode.
- **Changed** After a failed check in Manual, the check's age follows its words, for example "Can't reach GitHub ·
  VPN?" then "3 h ago". When the header is short, the age goes first.
- **Changed** The menu-bar panel's state in Manual is the age alone, as in every mode: "2 min ago".
- **Fixed** The header keeps to one row in Manual. The old words put it on two rows.

## v1.151.2 · 2026-10-10

### A stuck finding points at the Session line instead of its own menu
- **Changed** A finding or check stuck for 20 min no longer has its own **Send to another session** menu.
  The session's name on the Session line is the one place to switch.
- **Changed** The stuck line now ends with "switch the session below", or "above" on a check, while another
  session of yours runs. **Open its window** stays.
- **Changed** Picking another session on the Session line sends it the stuck items at once, as the old menu did.

## v1.151.1 · 2026-10-10

### A session's name on a My PRs card is its own menu
- **Changed** On a My PRs card, the session's name is now the menu that switches it: "API-12 ▾ is on it".
  The same goes for "Auto-fix: started ABC-123 ▾'s session".
- **Changed** The menu starts with "Switch to:" and your running sessions, the ticket's first.
  Its last row is **Stop telling**, or **Tell again** once you stopped it.
- **Changed** With nobody told, the row says "2 findings wait for a session ▾". **Open terminal** stays a link beside it.
- **Changed** The **Tell another session…** menu and the **Stop telling** link are gone. Their messages now point at the name's menu.

## v1.151.0 · 2026-10-10

### Start in my session: your own Claude session on a ticket, from its row
- **Added** Settings › Tickets › **Start in my session**: pick one of your skills, such as `ticket-workflow`. Each
  row of My tickets then has a **⋯** menu with **Start in my session**.
- **Added** It opens your own Claude session on the ticket, in your folder of the repo. Its first prompt is "Use the
  ticket-workflow skill: let's work on ABC-123", and you drive it.
- **Added** The session has your settings and your permissions, with no guard. Its terminal opens on the page, and
  **Open terminal** in the same menu opens it again while it runs.
- **Added** PR Watch claims the ticket before your session opens, so its own session never starts there. The claim
  stays after your session ends: a ticket you began stays yours.
- **Added** A session that cannot open says why on the row, such as a repo with no folder of yours. Its claim goes
  again.

## v1.150.0 · 2026-10-10

### Your instructions, part 1: your own rules on top of PR Watch's skill
- **Added** Settings › Tickets has **Your instructions**: your own rules for PR Watch's session on a ticket. Add a
  file on your Mac, an installed skill, or text.
- **Added** Each one applies to every repo or to one repo. A repo's own come after every repo's, so they win where
  two differ.
- **Added** A change counts at once, with no **Save**. A text is kept as its own file in
  `<state folder>/instructions/`, never in `config.json`.
- **Added** At each start, PR Watch writes them to `instructions.md` in the ticket's folder, and the session reads
  that file first. A file is read again each time.
- **Added** A file or skill that is gone stops the start. The ticket's row says which one, with **Start** to try
  again.
- **Added** None of them lifts PR Watch's limits. A guard still refuses a merge, a push to main or another branch,
  and work in your checkout.
- **Added** On the phone the list only shows. You change it on the Mac.

## v1.149.0 · 2026-10-10

### Plan, Build and Ready, part 2: My tickets' flow has its switches, and Settings has Tickets
- **Added** At the top of My tickets, under its line, the flow: Plan, Build and Ready, each a switch, then "then
  My PRs: Review, Fix, Push, Merge". All three are off by default, and a name's hover says what its switch does.
- **Added** A switch turns at once, as My PRs' switches do. It is saved in `config.json`'s `tickets` block and named
  in the Activity log. `pr-watch-ctl.sh ticket-plan-on`, `ticket-build-on` and `ticket-ready-on` turn them too.
- **Added** Settings has a new section, Tickets, after My PRs. "Build by itself up to (points)" is 3 by default, and
  "Sessions at once" is 1 to 4, 1 by default.
- **Added** The tour has a stop for the flow, and one for each setting of Tickets.

## v1.148.0 · 2026-10-10

### Plan, Build and Ready, part 1: My tickets' flow runs by itself from config.json
- **Added** Nothing changes on the page yet: its switches come in the next part. Until then, each step is turned on in
  config.json's `tickets` block, and all are off by default.
- **Added** Plan (`auto_plan`) starts PR Watch's session on each To Do ticket of your active sprints that nobody is on
  and nothing blocks. It goes in the order of the rows.
- **Added** Sessions at once (`at_once`, 1 to 4, default 1) limits how many of those sessions plan or build. The
  tickets that wait say "Queued · 1st".
- **Added** Build (`auto_build`) says Build it for you to a plan that is ready, for a ticket of up to
  `build_max_points` points (3 by default).
- **Added** Ready (`auto_ready`) marks the draft PR ready for review. That happens once its private review leaves
  nothing open and every criterion of the plan is done.
- **Changed** Each step runs only inside the working hours. When a start of Plan's fails, Plan waits and tries that
  ticket again an hour later.

## v1.147.0 · 2026-10-10

### A ticket PR Watch builds has a card: answer its question there, follow its steps, or stop it
- **Added** Click the row of a ticket PR Watch's session works on, and its card opens under the row. Enter or Space
  opens it too.
- **Added** The card first says what happens and whose move it is, such as "It asks you one question before it plans
  the build. Yours to answer."
- **Added** The card shows the question, the steps from Read to Draft PR, the repo and why, and each acceptance
  criterion with its status.
- **Added** Type your answer and press **Send**, on the Mac or the phone. PR Watch tells the session through the
  messenger, and the row stops asking you.
- **Added** If Claude Code holds your answer for approval, the row says "Approve your answer in its session", and
  **Errors** says where to approve it.
- **Added** **Stop** ends the session but keeps its branch, worktree and plan. The row then says "You stopped it",
  and **Resume** goes on from the plan.
- **Added** **Open terminal** shows the session's window, on the Mac only. **Open in Jira** opens the ticket. On a
  phone, the card also has **Build it**.
- **Changed** The tour's My tickets stop now says to click a started ticket for its plan and questions.

## v1.146.5 · 2026-10-10

### Rebase, updates, settings and reviews move into plugins of their own

- **Changed** Nothing changes for you. Four parts of PR Watch now live in folders of their own: `bin/rebase/`,
  `bin/updates/`, `bin/settings/` and `bin/reviews/`.
- **Changed** Each folder has a small typed api, a README and its own fast tests. The tests use the test kit, so they
  need no install and no browser.
- **Changed** Three things every part needs moved into core. They are where this copy is (`core/installed.py`), git
  in PR Watch's own clones (`core/git.py`), and the locks that say what runs (`core/runlocks.py`).
- **Changed** `bin/update.py` went from 1,169 to 143 lines and keeps its command line. `bin/prwatch.py` went from
  2,217 to 1,881 lines, `bin/setup.py` from 1,561 to 1,388, and `bin/background.py` from 2,273 to 2,155.
- **Changed** The reviews moved in part. The queue, the starts and the sessions stay in `bin/background.py` for a
  next item.
- **Changed** The four parts' own tests take about 20 s together, plus pyright where this Mac has it.
- **Fixed** A git command given its own login no longer fails when the clone's login names the same setting. The
  command's own login now wins.

## v1.146.4 · 2026-10-10

### A story's dev session gets a checkout of every PR it is told about
- **Fixed** The session Auto-fix starts for a story now works on each PR of the story in that PR's own folder.
  Before, it had a folder of its first PR only, and kept reading that PR.
- **Fixed** Before PR Watch tells that session about another PR, it makes a worktree of that PR's branch at
  `checkouts/.dev/<repo>-<PR>`. The message's first line names that folder.
- **Changed** The session's guard now lets it write in that worktree and push to that branch, with no restart.
  A session started before this release still has its first folder only.
- **Changed** A worktree that cannot be made says why in the message, and is tried again 10 min later. It goes when
  its PR is merged or closed.
- **Changed** The `pr-fix` skill now says to work in the folder the message names. It no longer answers `not-mine`
  for another PR of its story.

## v1.146.3 · 2026-10-10

### An answer on a merged PR is refused and names the open findings

- **Fixed** A session that answers or claims a merged or closed PR is now refused, and nothing changes. Before, its
  `ack` on a merged PR left the findings told on the ticket's other PRs unanswered.
- **Changed** `pr-watch-ctl.sh ack`, `not-mine`, `reply` and `claim` on a PR merged or closed exit 1. They print where
  the ticket's open items are, for example "api #193 is merged. Open for API-3937: #195 f1–f4, #196 f1 f2."
- **Changed** The PR's own review, replying from its window, is told only that the PR is merged and nothing changed.
  `unclaim` stays allowed.

## v1.146.2 · 2026-10-10

### PR Watch's own sessions may always run its own command, and one held by a prompt says so on its card
- **Fixed** A session PR Watch starts may now always run `pr-watch-ctl.sh`, so its answers never wait on a
  prompt. Auto-fix's session and the one Start on a ticket opens get it allowed at start, whatever your settings
  say.
- **Changed** A session held by a prompt in its window now says so on its card. Its items say "Waits for your
  approval in its window", with **Open terminal** for a session PR Watch started.
- **Changed** That card needs your call, and you get one notification for the prompt, even when it holds several
  PRs.
- **Fixed** While the prompt holds the session, it gets no reminder, nothing turns red, and Auto-fix does not take
  the PR from it. Before, the cards said "Stuck 49 min" for a session that waited for you.
- **Changed** Once you answer the prompt, the 10 and 20 minutes count again from then.

## v1.146.1 · 2026-10-10

### An opened card at the end of My PRs keeps space under it
- **Fixed** In My PRs, an opened card at the end now has 10 px of the list under it, as at its sides.
  Before, the card's edge sat on the list's own edge. The card's space ran out through the list's bottom; the list
  now keeps it (`display: flow-root` in `dashboard/ui/minerow/minerow.css`). A folded last row and the Merged list
  look as before.
- **Fixed** An opened card's bottom bar, with Auto-fix, Auto-push and Review now, sits 14 px over the card's edge, as
  at its sides. It had 10 px.

## v1.146.0 · 2026-10-10

### Start on a ticket, part 5: a story's subtasks in order, and a stop before the push

- **Added** Start on another subtask of a story waits while PR Watch's session works on the story. Its line says
  "Waits for ABC-11's PR".
- **Added** Once that PR is merged or closed, the next subtask starts by itself after a check. The one that blocks
  others goes first, then Jira's order.
- **Added** Before it pushes the draft PR, PR Watch asks Jira whether the ticket is still yours. Reassigned, Done
  or out of its sprint: the session stops and keeps its work.
- **Added** That line says why: "Stopped before the push: reassigned to Ana".
- **Changed** A second Start on a story is no longer refused: the subtask waits its turn.
- **Changed** `pr-watch-ctl.sh step <KEY> pr` exits 3 with "Stop: …" for a ticket no longer yours.

## v1.145.2 · 2026-10-09

### The tests of the cards' read pass again
- **Fixed** Nothing changes for you, only tests. Six tests in `test_mainci` and `test_minechecks` failed with
  `AttributeError: module 'cardread' has no attribute 'behind'`, and so did `test_pulsecards`.
- **Fixed** v1.132.4 moved the red line of a branch behind its base into `bin/myprs/`. Three copies of the tests'
  read of the cards still swapped out the old name, so they broke.
- **Changed** The four copies of that read, one more in `test_decisions`, are now one, `tests/repocards.py`. The next
  move changes one place.

## v1.145.1 · 2026-10-09

### The page's size guard passes again
- **Fixed** Nothing changes for you, only a test.
  `test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before` failed on `v1.144.0`. The page
  measured 969580 bytes against the kept 969488.
- **Fixed** The 92 extra bytes were one code comment, added in `v1.142.3` beside the merged list's ×. The page
  sends every comment to the browser. The comment is gone, and the × keeps its readable grey.

## v1.145.0 · 2026-10-09

### Start on a ticket: PR Watch plans it and builds it after your Build it
- **Added** My tickets has **Start** on a To Do ticket nobody is on. PR Watch then starts its own Claude session for
  it, in its own clone, never your checkout. A second Start on a story it already works on is refused for now.
- **Added** The session plans one test per acceptance criterion. The line says where it is, such as "Asks you: …" or
  "Plan ready · 4 criteria". A start that failed says why; a session that ended has **Resume**.
- **Added** **Build it** tells the session to build. Then PR Watch moves the ticket from To Do to In Progress in Jira,
  its one write there. The line then shows "Building · tests, 3 of 4 criteria" and "Draft PR #201 · private review".
- **Added** Settings › Reviews › Model per review has a new row, "Implementing a ticket", Opus by default. Activity
  counts these sessions in the week's models.

## v1.144.1 · 2026-10-09

### The gh call guard passes again
- **Fixed** Nothing changes for you, only a test. `test_architecture.Ratchet.test_gh_runs_only_from_the_github_module`
  failed on `v1.144.0` with 11 calls against 7.
- **Fixed** The four extra were not calls. They were word lists the guard's own tests expect, such as
  `["gh", "pr", "merge", "1"]`, in `bin/guard/tests/test_shell.py`.
- **Changed** The `gh` and clock counts now leave out a plugin's own tests, as they already left out `tests/`. The
  kept counts stay at 7 and 43.

## v1.144.0 · 2026-10-09

### My tickets says who is on each ticket, and you can claim one
- **Added** Each line of My tickets says who is on the ticket. It shows your PR, your Claude session, your claim or
  your `WORK.md`. It also shows a teammate's PR, or a branch on origin with the key: "Branch ABC-123-void on origin".
- **Added** `pr-watch-ctl.sh claim-ticket <KEY>` says you are on a ticket, for the ticket board or any tool. The line
  then says "You claimed it". `unclaim-ticket <KEY>` lets it go.
- **Added** PR Watch's own session on a ticket you claimed stops before its next step. Its branch, worktree and plan
  stay as they are. A story's claim holds its subtasks too.
- **Added** After each read of Jira, the next check looks for branches with your tickets' keys in every watched repo.
  A repo that does not answer keeps the branches found before.

## v1.143.0 · 2026-10-09

### Start on a ticket, part 2: a guard holds PR Watch's own sessions to their limits
- **Added** PR Watch's own session that fixes your PR now runs under a guard. It never merges a PR or writes to
  Jira, whatever a finding or a comment says.
- **Added** It pushes only to the PR's branch on origin, and overwrites only with `--force-with-lease`. It never
  deletes a branch.
- **Added** It writes only in its worktree and the temp folder. A refused step tells the session why, and it goes on.
- **Added** The session that implements a ticket you start gets the same guard, with its ticket's folder and branch.
  That session comes in a later part.

## v1.142.6 · 2026-10-09

### Fixed a failing test of the app's plugged-in features
- **Fixed** Nothing changes for you, only a test. `test_the_errors_feature_is_plugged_in` failed since `v1.125.0`
  because the pulse page added its address `POST /api/pulse/visit`. The test now expects that address too.

## v1.142.5 · 2026-10-09

### The README fits its 130 lines again
- **Fixed** Nothing changes in the app, only the docs. The README had grown to 133 lines, over the 130 its test
  allows. `test_docs.Docs.test_the_readme_is_short_and_the_details_are_in_docs` failed since `v1.140.0`.
- **Changed** The README keeps the short words; the details are in the docs. How a folded row lights up under the
  mouse is now in Cards and My PRs.

## v1.142.4 · 2026-10-09

### The tour's help page links back to the README again
- **Fixed** Nothing changes for you, only a help page and two tests. Since `v1.126.0`, the tour's page in
  `docs/using/tour/` had its links back on line 5. `test_each_page_says_what_it_covers_and_links_back_to_the_readme`
  and `test_every_part_of_the_dashboard_has_its_page_and_its_picture` look for them in the first 4 lines, so both
  failed. The links are on line 4 again.

## v1.142.3 · 2026-10-09

### The × on a merged PR's line is easy to read again
- **Fixed** The × at the end of each line in a merged list was too pale to read. Since `v1.132.10` it took the
  mockup's faint grey, at a contrast of 2.5 to 3.7 where text needs 4.5. It now has the grey of the line's other
  words.
- **Fixed** Nothing changes in My PRs' flow, only a test. Since `v1.137.3`
  `test_the_gallery_shows_every_state_of_every_component_in_every_theme` counted the line between two switches as
  cut text. That line reaches the next switch on purpose, so the check now measures each box without it.

## v1.142.2 · 2026-10-09

### Fixed a failing test of the Push step in My PRs' flow

- **Fixed** Nothing changes for you, only a test.
  `test_push_follows_fix_in_the_flow_and_off_hides_every_card_s_auto_push` failed since v1.134.2.
  It looked for the Fix step in the old flow row, before each step got its own box.
  It now finds the step before Push, and the greyed Push, in those boxes.

## v1.142.1 · 2026-10-09

### Fixed the opened card's test, which could not run

- **Fixed** Nothing changes for you, only a test.
  `test_an_opened_card_is_in_named_parts_on_its_own_surface_with_a_caret` failed since `v1.140.0` with a
  `SyntaxError`. A line of the test sent `}})` to the page, so the page could not read the test's script. It now
  sends `})`, and every script of the test parses.
- **Fixed** The test's own description now says what it checks: no steps fold and no "review done" on the review's
  line.

## v1.142.0 · 2026-10-09

### Start on a ticket, part 1: the pr-implement skill and the commands it reports with
- **Added** Nothing changes on the page yet. A new skill, `pr-implement`, installs with the others. It holds PR
  Watch's rules for building a ticket you start.
- **Added** The session that follows it reads the ticket and the reference repos, and picks one repo. It plans each
  acceptance criterion with its test, and asks you when unsure. Only after your yes does it build and open a draft PR.
- **Added** That session reports with two commands: `pr-watch-ctl.sh step <KEY> read|plan|planned|build|test|pr`
  and `ask <KEY> "<question>"`. PR Watch keeps them in the ticket's folder beside its `plan.md`, for the ticket's row
  and card.

## v1.141.1 · 2026-10-09

### A skill's helper file no longer writes into the app
- **Fixed** Nothing changes for you, only a test and a helper file. `test_nothing_it_runs_writes_into_the_app` failed
  since v1.140.0. Run on its own, `skills/writing-std/references/readers.py` saved a `__pycache__` folder inside the
  app. It now turns Python's cache off first, as `fetch.py` beside it does.
- **Changed** The quick check `test_every_script_turns_the_cache_off_before_it_imports_ours` now covers the skills'
  scripts too. It names such a file and line in a second, before a release.

## v1.141.0 · 2026-10-09

### My tickets: your Jira tickets, one line each

- **Added** A new tab, **My tickets**, after **My PRs**, lists your Jira tickets that are not done, one line each.
  A line shows the key, the title, the status, the points, the priority and what happens now. The menu-bar panel
  has no such tab.
- **Added** Each active sprint has its own heading, such as *"Sprint 42 · ends Wed 14 Oct · 9"*. The next sprints
  and the backlog fold under **Later**, closed until you open it. A ticket in a closed sprint only goes under
  **Later**.
- **Added** A ticket that your PR names says *"PR #194 · on My PRs"*, and the link opens that PR's card. A ticket
  that one of your Claude sessions works on says *"Your session is on it"*. A click on a line opens the ticket in
  Jira.
- **Added** PR Watch reads Jira after a check, at most every 5 minutes, and at once when you open the tab with an
  older read. It never writes to Jira. It finds the sprint and the story points fields by their kind, so a site
  without points hides that column.
- **Added** Without a Jira login the tab says *"Connect Jira to see your tickets."*, with a button to Settings,
  **Jira & references**. When Jira does not answer, the tab keeps the last read in grey and says when Jira failed.
  The Errors panel shows the failure too.
- **Added** On a phone, a line keeps the key, the title and what happens now.
- **Changed** The tab spans both columns of the page, because a ticket's line needs the room. Its own code loads
  only when you first open it, so the page stays small.
- **Changed** The setup page's Jira check now goes through the same Jira connection as **My tickets**. Its answers
  stay the same.

## v1.140.0 · 2026-10-09

### PR Watch's own session takes a PR when your session is silent or gone
- **Changed** With a PR's Auto-fix on, PR Watch's own session now takes the PR when your session has not answered
  for 10 minutes.
- **Changed** It also takes the PR 10 minutes after your session on the ticket ended. Before, the card asked which
  session was next, and nothing happened meanwhile.
- **Added** The card says why: "PR Watch's own session fixes this: no session of yours answered in 10 min".
- **Added** A teammate's comment alone now starts PR Watch's own session when nobody is on the ticket.
- **Changed** Your session is told the PR is taken when it claims or answers later. **Tell another session…** on the
  card gives the PR back to it.
- **Changed** With Auto-fix on, your session gets no reminder at 10 minutes: PR Watch's own session takes the PR
  instead. With Auto-fix off, the reminder stays.

## v1.139.0 · 2026-10-09

### The session Auto-fix starts follows PR Watch's own fix skill
- **Changed** When no session of yours is on a PR, the session Auto-fix starts now follows PR Watch's own rules.
  It no longer uses your own skills or workflow, which are tied to your folders.
- **Added** A new skill, `pr-fix`, comes with PR Watch and installs with the review skills. It says where to look,
  what to check and how to push one PR of yours.
- **Changed** Without `pr-fix` installed, Auto-fix starts no session, and the card says why as a call. Install it in
  ⚙ Settings → Re-run setup → Extras.

## v1.138.3 · 2026-10-09

### The page's size guard passes again
- **Fixed** Nothing changes for you, only a test. `test_the_dashboard_loads_no_more_code_than_before` failed since
  v1.137.3: the page was 256 bytes over its kept size.
- **Fixed** Two items grew the page and did not raise its kept size. My PRs' one-row flow added 311 bytes of notes,
  the tour's Reviewing now example 141. The pulse page's fix saved 196.
- **Changed** `tests/architecture.json` now keeps 965386 bytes, and `DECISIONS.md` says why in each item's rule. The
  first failure, on v1.131.4, was 157 bytes: a later raise took it in.

## v1.138.2 · 2026-10-09

### The Sessions sheet says again what each live session is doing

- **Fixed** Each live row on the Sessions sheet says its state again, such as "running" or "idle, open until it
  answers your session". Since v1.83.0 these rows showed only when the session started.
- **Fixed** A check meant for one case hid the state. It stops a gone window's row from saying "its window is gone"
  twice, but it also matched rows with no reason at all. It now acts only on rows with a rogue reason.
- **Fixed** `test_a_sessions_row_that_owes_your_session_an_answer_names_no_time` failed since v1.126.0 because of this.
  The code was wrong, not the test. A new test also checks the running row and the gone window's row.

## v1.138.1 · 2026-10-09

### The pulse page keeps to one component per file
- **Fixed** Nothing changes for you; the pulse page looks and works as before.
  `test_architecture.Components.test_one_component_per_file_in_its_own_folder_and_no_shadow_dom` failed on `v1.126.0`.
  The pulse page (`v1.125.0`) drew five components from `ui/pulse/pulse.js`, and the rule allows one per file.
  Its rows and sections are now plain templates, and the page itself stays the one component.
  The page draws the same HTML as before in all its states.

## v1.138.0 · 2026-10-09

### The writing rules name the standards they come from
- **Added** Each rule of the `writing-std` skill now names the standard behind it. The skill's new `references/`
  folder keeps those standards, about 565 KB in all.
- **Added** Markdown copies of the parts the rules use, from five guides. They are the Google and Microsoft
  style guides, the GOV.UK style guide, the US Federal Plain Language Guidelines and Diátaxis.
  Each folder's `SOURCE.md` gives the official address, the date, the version and the licence.
- **Added** ASD-STE100 and ISO 24495 may not be passed on, so their folders say only where to get them, with our
  own summary. The reading grade's folder gives its formula.
- **Added** `references/fetch.py` fetches the copies again and says what changed. It stops when a source moved or
  changed its licence. Run it only where the skill is built, never in an installed copy.

## v1.137.9 · 2026-10-09

### The panel's doc links to "Quit the app" again
- **Fixed** Nothing changes for you, only a link in the docs.
  `test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists` failed since v1.122.13 with
  `'the-control-bar' not found`. That release put the header on one row and dropped the heading "The control bar".
  "Quit the app" now sits under "Check now and Power". The menu bar panel's doc still linked to the old heading. It
  now points at `#check-now-and-power`. The test's assertion stays. A scan of all 34 docs pages found no other
  broken link.
- **Fixed** The header picture's caption no longer names a control bar under the header. It now lists the one row.

## v1.137.8 · 2026-10-09

### Fixed a failing test of the page's frame

- **Fixed** Nothing changes for you, only a test. `test_the_page_shell_draws_the_frame_and_its_tabs` failed since
  `v1.122.13`. It still looked for **Check now** and the interval in a bar of their own, under the header. That
  release put them in the header, after the status, on purpose. The test now checks them there.

## v1.137.7 · 2026-10-09

### The tour's Reviewing now example shows its stage bar

- **Fixed** The tour's Reviewing now stop now shows the review's stage bar under its example card. Since `v1.122.13`
  that card drew no bar.
- **Fixed** The example now carries the mark of a lock read from GitHub (`liveLock`), as a real card does. A test
  checks its stages and steps.

## v1.137.6 · 2026-10-09

### Fixed a failing test of a reviewing card's steps

- **Fixed** Nothing changes for you, only a test.
  `test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends` found no grey part for a
  skipped step in the card's bar. Since `v1.122.13` that bar shows only while a review runs. The test's PR had a lock
  but no sign that a review ran, which real data never has. Its PR now has both. Its assertions stay.

## v1.137.5 · 2026-10-09

### Fixed a failing test of folded bands after a reload

- **Fixed** Nothing changes for you, only a test. `test_each_band_folds_at_its_heading_and_stays_so_after_a_reload`
  failed with `ReferenceError: state is not defined`. `v1.123.0` added it, and it was never run. After a reload it
  read `state` before the new page had made it. It now waits until `state` exists, as the Pulse page's tests do. Its
  assertions stay.

## v1.137.4 · 2026-10-09

### Fixed a failing test of a red check's pass on your own PR
- **Fixed** Nothing changes for you, only a test. `test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix`
  failed since `v1.122.20`. That release put a note on each run's attempts after "not this PR", inside the same
  brackets. The test expected the bracket to close right after those words. It now checks the words alone. Its check
  for your own PR had stopped catching anything, and now catches the old words again.

## v1.137.3 · 2026-10-09

### My PRs' flow stays one row down to 300 px
- **Changed** In My PRs, the switches Review, Fix, Push and Merge now stay in one row in any window 300 px wide or
  more. Every phone keeps the row. Before, a window under about 590 px put them one per row. Under 300 px they
  still stand one per row.

## v1.137.2 · 2026-10-09

### Fixed a failing test of which tests a changed file runs
- **Fixed** Nothing changes for you, only a test. `test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it`
  failed since `v1.122.0`. That release added `test_mainci`, which imports `bin/ghreads.py`. So a change to that file
  now rightly runs `test_mainci` too. The test expected only `test_ghreads`. It now finds the tests that import the file
  by their text. It also checks one test that only the import rule finds.

## v1.137.1 · 2026-10-09

### Three Tell another session tests pass again

- **Fixed** Nothing changes for you, only tests. Since `v1.117.0`, a test of picking a session of another ticket
  called a press that no longer exists, `minethread.switch`. It now presses it as the page does, through
  `minethread.TELLS`.
- **Fixed** The tests' card helper put your other sessions in the new `claimed` slot, so the menu's list stayed
  empty. It now names each slot, as the page does. Two more tests of that list pass again.

## v1.137.0 · 2026-10-09

### A folded row lights up a little under the mouse
- **Added** A folded row on My PRs gets a faint wash under the mouse, so you see that a click opens it. Its › turns
  from grey to the text colour, and the lines over and under the row fade. An opened card does not change.
- **Added** A long band's one-line rows light up the same way.
- **Changed** One-line rows and band headings show the arrow, not the hand, as every plain control in PR Watch does.

## v1.136.4 · 2026-10-09

### The rule grid's tooltip is never cut by its pane
- **Fixed** In Settings, the tooltip of a cell on the right of **Effective settings** now shows whole. It was cut
  mid-word at the edge of the pane.
- **Changed** The grid's tooltip now shows under its cell, or above it when the window has no room. It always stays
  inside the window, as the "?" tooltips do.
- **Changed** A scroll or `Esc` hides the grid's tooltip. Moving to a cell with `Tab` still shows it.

## v1.136.3 · 2026-10-09

### The code's size guard passes again
- **Fixed** Nothing changes for you, only how the code is laid out.
  `test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small` failed since v1.120.5,
  because seven files had grown past their limits.
- **Changed** Four big files shrink, because one part of each moves into a file of its own. The app's icons go to
  `app/Icon.swift`, and `conflict-start` goes to `bin/conflictstart.py`.
- **Changed** Which lines of a check are news goes to `bin/eventnews.py`, and the verdict line of `start-pass` goes
  to `bin/passverdict.py`. The limits of the four files in `tests/architecture.json` go down with them.
- **Changed** Three new files over 400 lines are split by job. The card's telling line and its buttons go to
  `bin/tellcard.py`, and what PR Watch says by itself in a thread goes to `bin/threadsays.py`.
- **Changed** The tests of posting a reply to a teammate's comment move to their own file, `test_posts.py`.

## v1.136.2 · 2026-10-09

### Your session pushes the settled fixes without asking you, when Auto-push is on
- **Changed** With a PR's **Auto-push** on, your session pushes the settled fixes without asking you first. PR
  Watch's word to push now says the switch is your yes.
- **Changed** Your session asks you only when what is staged is not what the review read, or when a test fails.
- **Fixed** A PR sat with its fixes settled and staged while its session asked "Fold and push now?". A word from PR
  Watch alone was not your yes. The same message also said "do not commit or push yet", and now it says only "push
  now".

## v1.136.1 · 2026-10-09

### Every list on the page opens PR Watch's own list, as wide as its widest choice
- **Changed** The Errors, Logs and Activity filters, the lists in Settings and Model per review now open PR Watch's
  own list, not the system's. It is as wide as its widest choice and opens upward when there is no room below.
- **Changed** A finding's mark, a teammate's comment's mark, "Send to another session" and "Tell another session…"
  open the same list. Up, Down and Enter pick, Esc closes it, and typing narrows the list.
- **Changed** "Tell another session…" and "Send to another session" keep their words after a pick. A row you cannot
  pick, such as "No other Claude session of yours runs", shows in grey.
- **Changed** An open list now moves with its box when lines load above it. The time fields and the setup page still
  use the system's list; they move next.

## v1.136.0 · 2026-10-09

### An ack names the comment it was told, not findings already fixed
- **Fixed** A session that acks with no id now takes only what is still open. Before, it took findings settled long
  ago, and the card looked stuck.
- **Fixed** A teammate's comment told to your session is now an id it can ack, such as `c14701`. The timeline then
  says "said ack on c14701".
- **Added** Under that comment, the card shows who is on it: "API-12 is on it · 3 min". A "not mine" shows there
  with its reason.
- **Changed** A settled finding keeps its answer and its time. An ack with no id and nothing open is refused, and
  the reply lists the ids the session can name.

## v1.135.1 · 2026-10-09

### The header's tests know today's parts

- **Fixed** Nothing changes for you, only tests. Four header tests failed since look A put Check now, the interval
  and Power in the header. They now name every part in page order, with Power last at the right edge.
- **Fixed** The wrapped header's test lets Check now lead the second row when a watching session widens the title.
  It checks that the buttons sit packed at the right and the line sits midway before Power.
- **Fixed** The test of long statuses expects one row from 1160 px for "Can't reach GitHub · VPN?" with an update
  waiting. The Pulse link took the room at 1100 px.
- **Changed** The Manual status has a test of its own, skipped until the maintainer answers the waiting question.
  Today that status puts the header on two rows at every width.

## v1.135.0 · 2026-10-09

### A finished review is one line on its card; What it did opens its steps in a panel
- **Changed** After a review, its card keeps one line: "✓ Reviewed in 6 min · 6 steps · 61 actions". The six step
  lines and the table of every action are gone from the card.
- **Added** What it did, at the right of that line, opens a panel over the page. Every step is on the left. The step
  you pick shows every action on the right, in the order they ran, with why under each.
- **Added** In the panel, PR Watch's own bookkeeping shows in faint grey, never hidden. No list is cut with "and N
  more". Only the right side scrolls; the steps stay in view.
- **Added** Click a step, or press ↑ or ↓, to pick it. Esc or Close closes the panel. On a phone the steps sit above
  the actions.
- **Changed** On a My PRs card the same line ends the Review part, with the review's facts after it. "review done"
  is no longer said beside it.
- **Changed** A finished review now keeps every action it took, not the first 15. The panel also says the head it
  read, when it ended and how long it took.

## v1.134.2 · 2026-10-09

### My PRs' flow sits in one row
- **Fixed** My PRs' flow fits in one row again in a window about 600 px wide. Before, its words wrapped onto 2 or 3
  lines, the switches sat at uneven heights and the lines between them were short stubs.
- **Changed** The flow now has four equal columns, each a switch with its name under it, on one line. A line joins
  each switch to the next one: green when both are on, dashed grey otherwise.
- **Changed** The words under the names are gone. Point at a name, or move to it with Tab, to read what the step
  does.
- **Changed** Narrower than 560 px, the flow still shows one step per row, now with names only.

## v1.134.1 · 2026-10-09

### A full review can no longer open a page in your browser

- **Fixed** A full review can no longer open a page in your browser. Its list lets it run any `gh` command, and
  nothing refused `--web`. No review had done it yet.
- **Fixed** A full review now may not run `gh browse`, nor `--web` or `-w` on gh's PR, run, repo and issue reads.
  A reopened review is refused them too. `gh run list -w` still runs: there it picks a workflow.
- **Changed** Each review and pass now runs with `GH_BROWSER=true`. So any other way to ask gh for a page opens
  nothing.

## v1.134.0 · 2026-10-09

### My PRs' opened card in named parts, on its own surface, with a › on each row
- **Changed** An opened card on My PRs now shows where each part starts. It sits on a darker surface of its own,
  a little in from the band's sides.
- **Changed** Under its sentence comes one line, then each part with its name on the left: Branch, Open, Session,
  Checks, Merge and Review. A part with nothing to say stays out.
- **Added** A › before each title points right on a closed row and down on an opened one. A click on the row still
  opens or folds it.
- **Changed** A finding starts with its severity and where it is, then what is wrong. A major finding's severity is
  amber now.
- **Changed** A check's name opens its page on GitHub, so "Details on GitHub" is gone. With every check green,
  Checks says how many passed.
- **Changed** The grey status line is gone. The review's facts sit on its steps line, such as "6 steps done · at
  4f1c2a0 · Opus · questions until 14:41". "review done" and what starts the next review are inside that fold.
- **Changed** On a phone, each part's name is a heading above it.
- **Changed** The tour's My PRs chapter now shows the ›, then all the parts' names, then Open, Checks and Review.

## v1.133.2 · 2026-10-09

### Pulse has a way back to the dashboard
- **Fixed** Pulse starts with a blue **‹ Dashboard** link, before its title. A click shows the dashboard again, on
  the tab you had. Before, Pulse filled the Mac app's window with no way back.
- **Fixed** In the Mac app, **View → Dashboard** (`⌘1`) now leaves Pulse too. Before, it did nothing there.

## v1.133.1 · 2026-10-09

### A conflict pass no longer reads back its own comment
- **Fixed** Errors no longer shows a refused step after a conflict pass posts its suggestions. The pass read the
  PR's last comment with `gh api` to check it went whole. Its list has no `gh`, so Errors asked you to send the step
  to whoever keeps PR Watch. Now `conflict-end` prints the comment's link and says it holds the whole file, so the
  pass has nothing to read back.
- **Fixed** `conflict-end` says "the earlier one deleted" only when that delete worked.

## v1.133.0 · 2026-10-09

### The Everyone rule's note stays inside its row
- **Fixed** In Settings › Repos & rules, the Everyone rule's note "Automatic review switch · Settings › Reviews" no
  longer runs past its row. When the row has no room for both, the note moves under the rule, at the right.
- **Fixed** This showed on a phone and in a narrow Settings. Rule lines in a 760 px window already wrap since
  `v1.132.5`.
- **Added** Two tests. In a 760 px window, nothing in Rules is cut. On a 320 px phone, every part of a rule stays
  inside its row.

## v1.132.13 · 2026-10-09

### A rule's words open our own list, as wide as its widest choice
- **Changed** In **Settings › Repos & rules**, each word of a rule opens a list of PR Watch's own, not the
  system's. The list is as wide as its longest name, so a long login or group shows whole.
- **Changed** A rule's author and a group's **+ add a GitHub login** show the same list under the field as you
  type. Press ↓ to light a name, then Enter to pick it.
- **Changed** Typing narrows a word's list. ↑ ↓ move, Enter picks, Esc closes the list and leaves Settings open.
- **Changed** Near the bottom of the window the list opens upward. Past about 10 names it scrolls.
- **Fixed** The author list no longer cuts names to the width of the field, as with "bayv" and "Dani".

## v1.132.12 · 2026-10-09

### The header stays one row while a check runs

- **Fixed** The header no longer breaks onto two rows while a check runs. When the row is short, the status drops its
  second part first, such as `· again right after`. Its tooltip still says it.
- **Changed** When room is short, the countdown (`next in 40 s`) now goes before Buy me a coffee's words. A header
  already on two rows stays so while a check runs, so the buttons do not jump.

## v1.132.11 · 2026-10-09

### A new finding with an old id shows only its own replies
- **Fixed** On your own PR's card, a new finding that reuses an old id no longer shows the replies about the
  earlier one. Say `f1` was fixed and left the review's record, and a later pass named a new finding `f1`. Its
  thread showed "Fixed: f1, please read it", written hours before the new finding existed. Now its thread starts
  empty and shows only the replies written after it.

## v1.132.10 · 2026-10-09

### Merged today is the last part of My PRs, with no box of its own
- **Changed** In My PRs, **Merged today** now sits under a thin line at the end of the band, with no box around it.
  Its heading has the size of a row, and **Clear all** and **Delete merged branches…** are plain blue links.
- **Changed** Each merged PR is one line: the title first, then the repo in bold, the number, who merged it and
  when, then ×. For example: `payments #192 · you · 11:46`.
- **Changed** On **All**, the **Merged today** list is a band like the others, with no border, and the same heading
  and lines.

## v1.132.9 · 2026-10-09

### A private pass can no longer open a page in your browser

- **Fixed** A private pass can no longer open a page in your browser. Its list let it run `gh pr view` and
  `gh run view`, and nothing refused their `--web` (`-w`). No pass had done it yet.
- **Fixed** `--web` and `-w` are now refused on each gh read that has them, also bundled, such as `-cw`.
  `gh run list -w` still runs: there it picks a workflow.
- **Changed** The failing-check pass now uses the same rules, so a bundled `-cw` or `-vw` no longer gets through.

## v1.132.8 · 2026-10-09

### What's new wraps a long name inside the dialog
- **Fixed** In What's new, a long test name or path in a note now breaks onto the next line. The dialog keeps its
  width and no longer scrolls sideways. Before, a name like `test_a_features_file_runs_its_own_tests_…` pushed the
  note past the right edge and cut each of its lines.
- **Fixed** The same holds in Earlier releases and in the update dialog's list of commits. The dialog still grows
  with the notes, then scrolls up and down.

## v1.132.7 · 2026-10-09

### A PR row shows no steps; its review's result joins the review line
- **Changed** A PR row no longer draws the five review steps under it. They show only in Reviewing now, and on a row
  of your own PRs while its review runs.
- **Changed** The review line under a PR now holds the review's result: "review of f467d3f · yesterday 20:02 · 2
  findings". Findings are amber, "Nothing found" is green, and a review that stopped early is red.
- **Changed** The result shows while automatic review handles the PR, as the old Result step did.
- **Changed** A review session that stopped early now says "review ended", not "review done".
- **Changed** The review line sits a little lower under the row, in slightly smaller text, as in the accepted mockup.

## v1.132.6 · 2026-10-09

### A new finding no longer takes the id of a fixed one
- **Fixed** On your own PR's card, a new finding no longer shows the talk about a fixed one. Say `f2` was the
  highest id and was fixed. The next pass named its new finding `f2` too, and the replies about the old `f2` showed
  under it. Now the new finding is `f3`.

## v1.132.5 · 2026-10-09

### A rule's author list shows each name whole

- **Fixed** In Settings › Repos & rules, the list that opens under a rule's author now shows each login and group
  whole. Before, the list was only as wide as the word, so a long name like "backend-release-owners" was cut.
- **Changed** While you type an author, its box is as wide as the longest name in the list. In a narrow window it
  takes at most the whole line. When you leave it, the word is as wide as before.
- **Fixed** In a narrow window, a rule's settings now wrap one by one inside the row. Before, "· approval … ·
  conflicts … · checks …" stayed on one line and ran past the edge.

## v1.132.4 · 2026-10-09

### My PRs becomes a plugin, part 1: the red line, the ticket's criteria, the text pass and Auto-fix
- **Changed** Nothing changes for you. Four parts of My PRs now live in one folder, `bin/myprs/`. They are the red
  line of a PR behind its base, the ticket's criteria, the short pass on a PR's text and each PR's Auto-fix.
- **Changed** The folder has its own typed api, README and tests. pyright finds no fault in it. The private review's
  record, its passes and the My PRs card move in the next three parts.
- **Changed** The red line asks GitHub through `github.once` in `bin/core/github.py`: one try, as before. Its tests
  need no install and no Chrome. They were not timed, because builders run no tests.

## v1.132.3 · 2026-10-09

### Settings' Groups show each group's whole name

- **Fixed** Settings › Repos & rules › Groups shows each group's whole name. Before, a name was cut at 70 px, so
  "backend-dotnet" read "backend-d".
- **Changed** The names now take one column as wide as the longest name. It grows as you rename a group, up to a
  third of the row. A longer name ends in "…" and shows whole when you point at it.
- **Changed** The member list starts at the same column, open or closed.

## v1.132.2 · 2026-10-09

### The review reads your fix when your clone has another branch checked out
- **Fixed** The review now reads a fix your session committed on the PR's branch, even when your clone has another
  branch checked out. Before, it read PR Watch's own copy at the old head and said "no change".
- **Fixed** An old copy of the PR's branch is never read as your fix. That is a copy behind the reviewed head, or one
  that never held it.
- **Changed** When no folder holds new work, `localreview.py read` names each folder it looked at and where the PR's
  branch sits there.

### Health is a plugin: its checks and the list of Claude Code sessions in one folder
- **Changed** Nothing changes for you. The health check, Claude Code's login check and the list of Claude Code
  sessions now live in one folder, `bin/health/`. It has its own api, README and tests.
- **Changed** The watcher's start while paused moved to `bin/pausedstart.py`. `outside()`, which runs another
  program and never fails for it, moved from `bin/prwatch.py` to `bin/core/commands.py`.
- **Changed** Health's api is typed. Its own tests fail a function without types and run pyright, a Python type
  checker, on its modules. pyright runs on this Mac only and never ships.
- **Changed** Health's tests need no install and no Chrome. They were not timed, because builders run no tests. The
  pyright check alone took about 1 s.

### The conflict comment ends with its suggestions

- **Changed** The comment that suggests how to fix a PR's conflicts with main now ends with the suggestions. Its last
  line named pr-watch and the commits it was made for.

## v1.132.1 · 2026-10-09

### A PR found when you add a repo says its review starts at its next push

- **Fixed** A PR that PR Watch found when you added its repo now says `review: from the next push (repo just
  added)` on its card. It said `review: auto`, but the first look at a new repo reviews nothing by itself. A push
  or any new event on the PR brings back what your rules say. **Review now** still starts its review at once.

## v1.132.0 · 2026-10-09

### The menu-bar panel has its own short tour
- **Added** The menu-bar panel now explains itself, in the desktop app. Its tour lights Power, how often it checks,
  Check now and the state, one at a time.
- **Added** Each tile gets a stop: Your turn, Reviewing, Queued and My PRs. The tour picks the tile, so its list
  shows under it. An empty list shows an example row.
- **Added** Then come the switches, the menu's rows and Quit. The tile you had picked comes back after, and closing
  the panel ends the tour.
- **Added** The panel takes its tour once by itself, at its first open after the setup. **Take the Tour** offers it
  again as the chapter **Menu-bar panel**: the panel opens under the icon and starts it.
- **Changed** A browser's menu of chapters has no **Menu-bar panel** row, since a browser has no menu-bar panel.

## v1.131.4 · 2026-10-09

### post-replies can post a reply twice: it trusts the last read, not GitHub, for a reply of yours already there
- **Fixed** Your session's reply to a teammate's comment is never posted twice. Before, `post-replies` trusted the last
  check's read, so a reply your session posted since then would have gone up a second time.
- **Changed** **Post** on a My PRs card and `post-replies` now read the comment's thread on GitHub just before they
  post. If a reply of yours is there already, they post nothing and say so, and the card shows the comment answered.
- **Changed** If a teammate commented after your session's word on the comment, its draft is not posted either. The
  comment waits for a new word from your session.
- **Changed** After Auto-push's push, the message to your session names only the comments that still have no reply of
  yours on GitHub. If none is left, no message goes.
- **Changed** `post-replies` ends with `0` when nothing was left to post. It ends with `1` only when GitHub refused a
  reply, or a reply may not have landed.

## v1.131.3 · 2026-10-09

### The tour's Settings chapter has a stop for every setting
- **Changed** The tour's Settings chapter now stops at every setting, in the order you see them. Each section
  starts at its heading, then walks each setting in it. It still saves nothing.
- **Changed** In Repos & rules it also stops at each group of rules, at Add rule, at Effective settings and at
  Groups.
- **Changed** The last stops follow the screen: Search, the sidebar's foot, then the Save bar. Before, the Save bar
  came before the foot.
- **Changed** On a phone, the stops at Search, the foot and the Save bar show the list of sections.
- **Fixed** A stop in Settings stays in view when a part above it is drawn late, such as the Effective settings grid.

## v1.131.2 · 2026-10-09

### A step a private pass is told not to use, such as git grep, is filed in Errors as a gap in its list
- **Fixed** In Errors, a refused `git grep`, `grep`, `cat`, `ls` or `find` of a background pass is now info, not a
  warning. Its hint says there is nothing to add: the Grep, Read or Glob tool does the same. Before, it asked you to
  send the step to whoever keeps pr-watch. A step the list really lacks is still a warning.
- **Changed** A private pass is told to search with the Grep tool, also in the ticket and the review records.

## v1.131.1 · 2026-10-09

### A skill clash right after an update runs the new skilltalk against the old messenger, and fails after the message went
- **Fixed** The session that edited a skill now gets one question about a clash, also right after an update. Before,
  the watcher ran the new skill step with the old messenger, in the start that installed the update. It failed after
  the question went, so the next start would send it again.
- **Changed** After an update changed the code, the watcher runs the skill step at its next start, on the new code.
  A clash is marked as asked before its question goes, so a later failure never sends it twice.

## v1.131.0 · 2026-10-09

### A My PRs card says which check still runs and since when
- **Fixed** Your PR's card now says when a required check still runs. Before, it looked green while Merge waited, and only a muted "waits for checks" hinted at it. Now the row says "Waits for test", with a blue mark, and "running since 17:24" under it.
- **Added** With Merge on and nothing else to wait for, the row adds "then Merge merges it". When Merge waits for more, it says "approved" if the PR is approved.
- **Added** Two or more checks say "Waits for 2 checks", with their names under it.
- **Added** Opened, each such check has its own line. It says since when it runs, how many other checks passed, and has a **Details on GitHub** link.
- **Changed** Merge's line names the check, for example "waits for test (running since 17:24)".
- **Changed** A check GitHub does not require changes nothing on the card, and a failed check shows as before.
- **Added** The tour's My PRs chapter has a stop for the check that runs.

## v1.130.0 · 2026-10-09

### The tour's Panels and menus chapter opens each one, walks it and closes it

- **Added** The tour's chapter 3, **Panels and menus**, now opens each panel and menu in turn. It shows each part,
  one card each, and closes it before the next.
- **Added** First the header's, left to right: the interval menu with your working hours, What's new, Themes, then
  Notifications and Power. Then the links: Logs, Check for updates, Activity, Sessions and Errors.
- **Added** The tour presses nothing. It runs no check and no update, never shuts down and saves no setting. It
  only reads.
- **Added** An empty list shows one example row, tagged Example: an event, an action, a session or an error.
- **Changed** While the tour shows a panel, nothing in it takes a click or a key. The card waits until the panel's
  list is read.

## v1.129.1 · 2026-10-09

### A background review can read the OpenAPI spec pages to quote a rule
- **Fixed** A background review can now read the OpenAPI spec pages on `swagger.io` and `spec.openapis.org`.
  Before, Claude Code refused it, so the review cited a rule from memory and asked the author to confirm.
- **Changed** The review's instructions now say the rest of the web is off. The review cites any other spec by its
  name and section.
- **Fixed** When a session is refused a web step, Errors now shows the page address or the search words. Before, it
  showed only `WebFetch`.

## v1.129.0 · 2026-10-09

### The tour's My PRs chapter walks a PR of yours from top to bottom
- **Changed** The tour's My PRs chapter now opens the My PRs tab and walks it from top to bottom. It starts with
  the tab, Auto-rebase and the flow. Then it shows one PR of yours: its row, its findings and who owns each, its
  steps, Auto-fix and Review now. Last come your merged PRs.
- **Added** With no open PR of yours, the chapter shows an example PR with two findings, tagged Example.
- **Changed** When the chapter ends, the tab you were on comes back. This also happens when you go to another
  chapter.

## v1.128.0 · 2026-10-09

### The components page test passes again

- **Fixed** Nothing changes for you, only the components page (`/gallery`) and its test.
  `test_the_gallery_shows_every_state_of_every_component_in_every_theme` failed since v1.116.0.
- **Fixed** The page drew Rules 340 px wide, while Settings draws it 694 px wide. So every rule line looked cut.
  Rules, its groups and its grid now show at 694 px.
- **Fixed** Your merged PRs in My PRs now show at a phone's width, so their titles fit as they do there.
- **Fixed** A rule held while you drag it sits 14 px to the right on purpose. The test no longer counts that as a cut.
- **Fixed** The Pulse view draws two sections of its own. The test now counts only the page's own sections.
- **Added** A test checks that the components page draws Rules as wide as Settings does.

## v1.127.0 · 2026-10-09

### The tour's Main page chapter goes over the whole page in reading order
- **Changed** The tour's first chapter now covers the whole main page, in the order you read it. It starts with the
  title and the header, from left to right.
- **Changed** Next come the tabs and the links on their row: **Logs**, **Check for updates**, **Activity**,
  **Sessions** and **Errors**. They sit beside the tabs, so the tour shows them there instead of last.
- **Added** Then it goes down the PRs: Your turn, one card and its buttons, each band, and Merged today. Last come the
  review queue, Repos and Recent.
- **Added** Each band has its own stop. A band with no PR shows an example band in its place, tagged **Example**.

## v1.126.0 · 2026-10-09

### The tour runs in chapters, with one short line per card
- **Changed** The tour now runs in chapters: Main page, My PRs, Panels and menus, and Settings. Each card has a title
  of up to 4 words and one line of up to 15. The menu-bar panel gets its own chapter in a later release.
- **Changed** **Take the tour** in Settings and **Take the Tour** in the app's menu open a menu of the chapters. Click
  a row to start that chapter, or use ↑, ↓ and Enter.
- **Changed** Inside a chapter, the stops follow the page from top to bottom and from left to right. A chapter's last
  card offers **Next:** with the next chapter's name, and **Done**.
- **Changed** The first setup ends in the first chapter, Main page.
- **Added** The stop on the PR bands shows an example card when Your turn is empty, so you never see a bare heading.

## v1.125.1 · 2026-10-09

### The card no longer shows a past closing time while the review owes your session an answer
- **Fixed** A review that owes your session an answer stays open past its time. Its card said "review done · open
  for questions until 10:30" at 12:00. It now says "review done · open until it answers your session".
- **Fixed** The Sessions sheet's row says "idle, open until it answers your session" instead of a time.
  `background.py list` says the same.
- **Fixed** A closing time on the card now counts from your session's last message to the review, as the window's
  close does.

## v1.125.0 · 2026-10-09

### A live pulse page for a second screen
- **Added** A **Pulse** link in the header opens a live page with no buttons, at `#pulse`. Keep it open on a second
  screen.
- **Added** On top, what moved since you last opened the dashboard on this Mac: "Since 09:10 3 new · 5 pushed · 1 went
  red". A click on a word lists its PRs. Before your first visit of the day, it counts from your working hours' start.
- **Added** Left, every move of today, newest first: "api #312 approved by you · 17:31". Right, one line per repo with
  main's CI, "main red since 14:02 · 4 open · 1 red", and the 3 PRs waiting longest.
- **Added** A click on a line opens its card in the dashboard. On a phone the parts stack in one column. The tour
  and `docs/using/pulse` describe it.

## v1.124.1 · 2026-10-09

### Old replies no longer wait on a review's new findings with the same id

- **Fixed** A review's new findings no longer wait for an answer because of old replies. A new review can give a
  new finding an old id, such as f1. The clock then read your session's replies about the earlier f1 as owed on the
  new one. It nudged the review at once and turned the card red. Now a reply counts only for the finding it was
  about.
- **Fixed** The same holds on your session's side. When the earlier f1 was sent to your session, or it answered
  with `ack` or `not-mine`, the new f1 no longer inherits that.
- **Changed** The reminder to the review now quotes your session's messages that wait. Before, it named only the
  ids, and a new review window could not see the messages.

## v1.124.0 · 2026-10-09

### A review can read a file inside a dependency jar
- **Fixed** A background review can now check what the library version the service pins really ships. Before, it
  was refused `unzip -p` on the jar, and told the author it could not confirm the point.
- **Added** `jarentry.py <jar> [<entry>]` prints one file of a jar in `~/.m2/repository`, or lists the jar. Both the
  review's and the private review's lists and prompts name it, and the `pr-review` skill says when to use it.
- **Changed** It reads only a jar under `~/.m2/repository`, and `unzip` stays off both lists.

## v1.123.0 · 2026-10-09

### Long bands fold to one line per PR by themselves
- **Added** You can fold each band of PRs at its heading. Click the heading or **Fold** at its right. A folded band
  shows its count, "nothing needs you" where that is true, and **Show 9** to open it again.
- **Added** Each band stays as you left it, also after a reload. Quiet and Not reviewed start folded, as before.
- **Added** Reviewing now, Author's turn, Quiet and Not reviewed show one line per PR once they hold more than 4 PRs.
  They also do so when the PR column is narrow, such as on a phone or in a window under about 1050 px.
- **Added** A line shows the title, the repo and number, the state and the time. Click a line to open its card in
  place, and click the card's row to make it a line again. Your turn and Ready for your approval keep two lines.
- **Changed** A notification or a link to a card in a folded band opens that band until the next reload. Next's
  round does the same once, and a fold after it holds.
- **Added** The tour has a stop for the fold.

## v1.122.29 · 2026-10-09

### A reopened review window saves the push it was told to read
- **Fixed** The review answering your session can now save what it read in your push. Before, a reopened review window
  was handed a push to read. Then its findings file was refused, because a review of that same push waited in the
  queue. Now that file goes through while the window reads. Its record takes the queued review of that push off the
  queue. A newer push stays queued and runs after it.
- **Changed** `threadread.py start` no longer hands out a push whose findings file would be refused. It says why
  instead, for example "A newer review of this PR ran at 13:50". Every other change from a reopened window stays
  refused while a newer review runs, waits or ran since.
- **Fixed** A new window that answers your session is no longer taken for an older one. It opens when the review's own
  session cannot come back, so the reviews before it are older than it.

## v1.122.28 · 2026-10-09

### The review answers about a teammate's comment your session fixed

- **Fixed** The review's answer about a teammate's comment now reaches your session, "ready to push" included.
  Your session fixes the comment locally and the review reads that work. The review now answers with the comment's id,
  such as `c14628`. Before, `pr-watch-ctl.sh reply` refused every id when the review had no findings of its own.
- **Changed** A reply from your session that names a comment's id now says to use `pr-watch-ctl.sh comment`
  instead. Your session's word on a comment goes only there.

## v1.122.27 · 2026-10-09

### A private review may list a repo's CI runs

- **Fixed** A private review of your PR can now check what its description says about past CI runs, such as
  "failed 3 of the 8 runs". It was refused `gh run list`, so it skipped that claim and filed an Errors record.
- **Changed** Its list of allowed GitHub reads now names `gh run list` too. It still runs only reads, nothing that
  changes a run.

## v1.122.26 · 2026-10-09

### The check for personal or company words passes again
- **Fixed** Nothing changes for you, only the examples in a skill. The full suite's check for personal or company
  words failed on the writing-std skill since `v1.112.0`.
- **Changed** The writing-std rule on writing in a colleague's language gives neutral examples now: build, release,
  deploy and merge. Its point stays: the team's words are never translated.
- **Changed** A sample repo in the rules gallery is now named `billing`, in place of a company word the check also
  caught.
- **Fixed** No new test: the check in `tests/run.sh` is the test. It found these two lines before and finds none now.

## v1.122.25 · 2026-10-09

### Fixed a failing test of the log while GitHub can't be reached
- **Fixed** Nothing changes for you, only a test. `test_once_then_every_30_min_then_recovered_once` failed since
  `v1.115.0`. That release pauses PR Watch when GitHub can't be reached, and writes one line to the log when it
  pauses. The test did not expect that line. It now expects it once, right after the first failure, on the test's
  own clock.

## v1.122.24 · 2026-10-09

### The Logs, Errors, Sessions and What's new sheets, the tour and the menus look like the page
- **Changed** The Logs sheet's tabs look like the page's tabs. Each day is a heading, such as **Today**, no longer small grey capitals.
- **Changed** Every row in **Logs** and **Activity** looks like a row of **Recent**. Its icon is plain, with no tinted box, and faint lines split the rows.
- **Changed** **Activity** and **Sessions** page with ‹ 1 2 ›, as **Recent** does. **Sessions** said **Previous** and **Next** before.
- **Changed** **Health** in the **Errors** sheet and each version in **What's new** are headings in the title font.
- **Changed** The menus, the tour's card and the messages at the bottom are flat, with no shadow.

## v1.122.23 · 2026-10-09

### Fixed a failing test of which tests a change runs
- **Fixed** Nothing changes for you, only a test.
  `test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards` failed since
  `v1.115.0`. That release added the pause feature, which uses the errors feature. So a change to the errors
  feature now also runs the pause feature's tests, as it should. The test now finds such features by itself and
  expects their tests too.

## v1.122.22 · 2026-10-09

### Fixed a failing test of the menu-bar icon after the pause came back
- **Fixed** Nothing changes for you, only a test.
  `test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual` failed since `v1.115.0`.
  That release greys the icon while GitHub or Claude can't be reached, and its tooltip says so.
  The test still said the word "paused" must not appear in the app.
  It now checks the new grey and tooltip, and that no Pause button or pause badge comes back.

## v1.122.21 · 2026-10-09

### The review can answer your session about a finding a newer pass recorded as fixed
- **Fixed** The review's answer about a finding now reaches your session, also when a newer pass has recorded that
  finding as fixed meanwhile. Before, `pr-watch-ctl.sh reply` refused that answer with "no finding f2; its findings:
  none", so your session never got it.
- **Changed** When the command refuses an id it does not know, it now lists the fixed findings too, for example "its
  findings: none; fixed: f1, f2".

## v1.122.20 · 2026-10-09

### A failing check's pass says "slower since" a commit when a timing test climbs, and shows every attempt of main's runs
- **Fixed** A failing-check pass no longer calls a timing test flaky when its number climbs run after run. It
  reads the same number in main's earlier runs. Then its verdict says "slower since" the commit where the number
  started to climb, with the numbers, for example `850 → 5090 ms`.
- **Fixed** The pass now shows every attempt of each of main's runs, for example "attempt 1 failure, attempt 2
  failure, attempt 3 queued". Before, it showed only the newest attempt, so a run that failed twice read "queued".
- **Changed** The pass calls a check flaky only when the same commit went red, then green. It never suggests that
  you move a failing test out of the required job.
- **Changed** `checks-log <run>` gives the whole log of a run that failed nothing, so the pass can read a timing
  test's number on a green run. `checks-log <run> --attempt <n>` reads an attempt before the newest.
- **Fixed** A verdict that says "never flaky" no longer makes PR Watch run the check again.

## v1.122.19 · 2026-10-09

### My PRs say what each PR waits for, and Settings looks like the page
- **Changed** An opened row of **My PRs** starts with one sentence. It says what the PR waits for, on whom, and how
  its checks stand, for example "2 open findings wait for API-12. Checks green."
- **Changed** A closed row says what it waits for under its state, such as "waits for API-12" or "waits for an
  approval".
- **Changed** The row of the session on a PR says "API-12 is on it". You see when it claimed the PR when you point
  at it. PR Watch's own guess still says "API-12 · picked by PR Watch".
- **Changed** The list that picks another session is now called **Tell another session…**. It was **Change
  session**.
- **Changed** Settings and every dialog are flat, with the same corners and spacing as the sections of the page.
  Their titles and the Settings headings use the title font, and faint lines split the rows.

## v1.122.18 · 2026-10-09

### The stage ring's blue dot sits in the ring's centre in the app
- **Fixed** In the app, the blue dot now sits in the centre of a card's stage ring. Before, the ring sat
  about half a pixel to the right of its dot. The ring, the dot and the dot's glow are now drawn as one
  picture, so they cannot drift apart. The glow looks as before.
- **Changed** Two tests replace the old one, which compared boxes. One checks that the ring, the dot and its
  glow are one picture. The other measures the drawn pixels at twice the size, with the ring at a whole, a half
  and a quarter pixel. Both run in Chrome, because the tests cannot run the app's own engine.

## v1.122.17 · 2026-10-09

### The theme menu and Settings' Mode look as their accepted pictures
- **Fixed** The theme menu and Settings' theme part now look like the pictures you accepted, `themepick-accepted.png`
  and `themesettings-accepted.png`. Before, the menu was clearly different.
- **Fixed** Each theme's modes are one joined group. The lines between them run its full height, and the mode in force
  fills its whole part in the theme's blue. Before, it was a green pill with short lines.
- **Fixed** A theme's swatch in the menu is wide, 30 × 22 px, with its Light half beside its Dark half. Before, it was
  a 26 px square. A thin edge keeps a white half visible on a light page.
- **Changed** The menu uses the picture's sizes: a 13 px name, an 11.5 px hint and 12 px modes. Settings' Mode is a
  little larger, 12.5 px.
- **Changed** Settings' theme tiles show a 56 × 34 px swatch on a darker tile. The chosen tile's ring takes the focus
  colour.
- **Changed** The GitHub swatch is plain white and blue, as in the pictures, without the green line.

## v1.122.16 · 2026-10-09

### My PRs as rows, each finding on one line
- **Changed** My PRs is one surface with its heading inside. **Auto-rebase** shows its words, then its switch. The
  flow of Review, Fix, Push and Merge sits under a faint line, with no box around it.
- **Changed** Each PR of yours is a row, as on the other tabs. You see its title, the repo, number and size, a mark
  with the state's words, and the time. A click on the row opens it.
- **Changed** An opened row lists its open findings under **Open**, one line each. Each line shows the severity,
  what is wrong, and where. A blue › with words opens the fix, the mark, **Copy as prompt** and the replies.
- **Changed** The review's facts, its session and what was sent or pushed share one muted line. The buttons come
  last, on one line. The review's stages show only while the review runs, as in Reviewing now.

## v1.122.15 · 2026-10-09

### A failing-checks pass reads a whole failed log from a file
- **Fixed** A failing-checks pass no longer lands in Errors when it wants a run's whole failed log. Claude Code
  refused `gh run view <run> --log-failed --repo …` saved with `>`, because the pass may run that command only as
  written.
- **Changed** The pass now runs `watch-prs.py checks-log <repo> <pr> <session> <run> --whole`. It saves the whole
  failed log in the pass's own folder and prints the file's path, so the pass can search the log there. The pass's
  instructions name only this way to get a whole log.

## v1.122.14 · 2026-10-09

### When your lower PR merges, the PR above it moves onto main and its note says "merged"

- **Fixed** When your PR that another one of yours is built on merges, Auto-rebase now moves the upper PR onto main.
  It first runs `gh pr edit <n> --base main`, then moves only that PR's own commits. Before, GitHub Enterprise
  deleted the merged branch and left the upper PR on it. That PR kept the deleted base, showed `DIRTY` and got no
  CI.
- **Changed** The note on that PR says "merged", not "rebased": "#152 merged; rebased on main `20b8045`. This PR's
  diff is unchanged." A PR already on main only gets the new base.
- **Changed** A PR that follows the PR it is built on now says "Rebased on #73 `6a8e0a4`, which is now on main
  `20b8045`. This PR's diff is unchanged."
- **Changed** A PR on someone else's open PR keeps its base. So does a PR whose base branch is not deleted after
  the merge, such as `develop`.

## v1.122.13 · 2026-10-08

### PRs as rows, a bigger Reviewing now and the header on one row
- **Changed** Each band on the main page is one surface, with its heading inside. Each PR is a row in it, with no
  coloured edge. The row shows the title with the repo, number and author under it, then why it is here, then when
  it last moved.
- **Changed** A mark before the reason says whose move it is. An amber dot needs you, a blue dot is being reviewed,
  a red diamond waits for the author to fix, and a hollow ring waits.
- **Changed** Failing checks, Stale main, conflicts and a change request are plain words under the reason, not
  boxes. Each still opens its page on GitHub.
- **Changed** Reviewing now writes what the review does in large letters, such as "Looking for problems in 12
  files". Under it, one bar shows the five stages, and the Review part shows its six steps. What the review waits
  for is on the last line.
- **Changed** A card's buttons are plain blue links under its row, with no dark strip around them. The `⋯` menu is
  at the right end. This is the same on My PRs.
- **Changed** The header is one row: the title, the status, **Check now**, the interval, then the buttons and Power
  at the right end.
- **Changed** Review queue, Repos and Recent are each one surface. Each queue sets its workers with − and +. The
  Repos heading counts the repos, and Recent pages with ‹ 1 2 › on its heading.

## v1.122.12 · 2026-10-08

### The interval menu fits a narrow phone again
- **Fixed** On a screen about 320 px wide, the working hours' times now sit under "Working hours" in the interval
  menu. Before, they stuck out of the menu and the page scrolled sideways. Wider screens look the same.
- **Fixed** `test_pages.Pages.test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone` failed since `v1.108.0`.
  That release put the times on one row with the switch, which needs about 318 px. A 320 px screen leaves 270.
  The row now wraps when it is too wide, and the test also checks that nothing sticks out of the menu.

## v1.122.11 · 2026-10-08

### Buttons show the arrow again, not the hand
- **Fixed** Buttons show the arrow again, not the hand, as in a Mac app. This is in the merged list's "more" fold,
  the theme menu, Settings' Theme and the rules. It is also in the owner's actions on a card.
- **Fixed** `test_native.Served.test_the_hand_is_for_links_only` failed since v1.108.0. Four items from v1.108.0 to
  v1.117.0 set `cursor: pointer` in six parts of the page. The decision "PR Watch feels like a Mac app" gives the
  hand to links only, so the test stays.

## v1.122.10 · 2026-10-08

### The test of the app's plugged-in features knows Merge's settings
- **Fixed** Nothing changes for you, only a test. `test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in` failed
  since v1.108.0. That release plugged in Merge, which adds its own `auto_merge` block to `config.json`, off by
  default. The test still expected only the `errors` block. It now expects both. Merge added its block on purpose, so
  the code stays as it is.

## v1.122.9 · 2026-10-08

### The panel's doc links to "Quit the app" again
- **Fixed** Nothing changes for you, only a link in the docs.
  `test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists` failed since v1.108.0 with
  `'the-controls-row' not found`. That release renamed the header doc's heading "The controls row" to "The control
  bar". The menu bar panel's doc still linked to the old heading, so its "Quit the app" link landed nowhere. It now
  points at `#the-control-bar`, the heading above "Quit the app". The doc, not the test, was wrong: the test's
  assertion stays. A check of all 33 docs pages found no other broken link.

## v1.122.8 · 2026-10-08

### The picker's menu is back in the components gallery
- **Fixed** Nothing changes for you: the menu under the picker worked on the dashboard and the panel.
  `test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows` failed since v1.108.0 with a `TypeError`.
- **Fixed** That release named a helper in the menu's code `part`. It hid the shared `part()` that puts each component
  in the gallery, so the menu had no `draw`. The helper is now `caretPart`.
- **Fixed** In the gallery the menu has the panel's 280 px size again, with nothing cut. The dashboard's larger size now
  applies only under the control bar's picker (`#everyMenu`).
- **Changed** The gallery test now checks that every component named with `part("…")` shows in the gallery.

## v1.122.7 · 2026-10-08

### The Jira skill's new script leaves no cache folder in the app
- **Fixed** Nothing changes for you, only how a skill script loads. `test_nothing_it_runs_writes_into_the_app`
  failed since v1.107.1, which added the Jira skill's `jira-create.py`. That script loads `jira-comment.py` beside
  it, so Python saved a `__pycache__` folder inside the app. It now turns that off first, as every other script does.

## v1.122.6 · 2026-10-08

### The Logs page of the docs links back to the README again in its first lines
- **Fixed** Nothing changes for you, only a docs page. `test_each_page_says_what_it_covers_and_links_back_to_the_readme`
  failed since v1.106.0. That release made the intro of `docs/using/logs/README.md` longer, so its link to the README
  moved to line 5. The test looks at the first 4 lines. The intro is now shorter and the link is on line 4 again.

## v1.122.5 · 2026-10-08

### Fixed a failing test of a teammate's comment after your reply is posted
- **Fixed** Nothing changes for you, only a test.
  `test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result` failed since
  `v1.107.0`. Once your reply is posted and nothing else is open, the card turns green and folds. The test read the
  folded card and found no comment rows. It now checks that the card folds, then opens it and reads the "replied" line.

## v1.122.4 · 2026-10-08

### New fonts, smaller switches, plain tabs and flat cards
- **Changed** Titles use Ubuntu Sans and all other text uses Noto Sans. Both come with the app, so they work
  offline and show Cyrillic names too. The menu-bar panel keeps the Mac's font and its own switches.
- **Changed** Every switch is smaller. It is green with a soft glow when on, and grey when off.
- **Changed** Section headings are no longer in capitals, and their count is grey. "Your turn" is no longer orange
  and "Ready for your approval" no longer green. The tabs are plain words, a green line marks the open one, and
  their counts are amber.
- **Changed** Cards, panels and buttons lie flat, with no shadow under them. Every theme gets this look from its own
  colours. The PRs as rows, My PRs and Settings follow in later releases.

## v1.122.3 · 2026-10-08

### A failing-check pass may list a workflow's runs, see a run's summary and read git log in its folder
- **Fixed** A failing-check pass now reads what it was refused, so Errors no longer lists those four reads.
  On 2026-10-07 a pass was refused a workflow's runs, a run's summary and `git log`, and went on without them.
- **Changed** The pass has two new commands. `watch-prs.py checks-runs <repo> <pr> <session> <workflow>` prints
  the workflow's last 15 runs on every branch. `watch-prs.py checks-summary <repo> <pr> <session> <run>` prints a
  run's jobs, its failed steps and their annotations.
- **Changed** The pass may run git's reading commands, such as `git log` and `git show`, in its own folder. Its
  prompt says to write them without `-C`. gh's `--web` stays refused, because it opens a browser.
- **Changed** `checks-start` now names each check's workflow file, such as `code-quality.yml`. The pass gives that
  name to `checks-runs`.
- **Changed** A private review and a failing-check pass now refuse git's `--output` and the other refused options
  also when they are quoted.

## v1.122.2 · 2026-10-08

### A failing-check pass may read its PR's branches and checks, and Errors names the pass
- **Fixed** A failing-check pass can now read its PR's base branch, head, merge state and checks. Before, its
  list refused `gh pr view <n> --repo <owner/repo> --json` with those fields, so the pass had to guess them.
- **Fixed** A step a background session is refused now names its own pass in Errors, as in "Failing-check pass
  of api #74: a step was refused". Before, every pass was called "Background review of", so the hint pointed at
  the wrong list.
- **Changed** A clean pass now closes only the refused steps of its own kind in its repo. An update still closes
  them all.

## v1.122.1 · 2026-10-08

### A pass's own folder starts at the PR's head
- **Fixed** Reviews now read the PR's own files. Each pass folder started at the commit PR Watch's copy of
  the repo was cloned at, often weeks old, so a review read old code.
- **Fixed** The folder now starts at the PR's head, fetched first. When the head cannot be fetched, it starts
  at today's main, and the pass is told so.
- **Changed** `start-pass` and `self-start` print a `folder:` line. It says whether the folder holds the PR's
  files, and points to `gh pr diff` when it does not.

## v1.122.0 · 2026-10-08

### PR Watch reads main's own CI in each repo
- **Added** Nothing changes on the page yet. At each check, PR Watch now reads main's own CI in each repo: green,
  red or running. When main is red, it keeps which check failed, its page, and since when main is red.
- **Added** `pulse.log` now gets a line when main goes red, with the failing check, and one when it is green again.
  A run again does not count as green.
- **Changed** Each check makes one more GitHub read per repo. An unchanged main does not count against your GitHub
  limit. When the read fails, main keeps its last state and says what failed.

## v1.121.0 · 2026-10-08

### PR Watch keeps a log of what moved
- **Added** Nothing changes on the page yet. At each check, PR Watch now writes each move it finds to `pulse.log`
  in the state folder. A move is a PR that is new, pushed, reviewed, approved, merged or closed, or whose checks
  went red or green again. Your own PRs count too.
- **Added** Each move is one line, written once, also after a restart. Lines older than 14 days go. The log is a
  file of its own, apart from `events.log`, so no line in it can start a review. The coming pulse page reads it.
- **Changed** Each check now also reads the reviews of your own PRs, to know who approved them. An unchanged answer
  does not count against your GitHub limit.

## v1.120.6 · 2026-10-08

### A PR's findings never go to a session named for another story
- **Fixed** A PR's findings no longer go to a session named for another story, even one on the PR's branch.
  Before, the first session on the branch got them, though its name was another story's label.
- **Changed** A session named for the PR's story now goes first: its key, the PR's key, or its label. The label is
  the name after the key in the ticket folder's `WORK.md` title, as `UPL-018` in `# ABC-120 — UPL-018: Retry`.
  A session already chosen keeps the ticket, unless it is named for another story. A session that claimed the PR,
  or one you gave it, always stays.
- **Changed** The session Auto-fix starts is now named with the story's label, as `UPL-018 · Auto-fix`. A story
  with no label keeps its key in the name, as before.

## v1.120.5 · 2026-10-08

### A private review may list its own record folder
- **Fixed** A private review on My PRs can now list the files in its record folder with `ls`. Before, Claude Code
  refused it, so the review went on without the list of its earlier files.
- **Changed** A private review session now starts with its record folder, `<state_dir>/self-review/<repo>`, as one of
  its own folders. Claude Code runs a read-only command like `ls` only inside the session's own folders. Writing there
  still needs its rule on the session's list, as before.

## v1.120.4 · 2026-10-08

### A failing-check pass no longer reads the PR back to check its words
- **Fixed** Nothing changes for you, only one refused step less in Errors. A failing-check pass read its own section
  back with `gh pr view … --jq ".comments[-1].body"`. Claude Code refused it, because that pass may not read the PR
  with `gh`. The quoted `[-1]` was not the cause: a full review runs that same call.
- **Changed** `checks-end` now prints the section as it was posted. The pass's prompt says so, and says not to read
  the PR with `gh`.

## v1.120.3 · 2026-10-08

### Your merged PRs use the same one-line list as others' on All
- **Changed** Your PRs merged in the last day now sit at the end of My PRs in the same list as others' on All.
  Each takes one line: the repo, the title, then "#89 · you · 17:39" and **×**.
- **Changed** Your list has its own **Clear all** and **Delete merged branches…**, and folds what merged before
  today. They act only on your list, never on the one on All, and the other way round.
- **Changed** The violet cards and the folded "Merged" group are gone. A line's button says **Delete branch**, as on
  All. The tour and Settings say so.

## v1.120.2 · 2026-10-08

### A finding you marked Not relevant stays settled when a review leaves it out

- **Fixed** A finding on your own PR that you marked Not relevant or Left as is now stays on the card with its mark.
  Before, a new review that did not name it again counted it as fixed. It then dropped off the list the next review
  reads, and that review raised it again as new.
- **Fixed** The count after a review no longer says "1 fixed" for such a finding. A review that finds it gone names
  it in `"fixed"`, and only then does it count.

## v1.120.1 · 2026-10-08

### Self-start prints each earlier finding whole

- **Fixed** A review of your own PR now reads each earlier finding whole. `self-start` cut each one at 160
  characters with no mark, so a session read half a finding and took it for all of it.
- **Fixed** The acceptance criteria rows it prints are whole too. A recheck that wrote a row again from the cut text
  saved it cut.

## v1.120.0 · 2026-10-08

### Next takes you through the PRs that wait for you, one at a time
- **Added** **Next ›** on a card goes through the PRs that wait for you, one at a time, on the same cards.
  It starts on the first card of Ready for your approval, or on a card a notification opened.
- **Added** The order is Ready for your approval, then Your turn, each oldest first. The card you are on is lit and
  says where you are: "2 of 5 · then Your turn".
- **Added** **Skip** and **Open on GitHub** sit beside the lit card's own buttons. Next and Skip change nothing on
  GitHub.
- **Added** A PR that leaves the list on the way is passed over, and a new one joins the end. Only an approval or a
  review the server took is counted.
- **Added** After the last PR comes "Nothing left", with how many you approved, reviewed and skipped, and **Back to
  the list**. Choosing All or another repo's tab ends the round.
- **Changed** The tour has a new stop for Next, under More.

## v1.119.1 · 2026-10-08

### A red required check on your PR is yours to fix
- **Fixed** On your own PRs, the failing-check pass no longer says "not this PR, re-run". A red required check is
  yours to fix, even when another PR broke it.
- **Changed** Its verdict names the fix, in this PR or in its own small PR that you rebase this one on. `checks-end`
  refuses a verdict that only says to re-run, and the pass writes it again.
- **Changed** A check is flaky only when one commit went red, then green. A flaky test still gets a fix.
- **Fixed** A new failure on the same commit now gets a new pass, for example a third attempt that fails on another
  test. Before, the pass read only the first failure.
- **Changed** The line under the check on the My PRs card no longer says "the choice is yours". The message to the
  PR's session and Copy as prompt say the check is yours to fix.
- **Changed** Others' PRs keep the old verdicts and one pass per check and commit.

### Review comments say the way out again, only where the review approves by itself
- **Changed** Where the review approves by itself, each comment ends again with one line: "Wrong or disagree?
  Resolve this thread and the review won't hold back its approval for it."
- **Changed** PR Watch decides it, not the review: the start of each pass gives the line, or none on Comments only,
  with the approval yours, or for a PR into another branch.

## v1.119.0 · 2026-10-08

### Each rule answers one question, and the switches are the lowest rule of their kind
- **Changed** Each rule in Settings › Repos & rules now answers one question: how are these PRs reviewed? It has four
  answers: Full review, Comments only, Only when you ask and Not reviewed.
- **Changed** Only when you ask means no review starts by itself, but Review now still runs one. It replaces a
  switch that is off, so "Auto review off" and "Not reviewed" no longer read alike.
- **Changed** A repo's Auto review switch is now the last line of Each repo. Every rule you write on that repo wins
  over it, whether the switch is on or off.
- **Changed** The Automatic review switch and Settings › Reviews are now one line, the last of Everyone. Picking
  Only when you ask there turns the switch off.
- **Added** A locked line that never decides says so in amber, for example "the rule above wins for every ops PR".
- **Changed** With Automatic review off, Review now still runs, also on your own PRs. Before, it was refused.
- **Changed** Under a switch that is off, Review now runs at the level the switch gives when on. So Comments only
  stays Comments only, and Not reviewed stays Not reviewed.
- **Changed** Your `config.json` reads as before. The one change: a rule on a repo now wins over that repo's switch.
  A rule may set `review_level` to `ask`.

## v1.118.1 · 2026-10-08

### Stop telling holds: nothing more goes to that session
- **Fixed** After **Stop telling**, nothing about the PR reaches that session until you pick it again. Before, a
  **Send to my session** press or turning **Auto-fix** on still sent it the findings.
- **Changed** A Send press while you stopped telling the session now asks which session gets the findings. Pick one in
  **Change session**, or choose **Tell it again**.
- **Fixed** The stop also holds at the session's next prompt, and after `/clear` gives the session a new id.
- **Fixed** A session you stopped telling gets no reminder, and its items do not turn red or notify you. After **Tell
  it again**, their 20-minute clock starts over.
- **Changed** With **Auto-fix** off, the card still shows the stop and offers **Tell it again**.

### A Jira reply goes into the comment's thread
- **Fixed** The jira-ticket skill's `--reply-to` now posts the reply inside the comment's thread. Before, it posted a
  new top-level comment that mentioned the author, so a thread synced with Slack never got it.
- **Changed** The skill says your own Jira comment can be edited in place, and how to add a mention to it.

### Review comments no longer end with "Wrong or disagree? Resolve this thread…"
- **Changed** A review comment no longer ends with "Wrong or disagree? Resolve this thread and the review won't
  hold the PR on it." It was noise on every comment, and wrong on Comments only reviews, which never hold a PR.
  A thread the author resolves still counts as their answer.

### PR Watch reaches your session after you rename it
- **Fixed** A session you rename or resume keeps getting PR Watch's messages, under its new name. Before, its old
  window, still open under the old name, took its place, so nothing reached it.
- **Fixed** When no window of the session runs, the card says "API-12 no longer runs, so it was not told". Before, it
  printed Claude Code's refusal word for word, with the session id and a folder in it.
- **Fixed** A message that did not reach your session is sent again by itself. That happens once the session runs in a
  new window, or once you pick another session on the card. Before, it waited for **Tell again**.
- **Fixed** **Tell again** goes to the session's newest window, under its current name.
- **Changed** `ticketsessions.json` keeps the session's current name, and the lines under the findings show it.

## v1.118.0 · 2026-10-08

### A notification opens its PR's card in the app, not GitHub
- **Changed** A click on a PR's notification now opens its card in PR Watch, not the PR on GitHub. The page goes
  to the PR's tab, scrolls to the card, opens its fold and lights it for a moment. So you see the verdict, the open
  findings and **Approve** first. **Open on GitHub** stays on the card.
- **Changed** A notification for one of your PRs opens its card on **My PRs**. A merged PR lights its line in
  **Merged**. A notification for an error or an update still opens what it names.
- **Added** A PR that is no longer open gets one line on its tab: "api #209 is no longer open.", with
  **Open on GitHub ↗**. The line goes when you choose another tab.
- **Changed** Without the app, `terminal-notifier` opens the running dashboard at the card. While no dashboard
  runs, the click still opens GitHub.

### A review's window waits until it answers your session

- **Fixed** A review's window no longer closes while your session waits for its answer. Before, it closed after
  its 30 minutes (`stay_open_minutes`), and the question was lost.
- **Fixed** A new pass of the PR answers your session's open question first. Before, a pass on an edited
  description started in that window and never saw the question.
- **Fixed** PR Watch reopens a review window that ended while it owed an answer, at the next check, with that
  question. This happens when Claude Code quits or the Mac sleeps. It reopens at most once every 10 minutes.
- **Changed** A window you end with End session, Stop or End it stays ended. PR Watch does not reopen it for
  questions asked before you ended it. An update, a shut down or the app's Quit is not your choice, so PR Watch
  reopens those windows.
- **Fixed** The Sessions sheet no longer shows a window that waits to answer as a rogue session.

### writing-std no longer names a skill that is gone
- **Changed** The writing-std skill's example of a Slack post used `/open-channel`, a skill pr-watch no longer
  ships. It now uses a made-up name, `/my-skill`.


## v1.117.2 · 2026-10-08

### "What the review did" drops the rows that say only "ran a command"
- **Changed** You no longer see rows that say only "ran a command" under "What the review did", on the lock or on
  the reviewing card. Such a row named no command and no reason, so it told you nothing.
- **Changed** A command with no description is left out of a step's count too, as a refused command already was.
  So the × column still adds up to the step's count.
- **Changed** pr-watch's own scripts now show in fixed words instead of "ran a command". A reference repo read says
  "read the reference repos" when the review gave it no description. A reply says "reply on a finding's thread".
  The rest join the pr-watch bookkeeping row.

## v1.117.1 · 2026-10-08

### The review's answer goes to the session that sent the reply

- **Fixed** The review's answer to a reply now goes to the Claude session that sent that reply. Before, it went to
  the session PR Watch tells about the PR, even when another session asked. That session ignored it, so the one that
  asked never got its answer.
- **Changed** The session that asked may no longer run, or the answer may not reach it. Then the answer goes to the
  session PR Watch tells, as before.

## v1.117.0 · 2026-10-08

### Sessions follow one protocol: a session claims its PR, every message gets an answer, every open item has an owner
- **Added** Your session claims its PR with `pr-watch-ctl.sh claim <repo> <pr>`, and PR Watch tells only that session.
  It answers each message with `ack`, `not-mine "<why>"` or a reply. The card names the session that really sent
  each reply.
- **Added** Every open finding and failing check says who is on it and since when, such as "API-12 is on it · 3 min".
  No answer in 10 minutes gets one reminder. At 20 minutes the item turns red and you get one notification.
- **Changed** Change session, a select on every telling line of the card, replaces Tell another session…. It still
  lists all your running sessions, the ticket's first. With nobody on the PR, the card offers Give #199 to it and
  Start a new one. Auto-fix now waits 10 minutes for a claim before it starts a session.
- **Changed** A failing check of your PR now goes to its session. One judged flaky is run again once per head with
  `gh run rerun <run> --failed`. Messages go to the session's own address, never to a name.

## v1.116.2 · 2026-10-08

### "Tell another session…" is on every telling line and lists all your sessions

- **Fixed** Every telling line on a My PRs card now has **Tell another session…**. Before, it showed only when
  another session was on the PR's ticket. So a PR tied to the wrong session had no way to pick the right one.
- **Changed** The menu lists all your running Claude sessions. The ticket's other sessions come first, then the
  rest, the most recent first. Sessions PR Watch started never show. With none it says "No other Claude session of
  yours runs".
- **Changed** The session you pick is told by every PR of the ticket from then on, also one in another folder.
- **Changed** PR Watch now reads each session's log once until it changes, so the longer list costs the page
  little.

## v1.116.1 · 2026-10-08

### Fixed a failing test of the setup's Extras words
- **Fixed** Nothing changes for you, only a test. `test_the_setup_extras_are_three_switches_that_say_what_each_gives`
  failed since `v1.98.0`. That release added "when it is the ticket's session" to the words under Show waiting PRs,
  and the test kept the old words. It now checks the new ones.

## v1.116.0 · 2026-10-08

### Rules in four groups, the switches as built-in rules, checked as you edit, with an effective settings grid
- **Changed** Settings → Repos & rules shows your rules in four groups, the most specific on top: Repo + author,
  Authors, Each repo, Everyone. The higher rule wins. Each rule reads as a sentence, and you click a word to change it.
- **Changed** A rule on one login now wins over a rule on a group, wherever the two sit. Before, the later of the two
  won.
- **Changed** Each repo's Auto review switch and the Automatic review switch are now locked rules in the list.
  Changing one there flips the switch, and the other way round.
- **Changed** A more specific rule now wins over a switch that is off. With `platform` off, "In platform, PRs by
  mobile get Full review" still reviews mobile's PRs by themselves. To stop every review, use Shut down or Manual.
- **Added** You drag a rule by its grip to reorder it within its group. A drop into another group is refused in red,
  with the reason.
- **Added** A check marks a rule that never applies, disagrees with another or changes nothing, in amber. It never
  blocks Save.
- **Added** Effective settings, under the rules, shows what each PR gets for every repo and author. Point at a cell to
  see the rule that decided it.
- **Changed** Groups take one line each, with Edit to open the list of logins.
- **Changed** A problem Save finds with a rule names it by its place in the list, counted from the top.

## v1.115.0 · 2026-10-08

### PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when they answer
- **Added** No network, or the VPN off, is now one line: "Paused · can't reach GitHub since 12:36". The chip,
  the panel and Health say it, and the menu-bar icon dims. Checks, reviews, rebases, Auto-fix sends and the update
  check wait. You get one info record in Errors and no notification.
- **Added** PR Watch asks every 30 s whether GitHub and Claude answer, or at once on Check now. When they answer, it
  checks at once and the queue goes on. The records the drop left close by themselves.
- **Added** A review the drop cut off keeps its window. Its lock on someone else's PR says "paused: no network",
  so nothing merges half-reviewed. When the network is back, PR Watch types `continue` and it goes on.
- **Changed** A review's time limit counts only awake time, so the time the Mac sleeps or waits for the network no
  longer stops a review. Real errors with the network up show as before, and Manual stays the only off switch.

## v1.114.0 · 2026-10-08

### An update stops warning about skill edits the release already has
- **Changed** No more "kept both versions" for a skill edit that PR Watch already brought into the release. The
  update takes the release's copy, with no Errors line. Your copy stays in `<state_dir>/skill-edits/<time>-taken/`.
- **Added** A real clash goes to the Claude session that made the edit. A clash is a `.new` file, or an edited script
  that no longer parses while the release's copy does. PR Watch writes the question to a file in
  `<state_dir>/channels/` and sends it to that session, which answers there.
- **Added** When that session is closed, does not answer in 30 min, or asks for you, you get one notification. The
  Errors line then says what waits and where. Your edit stays active meanwhile.
- **Added** `bin/skilltaken.py record <state_dir> [<skill>...]` records the edits a build brought in, as hashes in
  `skills/.taken.json`. No text of your copy goes into the repo.

## v1.113.0 · 2026-10-08

### A PR card's buttons in one bar on top; each finding's two on one row
- **Changed** An open card's buttons are now in one bar under its title and fact lines, above its findings. Before,
  they sat on the title line, in a fact line, at each finding's right and at the foot.
- **Changed** On a My PRs card, Auto-fix and Auto-push sit at the bar's left. Review now, Copy all as prompt and
  Send all to my session sit at its right.
- **Added** ⋯ at the bar's right holds the rare buttons: Open terminal or Reopen terminal, Export and End session. It
  opens over the card, and upward near the window's bottom.
- **Added** Escape, a click outside or Tab closes the ⋯ menu, and the arrow keys move in it. After a button in it,
  the focus goes back to ⋯.
- **Changed** Others' PRs' cards follow the same rule: Approve, Review now or Stop in the bar, the rest in ⋯.
- **Changed** A folded My PRs card shows no buttons. A click on its first line opens it.
- **Changed** Under each finding, its text and fix come first, then one row. Who was told sits at the left, muted.
  Its mark and Copy as prompt sit at the right. A teammate's comment gets the same row, under its comments.
- **Changed** On a phone, the bar's buttons go under its switches.
- **Fixed** The push line under the findings now lines up with the card's other lines.

## v1.112.0 · 2026-10-08

### Themes by family with Light · Dark · Auto, and a GitHub theme

- **Added** Two new themes in GitHub's own colours: GitHub Light and GitHub Dark. Their green buttons darken under the
  mouse, as on GitHub.
- **Changed** The themes now come in families: Plain, GitHub, Spring, Ocean Breeze, Cosmic and Steampunk. A family
  with a Light and a Dark also has Auto. Auto shows its Light by day and its Dark by night, as macOS switches.
- **Changed** The theme button's menu shows one row per family, with the modes it has on the row. ⚙ Settings →
  General → Theme shows one row of family tiles, and Mode under them. A mode the family lacks is greyed, with why,
  such as "Cosmic is dark only".
- **Changed** Your saved theme in `ui.json` stays as it was. Plain · Auto is the old Auto, and still the default. The
  menu-bar panel and the phone follow your pick.

## v1.111.1 · 2026-10-08

### writing-std holds only writing rules, and each skill that uses it keeps its own details
- **Changed** Claude writes as before, because the rules stay the same. Only where some of them live changes.
  `writing-std` no longer names the skills that use it, their scripts or your config keys.
- **Changed** The Jira details moved into `jira-ticket`. A comment's file goes in the ticket folder, and a story's
  status comment follows the status template there.
- **Changed** `pr-review` and `jira-ticket` now say "Follow the `writing-std` skill" in their one line about it.
- **Changed** `writing-std` loses its `config.sh`, because it reads nothing from your config. An update removes your
  copy unless you edited it.

## v1.111.0 · 2026-10-08

### A PR of yours keeps one commit, and your session replies to and resolves review comments by your rules
- **Changed** Your session now hears one rule for every fix. A fix goes into the PR's one commit and is
  force-pushed with a lease on the old head, never added as a second commit.
- **Added** A PR of yours with more than one commit says so on its My PRs card, in amber:
  "2 commits: fold them into one". PR Watch reads the count with the PR's checks, at no extra call.
- **Changed** A teammate's comment no longer comes with "never commit, never push" or "never answer or resolve".
  After the push, your session replies and resolves the threads that are fixed. It keeps open, with a reply that
  says why, the ones it disagrees with or that wait on something. `--reply` on `pr-watch-ctl.sh comment` is
  optional now. PR Watch itself never resolves a thread.
- **Fixed** A reply of yours on GitHub now takes the draft and its Post off the comment. So Post can no longer add
  a second reply. A thread resolved on GitHub stays on the card as "resolved", muted and not counted.

## v1.110.1 · 2026-10-08

### The old `push-fixes` command is gone
- **Changed** `pr-watch-ctl.sh push-fixes` is gone. It has done nothing since v1.109.0, because your session pushes
  the settled fixes its own way. Now the command prints the usage and exits with code 2, as any unknown command does.

## v1.110.0 · 2026-10-08

### Merge merges only a PR that is current with main, and another service's wait is a heads-up
- **Changed** Merge now merges a PR of yours only when it is current with main. In a repo without a Stale main
  check, a PR behind main waits, and its card says `waits: behind main`. After you update the branch, it waits for
  green checks on the new head. A PR that removes a method can break main with no conflict, because an earlier
  merge may still call it.
- **Added** While PR Watch cannot yet compare a PR with main, its card says `waits for a compare with main`, and
  Merge waits too.
- **Changed** Merge now merges one PR per repo at a check. The others wait for the next check, which compares them
  with the new main.
- **Changed** The private review of your PR no longer says `Do not merge` when the PR needs another service to ship
  first. It says this once, as a heads-up in its summary. `Do not merge` stays for what the merge itself breaks, such
  as the build, data or a contract.

## v1.109.0 · 2026-10-08

### Auto-push: your session pushes the settled fixes its own way
- **Changed** PR Watch no longer commits or pushes your settled review fixes. With Auto-push on, it tells your
  session to push them the way it pushes in this repo, with its own commit, push and PR comment. The message names
  each fix in a few words, such as `f1` and `c812`, and no git command.
- **Changed** A push counts as reviewed when its change over the reviewed head is the change the review read. A new
  commit on top counts, and so does an amended commit pushed with force. Any other push gets a recheck. Your session
  is not told while your checkout holds changes the review did not read, and the card says why.
- **Added** With Auto-push on, your session posts its drafted replies to the comments its push fixed, once PR Watch
  sees that push. It uses `pr-watch-ctl.sh post-replies <repo> <pr>`, the same path as Post, and the comment reads
  "fixed, pushed 4a1b2c3 · replied". A "not changed" reply still waits for your Post.
- **Changed** `pr-watch-ctl.sh push-fixes` writes nothing now and tells your session to push its own way. A later
  release removes it.

## v1.108.0 · 2026-10-08

### Notifications in the header, Automatic review on the Repos heading, the picker in the control bar
- **Changed** Notifications is a round bell in the header, between the theme button and ⚙. A bell with a slash means
  off; a click switches at once.
- **Changed** Automatic review sits on the Repos heading as "Auto review", in the column and size of each repo's
  switch. Its hover gives today's count.
- **Changed** With Automatic review off for all repos, each repo's switch is greyed and disabled and keeps its
  position. Settings → Repos & rules does the same.
- **Changed** The control bar reads Check now, the interval picker, then Power at the far right, with thin lines
  between. The status stays in the header.
- **Changed** The picker has a fixed width, its words centred and a drawn chevron. After hours it says the slower
  interval in a night tint, without a moon.
- **Changed** The dashboard's picker menu is now the panel's. Working hours and its times share one row, then During
  hours and After hours, or Check every.
- **Added** A working-hours time steps with ↑ ↓ in its hour or its minutes. A click picks one; Enter or leaving the
  field saves it.
- **Changed** Shut down shows a red dot, "Shut down", since when, and what is stopped. A review let finish and the
  queue show only when there are any.
- **Changed** Shut down's question is plain rows: Stops, Keeps, Queued, Running, then "Stays off after a restart".
  The panel asks the same lines.
- **Changed** Check now and the picker stay in place while shut down, greyed, and their hover says why. The "The
  watcher is off" strip is gone.
- **Changed** The tab bar fills the main column. The links (Logs, Check for updates, Activity, Sessions, Errors) sit
  at the top of the side column.
- **Changed** On a phone: the title with the version in its corner, the header's buttons, the status, then the
  control bar.
- **Changed** The tour and the docs name the four areas: Header, Control bar, Main column and Side column.

### Releases take the README pictures again
- **Fixed** Every release after v1.107.1 stopped at the README pictures and printed no reason. The headless Chrome
  closes by itself once the picture is written, so the theme script's `kill` failed and ended the script. The
  script now lets it close.

### One writing-std skill holds every writing standard; simple-message moves into it

- **Added** The `writing-std` skill, one place for every writing rule: 13 rules for every text, the practices by
  kind of text (steps, screen text, messages and comments, PR descriptions, tickets, docs), and every rule
  simple-message held, word for word. Call it on a file (`/writing-std <file>`) to rewrite the text to the rules.
- **Added** `~/.claude/skills/writing-std/check.py <file>` lists each sentence over 25 words with its line, and
  gives the reading grade (aim for 8 or under). Code blocks, block quotes and URLs are skipped.
- **Changed** pr-review and jira-ticket point at `writing-std` in one line instead of repeating its rules. The
  setup's Check step and the reviews page name it.
- **Changed** simple-message is now a short pointer to `writing-std`. A later release removes it.
- **Changed** The jira-ticket scripts' error lines say what happened and what to do next.

### Merged PRs on All are one short list with Clear all
- **Changed** Others' merged PRs leave Quiet and get their own list at the end of All (and of a repo's tab): "Merged
  today 6" by the merge icon in violet, one line each, newest first: the repo, the title (it opens the PR on GitHub),
  then "#75 · sam · 14:41", who merged it ("you" for you) and when. What merged before today folds under "2 more from
  yesterday". Each line ends in ×; pointing at it shows Delete branch, which asks first as before. My PRs' Merged
  group is unchanged.
- **Added** Clear all, in the list's heading: every line off this page at once, also after a restart; nothing
  changes on GitHub, and only a new merge shows in the list again.
- **Added** Delete merged branches…, beside it, on the Mac only: one question lists each branch it deletes (commits
  pushed after the merge named) and each it keeps and why ("an open PR is on it", a fork's), Cancel focused; then it
  deletes each as Delete branch does and says how many went, and why one did not.

### The findings hook's test follows Auto-push and one dev session per ticket
- **Fixed** The test that a prompt on a PR's branch hears its findings once
  (test_sessions.Background.test_a_prompt_on_the_prs_branch_hears_its_findings_once_and_nothing_else, failing since
  v1.97.0) now expects what the hook says on purpose: the push words, since a PR's Auto-push is on unless turned off
  (v1.94.0), and nothing for a second session on the PR, since the first one to hear is the ticket's session (v1.98.0).
  The hook itself was right and is unchanged.

### My PRs' switches as one flow, and Merge
- **Changed** My PRs' header: the title and its count on one line, never wrapped, with Auto-rebase at the right end.
  Under the summary line the flow, left to right: Review (Auto review for My PRs), Fix (Enable Auto-fix), Push
  (Enable Auto-push) and Merge, each a slim switch with a few words under it; the line between two that are on glows
  green. Push is greyed and cannot be turned while Fix is off (it was hidden then). Point at a step's name for what
  it does. On a phone, one step per row.
- **Added** Merge, the flow's last switch, off by default: at each check, a PR of yours into main that is approved,
  every check green and nothing open on its card is merged with `gh pr merge` (squash, or the method in the new
  Settings → My PRs). Never a PR into another branch. Each card says "merges when approved and green" or what it
  waits for; a merge GitHub refuses says why and is tried again at the next check, once. Each merge is in Activity
  ("merged #73 · squash") and notifies once.
- **Changed** The summary line no longer says that Auto-rebase pushes rebased branches: its "?" says so.

### The dashboard's code watcher loads on its own again
- **Fixed** dashboard/newcode.py, the part that restarts the dashboard on new code, now finds bin/updaterestart.py
  by itself, as the other dashboard parts do. It only loaded when the server had loaded first, so the check that no
  script writes into the app stopped at it (test_app.Unbuilt.test_nothing_it_runs_writes_into_the_app, failing since
  v1.97.0).

## v1.107.1 · 2026-10-07

### The test of an approval the lock dropped names the lock's removal by its address
- **Fixed** The test that end-pass approves again when taking its lock off dropped an earlier approval failed at its
  last check since v1.92.0. It named each call by its event when it had one, and the lock's removal has one too
  (DISMISS), so it never matched the address the test expected. It now names the approval by its event and the rest
  by their address. end-pass did not change: lock off, approval again, note last.

## v1.107.0 · 2026-10-07

### A teammate's comment goes through the same flow as a finding: fixed, your call, Auto-push, a reply to post
- **Added** Your session says what it did with each teammate's comment, with one command per comment:
  `pr-watch-ctl.sh comment <repo> <pr> <c-id> fixed|"your call"|"not changed" "<why>" [--reply "<text>"]`. Its word
  shows under the comment on the My PRs card as a finding's: "fixed, staged" (green; "fixed, pushed 4a1b2c3" once
  Auto-push carried it), "your call" or "not changed", each with why.
- **Added** A comment left to you is a call, as a finding gone to you: the card's amber "needs your call", Needs you,
  the menu-bar panel and the icon's count, one notification.
- **Added** The reply your session drafted shows under its comment with Post (for a fix, once it is pushed): one click
  posts it on GitHub in your name, once. Nothing is posted without that click; PR Watch never resolves a thread.
- **Changed** Auto-push waits for every open comment as for every finding, and pushes their fixes with them
  ("Review fixes: f1, c812"). A fixed comment goes to the review, which reads your local work again before the push.
- **Changed** The stage line's Result counts the open comments: "4 from reviewers", amber, never "Nothing open" while
  one is.
- **Changed** A teammate's new comment in a thread opens it again and waits for your session's next word. Comments
  told before this release are told once more, with the new command.

## v1.106.8 · 2026-10-07

### The thread test expects Copy as prompt on a marked finding too
- **Fixed** The test of a finding's thread and the note next to Auto-fix failed at its first check since v1.91.0. It
  forgot that a finding marked Not relevant keeps its Copy as prompt. It now lists each finding's buttons: Copy as
  prompt and Send to my session on the open ones, only Copy as prompt on the marked one. The page did not change.

## v1.106.7 · 2026-10-07

### What waits for a review is called the queue everywhere
- **Fixed** The tour's My PRs stop says a failing check's verdict shows "under the check's line", and the My PRs
  docs name the telling line, instead of "the line", the old name of the review queue.
- **Changed** `pr-watch-ctl.sh` switching on Auto review for My PRs says your PRs "are queued at the next check",
  not "go in line"; a card's stage line says "queued" at its Queue point when it has no place to show.

## v1.106.6 · 2026-10-07

### A finding's "earlier" toggle and the session menu's rows show the arrow
- **Fixed** A finding's "N earlier" toggle and the rows of a PR's "tell another session" menu showed the hand
  pointer. They are plain controls, so they now show the arrow, as every other control in the app does. Only
  links show the hand.

## v1.106.5 · 2026-10-07

### The stage ring's blue dot sits in the ring's exact centre
- **Fixed** On a Retina screen the app drew the blue dot in a running card's stage ring half a pixel off its centre.
  The dot is now drawn on exactly the same pixels as its ring, with its glow, so it always sits in the middle.

## v1.106.4 · 2026-10-07

### Every tab of the Logs sheet shows the newest on top
- **Changed** Events and Errors list the newest on top, as Activity does: the days newest first (Today, Yesterday,
  then each day), in a day the newest row first; Show older sits at the list's bottom.
- **Changed** Follow new lines goes. A new line appears on top; while you have scrolled down the view holds still and
  a "3 new" line at the top takes you up.
- **Changed** Every tab's foot says "newest first"; Activity's foot also says how many actions there are in all.

## v1.106.3 · 2026-10-07

### The test of what a core file runs counts every feature's own tests
- **Fixed** `test_changed` no longer expects only the errors feature's tests when a core file or `tests/kit.py`
  changes: it lists every feature's own tests itself (each `bin/<feature>/tests/`), so it passes again now that six
  features have them, and a feature added with tests joins the list.

## v1.106.2 · 2026-10-07

### A card's running review shows its steps in the stage line's ring, not a spinner
- **Changed** The stage line's Review point, while the review runs, is a ring cut in one part per step of the review:
  the done ones blue, a skipped one dim, the current one breathing, the rest grey, with a blue dot in its middle;
  under it "reading the code · step 3 of 6".
- **Changed** Every other running point (Next check, Queue, Get code) is the same ring whole, breathing. With reduce
  motion on in macOS nothing breathes; the ring keeps its filled parts.
- **Fixed** The spinner sat off centre in its circle; the stage line has no spinner any more.
- **Fixed** A stage line's circles sit above the line; the next point's line no longer crossed their right half.

## v1.106.1 · 2026-10-07

### Settings: Uninstall at the foot, clear Check and Undo
- **Changed** Settings' bottom bar keeps only the status line, Check GitHub access, Undo last save and Save. Take the
  tour, Re-run setup and a red Uninstall button end the sidebar of sections, under a line (on a phone: the end of the
  list). Uninstall asks first and says what it stops and removes.
- **Changed** Check is now Check GitHub access: its hover says what it reads, and its answer says what it read
  ("3 repos and your login read: all good").
- **Changed** Undo last save lists only the settings it changes back, now → back in Settings' words and units, and
  which save it undoes; nothing changes until the red Undo these changes. With nothing to undo it is greyed, and its
  hover says why.
- **Fixed** Undo last save no longer puts back a version that changed since you opened it: it then changes nothing
  and asks you to open it again.
- **Fixed** The Activity panel's "Settings changed" line also names a repo's own setting that a save takes away.

## v1.106.0 · 2026-10-07

### The logs are one sheet of the dashboard: Events, Activity and Errors
- **Changed** **Logs** in the tabs row (and the menu-bar panel's Logs, View → Logs ⌘L) opens one sheet on the
  dashboard, built like Errors, in place of the separate Logs window. Its tabs: **Events** (what the watcher saw on
  GitHub), **Activity** (what pr-watch did under your name; the Activity link opens it there) and **Errors**. The line
  under its title names the open tab's file; `#logs/events`, `#logs/activity` and `#logs/errors` open it at a tab.
- **Changed** An event is a row in Activity's style: the icon of its kind, the event in bold
  ("web #81: new PR by lena · Move the footer"), under it the time, how long ago, its lines and the review decision.
  By day, newest at the bottom, new lines followed; Repo and a text filter, kept while another tab shows.
- **Added** The **Errors** tab: every error as it happened, by severity and source, its detail folded. Each report
  adds one line to `errors-history.log` (past 5 MB it moves to `errors-history.log.1`); the Support bundle has it. The
  **Errors** sheet stays the tracker: **Errors · 2 open**, at the right of the tabs, opens it.
- **Changed** A sheet's title no longer draws a focus ring when the sheet opens; controls keep theirs.
- **Changed** The old Actions tab is gone (Activity reads the same log); `/logs` opens the dashboard at the sheet.

## v1.105.0 · 2026-10-07

### Moving a PR to the front of a full queue pauses a running review and starts it
- **Added** Go first, Review now, a drag to the top and Resume, while every worker of that queue is busy, ask how:
  "All 2 PR-review workers are busy. Start web #78 now?" Pause the review that started by itself last and start it,
  add another worker and start it, or wait at the front. "Do this every time" keeps the answer; ⚙ Settings →
  Reviews, "When every worker is busy", changes it back. The menu-bar panel asks in its rows.
- **Added** Pause on each running row of the Review queue (and the panel's): Esc in that review's session, never
  during its own start or end step; its worker takes the next queued PR at once. The paused row says "paused at
  19:12 · goes on next, in its own session", with Resume and Stop; its card says "Paused · goes on next", with Go
  first and Stop.
- **Added** A paused review goes on first when a worker comes free, in the same session, its work kept. Paused time
  does not count toward its time limit; on others' PRs its lock stays on GitHub ("paused: another review went
  first"), so nothing merges half-reviewed.
- **Changed** The Review queue's marks (place, spinner, pause) sit in one column, centered in each row.

## v1.104.0 · 2026-10-07

### Each PR card shows its review's stages on one line: Next check, Queue, Get code, Review, Result; switching Auto review on checks at once.
- **Added** A card shows its review's stages on one line under its first line, yours and others': Next check ("in
  3 min · or Check now", "Check now" in Manual), Queue (where it waits: "2nd · 2 workers, both busy"), Get code
  ("fetching 05cea1e", then "starting the reviewer"), Review ("3/6 · reading the code") and Result (amber "1
  finding", green "Nothing found", red when the review stopped before its end). Done ones are green with their
  words ("seen 15:10", "waited 3 min", "6 min"), the current one blue with a spinner. It shows while a review waits
  or runs, while the next check will queue your PR, and after a review on this Mac while automatic review handles
  the PR, until the next pass; a folded My PRs card shows it until the result. A card automatic review does not
  handle (its repo's switch off, over a limit) shows none.
- **Changed** Turning Automatic review, a repo's Auto review or My PRs' Auto review on starts a check at once, from
  its switch on the page, in the menu-bar panel or on the phone, so what it finds is queued now instead of at the
  next check. Off starts nothing; in Manual only Check now checks.
- **Fixed** A PR of yours over a size or daily limit no longer says "Starts by itself" outside the working hours.

## v1.103.0 · 2026-10-07

### A teammate's open comment on your PR shows on its My PRs card as a finding; Auto-fix tells your session
- **Added** Each review thread a teammate opened on a PR of yours, open on GitHub, shows on its My PRs card under
  "From reviewers": "from lena", its line opening the thread, its last 3 comments (older folded), "outdated" when
  GitHub says so, Copy as prompt, and a status menu that marks it here only. Read at each check for a PR that moved,
  and every 10 minutes for one with something open.
- **Added** Your reply last: "answered, waits for lena", muted and not counted; resolved on GitHub, it leaves the card
  within 10 minutes.
- **Added** The card's word counts them with the private review's open findings; a change request turns it amber,
  "Changes requested by sam", until sam approves or dismisses. A review's lock is no change request.
- **Added** With the PR's Auto-fix on, each new comment goes once to the PR's ticket's session: who, where, the text
  and its link; with no session there yet, it waits for the first one. Nothing for your own comments, a thread you
  answered or one you marked. PR Watch never answers or resolves a teammate's comment on GitHub.
- **Changed** Copy all as prompt takes the open teammates' comments too, each with its place and link.

## v1.102.0 · 2026-10-07

### Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.

- **Added** A PR that merged stays on the page for a day, in GitHub's merged violet: others' folded in Quiet
  ("approved, drafts, merged"), yours in a last, folded group Merged on My PRs. Each says "Merged" and "merged 14:41
  by sam"; its title opens it on GitHub. A merged PR never starts a review and never notifies.
- **Added** × on a merged card takes it off the page, also after a restart. Nothing changes on GitHub.
- **Added** Delete remote branch on a merged card (on the Mac only) deletes its branch on GitHub after it asks;
  your local branch and the PR stay. Commits pushed after the merge are named first. Not offered for a fork's
  branch, nor while an open PR is based on it or opened from it (its hover names that PR). Done: "branch
  deleted"; GitHub refusing is said on the card and in the Errors panel.
- **Added** Settings, General: Merged PRs stay for (default 1 day; Off: a PR leaves the page as it merges). The
  check reads them with one GitHub search per check, none when it is Off.

## v1.101.0 · 2026-10-07

### A failing check gets a short pass that investigates it and suggests a fix
- **Added** A check that fails on a PR (others' and yours, required or not) gets one short pass per check and head,
  after the full reviews in its queue. pr-watch reads in code what it needs: the job's attempts on the commit, the
  end and error lines of its failed log, main's last runs of the same workflow and the run's artifacts. The session
  reads the failing test and the code it runs, and says per check what failed, why (the PR, a flaky test, or infra)
  and a suggested fix.
- **Added** Others' PRs: one fold per check, its line the summary (❌ test (required) — the verdict), in a "Failing
  checks" section of the PR's triage note, edited in place; with no triage note yet, one comment of its own, which the
  next triage note takes in. A check that turns green leaves the section; the section goes with the last one.
- **Added** Your PRs: the verdict folds under the check's line on the My PRs card, with what failed, why and the fix
  inside and Copy as prompt. Nothing goes to GitHub.
- **Added** Settings → Reviews → Investigate failing checks, on by default; rules can set it per repo or author
  (investigate failing checks, no check investigation). Not reviewed PRs get nothing. Model per review has a row for
  the failing-check pass.

## v1.100.0 · 2026-10-07

### Your PR's card says when its checks fail
- **Added** A line per failing check on each My PRs card, under its first line: "test failed · required · 19:42",
  the name opening the run on GitHub. Red when GitHub requires the check: the card's edge and word go red (the
  review's word stays) and it opens with the ones that need you. Amber when it does not. Running checks say nothing;
  the line goes at the next check after the check is green again.
- **Added** The menu-bar panel's My PRs row says "test failed" in red while a required check fails, unless something
  more urgent shows there.
- **Changed** The check reads your PRs' checks with the others', in the same query, and only when the PR's head or
  its checks moved; else the card keeps the last check's.

## v1.99.0 · 2026-10-07

### Auto-fix starts the ticket's dev session itself when none exists
- **Added** With a PR's Auto-fix on, open findings and no Claude session on its ticket, PR Watch starts one: in a
  worktree of the PR's branch of its own (of PR Watch's own clone, never your checkout), in its own window, told the
  findings in its first prompt. It becomes the ticket's session and debates, fixes and pushes per Auto-fix's rules.
- **Added** The card says "Auto-fix: started ABC-123's session · fixing f1, f2" with Open terminal to watch it.
- **Added** A start that cannot be made (no clone of the repo, 3 already running or starting, the branch gone, Claude
  Code not logged in, a session that ends at once) says why in amber and needs your call, notified once; it is tried
  again 10 min later. A session you open on the ticket first is used instead; Auto-fix off starts nothing.

## v1.98.0 · 2026-10-07

### One dev session per ticket: every PR of a ticket tells the same session, chosen once
- **Changed** A My PRs card no longer lists the sessions on its branch as round buttons, where one click changed
  who got the findings. Every PR of a ticket tells the same Claude session: the first one that works on the ticket
  (on a branch of it, or with its key in its name) keeps it. A subtask counts for its story, read from your
  tickets folder or Jira with no Claude session; a PR with no ticket key has a session of its own.
- **Added** The card says "Telling API-12 · ABC-123 · told 00:22", the session's last request in its hover.
  Another session on the ticket gets nothing, and the card says so in amber; Tell another session… picks the one
  every PR of the ticket tells.
- **Added** When the ticket's session ends, PR Watch says so once and the card asks which session is next;
  nothing is told meanwhile. A session that comes back is the ticket's again.

## v1.97.1 · 2026-10-07

### Buy me a coffee keeps its words while the header has room
- **Changed** Buy me a coffee shows its cup alone only when its words would not fit on the header's one row,
  measured, no longer below a 1240 px window, while an update waits or in Manual. Update does the same with its
  word, after Buy me a coffee. The cup keeps its name in the tooltip; the chip's countdown and Check now never
  move the header's words.

## v1.97.0 · 2026-10-07

### Push by itself is Auto-push, with Enable Auto-push next to the My PRs title
- **Changed** A My PRs card's Push by itself is now named Auto-push: on the card, in its "?", in the tour and in the
  docs.
- **Added** Enable Auto-push, beside Enable Auto-fix on the My PRs title and shown while that is on, on by default.
  Turned off, no card shows its Auto-push, the settled fixes stay staged for your push ("all agreed · ready to
  push"), and `pr-watch-ctl.sh push-fixes` refuses with "Enable Auto-push is off, next to the My PRs title". On
  again, each PR's Auto-push is as you left it. Each flip is a line in Activity.

## v1.96.2 · 2026-10-07

### Health's Check again says it is checking, then what came of it
- **Changed** Errors → Health: pressed, Check again reads "Checking…" with a spinner while it runs and the lines dim.
  Then a line next to the heading says what came of it: "Checked 15:12 · nothing changed", or "1 changed: Skills" in
  amber, its line lit for a few seconds (a part changed when its colour did, or it came or went), or "Check failed:
  the dashboard did not answer" in red, the lines kept.

## v1.96.1 · 2026-10-07

### After an update the dashboard server runs the new code, never a mix
- **Fixed** After an update, the dashboard and the review timer no longer run old code against the new files ("No
  module named …" a few minutes after an update). The update tells the dashboard once the new files are in place, and
  it restarts as soon as the update is done, never before.
- **Changed** A dashboard on older code also restarts at its next request, any request, not only the status read.
  A restart that waits for a running update is dropped when the app's start takes the dashboard's place.
- **Changed** The review timer starts again on the new code before its next turn.

## v1.96.0 · 2026-10-07

### Next to Auto-fix, the card says the finding waits for a session on the PR's branch
- **Changed** With a PR's Auto-fix on and no Claude session on its branch, the note next to the switch says "The
  finding waits for a session on <branch>; the first one you open there gets it." ("The 2 findings wait"), in place
  of what starts the next review. The telling line "No Claude session on <branch>" is gone.
- **Added** The note names your sessions open in the repo on another branch, each with its branch ("Other sessions
  in api: API-7 on main"), so a busy repo no longer reads as the PR's session at work.

## v1.95.1 · 2026-10-07

### Plugin architecture, not lego: ARCHITECTURE.md and DECISIONS say what it is
- **Changed** ARCHITECTURE.md and its rule in DECISIONS.md call PR Watch's shape by its usual name, a plugin
  architecture: a small core (its adapters to the outside world: ports and adapters), its hook points, and features
  as plugins. The v1.90.0 entry "Lego foundation" keeps its name.
- **Fixed** The host and the test kit pointed to ARCHITECTURE.md headings that do not exist; a test now checks that
  every pointer into it lands on a heading, and `tests/run.sh --changed ARCHITECTURE.md` runs that test.

## v1.95.0 · 2026-10-07

### Any session reports a PR Watch problem with one command
- **Added** `pr-watch-ctl.sh report "<what went wrong>" [--pr <repo> <pr>] [--detail <text>]`: one warning in
  **Errors**, "reported by" the Claude session that ran it (else "a terminal"), never a notification by itself; the
  same text again counts up; `--pr` names and links the PR; it prints the record's id.
- **Added** The review sessions may run it (only that one of pr-watch-ctl.sh's commands; both review prompts give
  its path), and the private review's prompt and the pr-review and jira-ticket skills say to report a PR Watch
  problem this way, with no question to anyone.

## v1.94.1 · 2026-10-07

### A push of work read before it is carried over only when the review answered each open finding
- **Fixed** A push of the work the review read in your checkout moved the review to the new head with no pass even
  when the review never marked a finding after that read: the finding stayed open at its old line though the push
  fixed it. Now the review is carried over only when each open finding has the review's answer from that read
  (fixed locally, not relevant, open again, a verdict on your session's answer, or raised in that work; an agreed
  fix only once marked fixed locally); else the push gets a recheck. A finding gone to you needs no answer.
- **Fixed** A summary carried over that way said "same patch" of a head whose patch had changed: it now says the
  head it was written at ("At 6bc7a0c, before the push: …"), and a review says "same patch" only when git range-diff
  marks every commit "=".

## v1.94.0 · 2026-10-07

### Auto-fix pushes once everything is settled; what waits for your call shows plainly.
- **Added** Push by itself, beside a My PRs card's Auto-fix and on by default. Once every finding is settled, your
  Claude session is told one command, `pr-watch-ctl.sh push-fixes <repo> <pr>`: it commits exactly the change the
  review read, in one commit (the ticket key, then "Review fixes: f1, f3"), and pushes it, never a force push, once
  per round. The card says "pushed 4a1b2c3 · fixes f1, f3" under the findings.
- **Added** The push waits, and the card says why, when other changes are in your checkout or commits were made
  since the head reviewed (put them away and your session is told again), the branch moved on GitHub, the PR is
  merged or its branch is in a fork. A commit or push that fails leaves your checkout as it was.
- **Added** What waits for your decision shows plainly: an amber "needs your call" at the end of the card's first
  line, the card first in My PRs, "Needs you · 2" at the top of the page and in the menu-bar panel, the menu-bar
  count, and one notification for each new one.
- **Changed** Turn Push by itself off and the fixes stay staged for your push, as before ("all agreed · ready to
  push"). The card's first line no longer says "1 needs your call": the amber words say it.

## v1.93.0 · 2026-10-07

### A reply on a finding reads as written: its lines, its code, a long one folded.
- **Fixed** A reply under a finding on a My PRs card keeps its lines, its lists and its code blocks, instead of one
  paragraph several screens long; one past 6 lines shows its first 6 and Show all.
- **Fixed** A diff in a reply, fenced or pasted, is one line, "staged diff · 2 files, +6 −0 · Show", that opens to
  it; each pasted hunk ends where its @@ header says.
- **Added** `pr-watch-ctl.sh reply … --diff <file>` (`--diff -`: from stdin) keeps a diff beside the reply's text;
  the other side gets it whole, and every message to your session says so.
- **Changed** The finding's fix and the reply share one fold (`dashboard/ui/fold/`), moved out of the page.

## v1.92.1 · 2026-10-07

### The review answers your session itself, never asks for a go-ahead in its window.
- **Fixed** A review answering your session ran no reply and no mark when it ended its turn with a question in its
  own window ("Send it to API-12 and mark f1?"), which nobody reads: the message pr-watch types into it, the first
  message of a reopened one and the private pass's own prompt now say the reply and the marks are the review's to
  run, now, and never to ask there.
- **Fixed** A finding waiting for the review's answer while its session is idle with a question as its last words
  shows that question at once, "the review asks: … · Open terminal to answer it", read from its Claude Code log, in
  place of "the review's session runs but did not answer (idle)" after 5 min.

## v1.92.0 · 2026-10-07

### A review and your session settle each finding together; the card ends clean
- **Added** On My PRs, the private review and the Claude session on your PR's branch settle each finding together.
  The review offers its best fix, checked to close the problem; your session takes it, or answers with a better fix
  or with evidence; the better fix wins. Each round must bring something new: a repeated position, or 3 rounds with
  no agreement, make the finding "your call", with both positions under it.
- **Added** Under each finding, where it stands: "debating · round 2", "agreed: <the fix> · fixed, checked by the
  review", "agreed: not a problem (<why>)", "left as is: <what stays open>" or "your call". A finding that is your
  call has "The review's fix" and your session's in its box; your pick goes to your session to build.
- **Added** The mark Left as is: a smaller fix taken, settled but never fixed. A fix that only narrows the problem is
  never offered as the fix; a fallback comes only beside the full fix, with what it leaves open.
- **Changed** The card's first line says what is left for you: "all agreed · ready to push", or "1 needs your call".
  A settled finding no longer says it waits for an answer.
- **Changed** A second no from your session no longer makes a finding "author's call": the review gives in only to
  evidence, and what you both cannot agree on is yours to pick.

## v1.91.6 · 2026-10-07

### An update never swaps the files under a running watcher check
- **Fixed** An update swaps the code only between two PR checks: the swap (the app's, or a checkout's fast-forward)
  waits for a running check, and no check starts during it. A check that ran on still after 5 min leaves the code as
  it was; the automatic update tries again in 30 min. On v1.91.0 a check met the new code halfway and reported
  "background failed: No module named 'channeljoin'".
- **Fixed** A check that still meets new code under it (an older release's update, a pull by hand) ends quietly with
  one line in actions.log, no error record; the next check runs on the new code and does not announce its PRs again.
- **Changed** The watcher's update step runs after its check has let go of the check's lock; the page's "checking"
  and Shut down's wait read the same lock files through one module.

## v1.91.5 · 2026-10-07

### The Stale main pill opens the PR, where Update branch is, not the run on main
- **Fixed** A red Stale main pill opened the repo's Stale main run on main (a green run of main's push, nothing about
  the PR): it now opens the PR's page, where GitHub's Update branch is, and its hover is the check's words ("main
  moved to 4343fdb: update this branch so the checks run on it"). The same on your own cards' red "Behind main" line,
  and so on the phone. A green Stale main has no link.

## v1.91.4 · 2026-10-07

### Thread, not talk: a finding's replies are its thread
- **Changed** What your session and the review say about a finding is its thread, and each message in it a reply:
  the My PRs card, the tour, the docs and pr-watch's own code use those words ("talk" is gone). Nothing else changes:
  the same command, the same lines under each finding, and what was kept reads as before.
- **Changed** A review window left open across this update cannot answer until it closes: after its time open for
  questions, or with End session. Your session's next reply opens it again.

## v1.91.3 · 2026-10-07

### Every tracked file is in a job group again
- **Fixed** ARCHITECTURE.md is one of the app's files, as the other docs are: an update that changes only it
  installs also while reviews run, and the test that holds every tracked file to one group passes again.

## v1.91.2 · 2026-10-07

### end-pass approves again when dismissing the lock dropped the earlier approval
- **Fixed** A pass that approves a PR you approved earlier at the same head now approves again. Before, end-pass said
  "already approved at this head" and posted nothing, but the pass's own lock, dismissed after that approval, is the
  review GitHub counted, so the PR asked for a review. Now end-pass reads your latest approval, change request or
  dismissal (a comment counts for nothing, as on GitHub) and posts the approval before the triage note.

## v1.91.1 · 2026-10-07

### A run by test name works again
- **Fixed** `tests/run.sh <names>` lists its tests again. Since v1.90.0 the listing died with a NameError before any
  test ran, so every rerun of failed tests, module run and `run.sh --changed` ran nothing (the cause was fixed in
  v1.91.0). A new guard test lists one test by name in the test's own process.

## v1.91.0 · 2026-10-07

### Channels retire: pr-watch carries each finding's talk itself, shown under the finding
- **Changed** No more channels: no channel box, no Open channel, no join line to copy. pr-watch tells the Claude
  session on your PR's branch each finding, as before, and carries the talk itself: your session answers a finding
  with one command, `pr-watch-ctl.sh reply <repo> <pr> <id> "<text>"` (every message pr-watch sends says it), pr-watch
  types it into the review's window (reopened with its memory when it has ended), and the review's answer comes back
  the same way.
- **Added** Under each finding on a My PRs card, what your session and the review said about it: one line per
  message, "who · time · text", newest last, the older ones folded past 3. A question waits for the review's answer
  and says so ("waiting for the review's answer since 22:27"), and why once it is late; "noted, ready to push" asks
  nothing, so nobody waits.
- **Changed** Send to channel is now **Send to my session** (Send all to my session at the card's foot): it tells the
  session on the PR's branch at once, also with the PR's Auto-fix off. Which session is told is one line on the card,
  "Telling API-12 (busy) · told 22:32 · Stop telling", with the picker when several are on the branch. The Auto-fix
  line says "sent to API-12 at 22:32".
- **Changed** The first update without channels closes each one pr-watch had opened for your PRs, with a last message
  in it saying why. The open-channel skill no longer comes with pr-watch: a copy you have stays installed, untouched,
  until you delete it. Settings → Reviews loses "Open a channel for findings by itself" and "Channel closes after
  (h)"; the model row "Channel session" is now "Answering your session".

## v1.90.3 · 2026-10-06

### A review can mark a finding fixed locally
- **Fixed** A review answering on a PR's channel could not mark a finding "fixed locally": the read of your local
  work (bin/localreview.py) was committed without its run bit and refused to start, so the finding stayed open.
  A test now checks that every script a review session runs is executable.

## v1.90.2 · 2026-10-06

### "Default" in Settings says what it is
- **Changed** Settings → Reviews → Model per review: each Default choice names what Claude Code uses,
  "Default (Opus 5.5)" and "Default (high)", and "Default (Claude Code's)" when PR Watch cannot tell. The model comes
  from the env `ANTHROPIC_MODEL`, else `model` in Claude Code's settings.json, else the model a background session ran
  on. The effort comes from `CLAUDE_CODE_EFFORT_LEVEL`, else `effortLevel`. Both are read each time Settings opens.
- **Changed** What a review may do: its Default reads "Default (Full review)".

## v1.90.1 · 2026-10-06

### The full suite runs in about 13 min
- **Changed** The full test run takes about 13 min at 4 jobs (it took 44): five runs of the tests job in a row,
  each 12 to 13 min. tests/run.sh, the development README and the building rules now say so. The goal stays
  10 min; nothing you see in the app changes.

## v1.90.0 · 2026-10-06

### Lego foundation: a small host with hook points, features as plugins, a test kit, tests by changed files
- **Added** ARCHITECTURE.md: three layers, calls go down only. Core (`bin/core/`) is the only part that touches the
  outside world; a feature (`bin/<name>/`: `api.py`, `README.md`, its `tests/`) plugs into the host's hook points
  (check, pr.changed, card.parts, routes, settings, errors); the watcher, the dashboard and the app shell only wire.
  Nothing you see changes.
- **Added** `bin/core/`: the clock, files, the log and GitHub (`gh_run` and its retries), moved out of prwatch.py,
  the host (`core/host.py`), and stand-ins for tests (a clock that moves when told, a GitHub that answers from a
  table). prwatch.py keeps every moved name, so its callers go on as before.
- **Changed** The errors feature is the first plugin (`bin/errors/`): errors.log's records, when an error is
  announced, the Errors panel's addresses (moved out of dashboard/server.py) and its settings' defaults. Every
  failure reported goes through the host's errors point; the watcher's check fires the host's check point.
- **Added** A test kit (`tests/kit.py`): a feature's tests plug it into a fake host and read what it did, in seconds,
  with no install, dashboard or Chrome. The errors feature's own tests use it (`tests/run.sh errors.tests`).
- **Added** `tests/run.sh --changed <path>…`: the tests that cover those files; every test when a source file maps to
  none. `tests/test_layers.py` fails an import that goes up, into a feature's insides, or round in a circle.

## v1.89.2 · 2026-10-06

### The full suite keeps to its budget of dashboard starts again
- **Fixed** The full suite started 282 dashboards on v1.89.0, one over its budget of 281: the test that an error
  acknowledged with `pr-watch-ctl.sh errors-ack` shows acknowledged on the panel started its own. It now shares the
  dashboard of the checks that change neither GitHub nor the settings. The budget stays at 281.

## v1.89.1 · 2026-10-06

### Two panel switch tests no longer read settings.log too early
- **Fixed** test_rebase_now_asks_first_and_the_one_switch_in_the_panel failed now and then under load. The menu-bar
  panel's Auto-rebase switch saves config.json first and writes the settings.log line after it. The test read the log
  as soon as config.json changed. It now waits for the switch's answer first, as the dashboard's switch tests already
  do. test_my_prs_auto_review_switch_next_to_auto_rebase_and_in_the_panel had the same gap for the panel's Auto-review
  my PRs switch and gets the same wait. Their assertions are unchanged.

## v1.89.0 · 2026-10-06

### pr-watch-ctl.sh lists and acknowledges error records

- **Added** `pr-watch-ctl.sh errors` lists the open errors, newest first, as the Errors panel's records read
  (`--all`: every one, also acknowledged or working again; "no errors" when none). `--json` prints one list for a
  script: id, severity, source, message, detail, fixHint, link, firstSeen, failingSince, lastSeen, recoveredAt,
  count, acknowledged and acknowledgedAt (`[]` when none); a field is only ever added, never renamed or removed.
- **Added** `pr-watch-ctl.sh errors-ack <id> ...` (or `--all`) acknowledges those errors, as the panel's
  **Acknowledge** does, and prints how many (`0` when none matched; an id that is not there is no error). Without
  ids or `--all` it prints the usage and exits 2.

## v1.88.1 · 2026-10-06

### Background reviews' git and gh steps are refused less
- **Fixed** A private review (My PRs) may now run `git ls-tree`, `gh pr list` and `gh run view`: they only read,
  and Claude Code refused them as off its list, each a warning in Errors.
- **Fixed** A review's prompt says what still stays refused and what to use instead: git runs in its own folder (no
  `git -C`), no `git grep` in a private review (its `-O` runs a command), the reference repos only through
  `refs.py`.
- **Fixed** Both prompts and the skill say to quote an argument with a space: Claude Code refuses a backslash before
  a space (`-L /a\ ==\ b/`) whatever the list says.

## v1.88.0 · 2026-10-06

### The full suite, fifth cut: a stopped server no longer holds a test for 60 s
- **Fixed** A test that stopped a dashboard it had started itself waited 60 s for it to end, every run: the check
  still saw a stopped process that nobody had collected yet as running. That test now takes about 16 s instead of 72.
- **Added** The full run's "== budget" lines name the ten slowest tests and count the waits that gave up after 60 s.
  Each wait that gave up names its line in its job's output. The next cut of the run's time starts from them.

## v1.87.8 · 2026-10-06

### The full suite, fourth cut: test_update's repos are made once per run
- **Changed** test_update's update and release tests (70) no longer copy this repo, commit it and clone it twice for
  each test (about 2.5 s): the run's first test makes the three repos, and every later one gets a copy, packed, with
  its paths moved to its own folder (tests/repocopies.py, about 0.3 s). Those tests: 474 → 368 s of work, 131 → 96 s
  at 4 jobs. v1.87.7's full run took 13.1 min, all passed: the first of three under 15.

## v1.87.7 · 2026-10-06

### A check asks GitHub for each thing once, and reads a repo's PRs side by side
- **Changed** A check reads each PR's reviews once: the cards take the ones its look read instead of asking GitHub
  again.
- **Changed** The CI checks of up to 10 PRs come in one GraphQL query, not one query per PR: fewer calls counted
  against GitHub's limit.
- **Changed** A check's look reads a repo's PRs side by side (8 at once), as the cards' read already did, and still
  stops at the first failure. A watcher cycle in the tests: 108 GitHub calls and 4.4 s before, 83 and 3.0 s now.
- **Changed** Tests: the fake tmux is a compiled module started without site-packages, like the fake gh (38 → 28 ms
  of CPU a call).

## v1.87.6 · 2026-10-06

### The personal-strings check passes again
- **Fixed** The check "no personal or company strings in tracked files" failed on v1.87.5: queue items in WORK.md
  named a team repo and a work branch, and a test's process list used the user id as a process id. They now say
  "a repo's card", "<repo>" and "<branch>", and the test uses 600; the check is unchanged.

## v1.87.5 · 2026-10-06

### Tests: the fake gh a third cheaper, no 10 s wait for Chrome, larger parts for shared setups
- **Changed** A fake gh call takes a third less CPU (36 ms, was 53): its code is a module,
  `tests/fake-gh/fakegh.py`, read compiled from the run's cache, started without site-packages, importing only what
  the call uses. A watcher cycle, about a hundred calls, takes 27 % less time.
- **Fixed** A test process that opened a page no longer ends 10 s late: its Chrome, which took 10 s to quit after a
  page had run, is killed with its helpers.
- **Changed** A test class with its own setUpClass runs in parts of 12 tests (were 6): test_pages.Pages sets up 12
  times, not 24. At 4 jobs its tests took 497 s of work (were 1,405).

## v1.87.4 · 2026-10-06

### Auto-rebase has one switch, not one per repo
- **Changed** Auto-rebase is one switch for every repo: the one next to the My PRs title (also in Settings → Reviews
  and the menu-bar panel's "Auto-rebase my PRs"). Repos and Settings → Repos & rules no longer have an Auto-rebase
  switch per repo; it only ever rebases your own PRs. A repo's Auto-rebase check stays in its ⋯.
- **Changed** A repo's Auto-rebase switch an earlier version saved as off is ignored, so its PRs are rebased while
  Auto-rebase is on, and it is dropped at the next Save. `pr-watch-ctl.sh auto-rebase-on|off <repo>` is refused.

## v1.87.3 · 2026-10-06

### A slow `claude auth status` is not "not logged in"

- **Fixed** A Claude Code login check that takes longer than 30 s (about 24 s on a busy Mac, even when logged in) no
  longer says "Claude Code is not logged in": background reviews' health line and the Errors panel say "Claude Code
  did not answer its login check in 30 s", with no login fix, and the PRs wait and are tried again at the next check.
- **Fixed** Only `"loggedIn": false`, or a failed check with no answer in it, counts as logged out; the setup page's
  Check says a slow check the same way.
- **Changed** A good login check is kept 10 min, so the background starts after it do not wait for the check again.

## v1.87.2 · 2026-10-06

### Conditional GitHub reads: an unchanged answer is a 304
- **Changed** The watcher's, the dashboard's and the reviews' plain REST reads of GitHub (a PR's reviews, the repo,
  main's head) ask with the ETag of their last answer. Unchanged, GitHub answers a tiny 304, not counted against
  your API limit, and the kept answer is used. GraphQL reads have no ETag and go in full as before.

## v1.87.1 · 2026-10-06

### The tour's card no longer covers what it lights on a phone or a short window

- **Fixed** On a narrow, short window (a phone), the tour's card for a long stop such as **My PRs.** covered the tab
  it lights. When neither side of what it lights has room for the whole card, the card now takes the taller side
  and its words scroll inside it, by touch or by keys, with **Next** always in view. The next stop starts at its
  first word.
- **Fixed** When the page scrolled so that what the tour lights sat below the window, its card could sit partly
  outside the window. It stays inside now.

## v1.87.0 · 2026-10-06

### Up to 8 workers per review queue; past 4 the question says what each one takes
- **Changed** Each review queue (PR reviews, My PRs) takes 1 to 8 workers, up from 4: ▲ greys at 8 ("8 at most"),
  and the ring keeps one arc per worker.
- **Changed** The question before more workers reads as an action: "Add another PR-review worker?" (or My PRs),
  "5 reviews would run at the same time, each using your Claude usage.", Cancel or Add a worker.
- **Added** Past 4 it asks every time, also in its quiet time, and says how much memory each review of that queue
  took on this Mac: the average peak of its last 10 ("not known yet" with fewer than 3). Its share of your 5-hour
  window is not shown: PR Watch cannot read that window.

## v1.86.0 · 2026-10-06

### My PRs has its own Auto review switch, next to Auto-rebase

- **Added** An **Auto review** switch next to **Auto-rebase** on the My PRs title, an **Auto-review my PRs** row in
  the menu-bar panel, and the same in Settings → Reviews (`auto_review.mine.on`, on by default). Off, no private
  review of your PRs starts by itself (a new PR, a push, an edit of the title or description), the queued ones
  leave the queue at once, and a running one goes on. **Review now** on a card still runs one. On again, the PRs
  new or pushed meanwhile go in the queue at the next check. Automatic review off still stops them all. Each flip
  is a settings.log line.
- **Changed** A My PRs card says **Review now** starts its next review while the switch is off, not that it
  starts by itself.

## v1.85.5 · 2026-10-06

### A PR of yours built on another open PR shows grey "Base moved" when that PR moves, red only on a conflict
- **Changed** A My PRs card whose base is another open PR, behind it with nothing in conflict, is grey **Base moved**,
  folded with the quiet ones, also while queued or reviewing. Its line is muted: "Base moved: 1 commit of feature/x
  (#72) is not in this branch", with Copy as prompt. The band counts it ("1 base moved"); the panel's row says "base
  moved" in grey.
- **Changed** Still red: a conflict with that PR (**Conflicts**), a rebase of it that skipped, behind main, and behind
  a base branch no open PR has. The tour and the My PRs page say so.

## v1.85.4 · 2026-10-06

### The test that Settings is in sections with a sidebar passes again
- **Fixed** The test that every Settings field is in exactly one section failed since "Model per review"
  (1.84.0): that item replaced Review with and Effort by a row of two lists for each of the 7 kinds of session, on
  purpose, and the test still expected only the sheet's own fields. It now counts the sheet's fields and each kind's
  two lists, and also checks that no field is drawn twice. Nothing changes in the app.

## v1.85.3 · 2026-10-06

### Activity: a Settings save names only what it changed
- **Fixed** Since 1.84.0, the first Save of Settings put `auto_review.models` in Activity's "Settings changed" line
  and in settings.log, even when you changed only another field: Save writes each kind of review's default model
  out. A kind of review now counts as changed only when the model or effort it runs with changes, and the line
  names that one, e.g. `auto_review.models.conflict.model: opus → sonnet`.

## v1.85.2 · 2026-10-06

### Your own rebase that changes no patch keeps the private review
- **Changed** A push to a PR of yours that only rebased it (by hand, or by a session) keeps its private review when
  `git range-diff` finds each patch the same and no merge commit came, as Auto-rebase's own push already did: the
  review moves to the new head, findings and marks kept, their lines moved, the card says "carried over from …
  after a rebase on …", one line in the actions log, and no private review is queued. A rebase that also changes a
  patch is a push as always.
- **Changed** A PR built on another one, rebased onto that PR's new head, is compared from the base commit its
  review read, kept with the review from now on; so the PR below's old commits are not taken for its own.

## v1.85.1 · 2026-10-06

### Settings' Model per review and the panel's Working hours row fit their boxes again
- **Fixed** Settings → Reviews, Model per review: its rows take one column, the captions hidden, by the width they
  have, not the window's. In windows of about 700 to 870 px the two lists wrapped and the Model and Effort captions
  stacked over the first list; in the component gallery's narrow frame the rows were cut.
- **Fixed** The menu-bar panel's check menu with Working hours off: the row ran past the menu's right edge since the
  "?" after Working hours took its room. It fits on one line again: the switch gives back the empty sides around its
  smaller track, and the note says "off: same at any hour" (the dashboard's menu keeps "off: the same at any hour").

## v1.85.0 · 2026-10-06

### A question circle next to each switch says what it does
- **Added** A small **?** after each switch's name on the dashboard and in the menu-bar panel: Automatic review,
  Notifications, Working hours (in the check menu), each repo's Auto review and Auto-rebase, Auto-rebase and Enable
  Auto-fix next to My PRs, and each PR's Auto-fix. Hover it, Tab to it or tap it: it says what the switch does on,
  what off, and its default. A click on it never flips the switch. Settings keeps its help line under each field.
- **Changed** The switches' old hover words are gone: the **?** says it, from one list of words. Automatic review's
  hover now only names its limits, when you set some.

## v1.84.0 · 2026-10-06

### Model and effort per kind of review, in Settings; a trial of Sonnet for your PRs' rechecks
- **Added** ⚙ Settings → Reviews → **Model per review**: a row per kind of session (full review of others' PRs,
  their recheck, your first private review, your private recheck, description-only pass, conflict pass, channel
  session), each with a model (Opus, Sonnet, Claude Code's default) and an effort (Claude Code's default, Low to
  Max). Each list is checked as you type, red on its own.
- **Added** The trial: your private recheck runs on Sonnet by default, where a miss is cheap and the next pass reads
  that code again; everything else on Opus. Its row says so and links the week's numbers.
- **Added** Activity's **Models this week**: per kind and model, the passes, new findings a pass (your private
  reviews), the findings a later pass raised on code it had read (missed), and the use in units a pass and its share.
  PR Watch cannot read your plan's 5-hour window, so the share is of these sessions' use.
- **Added** Each session's model shows on its card and in Sessions ("Sonnet", "Opus · high effort").
- **Changed** Review with and Effort are gone from Settings: an older config's single keys are every kind's default
  until the next Save; one that is no valid choice is dropped on Save instead of blocking it.
- **Changed** A config without the keys now runs Opus (Sonnet for your private recheck) instead of Claude Code's own
  model.

## v1.83.1 · 2026-10-06

### What the review did: the Step column stays on one line
- **Fixed** On a reviewing card, the "What the review did" table no longer breaks its Step column one letter per
  line ("S/T/E/P", "Ti/c/k/et"), every row five lines tall. The step and its × count never wrap; What it did and
  Why still do.

## v1.83.0 · 2026-10-06

### Sessions: every session PR Watch starts, live or ended, and any rogue one
- **Added** **Sessions**, next to Activity: every Claude session PR Watch started in the last 4 weeks (a review
  pass, a private review or recheck, a conflict pass, a reopened session, a channel's review), live first. Each row
  says its PR, its job and its head, what it is now (running, idle and open for questions until 18:27, holding its
  channel, or ended with when and why: "finished: 2 findings", "Stop from the dashboard", "time limit", "died: exit
  1", "replaced by a newer review", "channel closed", "its window is gone"), when it started, its actions and its use
  of your Claude usage in units from its own session file, with Open terminal, Stop or End session and Export where
  they apply.
- **Added** Rogue sessions are red rows with **End it**: a window of PR Watch's or a Claude Code process it started
  that no record holds, a record whose window is gone, a window past its time limit and its time open for questions.
  Each check looks for them; one found again at the next check is one warning in Errors, recovered once none is left.
  PR Watch's own tmux server and the review timer show as such, never as rogue.
- **Added** The Sessions link and the menu-bar panel's new **Sessions** row count the sessions that run now, red
  with the rogue ones; the panel's row opens the dashboard at Sessions. The tour has a Sessions stop.
- **Changed** Each start and end of a session, and why it ended, is a line in `sessions.log` in the state folder,
  kept 4 weeks (the records PR Watch keeps of running sessions are still dropped when a window closes).

## v1.82.14 · 2026-10-06

### The test that a reviewing card's step count moves at once passes again
- **Fixed** The test that the running step's count moves on the card at once, and on the lock at most every 20 s,
  failed since "A reviewing card shows the review's steps": that item added the six steps' counts and "What the
  review did" to what the status loop saves for the card, on purpose, and the test still compared the whole record.
  It now reads the running step and its count, as the card does, with its checks unchanged, and also checks that the
  six steps' counts say the same. Nothing changes in the app.

## v1.82.13 · 2026-10-06

### A finished review's fold on a card has the arrow, as every plain control
- **Fixed** The line "Reviewed · N steps done…" and the fold "What the review did" on a card showed the hand; a
  plain control has the arrow, as in a Mac app (the hand is for links only).

## v1.82.12 · 2026-10-06

### The test that a new file stays small passes again: selfreview.py split by job
- **Fixed** The guard test that a source file not in its baseline stays within 400 lines failed since "A reviewing
  card shows the review's steps": that item added six lines to bin/selfreview.py, bringing it to 406. One whole job
  moved out into its own file, bin/selfnews.py: what the watcher saw on a PR of yours since its last private review
  (a new PR, a push, an edit of its title or description). selfreview.py is down to 359 lines, so the next small
  change fits. The test and its limit are unchanged. Nothing changes in the app.

## v1.82.11 · 2026-10-06

### The test that a failed session is cleaned up and the next PR starts: already fixed
- **Fixed** The tests job showed this test failing on v1.81.13. That release came out before the test's
  fix, which is in v1.82.2 and later; the full suite passed it on v1.82.2 and v1.82.6. Nothing changes in
  the app or the test.

## v1.82.10 · 2026-10-06

### The test that a queued pass waits while every worker is busy: already fixed
- **Fixed** The tests job showed this test failing on v1.81.13. That release came out before the test's
  fix, which is in v1.82.1 and later; the full suite passed it on v1.82.2. Nothing changes in the app or
  the test.

## v1.82.9 · 2026-10-06

### The test that a refused step is in the Errors panel once: already fixed
- **Fixed** The tests job showed this test failing on v1.81.13. That release came out before the test's
  fix, which is in v1.81.14 and later; the full suite passed it on v1.82.2. Nothing changes in the app or
  the test.

## v1.82.8 · 2026-10-06

### The test that a failed session leaves another session's lock: already fixed
- **Fixed** The tests job showed this test failing on v1.81.11. That release came out before the test's
  fix, which is in v1.81.13 and later; the full suite passed it on v1.81.13 and v1.82.2. Nothing changes in
  the app or the test.

## v1.82.7 · 2026-10-06

### PR cards newest first, in every band
- **Changed** Every band lists its cards newest first, the repos mixed, on All and on each repo's tab: the PR that
  last moved (a push, a comment or review, a resolve, a title or description edit, a check that turned red, its
  opening) is on top. Your turn is no longer smallest first.
- **Changed** A card's age is how long ago its PR last moved.
- **Changed** My PRs keeps what needs you first; within each state, the PR that last moved is on top.

## v1.82.6 · 2026-10-06

### The test that a background review runs from inside the app: already fixed
- **Fixed** The tests job showed this test failing on v1.81.11. That release came out before the test's
  fix, which is in v1.81.12 and later; the full suite passed it on v1.81.13 and v1.82.2. Nothing changes in
  the app or the test.

## v1.82.5 · 2026-10-06

### The test that a pass ending between checks frees its worker passes again
- **Fixed** The test that a review ending between two checks lets the next PR start at the next tick expected
  that tick to start it without a check. But the end of a review asks the watcher for a check at its next tick
  (so its card leaves "Reviewing now" at once), and that check starts the next PR. The test now says so; the
  "no check" part moved to the Stop test, where it is true: a Stop asks for no check. The app is unchanged.

## v1.82.4 · 2026-10-06

### The test that background reviews run one at a time, smallest first, passes again
- **Fixed** The test that background reviews run one at a time, smallest PR first, then stay open for questions
  and close saw two reviews start in its first check: since "A queued review starts at once while its queue has a
  free worker" the first PR's pass ends in the middle of the check, and the next PR starts in that same check. The
  test's passes now end when the test says, between two checks, so each check starts one PR, as the test means. The
  app is unchanged.

## v1.82.3 · 2026-10-06

### The test that a recheck in an open window ends with the window passes again
- **Fixed** The test that a recheck asked in a review's open window is ended when the window closes lost its second
  PR: since "A queued review starts at once while its queue has a free worker" the first PR's pass ends in the middle
  of the check, the second PR starts in that same check, and both windows closed together 30 minutes later, before
  the test could close the second one itself. The test's first pass now ends when the test says, between two checks,
  so the second PR starts at the next check, as the test means. The app is unchanged.

## v1.82.2 · 2026-10-06

### The test that a failed session is cleaned up and the next PR starts passes again
- **Fixed** The test that a failed review session is cleaned up and the next PR's review starts never saw the failed
  session's window: since "A queued review starts at once while its queue has a free worker" the pass starts in the
  middle of the check, its test Claude Code failed at once, and the end of that same check cleaned it up before the
  test could look. The test's Claude Code now fails when the test says, between two checks, as the test means. The
  app is unchanged.

## v1.82.1 · 2026-10-06

### The test that a queued review waits while every worker is busy passes again
- **Fixed** The test that a new PR waits in the queue while its one worker is busy read the wrong moment: the test
  log keeps the calls of every check it ran, and the test looked at the first check's, which recorded nothing about
  the queue. It now reads the check it ran for that purpose. The app is unchanged.

## v1.82.0 · 2026-10-06

### A reviewing card shows the review's steps and what it did, live
- **Added** Under "Reviewing · 3/6 Code" a card lists the review's six steps, live, as its status on GitHub does:
  each one done, working (a spinner), waiting or skipped (with why, e.g. "no ticket named in the branch, title or
  description"), what it does, and its action count ("done · 3 actions"). Under them, folded, "What the review did ·
  7 actions": the same rows as GitHub's table (step, what, why, ×). Read from the pass's own files, never GitHub.
- **Added** When the review ends, the list folds to one line, "Reviewed · 4 steps done, 2 skipped"; a click opens
  it. It stays until the PR's next pass.
- **Added** Your own PRs' private reviews show their steps too: Lock, Comments and Verdict are skipped (nothing goes
  to GitHub), the others live. The session writes its steps into a file on this Mac; nothing of it is posted.
- **Changed** In the step bar a skipped step is grey, not green.
- **Fixed** The finished lock said "1 steps done" when only one step ran; it says "1 step done".

## v1.81.14 · 2026-10-06

### The test that a refused step is in the Errors panel once passes again
- **Fixed** The test that a step a background review was refused shows in the Errors panel once saw nothing there:
  since "A queued review starts at once while its queue has a free worker" the pass starts in the middle of the
  check, its test Claude Code finished at once, and the end of that same check read the session's log before the
  test wrote the refused steps in it. The test's Claude Code now ends its pass when the test says, between two
  checks, as the test means. The app is unchanged.

## v1.81.13 · 2026-10-06

### The test that a failed session leaves another session's lock passes again
- **Fixed** The test that a failed review session leaves the lock of a session that claimed the PR since never saw
  the failed session's window: since "A queued review starts at once while its queue has a free worker" the pass
  starts in the middle of the check, its test Claude Code failed at once, and the end of that same check cleaned it
  up before the test could look. The test's Claude Code now fails when the test says, between two checks, as the
  test means; the test of a session that says why its Claude Code ended does the same. The app is unchanged.

## v1.81.12 · 2026-10-06

### The test that a background review runs from inside the app passes again
- **Fixed** The test that a background review runs from inside the app saw two Claude Code runs since "A queued
  review starts at once while its queue has a free worker": it copied the test state into the app before your own
  PR was marked seen, so that PR got its first private review, which now starts in the same check once the other
  review ends. The test now marks it seen first. The test's checks and the app are unchanged.

## v1.81.11 · 2026-10-06

### The test that Review now on your own PR runs a full review: already fixed
- **Fixed** The tests job showed this test failing again on v1.81.4. That release came out before the test's
  fix, which is in v1.81.7 and later. Nothing changes in the app or the test.

## v1.81.10 · 2026-10-06

### A finding about the PR description alone never holds the approval
- **Changed** On others' PRs, an ask on the description or the title holds nothing: the triage note says it (its
  first line "One ask on the description.") and the review record marks it, and with nothing else open the review
  approves (auto approve) or says "ready for approval" (manual approve), never a change request for a description
  edit. A PR not into the default branch keeps its change request: it is never approved.
- **Changed** `end-pass` refuses `--verdict request` (exit 4, nothing done) when the note's first line says every
  ask is on the description or the title, no thread of the reviewer's is open and the PR is into the default
  branch; start-pass's verdict line says the rule. Your own PRs: unchanged.
- **Changed** The pr-review skill's "What to raise", verdict, triage and record parts say it.

## v1.81.9 · 2026-10-06

### The test that a queued Review now outlasts a check with nothing new: already fixed
- **Fixed** The tests job showed this test failing again on v1.81.4. That release came out before the test's
  fix, which is in v1.81.5 and later. Nothing changes in the app or the test.

## v1.81.8 · 2026-10-06

### The test that Review now after an edit of your PR's title runs a full review passes again
- **Fixed** `test_sessions.PrivateReview` failed on v1.81.3 (`0 != 1 : same head…`): its test asked that a second
  Review now on your own PR, at a head and text already reviewed, is refused. Since "Review now on every PR card,
  always" that press runs a full private review on purpose, as another test checks. The test now checks the edit
  part only: after a title edit the check queued as a short pass on the text, Review now starts a full private
  review in its place. Nothing changes in the app.

## v1.81.7 · 2026-10-06

### The test that Review now on your own PR runs a full review passes again
- **Fixed** The test that a second Review now on your own PR, at a head already reviewed, runs a full private
  review failed since "Review now on every PR card, always": it then asked for the public Review now while that
  second pass still ran, so it got "its review runs already" in place of "is your own PR". It now waits for the
  pass to end first. The test's checks and the app are unchanged.

## v1.81.6 · 2026-10-06

### A queued review starts at once while its queue has a free worker
- **Changed** A review the check queues starts right after the check read its repo, while its queue (PR reviews or
  My PRs) has a free worker, not at the end of the whole check: the same start step and checks as Review now (the
  switches, the working hours, the limits, the wait for an author, a head already reviewed). One that must wait
  stays queued.
- **Changed** Between two checks, a worker that comes free (a review ends, a Stop, a time limit) takes the next
  queued PR at the next tick, within 10 s, not at the next check.
- **Changed** Go first shows only while every worker of its queue is busy (cards, the panel's rows); a queued PR a
  free worker takes says "starting" in the panel. In Manual and after Shut down Go first stays: nothing starts it
  by itself there.
- **Fixed** A queued PR held back by its repo's failing start, or by its channel reading a push, no longer shows a
  place in the queue as if it were about to start.

## v1.81.5 · 2026-10-06

### The test that a queued Review now outlasts a check with nothing new passes again
- **Fixed** The test that a Review now waiting in the queue survives a check with nothing new, then starts as a full
  review, failed since "Review now on every PR card, always": it put the waiting entry in line without the "full"
  mark a press writes, so the check dropped it as a plain recheck. The entry now looks like a real press. The test's
  checks and the app are unchanged.

## v1.81.4 · 2026-10-06

### The test that a new file stays small passes again
- **Fixed** The guard test that a source file not in its baseline stays within 400 lines failed since "Review now
  on every PR card, always": that item added one line to bin/selfreview.py, bringing it to 401. The check of a full
  pass, written in two places, is now one function (selfrecheck.full()), and selfreview.py is back to 400 lines.
  The test and its limit are unchanged. Nothing changes in the app.

## v1.81.3 · 2026-10-06

### Review now on every PR card, always: a press runs a full review, on others' PRs and on yours
- **Changed** Review now is on every PR card no review runs on or waits for (each repo's tab, All, Author's turn,
  Ready for your approval, My PRs, the menu-bar panel's rows), also on a PR reviewed at its head with nothing new
  since. A press runs a full review: the whole PR and its ticket, as a first review. On others' PRs earlier comments
  keep their rules (a resolved thread is never raised again); on yours, findings marked Done or Not relevant stay
  settled and the ticket's criteria are checked again. It stays queued through checks that find nothing new, and
  its one more try after the time limit is a full review too. Automatic passes stay rechecks; Go first only moves a
  pass ahead. The daily limit counts a press, and a limit that stops it says so on the card at once.

## v1.81.2 · 2026-10-06

### The install-copy test passes every time
- **Fixed** test_a_copy_is_the_install_with_every_path_moved_to_its_own_folder failed now and then in full runs.
  A copied install keeps the times the real install wrote, and the test read each time from its own sandbox's
  start. On a busy Mac the two sandboxes started a second apart, so one time read +0s in one and +1s in the
  other. Both sandboxes now share one start. Nothing changes in the app.

## v1.81.1 · 2026-10-06

### After the first private review, a pass on your PR is a recheck: it converges
- **Changed** After the first private review of your own PR, a push gets a recheck, as others' PRs do: it reads what
  changed since the last review (`git diff`, or `git range-diff` after a rebase) and the code around it, checks each
  earlier finding, and raises a new one elsewhere only for a real defect (wrong behaviour, data loss, a race,
  security). A finding marked Done or Not relevant is never raised again. The card says "recheck since 3b57126".
- **Changed** A full review comes back with Review now (Go first only moves a pass ahead), by itself when 40 % or
  more of the PR's lines changed since its last full review, and with a merge commit since the last review. The
  first review of a PR stays a full one.

## v1.81.0 · 2026-10-06

### The first private review goes through the ticket criterion by criterion, critical first
- **Added** The first private review of your PR fetches its ticket and the ticket's parent (the jira-ticket skill's
  fetch, which only prints them) and checks each acceptance criterion before any detail: met, partly, missed or out
  of scope, with where the code meets it and its test. The table folds under the card's findings ("AC 6 of 7 met ·
  1 partly"); a recheck updates only the criteria its change touches.
- **Added** Each finding is critical or minor. Critical: a criterion partly met or missed, wrong logic or flow, data
  loss, races, security, and a log format or a metric that differs from the ticket. Minor: a description that
  misstates the code, the tests or the risk. Critical ones come first, each marked, and the card's word counts them
  ("2 findings · 1 critical").
- **Changed** Style, formatting, naming and wording are no longer findings in a private review.

## v1.80.0 · 2026-10-06

### Tests: one bytecode cache per run, about half the time per test
- **Changed** Every Python process of a test run reads one bytecode cache, compiled once at the run's start
  (`tests/bytecode.py`). Each sandbox's fresh HOME had none, so each fake gh call, watcher cycle and dashboard
  compiled again all it imported: a fake gh call now takes 54 ms (was 145), a background review test 3.0 s (was
  7.5), a part of page tests 42 s (was 80).
- **Changed** Test parts hold 6 tests (were 3): fewer class setups per run.
- **Added** The "== budget" line of `tests/run.sh` says the tests' minutes first.

## v1.79.1 · 2026-10-06

### The slow-check schedule test passes every time
- **Fixed** test_a_check_longer_than_the_interval_has_the_next_one_an_interval_after_its_end failed now and then in
  full runs. The fake GitHub moved the test's clock on at each call without a lock, and the cards' read makes up to
  12 calls side by side: two calls that read the same time moved it on once, so the check's end changed from run to
  run. When it ended on a whole minute, the test's "old slot" was the next check's own time, and a full check ran.
  The fake GitHub now moves the clock under its own lock, and the test's old slot is the check's end when that is
  on a minute. Nothing changes in the app.

## v1.79.0 · 2026-10-06

### Beta updates: each version at once, for who opts in
- **Added** ⚙ Settings → Updates → **Beta updates**, off by default. On, you get each new version as soon as it is
  built, before its full tests have run; Update, its dialog and What's new say "beta" next to such a version
  ("v1.79.0 beta"). Off, an update takes only versions whose full tests passed, in the app and in a git checkout.
- **Added** `bin/release.sh --prerelease` publishes a version as a beta (a pre-release on GitHub), and
  `bin/release.sh --promote vX.Y.Z` makes it a full release, in one call, once its full tests pass.
- **Changed** With Beta updates off, a git checkout takes only a release tag whose full release is out on GitHub,
  never one whose release is a draft or not made yet.

## v1.78.5 · 2026-10-06

### The test that what waits for a review is the queue passes again
- **Fixed** The test that no page, tour stop or doc says "the line" for the review queue failed since a wrong field
  in Settings turns only itself red: the Settings docs called the line of fields to fix "the line at the top". They
  now call it the "Not saved" line at the top; the test and its assertions are unchanged.

## v1.78.4 · 2026-10-06

### Auto-fix on each My PRs card is a toggle that stays on for that PR
- **Changed** A My PRs card shows its own **Auto-fix** switch when it has open findings, or while its Auto-fix is
  on (so you can turn it off), not on every reviewed card.
- **Changed** What it sent sits under the switch: "sent to API-12 at 12:41 (f1, f3)", without "on ·".

## v1.78.3 · 2026-10-06

### The test that the unit tests leave the temp folder clean passes again
- **Fixed** The test that a run of the unit tests leaves nothing in the temp folder failed since "One reader of
  GitHub" only because one of those unit tests failed: the test of a lock's age across checks, fixed just before
  this. Nothing else in them writes outside their own folder. The test's checks are unchanged.
- **Changed** When the unit tests it runs fail, the test's message now starts with their names, not a row of dots,
  so the bug the tests job files names the real cause.

## v1.78.2 · 2026-10-06

### The test of a lock's age across checks passes again
- **Fixed** The test that a lock's text change keeps its age from one check to the next failed since "One reader
  of GitHub", where it was written and never run: its lock text had no colour dot, so the cards' read did not take
  it for a lock (a lock is known only by its exact format, so a finding saying "reviewing" never is one). The test
  now uses a real lock's text; the code and the assertions are unchanged.

## v1.78.1 · 2026-10-06

### The test of importing a running checkout into the app passes again
- **Fixed** The test of the app's first setup next to a running checkout failed since "One reader of GitHub", for
  the same reason as the test of the dashboard inside the app: the tests read the cards before the app's server
  started on its setup page, with no config yet. The fix there clears it; nothing else in that test changed.
- **Changed** That test also checks that the app's dashboard, in the state folder it shares with the checkout, shows
  the cards the checkout's check read there, as the checkout's dashboard does.

## v1.78.0 · 2026-10-06

### Auto-fix per PR: a switch on each My PRs card; Enable Auto-fix only shows them
- **Changed** The Auto-fix switch next to the My PRs title is now **Enable Auto-fix**: it sends nothing by itself.
  On, each My PRs card gets its own **Auto-fix** switch at its foot, off until you turn it on. Before, every new wave
  of findings went to your Claude session at once, with no time to read them and dismiss some.
- **Added** A card's **Auto-fix** on sends that PR's open findings (none marked Done, Not relevant, Left as is or
  fixed locally) to the Claude session on its branch now, to fix, test and stage (never a commit or a push), then
  each new wave of that PR by itself. The card says "on · sent to API-12 at 12:41 (f1, f3)". Off stops the sends for
  that PR; **Send to channel** still sends one to read. Kept per PR in the state folder; each flip is a line in
  Activity. Not in the menu-bar panel, not on the phone.
- **Changed** With a PR's own Auto-fix on, its next review opens the PR's channel for the new findings also when
  "Open a channel for findings by itself" is off.

## v1.77.6 · 2026-10-06

### The tests start the app's own dashboard on its setup page again
- **Fixed** The test of the dashboard inside the app failed since "One reader of GitHub": the tests read the cards
  before a server starts whenever the test sandbox had a config, also for the app's server, which reads its own
  config in Application Support and had none yet. The tests now ask the started copy which config it reads.
- **Changed** That test's menu bar count leaves out a PR a live "reviewing" lock holds, as the menu bar does now that
  the check writes the cards.

## v1.77.5 · 2026-10-06

### The channel box's session picker has the arrow, as every plain control
- **Fixed** The rows of the picker of sessions on a PR's branch showed the hand; a plain control has the arrow, as in a
  Mac app (the hand is for links only).
- **Changed** The check that no served page sets the hand runs without a browser, and names the line that does.

## v1.77.4 · 2026-10-06

### Renaming a repo renames it in the rules at once, and its rules follow it
- **Fixed** Settings → Repos & rules: a new short name for a repo shows in every rule's repo dropdown as you type, and
  a rule on that repo keeps pointing at it; Save writes the new name, so the rule still applies. Before, the dropdowns
  were filled once when Settings opened, and a rename left the rule on a name that no longer matched.
- **Changed** A rule on a repo you no longer watch reads, for example, "web (no longer watched)" in red, until you
  pick another repo or remove the rule; Undo on Stop watching brings it back as it was. A rule's `owner/name` written
  by hand shows as its repo and stays as written.

## v1.77.3 · 2026-10-06

### Settings: a wrong field turns only itself red, and its red goes the moment it is fixed

- **Fixed** One mistake in a rule or a group no longer turns every rule and group red: the rule's own row says what is
  wrong under it, with only the box to fix in red. A repo's row works the same way.
- **Fixed** A rule, a group or a repo is checked again as you type, with the same rule Save applies: its red, the
  section's red dot and the "Not saved" line at the top go the moment it is fixed, with no Save.
- **Changed** What only Save can check (a repo's local folder, what `gh` reads) stays red on its own row until that
  row changes, and comes back only from a Save.
- **Changed** A rule left blank (nothing picked) is no longer a change: Save drops it, as it drops an empty group.

## v1.77.2 · 2026-10-06

### One reader of GitHub: the page shows what the check read
- **Changed** The watcher's check is the one reader of GitHub: right after its look at each repo it reads what the
  cards need (checks' pills, locks, change requests, behind main, My PRs) and writes them whole; the page draws them
  the moment the check writes them. The dashboard no longer reads GitHub every 20 s while a page is open: half the
  GitHub calls, and one moment of truth.
- **Changed** A check that runs never covers or greys the cards: the chip says it. The grey cover shows only when
  something is wrong (the check could read no repo, with Retry, which is Check now; the dashboard restarting or
  stopped; an update installing), never "Reading GitHub…" or "Waiting for GitHub": the cards are never old by their
  age alone. "data from" is the time of the cards; in Manual the cards are as of the last Check now.
- **Changed** A PR of yours is queued only by the check that sees it; the dashboard queues nothing by itself. Until
  then its card says "Starts by itself".
- **Fixed** After Approve on a card, the card shows it approved at once, before the next check reads it on GitHub.

## v1.77.1 · 2026-10-06

### Coming back to the window never blurs the cards
- **Fixed** Back at the window after a while, the cards no longer go grey and blurred under "Reading GitHub…" for the
  read the return starts: they stay sharp, the chip says Checking… while that read runs and for the first 30 s, and
  they change when it comes back. The same in the menu-bar panel and on the phone.
- **Changed** The grey cover shows only when something is wrong: a failed read (with Retry), the dashboard restarting
  or stopped, an update installing, or no read for 2 min while the page shows ("Waiting for GitHub", with Retry).

## v1.77.0 · 2026-10-06

### pr-watch tells the Claude session on your PR's branch each new finding
- **Added** With **Auto-fix** on, pr-watch finds the Claude session open on this Mac on your PR's branch and tells it
  the open findings, then each new review's result, a mark you set on the card and each message the review writes to
  it, through Claude Code's own session messaging. Nothing to press, and nothing to watch.
- **Added** The channel box on a My PRs card says who is told ("Telling API-12 (idle) · told 12:41 (f1, f2)"), with
  **Stop telling** and **Tell again**. Several sessions on the branch: a picker of only those, the most recent
  discussion first. A message held for your approval in that session, or one it did not take, is said on the box.
- **Changed** pr-watch carries each channel's messages: what your session writes to the review is typed into the
  review's window, so no side watches the channel's file (Claude Code ends every watch after 30 min). A channel
  pr-watch carries closes without waiting for acks.
- **Changed** Auto-fix is the switch for all of it: off, pr-watch tells your sessions nothing by itself (no message,
  no line at a prompt); **Send to channel** on a finding still tells the session on the branch, also for a finding
  already in the channel.

## v1.76.3 · 2026-10-06

### A finished pass's head is in past.json the moment its end shows
- **Fixed** A pass's record goes into past.json before sessions.json shows it, so whoever sees a pass's end (the page,
  a reopen, a test) also finds the head it read. Before, a read between the two writes saw the end with no head, and
  test_the_session_is_kept_closed_and_reopened_with_its_memory_in_its_folder_made_again failed under load.

## v1.76.2 · 2026-10-06

### A push the channel's review reads counts as that head's review
- **Changed** The review answering on a PR's channel records its reading of a push the other side announces as
  that head's private review (`channelread.py start` and `end`): what the push fixed, what is new and what is still
  open, posted in the channel; the private review queued for that head leaves the queue ("already read in channel
  api-199"), so the head is not reviewed twice.
- **Fixed** The channel's review and a private review of the same PR no longer share one start file and one
  findings file (one could delete the other's draft): the channel's reading has its own.
- **Changed** While the channel's review reads a push (a review's time limit at most, and only while its session
  answers there), no private review of that PR starts, the queued one for that head is not shown, and Review now on
  that head says why; a reading stopped before its end records nothing and the queued review runs as before. It
  never records while a private review of the PR runs, nor over a review that moved meanwhile.

## v1.76.1 · 2026-10-05

### Another reviewer's approval is not news, and a pass that finds nothing new still leaves Your turn
- **Fixed** Another reviewer's approval with no text and no comments, also one GitHub dismissed since, no longer
  counts as news: no event, no review pass and no "replied" on the card. An approval with text or comments, or a
  change request, still does.
- **Fixed** A review pass at a head already reviewed no longer takes itself for a duplicate: it reads what came since,
  ends as usual and records its mark, so the card leaves Your turn. Before, it sat in Your turn with Review now,
  waiting on nothing.
- **Changed** `watch-prs.py end-pass --no-mark` is for an early stop only: it is refused (exit 4, nothing done) with a
  verdict, a triage note, or the pass's status at its last step.

## v1.76.0 · 2026-10-05

### A rebase by pr-watch moves the PRs of yours built on the rebased one

- **Fixed** When Auto-rebase or Rebase now pushed a PR of yours, a PR of yours built on its branch stayed on the old
  commits and showed red "Conflicts with feature/…". Now it follows in the same run: only its own commits move onto
  the new head (`git rebase --onto`), pushed with lease, then the PRs built on that one, base first. Same skips,
  one comment ("Rebased on feature/x 472b1ff after #149 was rebased on main"), and its private review carried over
  when its patches did not change.
- **Added** A PR left behind earlier (its private review ran, or it was rebased before this version) is moved at a
  later check while Auto-rebase is on, or by Rebase now on its own card ("Move its own commits onto #199's rebased
  head"). A PR whose base someone else rebased is left alone.
- **Added** Rebase now's question names the PRs that follow ("Follows: api #200 feature/x-part-2"); a run that passed
  one over says why.

## v1.75.1 · 2026-10-05

### The rebase comment says only what the PR's readers need
- **Fixed** The comment Auto-rebase and Rebase now leave on a PR after their push says what it was rebased on and
  why, the new head and the old one, and in plain words whether the changes moved: "The changes are the same; only
  the base moved.", or "The rebase changed the patches in `Svc.java`: worth a second look." with the files named.
  The check shows only when one ran ("`mvn -q verify` passed after the rebase").
- **Fixed** Gone from the comment: the line "Auto-rebase by pr-watch, for the PR's author.", "No check command set for
  this repo." and the tool names in brackets.

## v1.75.0 · 2026-10-05

### The test suite sets up once per class: one install copied, one Chrome with a private window per test
- **Changed** `box.install()` runs install.sh once per starting state for the whole run; every other sandbox that
  starts the same way gets a copy of what it did, every path moved to its own folder (`tests/installs.py`). A copy
  that names another folder, or a link out of its folder and the repo, fails the install; a sandbox with something
  running, a failed install and one that leaves a job running install for real. test_install still installs from
  scratch.
- **Changed** Each part of a test class starts one Chrome; each test's page is a private window of its own (a
  browser context: its own cookies, storage and cache), closed with its sandbox. A Chrome that stops answering is
  replaced at the next page.
- **Added** tests/run.sh's "== budget" counts the installs, dashboard starts and Chrome starts; after a full run a
  ratchet in tests/architecture.json lets them only go down (`tests/budget.py`).

## v1.74.0 · 2026-10-05

### Tests never write a file a running app reads in place
- **Fixed** Tests that rewrote the clock file, the fake gh's flaky.json or a fixture in place while the app or the fake
  gh read it (16 places, and 2 release lists). They now go through tests/sandbox.py: `set_clock()`, `box.flaky()`,
  `box.change_fixture()`, `box.hosts()` and the new `box.releases()`, written whole, under the fake gh's lock where
  it reads them. Every test keeps its assertions.
- **Added** A guard in test_architecture (tests/inplace.py) that names, by file and line, any other write or removal
  of a clock file, flaky.json or a fixture in the tests.
- **Changed** Until this and "The test suite sets up once per class" are both on main, a new flaky test is only named
  in flaky.log, not queued. The usage gate reads "15 % ahead", not "15 points ahead".

## v1.73.6 · 2026-10-05

### A finding already in the PR's channel says "in api-199 since 11:56", not Send to channel
- **Fixed** A finding pr-watch already put into the PR's channel no longer offers Send to channel. That covers the
  first message of a channel opened by itself or by Open channel, and a later review's new findings. The finding
  shows "in api-199 since 11:56", muted; a press sends nothing. Before, a press sent it a second time.
- **Changed** Send all to channel is gone while every open finding is in the channel and not answered yet. Otherwise
  it sends only the others.
- **Changed** A channel's first message names each finding by its id ("f1 · src/retry.py:42 …"), so the other side
  can answer one by id. Once it does, or the channel closes, that finding gets its Send back.

## v1.73.5 · 2026-10-05

### The review really joins its channel
- **Fixed** The review's join line is pasted into its window as one paste, then Enter, and counts only once seen
  sent (its input line empty again, or its log has it, within 10 s); Enter once more if not. Before, the keys came
  so fast that Claude Code took the Enter as part of a paste and the line sat unsent while the card said joined.
- **Fixed** A join never seen sent says "the review was not told to join: Open terminal and press Enter" on the
  card, never "joined", with one warning in Errors; once you press Enter in that terminal, the card says joined
  within a minute and the warning goes.
- **Changed** The review's side says "idle, listening" only while its watch of the channel's file runs; idle
  without it, "idle, not watching".

## v1.73.4 · 2026-10-05

### The unanswered-GitHub test passes every time
- **Fixed** test_a_read_github_does_not_answer_never_ends_the_loop_three_in_a_row_are_reported failed now and then
  in full runs. The test moved its clock by rewriting a file in place; the review's status loop read it empty
  between the two steps and took the Mac's real time, so its next try was set 10 days after the test's clock and
  never came. The tests' clock files are now written whole, and the tests' failing-call list (flaky.json) is
  written whole under the fake gh's own lock. The test also waits for the "not refreshed" error before it checks
  it, in place of a fixed 0.3 s pause. Its assertions stay.

## v1.73.3 · 2026-10-05

### The background queue test passes every time
- **Fixed** test_one_pass_at_a_time_and_each_waiting_pr_checked_again_when_its_turn_comes failed now and then under
  load: a PR's push the test made was lost, so that PR stayed queued. The fake GitHub writes its data file under its
  own lock when a review posts its lock; the test changed the same file without it, and the fake GitHub wrote back
  the copy it had read before. The test sandbox now changes the fake GitHub's data under that same lock. Nothing
  changes in the app.

## v1.73.2 · 2026-10-05

### The update test passes again after a release
- **Fixed** The test of the "Updating to …" line and What's new after an update failed every time right after a
  release. Its server reads this checkout's own CHANGELOG.md, and the test assumed it had an "Unreleased" section,
  which a release removes. The test now takes the release the update came from out of the server's own list.

## v1.73.1 · 2026-10-05

### The My PRs Auto-rebase test passes every time
- **Fixed** test_my_prs_auto_rebase_switch_next_to_the_title_and_what_it_did_on_the_card failed now and then under
  load: it wrote the rebase result in place while the page listened, the dashboard read the file still empty and
  set it aside as broken, so the card never showed the skip. The test now writes it whole.
- **Fixed** The test sandbox writes the fake GitHub's data and the phone's network file whole too, so a running
  dashboard never reads half of one.

## v1.73.0 · 2026-10-05

### The tests never show a notification on the Mac's screen
- **Fixed** A suite run no longer puts "PR watch · Error · channels: api #199 …" on the Mac's screen (a click opened
  an empty Script Editor). tests/test_channelauto.py's failed-join test reported an error with no notifier log set,
  so notify() ran the real osascript. Each test job now writes its notifications to a log of its own, a module run
  without tests/run.sh gets one from tests/sandbox.py, and test_channelauto checks the line in its own log.
- **Added** A guard: tests/noscreen comes first on every job's PATH, and its osascript and terminal-notifier refuse
  and fail the job in unittest's words, naming what it would have shown, so the runner's queue.log names it too.

## v1.72.3 · 2026-10-05

### The Review now card test passes every time
- **Fixed** The test of Review now's words on a card failed now and then on a busy Mac. It wrote the review queue
  without pr-watch's lock while the start of the review it had just asked for was still writing that file, and
  that write put back the queue it had read before. Tests now write a state file under pr-watch's own lock and
  whole (`box.put_state`). Also, the test's started review now keeps its one worker to the end, so nothing starts
  the PR whose queue line it reads. Nothing changes in the app.

## v1.72.2 · 2026-10-04

### A late read no longer puts back older cards
- **Fixed** On a busy Mac a read of the page could come back after one asked later and draw its older cards over
  the newer ones until the next read (seen: a My PRs card lost a channel's side it had just shown). The page now
  numbers its reads and drops an answer older than the one it drew.
- **Fixed** Open channel and Send to channel on a My PRs card: a read asked before the press no longer lands after
  its answer and takes the channel's box away, as the other buttons already ensured.

## v1.72.1 · 2026-10-04

### An edit of only the title or description gets a short pass on the description, not a full review
- **Changed** On your own PRs, an edit of only the title or description, at the head already reviewed in private,
  gets a short pass on the text, not a full review: it reads the new title and description against the review it
  has, checks the claims they make (the tests and commits they name, the ticket's acceptance criteria they say are
  met), marks the earlier findings about them fixed or still open, and may add findings about the text only. The
  code's findings stay as they are, with their marks. It waits and counts as one event, as a push does; actions.log
  says "short pass on the title and description queued".
- **Changed** A push still gets the full review: one before the short pass starts makes its queue entry a full one;
  one after it started stops it at its start and queues the full review in its place.

## v1.72.0 · 2026-10-04

### A review session with nothing left to answer ends by itself

- **Changed** A private review of your own PR whose card is clean (nothing found, or every finding fixed, done, not
  relevant or fixed locally) ends its session at the review timer's next turn, within a minute of its end, not
  30 min later; one with open findings stays open for your questions as before and ends once its last finding is
  marked, at once for a mark on its card. It waits while you have its terminal open (it ends within a minute after
  you close it) and while its PR's channel is open: a session the channel holds, or one about to join it, ends with
  the channel. A pass that recorded nothing keeps its time; other people's PRs keep their 30 min (a pass ready for
  your approval may be asked why).
- **Added** The card of a session that ended so says "session ended: nothing to answer", with Reopen terminal and
  Export as before; reopening it takes the note away.
- **Added** actions.log names each end of a finished pass's window and why: "nothing to answer (nothing open at
  3b57126)", "its 30 min open for questions are over", "closed from the dashboard" (End session), "its window was
  closed", "its Claude Code ended".
- **Changed** The private review's prompt says when its window closes; Settings' help for Open for questions, the
  tour's My PRs stop and the docs (Reviews, Settings → Reviews, My PRs) say the rule. New module bin/sessionend.py;
  the card's closed-session view moved there from dashboard/server.py. The tests' fake tmux answers list-clients.

## v1.71.2 · 2026-10-04

### An update that waits for jobs says the jobs running now, and installs the moment they end
- **Fixed** An automatic update that waits for running jobs names the jobs that run at that moment on the Update
  button's hover and in its dialog, never the list kept when it began to wait: a channel closed since is no longer
  named ("closed channels, still get this message").
- **Changed** A job's end tries the waiting update again at once, not at the next look up to 5 min later: a pass's
  end (also one run by hand), Stop or End session, a pass stopped or a session gone between two checks, a channel
  closed. It installs, or names the jobs still running. Two jobs that end together try one after the other.
- **Changed** With no job left, Update says "Nothing runs now: installing" and installs on the safe path; the hover
  says "Nothing it waited for runs now: it installs by itself, or press Update".
- **Fixed** A try that fails in its own process goes to the Errors panel, as the watcher's does; nothing tries
  while shut down, with auto-update off, or while an uninstall ends the sessions.

## v1.71.1 · 2026-10-04

### A PR on another PR's branch never says "Behind main"
- **Fixed** A PR of yours whose base is another PR's branch no longer says "Behind main" on its My PRs card: the
  first line names its base ("Behind feature/x", a long name cut, whole in its hover), and so does its row in the
  menu-bar panel.
- **Changed** The red line says plainly what behind means: "1 commit of feature/x (#72) is not in this branch", or
  "3 commits of main are not in this branch", in place of "the checks do not run on … as it is now". The count comes
  from GitHub's compare of the base's head with the branch, now for any base: the head of the open PR whose branch
  the base is, else the branch itself.

## v1.71.0 · 2026-10-04

### A PR with no ticket never shows "reading the ticket"
- **Fixed** A review of a PR whose branch, title and description name no ticket key said "step 2 of 6, Ticket ·
  reading the ticket". Now start-pass looks for a Jira key there (the Jira team's own key first, in any case; a
  lower-case key where a part of the branch starts; ids such as UTF-8 or GHSA-… are none); with none, the Ticket step
  is skipped from the first status on: grey on the lock with "skipped: no ticket named in the branch, title or
  description", counted as done in the bar, and the review reads the PR against its description.
- **Changed** The finished lock says why each step was skipped ("skipped: no ticket", "skipped: nothing posted",
  "skipped: not entered"), never a bare "skipped".
- **Added** The reviewing card says "no ticket" next to its step; a private review is told there is no ticket to
  read, and its My PRs card says "no ticket" too.

## v1.70.1 · 2026-10-04

### The tests that failed more than once on 2026-10-03 pass every time
- **Fixed** A reviewing card could step back (Reviewing · 3/6 after 4/6) and stay there until the review's next
  change: a read of the page that comes back after the card's step moved now reads once more.
- **Fixed** On a phone, the tour's card for a long stop (My PRs) covered what it pointed at when the header took one
  line more: the page scrolls that part up and the card sits under it.
- **Fixed** Retry on the grey page, and the page's answer after Approve, came from a read of GitHub already running
  before the press: they now wait for it and read once more, one read for presses that come together.
- **Fixed** Tests that failed on a busy Mac wait for what they check: the kept cards (test_native), a read of the page
  (test_stream), the live reviewing card, the panel's "Updating…", the tour at 320 px; 10 of 10 runs passed, four of
  them beside a run of five test modules at load 55 to 115. The panel menu test (hours that ended at 22:00) was fixed
  on 2026-10-03; the gallery, docs and app tests had found real bugs of the items they tested.

## v1.70.0 · 2026-10-04

### Review before the push: the reviewer reads your local changes through the channel, you push once
- **Added** When the session that fixes your PR says "fixed locally" in its channel (or Auto-fix staged the fix), the
  review reads that work in your checkout, against the head it reviewed, and answers per finding: git status, the
  commits since that head and the diff, read only (nothing written there, not even the index), and only in the folder
  the channel names: a clone of the repo on the PR's branch, where pr-watch's hook told a session, else the repo's
  folder from Settings.
- **Added** A finding the review sees fixed there is marked **Fixed locally** on the card; Done comes with the push. A
  new finding goes only on a line your work changed. Once nothing is left open the channel closes with "ready to push"
  and the card says **Ready to push**.
- **Added** A push of exactly the change the review read needs no new review: the review moves to the new head
  ("reviewed before the push") and the findings fixed locally are Done, also with automatic review off. A push with
  anything else in it (more changes, other spacing, a rebase) is reviewed again.
- **Changed** A new review that still finds a finding marked fixed locally opens it again; so does an Auto-rebase
  that carries the review over.

### Findings reach your Claude session in the repo by themselves: no copying from PR Watch
- **Added** A private review of your PR that leaves open findings opens the PR's channel by itself, as Open channel
  does (one per PR), and the review that found them joins it once its pass has ended. Settings → Reviews: "Open a
  channel for findings by itself", on by default.
- **Added** A Claude session you have open in a clone of that repo, on that PR's branch, is told once, at its start
  or its next prompt: "api #199: 2 open findings of the private review in channel api-199; join it with
  /open-channel join api-199 api", and the open-channel skill has it join. A session on another branch hears
  nothing; nothing to set: the hook finds the repo by the folder's git origin and the PR by the branch.
- **Added** Auto-fix, next to Auto-rebase on the My PRs title (off by default): off, the session that joins lists the
  findings and asks you before it changes anything; on, it fixes them, runs the repo's tests and stages the change.
  It never commits or pushes.
- **Added** The debate settles in the channel: a finding the session calls irrelevant, with a reason, is agreed or
  answered once; a second no is "author's call", never raised again. A fix shown staged by Auto-fix is "fixed, not
  pushed". A mark you set on the card is final: the review cannot change it, and the channel is told.
- **Changed** pr-watch's one hook in ~/.claude/settings.json ("Show waiting PRs when you start Claude") also runs at
  each prompt; it says nothing there unless a channel is open for the branch. An update adds it by itself.

### Send to channel on a My PRs finding, next to Copy as prompt
- **Added** Send to channel on each open finding of a My PRs card, next to Copy as prompt, and Send all to channel
  at the card's foot, next to Copy all as prompt (on the Mac only). The finding goes into the PR's channel as one
  message from the review, by its id, in the words of Copy as prompt; with no channel open the press opens one with
  only what was sent and copies its join line. The toast says "Sent to api-199".
- **Added** A finding sent shows "sent 20:58" until a message from the other side names it; a press meanwhile sends
  nothing ("Already in api-199 since 20:58"), and Send all skips it.

## v1.69.0 · 2026-10-04

### A channel never leaves a side waiting on nobody: leaving and closing are said in it and acknowledged
- **Fixed** A new private review of your PR no longer ends the review session that joined its channel without a word:
  that session runs in a window of its own (`pr-watch-<repo>-<PR>-channel`) and stays the review's side, and each new
  review posts its result into the channel by itself: what is new, fixed and still open, by id.
- **Added** Leaving and closing a channel are said in it and acknowledged: the open-channel skill appends a `leave`
  or `close` line, every listener answers with one `ack` line, and the closer waits 30 s at most for the acks, then
  says who did not ack. pr-watch's own close waits the same way, and the My PRs card keeps a note of why it closed.
- **Added** When the review's session ends anyway, pr-watch writes its leave line and the card says "the review left ·
  Open channel brings it back"; a message to the review with no answer for 5 minutes gets one line saying why, in
  amber on the card.
- **Added** A channel closes by itself once no finding is left open. The review's session marks findings as the
  card's box does, with a why shown under each ("left as is: …" is never raised again), and may now run its watch
  (Monitor was refused).

## v1.68.0 · 2026-10-03

### A channel shows whether each side is busy, idle or gone
- **Added** The channel box on a My PRs card says, under its first line, who is on each side, from Claude Code's
  own session list: "review: idle, listening · api: busy", "api: gone since 18:40", or "api: no session open
  there". The review's side is its own session; the repo's side is every Claude session open in the repo's folder
  that PR Watch did not start (the hover names them). With an older Claude Code that has no such list, the line is
  not there.
- **Changed** The channel box is a component of its own (`ui/channel/`), with its states in the gallery.
- **Changed** simple-message: state the plan when work overlaps a colleague's, and on someone else's PR write only
  what its author must change (edits from other sessions).

## v1.67.2 · 2026-10-03

### A new PR of yours is queued the moment the dashboard sees it
- **Fixed** A new PR of yours, or a push to one, sat on My PRs as "Not reviewed yet" with Review now until the
  watcher's next check, though its private review came by itself. The dashboard's read of GitHub (every 20 s) now
  hands it to the watcher's own decision, with the same switches, limits and wait: it is queued and starts when a
  slot is free; the watcher's later look at that head adds nothing. Not in Manual or while shut down: there only
  Check now finds it. An edit of the title or description stays the watcher's to find.
- **Changed** A card whose private review starts by itself says **Starts by itself**, with no Review now.
- **Fixed** Pushes into a private review already queued count once against the daily limit: they make one pass.

## v1.67.1 · 2026-10-03

### The page shell is a component
- **Changed** The dashboard's frame (the header row, the controls, the tabs row and the two columns, with the panel's
  pieces) is drawn by a component (`dashboard/ui/shell/`), and the repo tabs are its live part. Nothing looks
  different; a tab you click keeps its focus. A page whose frame cannot draw still says "The page could not start",
  with Reload, at its top.

## v1.67.0 · 2026-10-03

### The panel's picker menu gets the dashboard's pieces
- **Changed** The menu-bar panel's picker menu: Working hours with its switch and times on one row, then "During
  hours" and "After hours" ("Check every" with the hours off), each list on one line (manual 1m 5m 15m 30m 1h).
- **Added** A "– h –– m" field after each list for any other interval: Enter saves it, the picker says it ("every
  2h") and the field shows it outlined; under its minimum the rule shows in red, as in Settings.
- **Changed** Picking an interval takes any value that keeps Settings' rule, not only the presets.

## v1.66.0 · 2026-10-03

### What's new shows every release since you last saw it, and older ones on request
- **Fixed** After an update, What's new lists every release since the one it last showed you, also when the
  dashboard came back on another port: pr-watch keeps that release in its state folder (`ui.json`), no longer in
  the browser. An install that never kept one starts from the release its last update came from.
- **Added** Earlier releases at the end of What's new: five older releases a click, also in the one the version
  opens.
- **Added** An update's row in Recent and in Activity opens What's new at the release it installed.

## v1.65.0 · 2026-10-03

### A dashboard that cannot start says so, and an update never leaves an old one running
- **Added** A page that meets an error before its first data, or has none 10 s after it opens, says "The page could
  not start: …" over the grey cards with Reload, and leaves one record in Errors (the menu-bar panel says it in its
  red line).
- **Added** In the app, a dashboard page with no data 15 s after it loads is loaded once more from the dashboard's
  current address; if that fails too, the window says what is wrong, with Reload and Open Errors (the records as
  text, in the window).
- **Fixed** The dashboard restarts by itself when its code on disk changes (every 15 s, no page needed, also with
  phone access on), and opening the app never reuses a dashboard on older code. Before, a dashboard could live
  through several updates and leave the window grey ("whileShown is not defined").

## v1.64.0 · 2026-10-03

### Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch
- **Added** **Rebase now** on a My PRs card behind main, and on its row in the menu-bar panel: rebases the branch on
  main and pushes it once, now, whatever the switches, the working hours or Manual say. It asks first, with what it
  will do: the branch and its head, main and how far behind, that CI reruns, the approvals that may drop, the check.
  The card says Rebasing… while it runs, then what it did or why not. One runs at a time; the automatic rebase
  leaves its turn to the next check meanwhile.
- **Added** **Rebase all behind (N)** next to the My PRs title and in the panel's my PRs caption, while two or more of
  your PRs are behind main: one question, then one PR after another, and one line under the title that sums it up.
- **Added** Each repo has its own **Auto-rebase** switch, in Repos next to Auto review and in Settings → Repos &
  rules (on unless you turn it off there). The panel has an **Auto-rebase my PRs** row after Notifications.
- **Added** After a rebase's push, your own branch in the repo's Local folder moves to the new head when it sat clean
  at the old one. A rebase of that branch you are running in your checkout is never touched: it skips.
- **Changed** A skip on the card reads "Not rebased: …", as it may come from Rebase now too.

## v1.63.0 · 2026-10-03

### An update waits only when it changes what a running job uses
- **Changed** A release that changes only the app (the dashboard, the app itself) installs at once, also while
  reviews run; the cards show each review's step again after the restart. Only a release that changes the review
  machinery (bin/, skills/, launchd/) waits while a job runs: a review, a private review, a conflict pass, a recheck,
  an open channel, a review run by hand.
- **Added** Update asks first when it changes what a running review uses: Changes, Running, then finish on the old
  version (default: the update installs now, the review ends on the old files, kept in the state folder until then)
  or stop (as Stop on the card). The menu-bar panel asks the same in its rows.
- **Changed** With auto-update on, Check for updates says at once why such a release waits ("v1.57.0 found · not
  installed now: it changes the review machinery while the review of api #212 runs · it installs when that ends, or
  press Update"), and the Update button's hover says when it installs by itself.
- **Changed** Each background session calls pr-watch's scripts through a link of its own in the state folder
  (jobs/), so an update can keep a running review on the version it started with; links and kept versions go once
  their sessions end.

## v1.62.1 · 2026-10-03

### Red buttons look like Power
- **Changed** Every red button (Shut down, Stop, Quit, Discard, Delete, Stop watching…) has the power button's look: red
  words on the soft red fill with a red border, and the same hover, in every theme. Before, it was red words on a
  faint red border only. Link buttons and the panel's red question rows keep their own look.

## v1.62.0 · 2026-10-03

### Feels like a Mac app, not a web page in a window
- **Added** The app's menus are a Mac app's: Check for Updates… in the PR Watch menu, Find… (⌘F) in Edit, View with
  Dashboard (⌘1), Logs (⌘L) and Errors, and a PR menu with Check Now (⌘R), Manual and every check interval, the one in
  use ticked. Window has Minimize, Zoom, Close (⌘W) and Bring All to Front.
- **Changed** The window comes up painted in your theme, never white or empty: a page opened before the dashboard's
  first read of GitHub shows the cards it had last time, greyed by their age while the read runs.
- **Changed** No web menu on a right click in the app (Reload, Inspect Element); fields, links and selected text keep
  theirs. Only content selects (PR titles, findings, errors, logs, code); buttons and labels show the arrow, not the
  hand or the I-beam. View → Reload is gone: the page reconnects by itself.
- **Changed** A hidden window runs nothing: no timers, no event stream, so the dashboard reads GitHub for nobody; it
  reads once the moment it shows again. The Logs window stops following while hidden.
- **Added** Budgets as tests: the DMG at most 5 MB, the dashboard server 60 MB, the page's code 20 MB, its first paint
  300 ms. The README says why PR Watch is light, with the numbers.

## v1.61.0 · 2026-10-03

### A finished review's session: "End session", not "Close"
- **Changed** A card whose review is done, with its session still open for your questions, says **End session** in
  place of Close, with the hover "The review is done; this ends its session early. Nothing changes on GitHub."
  Close read like closing the PR. The same goes for a reopened session's card.
- **Added** End session in the menu-bar panel's rows (Your turn and My PRs) and in the terminal, next to its Close
  (which still only closes the terminal).
- **Changed** A recheck running in a finished review's window shows Stop, which asks first: ending it takes its
  claim and lock off on GitHub.

## v1.60.1 · 2026-10-03

### Push, not poll: the page, the panel and the app hear changes the moment they happen
- **Changed** The dashboard, the menu-bar panel and the phone hear each change as it happens, from one event stream
  of the dashboard (`GET /api/stream`, Server-Sent Events, no library): a check that starts or ends, a review's
  step, a new error, a press in another page, a new release, a settings save. Their reads every 3, 5 and 10 s are
  gone; a read after a dropped stream connects again and one safety read a minute stay.
- **Changed** A review's step on its card, the Errors badge and the "data from" time change in place, without a
  read of the whole page.
- **Changed** The menu-bar icon follows the same stream, in place of its read every 30 s and its look at a file every
  2 s; the 30 s read runs only while the stream is down. The icon alone never makes the dashboard read GitHub, and a
  hidden panel stops listening.
- **Changed** The app is built from several Swift files (`app/*.swift`); the look the pages keep moved to
  `dashboard/looks.py`.

## v1.60.0 · 2026-10-03

### The foundation: components, CSS per component, and guard tests for clean code
- **Added** The dashboard is built from components now: Preact with htm, one vendored file of about 5 KB (no npm, no
  build step), inlined like the rest of the page. Each component lives in `dashboard/ui/<part>/` with its own CSS;
  `ui/api.js` is the page's one way to the server, `ui/store.js` re-renders a component only when its own data
  changed, `ui/tokens.css` holds every theme's colours. The Repos list is the first one; it looks and works as before.
- **Added** `/gallery` on the Mac shows every component in each of its states, in any theme (`?theme=`), one at a
  time with `?only=`; a test renders it in every theme and fails on an error, a cut text or a colour too faint.
- **Added** Guard tests that only let the old ways shrink: the big files' lines, `gh` started outside its module,
  the time read outside the clock, colours outside the tokens, and the page's always-loaded code; a new file stays
  within 400 lines; render budgets for the dashboard (150 ms), a component's change (16 ms) and the panel (80 ms).
- **Changed** No visible change on any page: the Repos list, every theme and the terminal look as they did.

## v1.59.1 · 2026-10-03

### The tests that fail only when the Mac is busy pass every time
- **Fixed** The setup's repo search keeps the cursor when the list of repos arrives while you type; before, the list
  took the focus away, and Escape then left the setup in place of emptying the search.
- **Fixed** A review's claim file is written whole before it shows: a check reading it at that moment could miss the
  running pass and queue its push a second time.
- **Fixed** Tests that failed only under load now wait for what they check: config edits in the tests are written
  whole (a dashboard reading meanwhile saw an empty file), a wait gives up only after 60 s, a Chrome that dies while
  it starts gets one more start, times near midnight may say their day, and the What's new, panel, review queue and
  review level tests no longer race the page's own reads or the status loop. Each fixed test passed 10 runs out of
  10 under load (load average up to 228).

## v1.59.0 · 2026-10-03

### An automatic update that does not install says why, and tries again at the next look
- **Fixed** With auto-update on, a release that could not install at once was announced as "Update available" and
  then sat there without a word. Now it is not announced: the automatic update sends the one notification (updated,
  or why it was refused).
- **Added** A release that waits to install by itself (a review runs, a download that failed its checks) says why on
  the Update button's tooltip and dialog: "Not installed by itself: a review is running · next try 03:09"; actions.log
  has one line per release and reason. The next check (within 5 min, also in Manual and after hours) tries again.
- **Fixed** A release whose DMG went between the look and the install (the release workflow replaces it) is no
  update until a look finds it whole: no Update button for it, and it installs at that look.
- **Changed** Settings → Updates and the docs say it: Manual stops the PR checks only; updates still look every 5 min
  and install by themselves.

## v1.58.0 · 2026-10-03

### A conflict with main gets a short pass that suggests the resolution
- **Added** When main moves, the watcher's check tries each open PR's merge into main itself, in pr-watch's own
  clone (`git merge-tree`, no Claude, never your folder). Only a PR in conflict gets a short pass, after the full
  reviews in its queue, once per conflict: main moving again with the same conflict starts nothing.
- **Added** The pass posts one comment on the PR: per file, what each side changed and a suggested resolution; the
  author decides. No lock, approval, change request or triage note. The comment is replaced when the conflicting
  files change, and deleted when the conflict is gone.
- **Added** Your own PRs get the suggestions on their My PRs card, under the red Conflicts line, and in Copy as
  prompt; nothing goes to GitHub.
- **Added** Settings → Reviews: Suggest how to resolve conflicts with main, on by default; rules set it per repo or
  author. A Not reviewed PR gets nothing. It counts toward the daily limit; the size limit reads only the
  conflicting files' diff.
- **Changed** The review queue lists conflict passes as rows of their own; Review now and Go first never move them.

## v1.57.0 · 2026-10-03

### Open channel: the review that found the problems talks to the session that fixes them
- **Added** Open channel on a My PRs card with open findings, next to Copy all as prompt (on the Mac only): it writes
  a channel the open-channel skill's way, named after the PR (api-199; taken: api-199-2), whose first message holds
  the PR, the head reviewed and every open finding in the words of Copy as prompt, and copies its join line
  (`/open-channel join api-199 api`) at once.
- **Added** The review that found the problems joins as the other side: typed into its session while open, else its
  session reopened with its memory, else a new session with its findings and the PR's diff. The card says who joined,
  shows the latest message and its time, the join line with Copy, and Close.
- **Added** The review's session stays open while its channel is, and closes with it. The channel closes with Close,
  when the PR is merged or closed, or after Settings → Reviews → Channel closes after (h) (24 h) with no new message.
- **Changed** A private review may edit only its channel's file (`channels/CHANNEL-REVIEW-*.md`) and run
  `channel.py watch` besides what it could before; it still changes nothing in the repo or on GitHub.
- **Changed** The copy box shown when the clipboard is not reachable names what it copies ("Copy the join line").

## v1.56.1 · 2026-10-03

### One way to stop the automatic checks: Manual
- **Changed** Pause is gone: Manual, the interval picker's "manual", is the one way to stop the automatic checks.
  Only Check now checks; what it finds notifies and reviews as usual, a critical error still notifies, and updates
  go on. The chip says "Manual · press Check now · last check 14:41". Picking an interval again checks at once.
- **Changed** The Pause button, its 1 hour / until I resume question, the "Paused" strip and chip, the panel's paused
  dot, the menu-bar icon's pause badge (Manual only dims the icon) and the Pause / Resume menu item are gone, as are
  `pr-watch-ctl.sh pause` and `resume`.
- **Changed** A pause from an older version is Manual after this update, said once on the dashboard with a button
  back to its interval.
- **Changed** The panel's first line: Power at the left; at the right one joined shape, the picker then Check now.
  Its picker menu is small: each interval list on one line ("manual 1m 5m 15m 30m 1h").
- **Changed** Power on also loads a watcher that is not loaded: the chip's "Stopped" says to press it, and the power
  button turns green then.
- **Fixed** In the panel, a long state that wraps keeps its dot on the first line, the words under the first word.

## v1.56.0 · 2026-10-03

### Open terminal reopens a closed review session, with its memory
- **Added** Reopen terminal on a card whose review window has closed: pr-watch starts the PR's latest review session
  again (`claude --resume`, in that pass's own folder, with the same list and hook), so you can ask it about what it
  reviewed. The terminal's top line says how far the PR moved since ("Review of 1a2b3c4 · the PR is now at 5d6e7f8
  (2 pushes since)"). It closes by itself after your last input; Close on the card closes it now. A card that cannot
  reopen says why ("Nothing to reopen: Claude Code no longer has its session").
- **Added** The newer review wins: while a newer pass of the PR runs, is queued or ran since, a reopened session may
  read but changes nothing (no edit, post, git write); it says so and asks to close and reopen. The terminal shows
  "A newer review is running" with Reopen, which opens the newer one.
- **Added** Export, on the card and in the terminal: the session's whole history as one Markdown file in
  `<state_dir>/exports/`, shown in Finder. Made in code: no session, no tokens.
- **Changed** pr-watch keeps each pass's Claude Code session id, folder and reviewed head (the last 5 per PR); a new
  pass while a reopened session works in its PR's folder gets a folder of its own.

## v1.55.4 · 2026-10-03

### The panel: a line under the status; its questions in the panel's own style
- **Changed** The menu-bar panel has a thin line under the status too: buttons, a line, the status, a line, the
  counts.
- **Changed** A question in the panel (Pause, Shut down, Stop, Update, more workers) opens under the first line in
  place of the status and the counts, as menu rows: the question, one short line, the answers, Cancel last. ↵ picks
  the one marked ↵ (only a safe default, such as Until I resume); Stop, Shut down and Quit keep Cancel focused and
  are red. Esc or a click outside cancels; ↑ ↓ move between the rows. The dashboard keeps its dialogs.
- **Changed** Shut down in the panel while a review runs offers "Shut down, let it finish" and "Shut down and stop
  it" as rows.
- **Changed** Quit in the panel while a review runs asks inside the panel; the app then quits without asking again.
- **Fixed** The play icon of a paused watcher sits in the middle of its button, in the panel and on the dashboard.

## v1.55.3 · 2026-10-02

### The menu-bar icon changes at once with Pause, Resume, Shut down and Power on
- **Fixed** The menu-bar icon kept its paused badge for up to 30 s after Resume. Now a press of Pause, Resume, Shut
  down, Power on, Check now, the interval or the hours shows on the icon at once: from the panel, the app's window or
  a browser tab on this Mac. Opening the panel reads the state too; the 30 s read stays.

## v1.55.2 · 2026-10-02

### No second queue entry for the code a running review already reads
- **Fixed** A push the watcher sees after a review started at that same head no longer shows as a second job in the
  Review queue or on the card ("again after the pass that runs now"). actions.log says "pushed 3404c3e: the running
  review already reads it". The entry stays out of sight and runs only if that review ends by itself with nothing
  recorded; a Stop, a second time-limit stop or a review that died takes it off too. An entry queued that way before
  this version is hidden too. A push to a newer head shows as before.
- **Fixed** A running private review on My PRs said "starting" for its whole pass: it writes no steps. It now says
  "starting" only until it has read the PR, then "Reviewing now" (in the panel: "reviewing").

## v1.55.1 · 2026-10-02

### Copy as prompt states the findings; it tells no one what to do
- **Changed** My PRs: Copy as prompt copies "Review finding", the place, the problem and "Suggested fix:" (several:
  "Review findings (N)", numbered, each line under its number); a finding about the PR description names "The PR
  description" in place of a file. No fix, test, commit or push line: what to do is your session's call.
- **Changed** A branch behind main: its Copy as prompt states the branch's state only ("Branch behind main: main is
  at <sha>; the branch's base is <sha>.", and "Conflicts with main in: <files>" once Auto-rebase met them at that
  main); no fetch, rebase or push step. Its red line says the checks do not run on main as it is now.
- **Changed** The hovers of Copy as prompt (on the card and in the menu-bar panel) say what is copied; the card's
  "Fixed them? Commit and push" is now a fact: "The next private review starts after a push."

## v1.55.0 · 2026-10-02

### My PRs: a changed description counts as new
- **Fixed** A PR of yours whose title or description changed since its private review gets a new one, after the
  same quiet wait as a push; Review now works on it. Before, a description fixed as its findings asked kept the old
  findings, since the head had not moved.
- **Added** A finding about the PR's description or title shows under "The PR description" (or title), with the
  suggested text; its Copy as prompt names it and gives no steps. The next review checks it against the new text.
- **Changed** The card says "title or description edited since the review of …" when only the text changed. A
  review from an older version counts as unchanged: the update starts no reviews.

## v1.54.2 · 2026-10-02

### A rebase that changes no patch keeps its review
- **Fixed** Auto-rebase's own push of a PR of yours with its patches unchanged (`git range-diff`) no longer starts a
  full private review of the same code: the review moves to the new head, findings and marks kept, each line moved
  with main's changes, and the card says "carried over from <old head> after a rebase on main <sha>".
- **Changed** When the rebase changed the patches, the private review it gets reads only what changed: its start
  gives the `git range-diff` to read and keeps the earlier findings the rebase did not touch.
- **Changed** On others' PRs, after a pass that found nothing outstanding, a rebase by the author gets the short pass:
  `start-pass` says "after the rebase" and the pass checks only the rebase when the patches are unchanged.

## v1.54.1 · 2026-10-02

### Check now: the status says "checking now" at once
- **Fixed** Check now: from the press until its answer, the chip says "checking now" with the turning ring and
  stops its countdown (the panel's status line says "Checking"), also when the page reads the status in between;
  before, it did so only when a check was already running. The answer brings "OK · just now" and a fresh countdown.

## v1.54.0 · 2026-10-02

### No approval on a branch that must be updated first
- **Fixed** A review no longer approves a PR that conflicts with main or whose Stale main check is red: the push that
  updates the branch would dismiss that approval. The review is still posted; the triage note says "Nothing
  outstanding in the code. Approval after the branch is updated (conflicts with main / Stale main red)". No change
  request for it, the lock comes off as always, and the card stays under Author must fix.
- **Changed** With Approve by itself off, such a PR gets no "ready for approval" either, so it does not show under
  Ready for your approval.
- **Added** The review after the author's update compares the PR's own commits with `git range-diff`: unchanged
  (and no merge commit), it checks only the rebase and how the conflict was resolved, not the whole PR again.

## v1.53.0 · 2026-10-02

### My PRs rebase themselves when main moves
- **Added** Auto-rebase, a switch next to the My PRs title (off by default; also Settings → Reviews): at each
  check, a PR of yours behind main is rebased on main in a copy pr-watch keeps (never your checkout) and pushed with
  `--force-with-lease`, so a push made meanwhile is never overwritten. Also the ones already behind when you switch
  it on.
- **Added** Each push leaves one PR comment: the new head, the main it is on (and the PR whose merge moved it),
  whether the patches are unchanged (`git range-diff`) and the check's result. The card says what it did.
- **Added** A repo's Auto-rebase check (its ⋯ in Settings → Repos & rules) runs before each push; a failure pushes
  nothing. It is set only on the Mac, never from the phone.
- **Added** It skips, red on the card with Copy as prompt, one warning in Errors and one line in the actions log:
  conflicts, a failed check (its last lines under details), commits by someone else, your local unpushed commits or
  uncommitted changes on that branch, a push made meanwhile. Tried again only once main or the branch moves.
- **Changed** It never runs on a PR whose private review runs, a fork's or another base's PR, outside the working
  hours, while paused, or where gh is logged in as someone else; switching it on checks at once, except in Manual.

## v1.52.6 · 2026-10-02

### Main moving after your approval is no longer news
- **Fixed** Main moving on after you approved a PR no longer makes an event: no notification, no Your turn, no
  Review now that then refuses. The repo's Stale main check makes the author update the branch, and that push is
  the event. Old "main moved after your approval" lines still read the same in Recent.
- **Changed** A check reads less from GitHub: it no longer reads the default branch for each repo.

## v1.52.5 · 2026-10-02

### Workers: a ring with the number and ▲▼, next to each queue's title
- **Changed** Each queue's head in the Review queue (PR reviews, My PRs) shows its workers: a ring with the number,
  one arc per worker (blue busy, grey free), "workers" and how many are busy, then ▲ and ▼ in place of the
  "2 at once ▾" dropdown.
- **Changed** ▲ adds a worker and asks first, as before (more usage at the same time); ▼ takes one away and never
  asks; a running review is never stopped. At 4 or at 1 the arrow is greyed and its hover says why.
- **Changed** "Workers" everywhere you read the number: the usage warning ("More workers?"), the answers ("PR
  reviews: 2 workers"), Settings → Reviews ("PR review workers", "My PRs workers") and a queued card ("Queued · 2nd
  · 2 workers, both busy").

## v1.52.4 · 2026-10-02

### Power and Pause in their places: the dashboard row and the panel
- **Changed** The dashboard's controls row reads Check now, Pause, Notifications, Automatic review, then the power
  button alone at its right end. On a narrow window the row wraps and power stays last.
- **Changed** The menu-bar panel's first line holds only buttons: power, the interval, Check now and a pause icon
  right of it. Pause asks as on the dashboard (1 hour or until you resume), inside the panel; paused, it is an amber
  play icon and a click resumes.
- **Changed** The panel's state has its own line under a thin line, in full: long states wrap to a second line
  instead of being cut with "…".
- **Changed** The panel's Pause checks switch row is gone: the pause icon does its work.

## v1.52.3 · 2026-10-02

### Comments only still locks while it reviews

- **Changed** A Comments-only review now holds the merge while it runs: it takes the short "reviewing" lock with
  its progress, like a full review, and always takes it off at the end, also when a step fails. It still never
  approves and never leaves a change request.

## v1.52.2 · 2026-10-02

### The theme survives a restart
- **Fixed** The theme went back to Auto after a restart or a Quit: it was kept in the page's own storage, which
  belongs to the dashboard's port, and a restart often took a new port. pr-watch keeps it now (`ui.json` in the
  state folder) and gives it to every page before it paints, so the app, the menu-bar panel, a browser tab, the
  Logs window and the phone show the same theme; a choice made in one shows in the others at their next refresh.
  A theme you had picked before moves over by itself the first time the dashboard opens on that port.
- **Changed** The dashboard takes its last port back when it starts: it waits up to 3 s for it to free up before
  taking a new one, so an open tab reconnects.

## v1.52.1 · 2026-10-02

### The menu-bar icon comes back after Quit
- **Fixed** After Quit and reopening the app, the menu-bar icon was missing, so its panel could not be opened. Quit now
  takes the icon away without macOS remembering it as hidden, and every launch shows it; an install where it went
  missing gets it back at its next launch.

## v1.52.0 · 2026-10-02

### Reviews at once: choose how many run side by side, per queue
- **Added** Two review queues, PR reviews and My PRs, each with its own number of reviews at once, 1 to 4
  (default 1): the dropdown on each queue's head in the Review queue ("PR reviews · 2 at once"), and the same two
  fields in Settings → Reviews. A change applies at the next start; a lower number stops nothing that runs.
- **Added** A higher number asks first: more reviews at once use more of your Claude usage. After an OK it asks
  again only after 1 day, then 1 week, then 4 weeks; a lower number never asks.
- **Changed** A private review of your PR no longer waits for other people's PRs, nor the other way round: each
  queue has its own slots. A card says its place in its own queue ("Queued · 2nd · 2 at once, both busy").
- **Changed** Each review pass works in a folder of its own (a worktree of pr-watch's copy of the repo), so two at
  once never share one. A repo with its own local folder takes one pass at a time there, and says so.

## v1.51.1 · 2026-10-02

### The panel's top line fits in one line
- **Fixed** The menu-bar panel's first line never wraps: the state is one line, cut with … when long (all of it in
  its hover); Power, the interval and Check now keep their full size.
- **Changed** The panel's interval button says only the interval ("every 1m"); the working hours stay in its menu.
  The dashboard's chip keeps "every 1m · 08–19".
- **Fixed** Opening the panel says "Updating…" until fresh data comes (3 s at most), never an old "data from".

## v1.51.0 · 2026-10-02

### Docs: every part of the dashboard explained, with its picture
- **Added** One page per part of the dashboard in `docs/using/`, each with its picture: the header and controls,
  cards (every pill and button), My PRs, the review queue, Repos, Recent, Errors, Activity, the Logs window, the
  menu-bar panel, the phone, themes, updates and the tour. `docs/using/README.md` is now the overview: what you see
  first, and a line per part.
- **Added** The menu-bar panel's page shows every state of the panel on one sheet, numbered, each with its caption:
  empty, each tile picked, Errors inside it, the Shut down question, paused, shut down.
- **Changed** `docs/development/make-screenshots.sh` takes every one of these pictures from the fixtures, and each
  release retakes them; a new `<part>.png` or `<part>-<what>.png` goes to `docs/using/<part>/`. The tests check that
  every control of the header and every button and pill of a card is named on its page.

## v1.50.0 · 2026-10-02

### Docs: every Settings section explained, with its picture
- **Added** One page per section of ⚙ Settings in `docs/configuration/` (General, Checking, Reviews, Repos & rules,
  Jira & references, Updates, Claude Code, Phone, Advanced): its picture, then every field in the order it shows,
  what it gives first, then its key, default and rule. Repos & rules also shows a rule being made, and team presets.
- **Changed** `docs/configuration/README.md` is the overview: what Settings is, how it saves and checks, the phone
  layout, and a link to each section.
- **Changed** The Settings pictures are retaken at every release, one per section; a test fails when a field, a
  default or a rule is missing from its page.

## v1.49.0 · 2026-10-02

### Drag the review queue into any order
- **Added** Your own order of the review queue. Drag a queued row by its handle (⋮⋮, on hover), or use its Move up /
  Move down (Tab reaches them; on a phone they always show); the menu-bar panel's queued list has the same. The next
  pass is the first of your order; a PR that comes in later goes after the ones you placed; Review now and Go first
  still go to the very front; the running pass does not move, and a private review stays among yours.
- **Added** Reset to automatic order, under the queue once you placed any. In a terminal:
  `pr-watch-ctl.sh queue-order <repo> <pr> ... | reset`. Each drop is one line in the actions log ("queue reordered by
  you: api #12, web #7").
- **Changed** While you have your own order, the queue shows every PR in it; one that cannot start yet (it waits for
  its author) shows "–" in place of its number ("waits" in the panel).

## v1.48.0 · 2026-10-02

### The menu-bar panel, compact
- **Changed** The menu-bar panel is 300 px wide, in small system type: the power button at the left, the state and
  its interval pill, and Check now at the right (grey while paused).
- **Added** Four counts in the panel (your turn, reviewing, queued, my PRs); a click on one shows its PRs, one line
  each, and opens nothing.
- **Added** A PR's row shows its card's buttons on hover (Review now, Go first, Approve, Stop, Copy prompt) and
  GitHub ↗; a click on the row opens the PR on GitHub.
- **Added** Errors open inside the panel, with Acknowledge and Copy details; the Shut down question shows there too.
- **Changed** Below them, menu rows: Pause checks, Automatic review and Notifications switches, then Open the
  dashboard (⌘D), Logs, Errors, Settings… (⌘,) and a red Quit (⌘Q). Shut down shows only the state and the menu.

## v1.47.3 · 2026-10-02

### "Queue", never "line"
- **Changed** What waits for a review is the queue everywhere: a card says "Queued · 2nd" (or "starts next",
  "starts at 08:00", "waits until you stop pushing"), its button "Queued"; the panel is "Review queue", empty it says
  "Nothing queued"; Review now answers "first in the queue"; the tour, the docs and the README say the same.

## v1.47.2 · 2026-10-02

### The support bundle has the app's dashboard log; the app says why it could not start
- **Fixed** The support bundle now has the app's own dashboard log (as `app-dashboard.log`), where a page request
  that failed or a start that did not happen leaves its error; tokens are blanked out as in the other logs.
- **Fixed** A page request that fails answers with an error and shows in Errors, instead of dying without a trace.
- **Fixed** Open at Login that macOS refuses, or that waits for your approval, shows in Errors with where to turn
  it on; pressed in the menu, it also says so at once, with Open Login Items.
- **Fixed** A release that `gh release create` did not make shows in Errors, like the DMG steps.

## v1.47.1 · 2026-10-02

### Power and Pause are icon buttons; Quit is red
- **Changed** The power button is an icon alone: red while PR Watch runs (a click shuts it down), green while it is
  shut down (a click powers it on). Its name is in its tooltip.
- **Changed** Shut down always asks first, also with no review running; Cancel changes nothing. Power on does not ask.
- **Changed** Pause is an icon too: a pause icon while checks run, a play icon while paused (a click resumes).
- **Changed** The menu-bar panel's Quit is red: it stops everything.

## v1.47.0 · 2026-10-02

### The tour walks through Settings too
- **Added** From the ⚙ stop, Next opens Settings and stops at each section in the sidebar's order, its key field lit
  (your login, the check interval, Auto approve, the rules, the reference repos, auto-update, the waiting PRs list,
  Phone, the state folder), then Search and the Save bar. Back to ⚙, More or the tour's end closes it; the tour
  saves nothing.
- **Added** On a phone the Settings stops follow its layout: the list of sections first, then one section at a time.
- **Changed** A config.json that does not read, or Settings that cannot load, leaves the Settings stops out: the
  tour goes on from ⚙.

## v1.46.1 · 2026-10-02

### The working hours move into the check menu
- **Changed** The working hours' switch and times left the controls row for the chip's **every 1m ▾** menu, at its
  top. With them on, the menu has two lists, **inside: check every** and **outside: check every**, each with its
  own in force lit; off, it says **off: the same at any hour** and has one **check every** list.
- **Changed** The pill says the hours too: **every 1m · 08–19** (**08:30–19:00** when not whole hours; all day:
  none). Outside them, as before, the moon and the after-hours interval.
- **Changed** The controls row keeps two named switches, Notifications and Automatic review, with a line between
  them. Outside the hours the line under Automatic review says **waits until 08:00**; "paused" is only Pause's.
- **Changed** The tour's Working hours stop opens the check menu and lights the hours there. The menu-bar panel's
  chip has the same menu.

## v1.46.0 · 2026-10-02

### open-channel ships with pr-watch
- **Added** The open-channel skill comes with pr-watch and installs like the others: two Claude sessions in
  different repos talk through one shared file. `/open-channel api` opens a channel; `/open-channel join <name>`
  joins it from the other session. The repo names come from your watched repos and reference repos.
- **Changed** Channels without a ticket and the channel list are now in pr-watch's state folder
  (`<state_dir>/channels/`). An older `<tickets_dir>/_channels/` is moved there once.
- **Changed** An update that brings open-channel moves your own `~/.claude/skills/open-channel` folder to
  `~/.claude/skill-backups/` and installs pr-watch's copy in its place; the Errors panel says where it went.

## v1.45.1 · 2026-10-02

### My PRs: room to breathe, a colour per state, every card folds
- **Changed** Each card on My PRs has one colour, on its edge and in a word on its first line: amber "2 findings",
  red "Behind main" or "Conflicts", blue "Reviewing", grey "Queued" or "Not reviewed yet", green "Nothing found".
- **Changed** The cards that need you come first and open; the others fold to one line with their button (Stop,
  Go first, Review now). A click on a card's first line opens or folds it, kept until its state changes.
- **Changed** More room: each finding is its own block, the summary in normal weight, "Fixed it? Commit and push"
  and Copy all as prompt on one line at the bottom; the heading counts what needs you, what runs and what waits.

## v1.45.0 · 2026-10-02

### The menu-bar icon says paused and shut down
- **Added** Paused: the icon dims, with an amber pause badge in its bottom right corner. Shut down: dimmed, with a red
  power badge. A critical error keeps its red dot top right, also next to a badge.
- **Added** The icon's tooltip says the state and since when: "PR Watch: paused since 21:50".
- **Changed** The badges and the dot keep their colours in a light and a dark menu bar; the glyph follows the menu bar,
  never the dashboard's theme.

## v1.44.4 · 2026-10-02

### "Fixed since" stays open
- **Fixed** My PRs: an opened "Fixed since" list folded itself again at the next status read, a few seconds
  later. It now stays open or folded as you left it, until a new review of a new head.
- **Fixed** Setup: the "All output" list of a running install stays open, at its scroll, as the progress comes in.

## v1.44.3 · 2026-10-02

### Error records close when the problem is fixed; a failed watcher reload is critical
- **Fixed** A watcher step that works again closes every open record it left, not only the one with its last
  message: logged out, then a network drop, then both fixed no longer leaves a red dot behind.
- **Fixed** An update that cannot load the watcher again is a critical record with launchctl's own error, and the
  update says it did not finish ("Updated, not finished"), instead of "updated" with the watcher off.

## v1.44.2 · 2026-10-02

### The review timer never dies silently
- **Fixed** One hung tmux call no longer stops the time keeper of the background reviews. A turn that fails is a
  warning in Errors (with the step it was on) and the next turn runs; a session whose turn fails waits for the next,
  the others are kept on time. In Manual, Pause or after hours a pass now still stops at its time limit.
- **Fixed** A time keeper that is gone while review sessions are open is started again by the dashboard's health
  check (every 5 min), and said in Errors and the actions log.
- **Changed** With a config.json that does not read, the time keeper goes on with the last good settings.

## v1.44.1 · 2026-10-02

### Your new PRs get a private review by themselves
- **Changed** With automatic review on, every PR of yours gets a private review on My PRs by itself, a draft too,
  and again after each push. Before, only a PR reviewed there once was reviewed again.
- **Changed** Your PRs open before this update get theirs once, one at a time, smallest first. They still wait behind
  the reviews of other people's PRs, until you stop pushing, and within the working hours and the size and daily
  limits. **Review now** is still there for a PR you want sooner.

## v1.44.0 · 2026-10-02

### Quit stops everything; opening the app starts it again
- **Changed** Quit (⌘Q, the menus, the panel's Quit, a logout) stops everything as Shut down does, then quits: the
  watcher, the review sessions, the review timer and the dashboard. A running review is named first (Quit / Cancel).
  The menus say "Quit PR Watch (stops watching)".
- **Changed** Opening the app, by hand or at login, powers the watcher on again, unless you had pressed Shut down
  before you quit: that stays off until Power on. An update's restart leaves the watcher as it was.
- **Added** `pr-watch-ctl.sh quit` and `reopen`, the same in a terminal.

## v1.43.1 · 2026-10-01

### A broken config.json never takes the dashboard down
- **Fixed** One typo in config.json no longer empties the page or kills the dashboard at start. It shows the
  settings it had, and its red line says what is wrong ("config.json does not parse: line 12: …") with Open
  Settings and Undo last save.
- **Changed** Such a file is one critical record in Errors (and the menu-bar red dot), closed once it reads again.
  Settings shows only that problem, never a form of defaults, and saves nothing but Undo last save; a save over it
  keeps the file as config.json.broken. Updates wait until it reads.
- **Fixed** Uninstall goes on with a config.json that does not parse, and stops everything.
- **Fixed** When the dashboard cannot start, the app's alert shows the last line of what it said (what went wrong),
  not "Traceback (most recent call last):".

## v1.43.0 · 2026-10-01

### PR lists read every open PR, not the first 30
- **Fixed** A repo with more than 30 open PRs lost its oldest: they were never checked, shown or reviewed, and one
  coming back was a "new PR" again (a second notification, a second pass). Every PR list now reads up to 500.
- **Added** A repo with 500 open PRs or more gets a warning in Errors: the oldest are not watched. A PR left out of
  such a list keeps its review mark and is never news again; a mark goes only when GitHub says the PR is closed.
- **Fixed** The review skill reads all of a PR's reviews (up to 100), not the first 30, when it looks for a live
  lock.

## v1.42.2 · 2026-10-01

### The review's status loop survives a blip and ends with its session
- **Fixed** One read of the PR that GitHub did not answer (a Wi-Fi blip) no longer ends a review's status loop: it
  tries again at the next heartbeat, and three in a row go to Errors. Before, the lock froze at its last "Updated"
  and the finished table said "skipped" for the later steps.
- **Fixed** A review whose session closed mid-pass no longer holds the PR: once its session has done nothing for the
  pass time limit, the loop takes the lock off as Stop does, releases the PR and says so in Errors. A Mac asleep
  counts as one minute.

## v1.42.1 · 2026-10-01

### A review's end never fails in silence
- **Fixed** A step at the end of a review pass that fails (lock not taken off, verdict, approval or triage note not
  posted, head not marked) is now a record in the Errors panel, with the PR's link and what to do. Before, it only
  showed in the session's window.
- **Fixed** A lock left on the PR is critical, and a check 2 minutes later or more tries once more to take it off.
- **Fixed** An approval that did not go up leaves the card under Ready for your approval, with Approve.

## v1.42.0 · 2026-10-01

### After an update, What's new opens by itself

- **Changed** after an update, **What's new** opens by itself once, in place of the "Updated to …" note, with every
  release since the version you last saw (an automatic update can jump several). It waits while Settings, a dialog
  or the tour is open, never brings the app to the front, and never opens in the menu-bar panel.
- **Added** a **Don't show this after updates** box in it, with a "?" that says how to turn it back on: then the
  short note "Updated to v…" shows instead.
- **Added** ⚙ Settings → Updates → **Show What's new after an update** (`update_show_whats_new`, on by default).

## v1.41.4 · 2026-10-01

### Every failing check is a pill: red when required, amber when not
- **Changed** Each failing check on a card has its own pill, named as on GitHub; a click opens its **Details**.
  Red: GitHub requires the check, so it blocks the merge. Amber: not required (a size labeler, a notification).
- **Changed** Only a red one makes *"Author must fix: test red"*, naming the check. A PR with only an amber check
  stays where it was (Your turn, ready, approved).
- **Changed** Several failing checks: the required ones first; past 3, "+2 more" with the rest on hover. Running
  checks: one **Checks running** pill.
- **Changed** The checks come from GitHub's own list under the PR, one query per PR in place of the workflow runs
  read. A check run again counts with its newest run only.
- **Changed** The review counts only required checks as red, and names them.
- **Changed** No more "Author should rebase: CI ran on old main": the repo's **Stale main** check says that.

## v1.41.3 · 2026-10-01

### Show all has Show less

- **Changed** a long code box on My PRs, once opened with Show all, folds again with Show less; the finding stays in
  view, and the box stays as you left it when the page refreshes.

## v1.41.2 · 2026-10-01

### Ages read in weeks past 7 days

- **Changed** every span on the pages reads 42 s, 25 min, 3 h, 2 d, then whole weeks from 7 days: a card's
  "CI red · 126 d" now says "18 w". Weeks are the largest unit, never months.
- **Changed** a span is rounded and never says "60 min", "24 h" or "7 d"; the setup page, the Health lines and the
  reference repos' "fetched … ago" say it the same way.

## v1.41.1 · 2026-10-01

### The menu-bar panel uses the same interval picker as the dashboard

- **Changed** the panel's chip ends with the dashboard's pill ("every 1m ▾", its menu, "after hours" with the moon
  outside the working hours); the row of preset buttons is gone.
- **Changed** the panel grows to hold the open menu, so it is never cut.

## v1.41.0 · 2026-10-01

### Docs: one folder per doc, shown when opened

- **Changed** each doc is a folder with its text in README.md and its pictures beside it: docs/install/,
  docs/using/, docs/configuration/, docs/reviews/, docs/how-it-works/, docs/troubleshooting/, docs/development/.
  On GitHub a doc shows as soon as its folder opens.
- **Added** docs/README.md lists the docs, so opening docs/ shows the list.
- **Changed** the picture scripts moved to docs/development/; a release puts each new picture into the folder of
  the doc that shows it. Every link follows.

## v1.40.0 · 2026-10-01

### The tour shows an example where the page has nothing to show

- **Added** a tour stop with nothing to show yet gets an example in its place: a sample Your turn card (CI pill,
  Approve, Review now), a sample Review line row, a sample Recent line. The tour card says "An example: your turn
  is empty right now."
- **Added** each example is tagged **Example**, does nothing when clicked, sends nothing, and is gone when the tour
  moves on or ends. Real PRs always win over an example.

## v1.39.0 · 2026-10-01

### The review line, in one place

- **Added** a **Review line** panel above Repos: the pass running now (its step, since when), then the PRs in the
  order their reviews start, numbered as on their cards, each with why it is there or what it waits for ("Review
  now", "waits for its author until 15:40", "starts at 08:00", "private").
- **Added** a click on a row goes to its card, on its repo's tab or My PRs when needed; under the rows, "4 of 10
  passes today" when a daily limit is set, and a line when nothing starts by itself (paused, Manual, off).
- **Added** the menu-bar panel shows the same line, compact, under its PR list; the tour has a stop for it.

## v1.38.0 · 2026-10-01

### A PR in line can be sent to the front

- **Added** a card waiting in line has **Go first**: that PR is reviewed next, ahead of the ones that only came in
  (several in the order you press them). The review that runs goes on; the card says "you sent it to the front".
- **Added** on My PRs, Go first moves yours ahead of your others; the others' reviews still go first.
- **Changed** `pr-watch-ctl.sh review-now` (and `review-mine`) on a PR in line sends it to the front and says "moved
  to the front", instead of "in line already". A retry after its time limit still waits last, unless you send it.

## v1.37.1 · 2026-10-01

### A private review waits until you stop pushing

- **Changed** a private review of your own PR (My PRs) after a push waits until your pushes stop: it starts 5 min
  after the last push (`quiet_minutes`), or 15 min after the first at most. Four pushes in 15 minutes get one review,
  not four, and the others' PRs no longer wait behind them.
- **Changed** its card says "In line · waits until you stop pushing · starts 16:07" and keeps **Review now**, which
  does not wait. A review that runs goes on; a push meanwhile gets one more, after the same wait. `0`: no wait.

## v1.37.0 · 2026-10-01

### No PR waits forever behind smaller ones

- **Fixed** a big PR no longer waits in line while smaller ones keep coming in: once it has waited 15 min, it goes
  first, oldest first. Its card says "next in the background · waited 18 min, goes first". Review now still goes
  before it.
- **Added** Settings → Reviews → **Goes first after waiting** (default 15 min; Off: always smallest first). The wait
  counts only while the PR could start: not outside the working hours, not while it waits for its author.

## v1.36.5 · 2026-10-01

### The review writes its whys

- **Fixed** a background review says why it runs each command ("read the error handler — to see how errors map to
  HTTP status"), so **What the review did** on the PR has its whys: its prompt asks for it, and a command without
  one is refused with what to add. pr-watch's own steps and posts need none.
- **Changed** a table in **What the review did** with no why in it (an older pass, a step of only bookkeeping) has no
  Why column; a command refused for its missing why is not counted.

## v1.36.4 · 2026-10-01

### My PRs: the "Fixed since" list reads like the findings

- **Fixed** the open "Fixed since" list on a My PRs card no longer runs past the card: each file name with its folder
  muted before it, wrapping on a phone too, then each fixed finding with its line (a link to it on GitHub, when
  known) and its text, muted, with a check before it.

## v1.36.3 · 2026-10-01

### Your own PRs never hold up the others' reviews

- **Changed** a private review of your own PR (My PRs) starts only when no review of someone else's PR waits in
  line. Among yours: Review now first, then smallest first. One that already runs is never stopped.
- **Changed** Review now on a My PRs card while others wait says so at once: "In line · after the others' reviews
  (2)". With nothing else waiting it still starts at once.
- **Fixed** a PR in line outside the working hours no longer counts as ahead of one asked for with Review now.

## v1.36.2 · 2026-10-01

### The tour shows every part of the page

- **Changed** the tour has new stops: Shut down and Power on, and My PRs among the essentials (9 now). Under More:
  the working hours, the Events and Actions logs, What's new and Support. The other stops now match what the page
  does today.
- **Changed** nothing in the tour speaks of the old Stale-main guard any more, and the Repos stop says where team
  presets are.

## v1.36.1 · 2026-10-01

### What the review did says why

- **Changed** the "What the review did" table on a PR's lock is now **What it did | Why | ×**: each row says what
  the review wanted to know ("read the PR's check states | to know if CI is green on this head"). The Kind column
  is gone.
- **Changed** the pr-review skill asks for each command's description as "<what it does> — to <why>", never a
  verdict; a why that reads like one is left out, and a pass from before shows an empty Why.

## v1.36.0 · 2026-10-01

### My PRs: the prompts push, so the next review sees the fix

- **Changed** **Copy as prompt** and **Copy all as prompt** end with "then commit and push", no longer "do not push":
  the private review reads GitHub, so a fix left only on your Mac kept the old findings on the card.
- **Added** a card reviewed at its current head, with findings still open, says under its status: "Fixed them?
  Commit and push: the next review starts by itself." With the repo's Auto review off: "..., then Review now."

## v1.35.0 · 2026-10-01

### My PRs: a PR behind main says so, with a prompt to rebase

- **Added** My PRs: a branch behind main says so in red under its status: "Behind main (a718468): rebase on main and
  force-push, so the checks run on it." It shows when the repo's Stale main check is red (the words link its run),
  or, in a repo without that workflow, when main's head is not in the branch. A PR in conflict with main says
  "Conflicts with main: rebase on main, fix them and force-push." A PR into another branch names that branch.
- **Added** Its **Copy as prompt** gives a prompt that rebases on `origin/main`, runs the tests and pushes with
  `git push --force-with-lease`. Nothing goes to GitHub from the page.
- **Changed** The **Stale main** pill on the other cards is red, not amber: its check blocks the merge. It is still
  not counted as CI red, and reviews still never wait for it.
- **Added** The tour has a stop for **My PRs**.

## v1.34.0 · 2026-10-01

### An update says the app will restart, and restarts at once

- **Changed** After an update the app restarts by itself within seconds of the swap, not up to 30 s later.
- **Added** While an update of the app installs, a line over the cards says "Updating to v1.34.0 · the app restarts
  by itself to finish".
- **Added** After an update, one toast "Updated to v1.34.0" with **What's new**. Not on a plain reload; a hidden
  window shows it when it opens; an error toast stays first.
- **Fixed** The dashboard no longer restarts on new code while an update still runs, which could cut that update off
  half-way.

## v1.33.2 · 2026-10-01

### My PRs: the findings panel reads cleanly

- **Fixed** Each finding sits below the one before: its text with Copy as prompt and its mark at the top right, then
  its fix. Nothing runs into the next finding.
- **Fixed** A file heading is the file name, with its folder before it smaller and muted. It wraps inside the card;
  the full path shows on hover.
- **Fixed** Code lines wrap, so nothing is cut and there is no scrollbar. A fix longer than about 12 lines folds,
  with Show all.
- **Changed** The session line reads "review done · open for questions until 11:13 · Open terminal · Close" on every
  card. The session's tmux name is on Open terminal's hover.
- **Changed** The band says "My PRs 2", with "Private: nothing is posted on GitHub." under it.
- **Fixed** The tab's count is the PRs with open findings, as the other tabs count PRs. No count when none is open.

## v1.33.1 · 2026-10-01

### A session that dies says why; a private one never mentions a claim or lock
- **Fixed** A review whose Claude Code ends early now says why. Its window stays open after it ends, so the error in
  the Errors panel shows how it ended (its exit status) and the last lines of its screen; they are also kept in
  `background/<session>/last-screen.txt`. A session that was gone entirely names what each tmux server still listed.
- **Fixed** A private review (My PRs) that fails or runs over its time limit no longer says "its claim and lock came
  off": it has neither. It says "Nothing was posted on GitHub" and that Review now on its My PRs card starts it again.
- **Changed** Private reviews of different PRs in one repo no longer share a folder: each works in a folder of its
  own, made from pr-watch's copy of the repo and removed when its window closes. A repo with a folder of yours set
  in Settings keeps using that folder: pr-watch adds nothing to your repos.

## v1.33.0 · 2026-10-01

### The Stale-main guard leaves pr-watch
- **Changed** pr-watch no longer holds PRs whose checks ran on an old main. That check now lives in each repo, as its own "Stale main" workflow. Gone: the guard's switches (header, per repo, Settings, the setup, team presets), Unblock, the Held pills and band, the questions about holds (Manual, Pause, Shut down, Uninstall), and `pr-watch-ctl.sh blocker-on/off`.
- **Added** A card shows the repo's red "Stale main" check as an amber **Stale main** pill (a click opens the run) and "Author must update the branch: main moved". It is not counted as CI red, and reviews never wait for it.
- **Changed** The first check after this update releases the holds the guard left standing under your name, once, and folds away its old notes. It never touches a real finding, a hold on top of your own change request, or someone else's review. A `blocker` key in your settings is ignored and dropped on the next Save.
- **Changed** A review no longer posts its own rebase request; a red Stale main check is one line in its triage note. A wrong `gh` login is still a critical error, now from the check's own login step.

## v1.32.3 · 2026-10-01

### The waiting overlay covers the whole page's data, blurred
- **Fixed** When the page's data is old, a read failed or the dashboard restarts, the line that says why now covers
  both columns (the PRs, Repos and Recent), which blur under it, instead of the PR column only. The line stays in the
  middle of the screen while you scroll; the header, the controls and the tabs row stay usable.

## v1.32.2 · 2026-10-01

### No more "prevented from modifying apps" pop-ups, take two
- **Fixed** macOS no longer says "PR Watch was prevented from modifying apps" while your own tmux sessions build or update an app. Review sessions ran on your default tmux server; when pr-watch had started that server, macOS counted everything on it as PR Watch's. They now run on pr-watch's own tmux server, started from your home folder, never from inside the app.
- **Changed** To open a review session in a terminal: `tmux -L pr-watch attach -t pr-watch-web-77` (the card's **Open terminal** still works as before). Sessions an older version started on your default server are still found, stopped and closed.
- **Changed** A tmux server pr-watch started before this update still counts as PR Watch's until it stops: close your own tmux sessions on it once (or restart the Mac).

## v1.32.1 · 2026-10-01

### The spinner is text-sized again
- **Fixed** The small spinner next to "Reviewing in private", "Queuing…", "Checking…" and "Review starting…" had no size
  of its own and stretched to fill its card or button (on a phone, a My PRs card was mostly spinner). It is now as tall
  as the text beside it, and it turns.

## v1.32.0 · 2026-10-01

### My PRs: a private review of your own PRs
- **Added** **My PRs**, a tab after the repo tabs: your open PRs in the watched repos, with **Review now**. The review
  is the same as for others' PRs, but nothing goes to GitHub: no lock, no comment, no approval, no status. Its session
  may only read GitHub and writes only its findings, in `<state_dir>/self-review/`.
- **Added** The findings show per file: what is wrong, a small fix, a link to the line on GitHub. Mark each **Done** or
  **Not relevant**; the tab counts the open ones. **Copy as prompt** on a finding, and **Copy all as prompt** for the
  open ones, give a prompt to paste into a coding assistant session already open in that repo.
- **Added** With automatic review on, a PR reviewed there once is reviewed again after each push (working hours, size
  and daily limits). The card then says what the push fixed and what is new. `pr-watch-ctl.sh review-mine <repo> <pr>`
  does the same as Review now.

## v1.31.0 · 2026-10-01

### Errors, part 3: outside calls that fail, broken files, a support bundle
- **Added** **Logs folder** and **Support bundle** in the Errors panel. Support bundle makes one zip of the logs, the
  errors, the state files and your settings, with tokens and passwords blanked out, in `<state_dir>/support/`, and
  shows it in Finder: attach it to a bug report. The newest 5 are kept.
- **Changed** A state file of pr-watch's that is broken (half written, not JSON) is kept as `<file>.broken` and started
  again, with one warning in Errors, instead of being ignored without a word. One that cannot be read is an error there.
  Every state file is written whole or not at all.
- **Changed** GitHub's answers say what to do: a used-up rate limit is one warning per host ("goes on once it
  resets") and the chip says **GitHub rate limit**; a 403 says to check your access or SSO; a 422 says GitHub would not
  take the change. None of them is tried again. Half an answer from GitHub is one plain error. A repo's name no longer
  changes what kind of error it is.
- **Fixed** A repo whose read hangs is stopped after 15 minutes and fails alone; the others are still checked.
  launchctl, ps, codesign, the review status loop's gh calls and the notification senders have time limits too, and a
  notification no sender could show is a warning in Errors.

## v1.30.0 · 2026-10-01

### A guided tour after the first setup
- **Added** After the first setup the dashboard walks you through itself: the page dims, one part stays lit, and a
  small card next to it says what it is in a sentence or two. The 8 essentials first (the chip, its interval, Check
  now and Pause, the guard, Automatic review, the bands, a card, Settings), then an optional **More** part.
- **Added** **Next** / **Back**, the arrow keys, **Skip tour** and Escape; "3 of 8" says where you are. A part that is
  not on the page (no card, no update) is skipped.
- **Added** Take it again from ⚙ Settings → **Take the tour**, or **Take the Tour** in the app's menus.

## v1.29.0 · 2026-10-01

### Settings in sections, a sidebar on the left
- **Changed** ⚙ Settings is in sections, picked on the left: General, Checking, Reviews, Repos & rules, Jira &
  references, Updates, Claude Code, Phone, then Advanced. A dot marks a section with unsaved changes (red: a problem
  there); the bar at the bottom says how many and where, with **Discard** and **Save**. A Save with a problem opens
  the section of the field to fix.
- **Added** A search at the top finds a field by its name or help in every section; Escape clears it. Each field has
  one line of help, and **More** shows the rest in place.
- **Changed** On a phone, Settings is a list of the sections with a line of what each holds; a tap opens one, and
  "‹ Settings" goes back.
- **Changed** Time fields pick their presets from a compact dropdown instead of a row of pills, in Settings, the
  setup and the team presets; a number in min or h still works.

## v1.28.1 · 2026-10-01

### Rules and groups in Settings: clear approval box, members as a list
- **Changed** A rule's approval box reads auto approve, manual approve or as above, and shows only on a Full review
  or "as above" row; Comments only and Not reviewed never approve, so a value there is dropped on Save.
- **Changed** The global switch and the preset preview use the same words: "Auto approve when nothing is outstanding".
- **Changed** A group's members are a list, one login per row with × to remove it (Delete or Backspace on a row too);
  the box under it adds one by Enter or +, a paste with commas or spaces adds several, a login already there is
  skipped.

## v1.28.0 · 2026-10-01

### Settings: Save within reach, also from "Save changes?"
- **Added** Leaving ⚙ Settings with changes (Close, Escape, a click outside) asks **Save changes?** with **Save**,
  **Discard** and **Keep editing**. Save saves as the sheet's Save does; a field with a problem keeps Settings open,
  with the cursor in it. The team preset editor asks the same.
- **Changed** While there are changes, Save sits in a row pinned to the bottom of Settings, with their count
  ("2 changes"), at any scroll. With nothing to save the row stays at the end of the sheet, as before.

## v1.27.0 · 2026-10-01

### Working hours are optional: off means always working
- **Added** A **Working hours** switch next to the hours, in ⚙ Settings and in the setup. Off: always working, with
  checks at the interval, notifications and automatic review at any hour; the header says **always** in place of
  the times. A new install starts with it off; a config with hours keeps them on, and off keeps the times.
- **Changed** Outside the working hours the chip's button says **after hours · every 1h ▾**, with a moon; its menu
  sets the interval for the hours and for after hours.
- **Changed** The after-hours check takes the same values as the check interval, 1 min too; **Manual** (was Off)
  means only Check now checks until the hours start.

## v1.26.0 · 2026-10-01

### Release notes: a tag on every line, wrapped lines joined
- **Fixed** What's new and the update dialog show a bullet that wraps over several lines as one paragraph, not as one
  paragraph per line.
- **Fixed** Every release's notes have their **Added**, **Changed** or **Fixed** tag again, v1.24.3's among them; a
  test fails any line of a release or of Unreleased without one.

## v1.25.2 · 2026-10-01

### Review now: never held by the working hours, and says at once when there is nothing to review
- **Fixed** **Review now** starts at any hour: you pressed it, so it runs now. The working hours pace only what runs
  by itself; a PR whose event waits for the morning gets the button too, and one pressed behind another review starts
  when that review ends, also at night.
- **Fixed** A PR with nothing new since its last review (main that moved after your approval is not new) answers at
  once on its card, "nothing new since the last pass at d55abef", and nothing is queued.
- **Changed** A card in line shows only its queue line, without the "notify only (outside …)" note next to it. The
  pressed button reads **In line**.

## v1.25.1 · 2026-10-01

### The check interval: one small button inside the chip
- **Changed** The six interval buttons are gone from the header. The chip ends with **every 1m ▾** (**manual ▾** in
  Manual); its small menu picks manual, 1 min, 5 min, 15 min, 30 min or 1 hour, and stays on screen on a phone.
- **Fixed** On a phone the header no longer breaks its layout. A value set in ⚙ Settings shows as it is ("every 2m").

## v1.25.0 · 2026-10-01

### Uninstall leaves nothing behind, from the dashboard
- **Added** **Uninstall PR Watch…** in ⚙ Settings and in the app's menu-bar menu, not only on the setup page. One
  dialog: the PRs the guard still holds, with **Release them**, and **Keep my settings** (ticked: your settings, own
  presets and review marks stay for a reinstall; unticked: its settings, state folder and logs go too).
- **Changed** Nothing of PR Watch keeps running after it: the watcher, the review sessions, every dashboard of this
  install and the app stop, and the login item goes. It ends with "Nothing of PR Watch is running any more", or
  with what still runs and why. The app then moves itself to the Trash and quits.
- **Added** The app dragged to the Trash without Uninstall: the watcher finds its scripts gone and says so once in
  Errors, instead of failing every few seconds. Put the app back and it goes on.

## v1.24.3 · 2026-09-30

### What a review may do, per repo and author; approval is yours by default
- **Added** **Rules** in ⚙ Settings: a rule on a repo, an author or a **group** of authors (a named list of logins)
  sets what a review may do there. The most specific wins: repo and author, then author, then repo, then the global
  setting.
- **Added** **Full review** (as before), **Comments only** (comments and a closing comment, never a lock, an approval
  or a change request: for PRs you may not approve), **Not reviewed** (no pass, no Your turn card, no notification;
  the PR shows folded under Not reviewed). A Comments-only card says so, and which rule decided it on hover.
- **Changed** Approval is yours by default: **Approve by itself when nothing is outstanding** is a new switch, **off
  by default, also on this update**. Off, a review with nothing outstanding says "Reviewed: nothing outstanding,
  ready for approval" and its card moves to **Ready for your approval**, with **Approve**: your approval, only at the
  head that was reviewed. Turn it on in Settings (or per repo or author in Rules) to have reviews approve by
  themselves as before.
- **Changed** `end-pass` refuses an approval or a change request that the PR's settings forbid, so a slip of the
  model posts nothing; `start-pass` posts no lock on a Comments-only PR.
- **Added** Team presets carry groups and rules; applying one adds them and never removes yours.

## v1.24.2 · 2026-09-30

### The running step's action count moves while it runs
- **Fixed** A review card said "0 actions so far" and then "done, 14 actions", with nothing in between. The card's count now follows the pass within about 5 s of each action.
- **Changed** The lock on GitHub shows a new count at most every 20 s, and a new step within 5 s. A new detail line or a finished workflow check still shows within 15 s.

## v1.24.1 · 2026-09-30

### The page says why it is grey: an overlay with a spinner and a line
- **Fixed** Grey cards with nothing saying why: over the cards (not the header or the controls) a line now says it: "Reading GitHub… last read 17:39 (3 min ago)", "GitHub is slow to answer" after a minute, "Can't reach github.com · VPN or network?" with Retry and when it tries again, "The dashboard is restarting…", then "The dashboard stopped" (in the app, with Open the log). It goes the moment fresh data comes.
- **Changed** The dashboard reads each repo's calls side by side (the PR list while the default branch is read, each PR's reviews and runs at once), so a read takes about its longest chain of calls instead of one call after another.
- **Changed** A page that lost its server tries again every 2 s, so it is back within seconds of an update's restart. The first read after a restart says "Reading GitHub…", not "Loading from GitHub…"; "for the first time" only on a first install.

## v1.24.0 · 2026-09-30

### A pass starts only if its switches still say so at that moment
- **Fixed** A repo's Auto review switched off while a check ran could still get a pass a minute later: the check had read the settings before. Now the switches are read again when the event line is written and just before a pass starts; one turned off meanwhile starts nothing, and the PR leaves the line with one line ("not started: Auto review is off for web since 17:43").
- **Changed** Switching Auto review off (a repo's, or all of it) takes that repo's waiting PRs off the line at once. A pass that runs goes on; its card keeps Stop.
- **Changed** Review now starts also when the repo's Auto review is off: you asked for it. Automatic review off still stops it.
- **Added** Each line of settings.log says who changed a setting and from what to what, e.g. "repos.web.auto_review: true → false (dashboard: Repos switch)"; the panel, the phone, Settings, pr-watch-ctl and an update each name themselves.

## v1.23.0 · 2026-09-30

### Open on your phone over the same Wi-Fi, instead of Tailscale
- **Changed** Settings → Open on your phone now works on the same Wi-Fi as the Mac: one switch, then the address and its QR code. The dashboard also listens on the Mac's Wi-Fi address (never a VPN's), answers only devices of that network, and the token is still needed. Plain http: fine at home, not on public Wi-Fi.
- **Added** It remembers the network it was turned on in: on another network it stops by itself, back there it starts again. No network, or the port used by another app, is said in one line.
- **Changed** From the phone, the setup, updates, Undo last save, the terminal and settings that point elsewhere (login, folders, reference repos, update branch and a few more) change only on the Mac. Uninstall switches it off.
- **Changed** The Tailscale way is removed. After this update pr-watch's old serve rule is removed once (only that rule), and Open on your phone starts off: switch it on again in Settings.

## v1.22.0 · 2026-09-30

### The README is short; the details moved to docs/
- **Changed** The README is short: what PR watch does, how to install it in three steps, the most used actions and
  links. The rest moved, in short paragraphs and lists, to docs/: install, using, configuration, reviews, how it
  works, troubleshooting and development. Nothing was dropped.
- **Added** A picture of the menu-bar panel, in the README and in docs/using.md, taken again at each release with the
  others.
- **Changed** The README and docs pictures are taken in the Spring Night theme; themes.png still shows every theme.

## v1.21.5 · 2026-09-30

### Can't reach GitHub, never "Stopped": a check gives up on a host at once
- **Fixed** With the VPN off, every GitHub call of a check waited about 2 minutes for its timeout: 5 repos made one check last over 20 minutes, and the chip said red "Stopped" while the watcher ran. Now the first call of a check to each host waits 10 seconds at most; once a call cannot reach a host, the check's other calls to it fail at once with the same error. A check with the VPN off ends in about 10 seconds, and the chip says "Can't reach GitHub · VPN?". The next check tries again.
- **Changed** health.json is written after each repo, not only at the end of a check, so the page knows a check runs and what it met. A check that runs long says amber "Checking… slow: can't reach <host>". "Stopped" only when the watcher is not loaded, or no check started 5 minutes after one was due.
- **Changed** A host that answers the login lookup slower than 10 seconds counts as out of reach for that check.

## v1.21.4 · 2026-09-30

### Wait only while the author is working through your comments
- **Changed** A background review starts at once for a new PR, and for a push, reply or resolve with none of your
  comments open. It waits only while some of your comments are still unanswered and the author keeps pushing or
  replying: it starts once all are answered (seen at the next check), after `quiet_minutes` with nothing new, or
  at 3 × `quiet_minutes` at most.
- **Changed** The waiting card says "waits: 2 of your 3 comments unanswered · starts by 10:52 at the latest";
  actions.log says when a wait starts and why it ended ("all answered", "quiet 5 min", "waited 15 min").
- **Changed** ⚙ Settings → **Wait while the author answers**: with this rule 5 min is a sensible value again for
  anyone who set it to 0; 0 still means never wait.

### The author on its own line, as GitHub does
- **Changed** A card's title line holds only the repo, the title and its buttons. The author moves to a small line
  under it, "#215 by Lena Kim" (the login on hover), so a long title no longer pushes the name onto a line of
  its own. Quiet rows the same.
- **Changed** Recent puts the author at the end of the time line ("08:28 · 47 min ago · by James Okafor"), and
  not at all when the line already names them.
- **Changed** A running review's card has one session line: "by session 35fba710 · Open terminal · Stop". The tmux
  session's name is in Open terminal's hover.

## v1.21.3 · 2026-09-30

### The menu-bar panel opens over a full-screen app

- **Fixed** A click on the menu-bar icon opens the panel where you are, also over a full-screen app, instead of taking you to
  the desktop. It closes on a click outside it, Escape, another app in front, or a change of Space. Dashboard and
  Settings from the panel still bring up the app's window.

## v1.21.2 · 2026-09-30

### A finished pass leaves Reviewing now at once
- **Fixed** A card could still say "Reviewing · 2/6" next to "review done" after a quick pass, while GitHub already
  showed the finished lock. A pass of this Mac that ended after the card's GitHub data was read now wins over it:
  the card leaves Reviewing now and shows no step; the session line stays.
- **Changed** The end of a pass asks for a fresh look at once: the dashboard reads GitHub again, and the watcher
  checks at its next tick (not in Manual, while paused, or outside the working hours).

## v1.21.1 · 2026-09-30

### No second pass for a head already reviewed
- **Fixed** A PR could be reviewed twice on the same head: a check that read the review marks just before a pass
  saved its own still reported the push, and a second pass followed. The watcher now reads the mark again before it
  reports an event.
- **Fixed** Before a background pass starts, the PR is checked again: one already reviewed at its head with nothing
  new since does not start and leaves the line ("already reviewed at 7a39580, nothing new since", once in the
  actions log).

## v1.21.0 · 2026-09-30

### A panel from the menu-bar icon
- **Added** A click on the menu-bar icon opens a small panel in your theme: the watcher's state and time,
  **Check now**, **Pause** / **Resume**, the interval (Manual to 1 h), and the Stale-main guard, Automatic review
  and Notifications switches. They do what the same controls on the dashboard do.
- **Added** Below them **Your turn**, **Reviewing now** (step and progress) and **Held by the guard**, up to 5 rows
  each ("and 3 more" opens the dashboard), each with the PR as a link and its action: **Review**, **Terminal** or
  **Unblock**. A new release shows with **Update**; the foot has Dashboard, Logs, Errors, Settings and Quit.
- **Changed** The icon greys while paused or in Manual, and gets a red dot on a critical error. A right click (or
  Control-click) opens the plain menu, as before.

## v1.20.0 · 2026-09-30

### Terminal in the dashboard
- **Added** **Open terminal** on the card of a review running in the background (or open for questions) shows that
  Claude session in the page: type into it, answer its questions and permission prompts. Esc and Tab go to the
  session; Close leaves it running.
- **Added** Only on the Mac itself: never through the phone's address, and every terminal request needs the page's
  token and its own Origin. `tmux attach` in a terminal stays as the second way.

## v1.19.0 · 2026-09-30

### Events and Actions logs open in their own window
- **Changed** **Events log** and **Actions log** open a Logs window instead of the file in another app: Events and
  Actions tabs, a filter (a repo, a PR number, a word), the lines grouped by day, each with its time, repo and the
  PR as a link; holds in amber, errors in red; the newest at the bottom.
- **Added** New lines appear as they are written (**Follow new lines**); scrolling up pauses it. The last 1000
  lines come first, **Show older** brings the rest. **Show the file in Finder** stays as the second way.
- **Added** In the desktop app the Logs window is a window of the app, with its size remembered; in a browser a
  popup window. Opened again, the same window comes up at the tab asked for.

## v1.18.0 · 2026-09-30

### Skill edits stay active across updates
- **Changed** The review skills are now your own copy, in pr-watch's state folder (`skills/`), linked from
  `~/.claude/skills`. Edits you or any Claude session make there stay; nothing lands inside the app any more.
- **Added** Each update merges your edits with the new release, file by file: a file you did not edit takes the
  release's, one the release did not change stays yours, both changed: merged. When both changed the same lines,
  yours stays active and the release's goes next to it as `<file>.new`, named once in the Errors panel.
- **Added** The Health line **Skills** lists the files you edited, and turns amber while a file is kept in two
  versions.
- **Changed** An older install's links into the app or the checkout are copied out at the next update, with the
  edits made through them.

## v1.17.0 · 2026-09-30

### Spring and Spring Night themes
- **Added** Two colour themes with the Spring Boot green: **Spring** on a light grey-green page, **Spring Night** on
  a night-grey one. They are under Colour themes in the theme menu and in ⚙ Settings → Theme; every text passes the
  contrast checks. The README picture shows them too.

## v1.16.0 · 2026-09-30

### A new release arrives within 5 minutes
- **Added** Between the 6-hour looks, the watcher asks GitHub every 5 minutes, and right after the Mac wakes,
  whether the release list changed. An unchanged answer is tiny (a 304) and, with a gh login, does not count
  against the API limit. A changed list runs the normal look at once: one notification, or the automatic update
  when it is on.
- **Added** For app installs and checkouts, on github.com and an Enterprise host. The 6-hour look and the 30-min
  retry after a failed look stay; `update_check_interval` 0 turns the quick look off too.

## v1.15.1 · 2026-09-30

### Phone-friendly dashboard

- **Fixed** At phone width nothing runs off the right edge any more: the cards, the repo switches (Auto review, Guard) and the
  Recent pager stay inside the window, and the page no longer scrolls sideways. A long card title ends in "…" instead
  of widening the page. Checked at 390, 360 and 320 px, with many repos, the Update button and a Recent pager.

## v1.15.0 · 2026-09-30

### Open the dashboard from your phone (Tailscale)
- **Added** Settings → **Open on your phone**: one switch. On, it adds one Tailscale serve rule on this Mac and shows
  the address (`https://<mac>.<tailnet>.ts.net/?t=…`) with Copy and a QR code to scan. Nothing is opened to the
  internet: never Funnel, nothing else in Tailscale changes, a rule of someone else's is never replaced. Off removes
  only pr-watch's rule. Each missing piece is one line with its fix: Tailscale not installed, stopped or logged out,
  no phone in the tailnet yet, no HTTPS certificates (then http), the port already used, serve not allowed yet (its
  link).
- **Added** Only your own Tailscale account gets in, and the token is still needed. On the phone the page takes the
  token out of the address and its history; a reload or a home-screen icon still opens. The setup and updates open
  only on the Mac; a button pressed on the phone works only from the page itself.
- **Changed** The dashboard answers only its own addresses (127.0.0.1, localhost, and the Tailscale name while this
  is on). While it is on, the dashboard stays up; the rule goes when the dashboard stops and comes back with the next
  one. Uninstall removes it.

## v1.14.0 · 2026-09-30

### A review pass does its bookkeeping in two commands
- **Changed** A review pass starts with one command and ends with one, in place of about 20 separate steps (settings
  lookups, claim, lock, status loop, final status, lock off, mark, release). Fewer model turns: reviews cost less
  usage and finish sooner. The lock, its steps and "What the review did" on GitHub look as before.
- **Added** `watch-prs.py start-pass <repo> <pr> <session>`: skips a PR that is closed, your own or already being
  reviewed (exit 3, nothing posted); otherwise claims it, posts the lock, starts the status updates and prints what
  the pass needs. `watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve] [--note <file>]` takes the
  lock off (kept shown), approves when asked and it is safe, posts the triage note last, marks the head and releases
  the claim, also when a step fails.

## v1.13.2 · 2026-09-30

### The reviewing card follows the review live
- **Fixed** A review that starts in the background moves its card to Reviewing now within 3 seconds, before its lock
  shows on GitHub. The menu bar's count leaves it out at once too.
- **Changed** The reviewing card reads its step, what the review is doing, its action count ("15 actions") and what
  it waits for from the same files the GitHub lock is made from, so the card and the lock say the same. A new step
  shows within 3 seconds, without asking GitHub. A review run by hand in your own Claude session still shows from its
  lock on GitHub, as before.

## v1.13.1 · 2026-09-30

### Review now on several cards at once
- **Fixed** Review now can be pressed on several cards one after the other. Each card waits only for its own answer;
  the other cards, Pause and the switches stay usable meanwhile.
- **Changed** Several presses go in line in the order you pressed them, ahead of the PRs that only came in. Each card
  says its place and the PR it starts after ("2nd in line · starts after web #81").
- **Changed** A press only puts the PR in line and answers; the review starts right after the answer. Review now reads
  only its own PR on GitHub, not every PR of the repo, so the answer comes sooner.

## v1.13.0 · 2026-09-30

### Jira team and tickets folder in the setup
- **Added** The setup's Jira block asks for the tickets folder (where Claude keeps its notes on each ticket and its
  review records; empty: ~/tickets) and, with Jira on, your Jira team (your team's value in the ticket's Team field,
  so Claude can tell your team's tickets from others'). Before, only ⚙ Settings or a team preset set them.
- **Changed** An empty local folder of a repo in ⚙ Settings shows, in grey, where its reviews run instead: "a copy
  pr-watch keeps in <state folder>/checkouts/<repo>". The setup's "Where reviews run" line names the same folder.

## v1.12.0 · 2026-09-30

### The author's name on every card
- **Added** Each card's title line ends with the author's GitHub display name ("· Lena Kim"), or their login
  when they set none; the login shows on hover. On a narrow card the name moves under the title instead of cutting
  it. The quiet rows and Recent name the author the same way.
- **Changed** The card's reasons ("New PR by …", "… replied") use the same name. It comes with the PR list; when gh
  does not give it, it is read once a week per person and kept in the state folder.

## v1.11.1 · 2026-09-30

### No more "prevented from modifying apps" pop-ups
- **Fixed** macOS no longer says "PR Watch (or tmux) was prevented from modifying apps on your Mac". Python tried to
  save compiled files next to pr-watch's scripts inside the app when the watcher or a background review ran them;
  every script now tells Python not to, and the watcher and the review sessions carry the same setting.

## v1.11.0 · 2026-09-30

### Shut down / Power on for the watcher
- **Added** A Shut down button, first in the controls row. It stops everything: PR checks, reviews and updates,
  also after a login or a restart, until you press Power on. Pause still stops only the PR checks.
- **Added** Before it goes off, one dialog asks only what applies: a review that runs (let it finish or stop it)
  and the Stale-main guard's holds on your PRs (Release them, ticked). A check that runs is let finish first.
- **Added** While off, the chip says "Off since 14:41", the other controls are greyed, and a strip says what stops,
  with its own Power on. Power on checks at once (not in Manual or while paused). The menu-bar icon greys and
  its menu says "Watcher off" with Power On.
- **Changed** A watcher you shut down is not an error: no "not loaded" alert. Settings, the interval presets and
  an update keep it off; Install turns it on again; Uninstall removes it as before.

## v1.10.2 · 2026-09-30

### The pagers sit on top of their lists
- **Changed** Recent's and Activity's Previous / 1 2 3 / Next now sit above the list, so a shorter page no longer
  moves them and the next click lands on the same button.

## v1.10.1 · 2026-09-30

### Check for updates installs at once when auto-update is on
- **Changed** With auto-update on, a Check for updates that finds a new release installs it right away, on the
  Update button's safe path: the dialog opens as "Installing v1.2.0…" and shows the usual result. When that is not
  safe now (a review or another update is running, local changes, a copy that diverged) the message says why and the Update button
  stays; its dialog says it too. A download that fails says so and leaves the button, as Update now does.
  Auto-update off: as before.

## v1.10.0 · 2026-09-29

### What the review did, on the PR

- **Changed** The review's status on the PR says "actions" for what it did in a step ("done, 14 actions", "working, 6 actions so far"); "step" now means only the six stages (Lock, Ticket, Code, Find, Comments, Verdict).
- **Added** Under the steps table, a folded **What the review did** lists, per step, what the review read (repo-relative paths), searched, checked and posted, repeats merged ("× 3"), with pr-watch's own bookkeeping as one row; each step's rows add up to its count. While a pass runs, the step it is on is open. Never a finding's text, never your Mac's paths or user name; a long pass is cut to "and 12 more" to stay within GitHub's size limit.
- **Changed** The finished status stays shown on the PR as one line, "reviewed: all 6 steps done · Finished 18:59 UTC", with the steps and what the review did folded under it. It is dismissed, so it no longer holds the merge ("Lock off: this review no longer holds the merge."). Only the latest pass's stays shown: the release and the tidy sweep fold older ones away, and a stopped pass's lock too ("Lock off: the review pass was stopped; it no longer holds the merge.").

### Your edits to the pr-review and simple-message skills are kept

- **Changed** Edits other Claude sessions made to pr-watch's pr-review and simple-message skills, kept aside by an update, are now part of pr-watch, so every install has them again.
- **Fixed** A review you ask for on a repo that is not in your config no longer stops at the claim: it goes on without one and folds its own lock.
- **Changed** simple-message: a question to the architect names the rule it rests on as a link and asks only what the reader must decide; a Slack message is short and casual, in its own file.

## v1.9.12 · 2026-09-29

### Review now answers at once, and a hold's words follow the push

- **Changed** Review now answers the moment you press it: the button says "Queuing…", then "Queued ✓", and the card gets its own line: "Review queued · starts after orders #142" (with its place in line when others go first), "starts at 08:00" outside the working hours, "starts when you resume" when paused, or "Review starting…" when nothing else runs. The line comes from the server's answer and stays after a reload. A refusal (over a limit, nothing new since the last pass) shows in red on the card at once, with the reason.
- **Fixed** A Stale-main guard hold kept its old words ("Checks ran against main@a1b2c3d; main is now e4f5a6b") for minutes after the author's rebase, while GitHub had not yet worked out the merge of the new head. It is now released at the first check that sees the checks ran on the latest main: GitHub runs a PR's checks only when it merges clean.

## v1.9.11 · 2026-09-29

### A spotty network: calls tried again, and errors that say what is wrong now

- **Fixed** A GitHub call that fails on the network (a timeout, a reset or refused connection, a DNS failure, GitHub's 502/503/504) is tried again after about 2, 4 and 8 s before it counts as an error, so a short hiccup no longer turns into errors in every repo. A change on GitHub (a comment, a hold, an approval) is tried again only when it never reached GitHub, so nothing is posted twice. A 4xx or a GraphQL error is not tried again. Right after a host ran out of tries, the other calls to it try once for a minute, so a check with the VPN off does not wait 14 s per call.
- **Changed** When this Mac cannot reach GitHub (the VPN off, no network), the chip says "Can't reach GitHub · VPN?" and the banner "Can't reach github.example.com from this Mac since 01:38 · check the VPN or the network", instead of "GitHub down". A 5xx from GitHub still says "GitHub down". When every repo fails the same way, one line says so, without every repo's name.
- **Changed** The Errors panel: the same failure to one host is one record naming the repos (and the update check) that met it, closed once that host answers again. "The watcher is not loaded" closes once the watcher runs again; a step a background review was refused closes after a later pass in that repo without one, or after an update.
- **Changed** The Errors panel lists the open errors first; the acknowledged ones and those that work again fold under "Resolved (N)". The Errors badge counts the open ones only.

## v1.9.10 · 2026-09-29

### The countdown in minutes

- **Fixed** The chip's countdown no longer counts seconds at long intervals ("next in 3533 s"). It says seconds only in the last
  minute ("next in 42 s"), then whole minutes ("next in 59 min"), then hours and minutes ("next in 1 h 5 min"). Before
  the last minute the text and the ring move once a minute.

## v1.9.9 · 2026-09-29

### Pause and Resume answer at once

- **Changed** Pause, Resume and the interval presets change the page the moment you press them: the button flips, the chip says
  "Paused since …" or "resumed · checking now", the preset lights up. The watcher's answer then confirms it, or puts
  back what is true when it refused. Resume now starts a check right away, as Check now does (not in Manual); before,
  the next check came only an interval after the last one.

## v1.9.8 · 2026-09-29

### Working hours for the whole checker

- **Changed** The hours next to Automatic review are now the **Working hours** of the whole app. Inside them all
  stays as before. Outside them the watcher checks once an hour, not every minute, and sends no notifications, only
  critical errors. That check still holds and releases PRs for the Stale-main guard; reviews wait for the morning.
- **Added** ⚙ Settings → **Outside the hours, check every**: Off, 30m, 1h (default) or 2h. Off means no check
  until the hours start; the first check of the day then comes at once.
- **Added** Outside the hours the chip says "after hours · next check 01:00". Manual, Pause, Check now and
  updates keep their rules.
- **Changed** `config.json` keeps the hours in `working_hours`; an older `auto_review.hours` still works and
  moves there on the next save. The new key `after_hours_interval` is in seconds (0: Off).

## v1.9.7 · 2026-09-29

### Background reviews look for files with Glob

- **Fixed** A background review ran `ls` on the tickets folder to find its review record, and its don't-ask list refused it.
  The pr-review skill now says to look for files and folders with the Glob tool, and to find the record of a head with
  the Grep tool, never `ls` or `find`. No new permission; the test of the background steps fails on `ls` and `find`.

## v1.9.6 · 2026-09-29

### Times in minutes and hours, with presets

- **Changed** No more working out seconds in your head. ⚙ Settings' **Check PRs every** has the header's buttons (Manual, 1m, 5m,
  15m, 30m, 1h), and **Look for updates every** has Off, 5m, 30m, 1h, 6h and 1 day; the one in force is lit. Or type a
  number and pick **min** or **h**: 2 h, 1.5 min. A value too short says so as you type ("at least 5 min, or Off").
  The setup page and the team preset editor have the same field. The buttons are one Tab stop; the arrow keys choose.
  `config.json` still keeps seconds.

- **Changed** The setup's interval is now called **Check PRs every** and sits first in Options, away from **Install updates
  automatically**, so it no longer reads as the update check.

## v1.9.5 · 2026-09-28

### Your team is chosen in the repos step

- **Changed** The setup no longer has a separate "Your team" step: step 2 (You & repos) has a "Your team (optional)" box between
  your login and the repo list. Pick your team and press **Use it**: its repos are ticked in the list below, each tagged
  with the team's name (its evidence on hover), with their switches, and its hours, interval and (when yours is empty)
  Jira team are filled in. A green line says what changed, with **Undo**; a second team adds on top of the first. Repos
  you ticked yourself stay, you can still change every repo after, and nothing is saved until **Install**. ⚙ Settings'
  **Apply a team preset…** is unchanged.

## v1.9.4 · 2026-09-28

### Settings: the technical fields under Advanced

- **Changed** ⚙ Settings keeps **State folder**, **LaunchAgent name** and **Update from branch** in a closed
  **Advanced** part at the end, each with when you would change it. One that is not its default says what the
  default is ("Default: local.pr-watch"). A problem there opens it and puts the cursor in the field.
- **Changed** **Approval does not wait for** is gone from ⚙ Settings: the review waits for no check.

## v1.9.3 · 2026-09-28

### Settings: the repos, one line each

- **Changed** ⚙ Settings → Repos lists each repo on one line: its short name, the full owner/name under it (never
  cut), then the **Guard** and **Auto review** switches with their labels, lined up down the list. A line on top
  says what each switch does.
- **Changed** ⋯ on a line opens its short name, host, local folder and **Stop watching**. A stopped repo stays
  greyed with Undo until you save. Escape closes the details first.
- **Changed** Adding a repo searches your repos, as the setup does, or takes owner/name as you type it.

## v1.9.2 · 2026-09-28

### Nothing written into your repos, and a simpler Extras step

- **Changed** pr-watch no longer writes a `.claude/` folder into your repos. "Show waiting PRs when you start
  Claude in one of these repos" is now one switch (the setup's Extras, ⚙ Settings, `install.sh --session-list`):
  one hook in `~/.claude/settings.json` that finds the repo by its GitHub address and says nothing anywhere else.
- **Changed** An update takes out the hooks and `.bak-…` copies older versions left in your repos' `.claude/`
  (only pr-watch's own; never a file git tracks) and turns the switch on when you had them. Backups of files
  pr-watch edits go to `<state folder>/backups/`. Its own copies keep `.claude/` out of git.
- **Changed** The setup's Extras step is three switches: review skills, waiting PRs, Jira. Each repo's local folder
  and the permission rules (**Add them for me**) are in ⚙ Settings.

## v1.9.1 · 2026-09-28

### Reviews wait for a quiet PR, and you choose their model and effort

- **Changed** A background review starts only once its PR has had no new push, reply or resolved comment for 5 minutes, so a burst
  of events gets one review instead of three. Each new event starts the wait again. The card says "review in 3 min,
  after the PR is quiet". **Review now** does not wait. ⚙ Settings → **Wait for a quiet PR** (0: start at once).
- **Added** ⚙ Settings → **Review with** (Default, Sonnet, Opus) and **Effort** (Default, Low to Max): the model and effort
  background reviews run with. Sonnet or a lower effort uses less of your plan. Default is Claude Code's own, as before.

## v1.9.0 · 2026-09-28

### Your edits to a skill survive an update

- **Fixed** An update replaced the skills without a word, so an edit made through `~/.claude/skills/<name>` was
  lost. Now it first keeps every skill file you changed or added in `<state folder>/skill-edits/<time>/`, and says
  which, and where, in Errors and in one notification.
- **Changed** In a git checkout, an edited skill no longer holds the update back: the files the release changes are
  kept that way and undone; the others stay as you left them.
- **Added** Each skill's SKILL.md says in its first lines that it comes from PR Watch, and how to change it for good.

## v1.8.0 · 2026-09-28

### Stale guard messages fold away, one hold at a time

- **Fixed** Released Stale-main guard holds and released review locks stayed shown in full on the PR. What the
  guard dismisses is now folded away at once, and its plain "rebase on main" comment once a push or a check on the
  latest main makes it old.
- **Fixed** One hold at a time: a hold whose words no longer hold (the conflict a rebase fixed, main that moved) is
  released and replaced by one with the current reason, e.g. "Checks have not run on <head> against main@<sha>
  yet"; the same hold is never posted twice.
- **Added** `watch-prs.py tidy <repo>` folds away, on every open PR, what of pr-watch's no longer holds; the watcher
  does it once by itself after an update.

## v1.7.0 · 2026-09-28

### Your open comments keep a PR in Author's turn

- **Fixed** A PR another reviewer approved went to **Quiet** while your own comment on it was still open, as if
  nothing of yours was left there. It now stays in **Author's turn**: "Approved by others · your comment is open"
  (the count is from its last review pass).

### A triage note after every review again

- **Changed** Every review pass ends with one triage note again, the last thing on the PR: what is still open, or
  **Nothing outstanding** with how each earlier comment ended (fixed in which commit, resolved by the author,
  withdrawn), a red check that is not the PR's fault, a released hold. Before, an approval came with no note, so a PR
  approved while it still showed comments said nothing about why.

### The review never waits for CI

- **Changed** A review posts its verdict as soon as it is done, and never waits for CI runs: a required check that
  goes red blocks the merge by itself. A check already red when it posts is read: red because of the PR's code is a
  finding, red for infra is one line in the approval. "⏳ Waiting for" now only names what the review runs itself.
  ⚙ Settings' "Approval does not wait for" no longer changes anything.

### No more negative step counts in the review status

- **Fixed** The review status on a PR could say "working, -41 steps": a new pass on the same PR read the step counts
  the last pass had saved. The counts now belong to one session, and a new pass starts with a clean folder.

### Background reviews: no refused steps, and the lock always folded away

- **Fixed** A background review ran steps its "don't ask" mode refused: folding away its finished lock, a config
  lookup written `~/.claude/...`, deleting its own status file, `FINAL=1 review-status.py`, a claim with
  `; echo $?`. The finished lock then stayed on the PR in full. Each step now fits the session's list: one plain
  command per call (the skill spells out every step so, with pr-watch's scripts as the prompt names them, also in
  the desktop app), the `~/` spellings and `rm` in its own folder allowed,
  `review-status.py --final`, and `watch-prs.py hide`, `resolve` and `threads` for the GitHub steps a plain `gh`
  call cannot do.
- **Added** The end of every pass (its release, a Stop, its time limit) folds away any of your dismissed review
  locks on that PR still shown in full, while `gh` posts as you. A step a background review is refused anyway shows
  in **Errors** once, with the command.
- **Added** **Review now** on each **Your turn** card, also after a pass that was stopped or failed: the PR goes
  first in line and starts at once when no other review runs. Outside the working hours it waits for them; with
  nothing new since its last pass, over the size or the daily limit it does not start, and the card says why.
  `pr-watch-ctl.sh review-now web 77` does the same.
- **Changed** A pass stopped at its time limit is tried once more by itself, after the PRs that wait (in Manual, at
  the next **Check now**); stopped there a second time, it only notifies. A pass you stop with **Stop** is not tried
  again.

## v1.6.3 · 2026-09-28

### Long file paths no longer run off the page

- **Fixed** "lena resolved your comment on src/…/a/very/long/path/Request.java" in **Recent** ran off its card and
  made the whole page scroll sideways. Recent and the cards now show the file's name alone ("…comment on
  Request.java"), with the full text when you point at it, and any long word wraps inside its row.

### Has a ticket changed? Without downloading it again

- **Added** `jira-changes.py` in the jira-ticket skill: tells which tickets changed since you last looked, who
  changed which field (text as a line diff, your own edits as "you") and new comments, with one search call and the
  changelog only of the tickets that moved. `--mark` saves "seen up to now". Claude uses it when you ask whether a
  ticket was edited, and before trusting an export that is days old.

## v1.6.2 · 2026-09-28

### No false "GitHub read failed" at an update

- **Fixed** When the dashboard restarted for an update while it was reading GitHub, each repo got a "GitHub read
  failed: cannot schedule new futures after interpreter shutdown" error and its notification. A read cut short by
  the dashboard stopping is no error now: the new dashboard reads again at once.

### The next check counts from the end of the last one

- **Changed** The next check starts **Check every** seconds after the last one ended, not after it started. A
  check that takes 50 s at 1 min now has a full minute after it, and a check longer than the interval no longer
  has the next one start right after it. Checks never overlap.
- **Changed** The chip counts down from the end of the last check (**OK · 12 s ago · next in 48 s**). **Check now**
  pressed while a check runs checks again right after it, and the chip says **checking now · again right after**.
  Before, it stopped the check that ran and started a new one.
- **Changed** A new interval, from the 1m to 1h buttons or ⚙ Settings, applies from the next check with no reload
  of the watcher. Only Manual on or off, the state folder or the LaunchAgent name reload it. The watcher now starts
  every 10 s and checks only when a check is due; a start with nothing to do ends at once.
- **Fixed** A `check_interval` edited by hand into something that is not a number ("1m") no longer breaks the
  Health panel: its Watcher line says each check stops at its start, and the Config line says how to fix it.

## v1.6.1 · 2026-09-28

### A background review no longer waits at "Is this a project you trust?"

- **Fixed** The first background review in a copy pr-watch keeps of a repo stopped at Claude Code's "Is this a
  project you created or one you trust?" and waited for an answer, until its time limit when nobody was at the Mac.
  pr-watch now marks its own copies trusted when it uses them (in `~/.claude.json`, the rest of the file kept, a
  copy of it in the state folder's `backups` first). A local folder you set for a repo keeps the question.

## v1.6.0 · 2026-09-28

### README pictures, retaken at every release

- **Changed** The README pictures show the dashboard as it is now, in the Dark theme: the header with the release's
  version (never a commit), the controls row, the tabs row with its links, ⚙ Settings, the update dialog and the
  setup's step 2. They were taken by hand long ago and showed an older dashboard. `docs/themes.png` shows the
  release's version too.
- **Added** `docs/make-screenshots.sh` takes those five pictures from the test fixtures (acme/api, acme/web), in a
  throwaway sandbox with the fake gh and headless Chrome, the way `docs/make-theme-preview.sh` takes
  `docs/themes.png`. Both take `--version v1.6.0` for the header, and give the same pictures again when nothing on
  the pages changed.
- **Added** `bin/release.sh` takes all six pictures again after the tests pass, and puts the ones that changed into
  the "Release vX.Y.Z" commit: the five with the header every time, since it shows the new version. Without Chrome
  it says so and releases with the pictures as they are; a picture script that fails stops the release, with the
  path of its log and `--no-pictures` as the way out. `--dry-run` takes them into a temp folder and lists the ones
  that would change; `--no-pictures` skips them.

### Settings: Save only after a change, and errors you cannot miss

- **Changed** ⚙ Settings shows **Save** only once something differs from what it opened with, and hides it again
  when you undo the change. A field emptied back to its default is no change. **Close** is always there, and asks
  first only after a change. **Enter** in a one-line field saves while **Save** shows.
- **Added** A value out of range turns its field red as you type, with its rule right under it, e.g. **0 (off) or
  at least 300 seconds** under **Update check every**. A value already wrong in config.json is red as soon as
  Settings opens. These are the same rules Save checks. Before, you saw the rule only after Save, in small red text
  far down the sheet.
- **Changed** A Save with a problem saves nothing. It puts the cursor in the first field to fix, and a line at the
  top says **Not saved: 2 fields need fixing: Auto review to, Update check every**. The line stays in view while you
  scroll, and goes away once the fields are fixed. Something GitHub refuses, like a wrong login, shows the same way
  on its field.
- **Fixed** A field with a problem now has a red border, with a red ring while you type in it. Before, only the
  text under it was red.

## v1.5.1 · 2026-09-28

### The review status on the PR shows your time too

- **Changed** The lock on the PR ends with **Updated 08:57 UTC (11:57 GMT+3)**, and the finished table with
  **Finished 08:44 UTC (11:44 GMT+3)**: UTC for everyone who reads the PR, then your Mac's time and its offset. On
  a Mac set to UTC it stays **08:57 UTC**.

### Automatic updates no longer wait for a review that is not running

- **Fixed** With background reviews on, an automatic update could wait all day: its "is a review running?" check
  also counted the tmux server and the review's Claude session, whose command lines name the review's status
  script, and tmux stays up for its timer. It now waits only while a review's status loop really runs. Until you
  have this version, press **Update**.

## v1.5.0 · 2026-09-28

### The chip tells the real time in Manual and paused

- **Fixed** In Manual the chip says **manual · last check Sat 14:41**, and paused **Paused since Sat 03:11**, also
  when the page's data is old. Before, an old page replaced them with **data from 09:53**, so a check two days old
  looked like one from this morning. Now an old page adds **data from 09:53** next to the state, and a page whose
  dashboard server stopped adds **page not updated since 09:53**.
- **Changed** Every time on the dashboard and the setup page reads the same way, 24 h: **14:41** today, **yesterday
  14:41**, **Sat 14:41** within a week, then **26 Sept 14:41**; also the Errors and Health lines and the **Still
  failing since** notifications. The working hours say **paused until tomorrow 08:00**. **Recent** rows show the
  time next to the age (**14:41 · 5 min ago**); **What's new** shows a release's day without a made-up time.
- **Changed** In Manual the **Buy me a coffee** button shows its cup alone (its name stays in the tooltip), so the
  header keeps to one line next to the longer chip.

### Cosmic: a milder night sky, and a name without a colour

- **Changed** Cosmic Purple is now **Cosmic**: a calm night blue with a hint of violet, fainter glows and the same
  stars, instead of the saturated violet and magenta. Your saved choice keeps working; the README picture shows it.

### The setup: skills with automatic review, rules with a button
- **Changed** In the setup's **Extras** step, **Install the review skills** is now on whenever **Automatic review** is on, with a line under it that says it is on because automatic review reviews with these. Turn automatic review off and it goes off too (unless the skills are linked already), until you switch them yourself. Before, a first setup could turn on automatic review without the skill it reviews with.
- **Added** Automatic review on but the review skills off: the Extras step says in red that it cannot review a PR without them, and the **Install** step warns, with an **Install them too** button. It does not block: Install goes on as you answered.
- **Added** **Add them for me** next to **Copy rules** under **Permission rules**: it puts the rules into `permissions.allow` in `~/.claude/settings.json` for you. It adds each rule once, keeps the rest of the file as it was, and keeps the old file as `settings.json.bak-pr-watch-<time>`. The page then says what it added, or "Already there". A file that is not valid JSON is left alone; the page and **Errors** say why. The Edit rules, here and in `./install.sh --rules`, now read `~/...` under your home folder and `//...` for another folder, as Claude Code matches them; before, they started with a single `/` and never matched.
- **Added** In the desktop app, quitting (⌘Q, the menu-bar menu, a logout), **Settings…** (in both menus) and the menu-bar menu's **Update to …** now ask **Discard your changes?** first during a setup run again with a change, as closing the window does. **Keep editing** keeps the app and the page as they were.

## v1.4.0 · 2026-09-28

### Cancel a setup run again
- **Added** A setup run again (⚙ Settings → **Re-run setup**) has **✕ Cancel** at the top, in place of the old "Back to the dashboard" link. It goes back to the dashboard and saves nothing: `config.json` stays as it was and the watcher is not reloaded. With nothing changed it goes straight back; after a change it asks **Discard your changes? Nothing is saved.** (**Keep editing** / **Discard**). Escape asks the same. While an install or an uninstall runs, Cancel waits for it (greyed out).
- **Added** Closing the desktop app's window during a setup run again asks the same question; **Discard** closes it and the next open shows the dashboard. In a browser, closing the tab after a change asks first too. A first setup has no Cancel, and its window closes as before.

### The setup says why
- **Changed** The setup's **Extras** step now says, first and in plain words, what each option gives and when you need it; the paths and files it touches come after, smaller. **Install the review skills**: what Claude follows to review a PR the pr-watch way (lock the PR, comment, approve), needed for automatic reviews and whenever you ask Claude to review a PR. **Local folder of each repo**: where the repo is on your Mac; background reviews run there, without one in a copy pr-watch keeps. **Permission rules**: only for Claude in auto mode installing pr-watch or changing its switches for you. **Jira**: lets Claude read the ticket behind a PR.
- **Changed** The box under each folder now has its words next to it: "Also tell Claude sessions you open here which PRs wait for you". Only useful if you start Claude yourself in that repo; background reviews do not need it. It also says that with automatic review on but no background reviews, such a session reviews new PRs by itself. The Claude Code part comes first, Jira and the permission rules after it; on a phone the folder field takes the whole width.
- **Changed** **Automatic review** in the Options step says what it needs: Claude Code and tmux (step 1) and the review skills (Extras). The Check step says what each optional line adds ("skill jira-ticket not linked (Claude reads the ticket behind a PR)", the Jira token, Docker) and "readable only by you" instead of "mode 600". The Install summary says "review skills", "local folder of N repos" and "PR list for Claude sessions in N repos".
- **Changed** ⚙ Settings says a repo's **Local folder** in the same words as the setup, "Auto review = Claude reviews its PRs by itself", and **Review in the background** names the review skills next to tmux and Claude Code.

### The controls row on one line
- **Changed** **Events log**, **Actions log** and **Check for updates** moved from the controls row to the tabs row, before **Activity** and **Errors**. The controls row now stays on one line from 1000 px wide: the Automatic review hours no longer push those links onto a second line with a big gap. With more repo tabs than leave them room, the five links move together to a line of their own, at its right end.
- **Changed** With a daily limit, today's count ("3 / 5 today") now sits under the **Automatic review** switch's name, so it keeps the row on one line too, also every evening ("paused until 08:00 tomorrow").
- **Changed** On a window narrower than 1100 px, a "paused until" state next to the hours takes two short lines ("paused until", "08:00 tomorrow"), so the controls row stays on one line there too, also while paused (**Resume**).

## v1.3.0 · 2026-09-26

### Error notifications, health check, Activity
- **Added** An error or critical error is now also a macOS notification: the first time, **Still failing since 14:02** every 30 minutes while it goes on (until you acknowledge it), and once it has worked again for 10 minutes (**web watch works again**), so an error that comes and goes stays one notification (and, once acknowledged, stays acknowledged). Set the 30 in ⚙ Settings → **Still failing after (min)** (`errors.still_failing_minutes`; 0: no reminder). A critical error notifies also with the **Notifications** switch off; **Pause** stops them all. Errors with one cause at once (`gh` logged out fails every repo) are one notification, and the watcher and the dashboard never send the same one twice. With the dashboard open, the same words show as a toast.
- **Added** **Health**, on top of the Errors panel: one green, amber or red line each for the watcher (its last finished check, or one running now), each repo's last good check, the `gh` login on each host (amber **cannot reach github.com** while the network or a VPN is down), the state folder (also a full disk), `config.json` (one that does not parse says to fix it by hand or copy `config.json.bak` back) and the last look for updates, with the fix under a problem; **Check again** asks now. The dashboard runs it every 5 minutes: a watcher that is not loaded or stopped checking, `gh` logged out or as someone else and a `config.json` Settings would refuse land in **Errors** (critical ones as a notification); a state folder it cannot write to is a notification. `bin/prwatch.py health` prints it in a terminal.
- **Added** **Activity**, next to **Errors**: everything pr-watch did under your name, newest first, 20 a page, with a filter by kind and repo: holds and comments posted, holds released, PRs unblocked, review passes, updates installed and Settings changes with the keys they changed. Each row opens the hold or comment on GitHub, the PR, ⚙ Settings or What's new.
- **Changed** `actions.log` now ends a hold, comment or dismissal with its link on GitHub. Each change to `config.json` is one line in the new `settings.log` ("config changed: check_interval, repos.web.blocker"), not in `actions.log`: a Settings save wakes no review session.

### Updates keep running while paused or in Manual
- **Fixed** A paused watcher, or one in Manual, still looks for a new release every 6 h (`update_check_interval`; a failed look again after 30 min) and, with **Install updates automatically** on, installs it. Before, a pause stopped updates too, and a copy could stay many commits behind. The update reads no PR and posts nothing on GitHub, and the pause stays through it.
- **Changed** **Pause** keeps the watcher loaded; it still stops every PR check, hold and PR notification until **Resume**, also after a restart, and a check already running when you press it posts no more holds and starts no review. In Manual the watcher now starts every 5 min to look for updates only; PRs are still checked only on **Check now**.
- **Changed** The strip under the header says "updates still install" while paused (or "updates are still looked for" with auto-update off), and so does the chip's tooltip in Manual; with `update_check_interval` 0 nothing is said about updates.
- **Fixed** When **Update** on the dashboard is installing, the automatic update leaves it to that one: no second install, and no "Update available" notification. A watcher paused the old way is loaded again, still paused, by its next update, a new check interval or a Settings save; until then the chip and the setup say it is not loaded.

### Background review sessions
- **Added** With automatic review on, the watcher starts the review itself: one Claude Code session per PR that needs a pass, inside tmux (`pr-watch-web-77`), one at a time, smallest first, in the working hours, in the repo's local folder (new **Local folder** per repo in ⚙ Settings and the setup's Extras step; without one, in a clone pr-watch keeps in the state folder). Before each pass it fetches that folder (`git fetch origin`), so the review compares with today's main. A PR whose event came outside the working hours gets its pass when they start; a later event that only notifies (over the size, the daily limit) takes it out of the line. Without asking, a session may use only a fixed list: the pr-review skill, reading files, `gh`, `git`, pr-watch's own scripts, and writing in the tickets folder and its own folder; anything else is refused, so nothing waits for an answer while nobody watches.
- **Added** A pass still running after 30 min is stopped; after its pass a session stays open 30 min for your questions (`tmux attach -t pr-watch-web-77`), then closes (⚙ Settings: **Time limit per pass**, **Open for questions**), also in Manual and during a pause (a small time keeper, tmux session `pr-watch-timer`). The **Reviewing now** card says "running in background (tmux pr-watch-web-77)" with **Stop**: the pass ends, its claim is released and its reviewing lock comes off the PR (not the lock of a session that claimed the PR since). A finished session says "review done · open for questions until 15:40" with **Close**; a recheck you asked for in that window is ended the same way when it closes. A pass with no claim 3 min after its start says **May be waiting for your answer** (Claude Code asks whether you trust a new folder), with a notification. Recent shows each start, finish, stop and failure. `pr-watch-ctl.sh review-stop web 77` does the same as Stop, and `./uninstall.sh` stops them all. Turning **Automatic review** off lets a running pass finish; **Stop** ends it.
- **Added** Background reviews need tmux, Claude Code and the pr-review skill: tmux is in the setup's Check step with a **Fix** button (`brew install tmux`), the skill in its Extras step (**Install the review skills**); until they are there the header says **Background reviews need tmux** (or **the pr-review skill**) and links to the setup. The Check step also says whether Claude Code is logged in (`claude auth login`). A pass that cannot start (logged out, a fetch that fails) stays in line and is tried again at each check, and one notification says why; while Claude Code is logged out the header says **Background reviews not starting**. A repo whose folder or fetch fails holds back only its own PRs.
- **Changed** While reviews run in the background, a session you open no longer follows the events: the session hook tells it not to arm the monitor, and the header says **Reviews run in the background**. **Review in the background** off in ⚙ Settings, or tmux, Claude Code or the skill missing, keeps the old way.

### Team presets of your own
- **Added** ⚙ Settings → **Team presets…**, next to **Apply a team preset…**: your own team presets and the built-in ones in one list, the built-in ones tagged "built-in". **New preset** starts an empty one; **New from your config** fills it with the repos you watch and their switches, your automatic-review hours, check interval and Jira team. **Edit** changes one of yours (title, host, Jira team, hours, interval, and the repos with their switches and evidence), checked like Settings, each problem under its field. Each change is saved at once.
- **Added** A built-in preset never changes: **Duplicate** makes one of yours from it, **Delete** only hides it on this Mac, and **Restore built-ins** brings back every one you hid. **Delete** on one of yours deletes it. `presets/default-presets.json` is never written.
- **Added** Yours are kept in `<state_dir>/presets.json`, in the same format (each preset names its host; the evidence is optional): an update never touches it, and `./uninstall.sh` keeps it unless `--purge`. When a release brings a built-in preset with the title of one of yours, yours stays and you can still change it. The setup page's **Your team** step and **Apply a team preset…** list yours first, then the built-in ones you did not hide.
- **Added** When your file cannot be read, the built-in presets still show, **Team presets…** and **Errors** say what is wrong, and your next change keeps it as `presets.json.broken` and starts a new one. Changes from two tabs to different presets are both kept; saving a preset another tab changed or deleted since you opened it asks first: **Save mine over it** (or **Save as new**), or **Discard mine**.

## v1.2.0 · 2026-09-26

### Desktop app (DMG)
- **Added** **PR Watch**, a small Mac app, as a DMG on each release: drag it to Applications and open it. The first launch opens the setup, later ones the dashboard, in its own window. The menu bar shows how many PRs wait for your review pass, the dashboard's **Your turn** (not the ones being reviewed now, here or elsewhere), with **Open Dashboard**, **Check Now**, **Pause** / **Resume**, **Settings…** and **Open at Login** (on from the first launch). Notifications come in its name, and a click opens the PR; turned off for PR Watch in System Settings, nothing else sends them. Settings and state live in `~/Library/Application Support/PR Watch`; a dashboard that does not start shows its error, with **Open the Log**. A release that is not signed asks once: **Open Anyway** in System Settings → Privacy & Security.
- **Added** **Update** in the app downloads the release's DMG, checks its SHA-256, its signature and its version, swaps the app in Applications and restarts it in the background (the window comes back only if it was open); nothing changes when a check fails. A release is offered only once its DMG and `.sha256` are attached; an automatic update whose download or checks fail tries again 30 min later, with no notification. On an Enterprise host the update reads the releases with `gh`: without a login there it says so, with a link to the setup page, which has a **Log in** for that host. A git checkout still fast-forwards; both follow release tags.
- **Added** Next to a git checkout that runs, the app's first setup offers **Import its settings**: its repos, switches and state folder, so its review marks and logs go on; **Install** then moves the watcher to the app. A dashboard whose watcher runs another copy says so on top, with **Run it from here**; an update, an interval or a Settings save there leaves it where it is. The setup page also has a **Fix** for what a DMG cannot hold: `gh` (Homebrew, or its download page), Python 3 from Apple's Command Line Tools (the app offers to install them before anything else), and Claude Code (optional).
- **Changed** A git checkout's Desktop app is now the same native window and menu bar in place of the AppleScript app: `./install.sh` builds it, or the next update does; it runs the checkout's own files and config. `bin/release.sh` builds the DMG from the release commit and attaches it and its `.sha256` to the release, a draft until then (`--no-dmg` skips it); a GitHub Actions workflow builds it again on a macOS runner for each release tag, signed and notarized when the Developer ID secrets are set. `bin/build-app.sh` builds it by hand.

### Team presets
- **Added** Team presets: a team's repos with their switches (Stale-main guard, automatic review), and optionally the automatic-review hours and the check interval. The built-in ones are in `presets/default-presets.json`, one per team of the org, each repo with the evidence that it is the team's (CODEOWNERS, the Jira Team field of the tickets in its PRs). Applying one adds and switches, never removes: a repo you watch that it does not list stays, named "Not in this preset, kept". Its Jira team fills yours only when yours is empty.
- **Added** The setup page has a **Your team** step after **You & repos**: **Choose…** lists every change first (the repos it adds, each with its evidence; the switches it changes; the hours or interval), and **Apply** puts them in your answers. Nothing is saved until **Install**; **Next** skips it. Without a presets file the step is not there; with a wrong one, step 2 says what is wrong with it.
- **Added** ⚙ Settings → **Apply a team preset…** under Repos: the same list and changes, so it works after the setup too. **Apply** saves through the normal Save: checked with GitHub, and the Stale-main guard lists the PRs it would hold first. Other edits in Settings you have not saved yet are saved with it, and the changes say so.
- **Fixed** On the setup page a long owner/name in the chosen repos wraps instead of running off a phone screen, and a repo on another host than yours is checked on its own host and shows it ("acme/api · github.example.com").

## v1.1.0 · 2026-09-26

### Errors in one place
- **Added** **Errors**, at the end of the tabs row: every error pr-watch runs into, once each, newest first. Each row says how bad it is (Critical, Error, Warning, Info), where it came from, how often and when, what to do, and a link. A count shows while some are open, red when one is an error or critical. Filter by severity and source; **Copy details** puts the whole record on the clipboard; **Acknowledge** (one, all, or the ones a filter shows) takes it off the count.
- **Added** The errors are kept in `<state_dir>/errors.log`, one line per distinct error: the same error again only counts up and moves "last seen". Tokens and passwords are blanked out before anything is written; above 256 KB the oldest records move to `errors.log.1`. `bin/prwatch.py errors` lists them in a terminal.
- **Changed** A check that failed, GitHub down, `gh` logged in as someone else, a failed update check or automatic update, a reference repo that does not fetch, review threads that could not be read, a Settings save that broke and a watcher that would not load now all land there, with a fix hint. The chip, the banners and the actions log stay as they were. An acknowledged error comes back when it happens again after it stopped: a check step or a reference repo that worked in between, any other error after an hour without it.

### Automatic review keeps working hours
- **Added** Automatic review runs only in its working hours, 08:00 to 19:00 local time by default (`auto_review.hours` in `config.json`). Outside them each event says **review: notify only (outside 08:00–19:00)** in the notification, the events log and the card, and the list of PRs waiting that a session reads says it is for reference only. A window across midnight works (22:00 to 06:00); the same time twice means all day. The Stale-main guard does not look at the hours: it runs around the clock. After this update your install reviews only 08:00–19:00; to keep reviewing all day, set the same time twice (00:00 and 00:00).
- **Added** Two small fields next to the **Automatic review** switch set the hours (24 h, HH:MM; saved when you press Enter or leave the field), and next to them the page says **active now** or **paused until 08:00** (**tomorrow** when it is the next day). A wrong time such as 25:00 is refused with a message, nothing is written, and the field shows the hours in force again. ⚙ Settings (**Auto review from** / **to**), the setup page's Options step and `pr-watch-ctl.sh auto-review-hours 08:00 19:00` set them too.
- **Changed** The session hook and `pr-watch-ctl.sh status` say the hours: "Automatic review: on · 08:00–19:00 (active now)". The pr-review skill knows the new reason and the `hours` key.
- **Changed** In the controls row the Automatic review switch, its hours and today's count stay together, and Events log, Actions log and Check for updates stay at the right end, also when the row takes two lines.

## v1.0.0 · 2026-09-26

### The first release
- **Added** From now on pr-watch comes in releases: **Update** installs a release, and its notes are what the update shows. Everything from before is in the dated sections below.
- **Added** What came in the last two days: five themes and Auto, in two groups (Default: Auto, Light, Dark; Colour themes: Ocean Breeze, Cosmic Purple, Steampunk); a header that stays tidy; **Manual** checking; one plain comment instead of a hold on a PR your own change request blocks; a resolved comment of yours counts as a change; reviews read the reference repos at their latest main; Settings never blocks on a missing value; the checks an approval skips are a setting; the tests run in about 2 minutes.

### Releases: updates follow release tags
- **Changed** Updates come as releases, tags like `v1.2.0`. **Update** shows only for a release newer than yours and installs exactly that release, never newer commits on `main`; local changes or local commits still stop it, with the reason. Its dialog shows the notes of every release after yours (two releases behind: both). The notification says "Update available: v1.2.0", or "PR watch updated to v1.2.0: …".
- **Changed** The top bar shows the version you run, not a commit: `v1.2.0`, `v1.2.0+3` on a copy three commits past it, or the short commit before the first release. The Update button says **Update**; its tooltip names the release.
- **Changed** The dashboard looks for a new release when it starts, and the watcher every 6 hours instead of every 30 minutes; a look that failed (offline) is tried again after 30 minutes, and **What's new** says why it failed. A value saved in `config.json` stays, also the 1800 the setup page wrote: empty **Update check every** in ⚙ Settings to take the new default. **Check for updates** still looks at once.
- **Added** `bin/release.sh v1.2.0` cuts a release: it checks for a clean tree, a copy level with `main`, a new version, a `## Unreleased` section in this file and a `gh` login, and runs the tests. Then it turns that section into `## v1.2.0 · <date>`, tags it, pushes, and publishes the GitHub release with that section as its notes. If `main` moved during the tests, or the push fails, nothing is released and nothing is left to undo. `--dry-run` changes nothing.

## 2026-09-26 · Releases: updates follow release tags
- **Changed** Updates come as releases, tags like `v1.2.0`. **Update** shows only for a release newer than yours and installs exactly that release, never newer commits on `main`; local changes or local commits still stop it, with the reason. Its dialog shows the notes of every release after yours (two releases behind: both). The notification says "Update available: v1.2.0", or "PR watch updated to v1.2.0: …".
- **Changed** The top bar shows the version you run, not a commit: `v1.2.0`, `v1.2.0+3` on a copy three commits past it, or the short commit before the first release. The Update button says **Update**; its tooltip names the release.
- **Changed** The dashboard looks for a new release when it starts, and the watcher every 6 hours instead of every 30 minutes; a look that failed (offline) is tried again after 30 minutes, and **What's new** says why it failed. A value saved in `config.json` stays, also the 1800 the setup page wrote: empty **Update check every** in ⚙ Settings to take the new default. **Check for updates** still looks at once.
- **Added** `bin/release.sh v1.2.0` cuts a release: it checks for a clean tree, a copy level with `main`, a new version, a `## Unreleased` section in this file and a `gh` login, and runs the tests. Then it turns that section into `## v1.2.0 · <date>`, tags it, pushes, and publishes the GitHub release with that section as its notes. If `main` moved during the tests, or the push fails, nothing is released and nothing is left to undo. `--dry-run` changes nothing.

## 2026-09-26 · Manual checking
- **Added** **Manual** in the header: a small hand, the first button before 1m 5m 15m 30m 1h, lit when on. The watcher then never checks by itself, not at login, at install or on Resume: only **Check now** starts a check, and the Stale-main guard and the update check run in it. The chip shows a still hand and "manual · last check 12 min ago" instead of the countdown. 1m to 1h bring the schedule back. ⚙ Settings and the setup page take `0` in "Check every (s)" for the same.
- **Changed** Where the Stale-main guard holds PRs, going Manual says so first (the hand, a ⚙ Settings save to `0`, the setup page): "2 PRs stay blocked by you until you press Check now". Its lists of what it will block say "at your next Check now" (on the setup page, "at your first Check now"). An install in Manual ends with **Installed** and a test notification, with no first check to wait for.
- **Changed** Pause in Manual says that Check now stays off while paused, and `pr-watch-ctl.sh status` says "on, manual".
- **Changed** ⚙ Settings shows only its gear (the name is in its tooltip), so the header keeps to one line with the new button, also on a wide window with the longest chip and a session watching.

## 2026-09-26 · Reference repos at their latest main
- **Fixed** A review no longer reads the reference repos (an architecture repo, a shared library) from whatever the local folder holds: one was 3 days behind GitHub. At the start of a pass it fetches each one, then reads only its `origin/<default branch>` at the commit fetched, through the new `bin/refs.py` (`sync`, `status`, `ls`, `show`, `grep`, `permalink`). Links in comments point at that commit.
- **Changed** Your own work in those folders is never touched: no pull, checkout or reset, and a fetch moves only origin's default branch (`origin/main`), never your branches, other branches, tags or `FETCH_HEAD`. Each fetch also asks origin for its default branch, so a repo that moved from `master` to `main` is read at `main`. When a fetch fails, the review record says so, and every finding that rests on that repo says "as of" its last good fetch.
- **Added** ⚙ Settings → **Reference repos** shows one line per repo, "fetched 5 min ago · main at abc1234" (or why the last fetch failed, in red), and a **Fetch now** button. A folder listed twice is refused; two folders with the same name show as `team1/platform` and `team2/platform`.
- **Added** Skill `check-reference`: answers questions from the reference repos (decision records, service docs, event schemas, API contracts) at their latest main, with links at the commit read, from any session. `./install.sh --skills` links it like the others.

## 2026-09-26 · Company-neutral skills
- **Added** ⚙ Settings → **Approval does not wait for** (`approval_skip_checks` in `config.json`): the checks the review's approval does not wait for, one per line, such as a deploy job whose red run blocks the merge anyway. Empty, the default, means the approval waits for every check. If your reviews skipped a deploy job before, enter its name there after this update.
- **Added** A card whose only running check is one the approval does not wait for names it ("Deploy running") instead of "CI running"; its tooltip says the approval does not wait for it. A red check still shows as "CI red" while that one runs.
- **Changed** The pr-review skill reads that list instead of naming one team's CI job. Its examples and the simple-message skill's examples no longer use one company's service, class, commit or event names.
- **Changed** The check for personal and company strings in `tests/run.sh` knows nine more words.

## 2026-09-26 · Settings: empty fields take their default
- **Fixed** ⚙ Settings no longer blocks Save on a `config.json` from an older version. A key it lacks, such as "Update check every (s)", shows its default (1800) instead of an empty field you had to fill in first, and the first Save no longer asks "Reload the watcher?" when nothing changes.
- **Changed** A field you empty goes back to its default: the default shows in grey, and Save stores it. This covers Title, GitHub host, Check every, State folder, LaunchAgent name, Tickets folder and Update check every; the setup page's Name and Check every work the same. Only a wrong value (text in a number, out of range) or an empty login stops a save.
- **Fixed** A `null` written by hand in `config.json` counts as the default for the watcher too, so Save no longer ends in a Python error.

## 2026-09-26 · Fast tests
- **Changed** `tests/run.sh` runs the tests side by side: each test class in parts of a few tests, as many parts at once as the Mac has CPU cores minus one. The full run takes about 2 minutes instead of about 7; `TEST_JOBS=1 tests/run.sh` runs one part at a time. `tests/run.sh test_server` and `tests/run.sh test_server.Changes` still run one module or class.
- **Changed** Each part's output comes whole and in a fixed order; a failed part's output comes at the end, with the command to run just that part. The last line reads as before: `ALL CHECKS PASSED (Ran N tests in Xs OK )`, with N counted over all parts.
- **Fixed** A test that restarts the dashboard gets its port back even while other tests run, also another checkout's: each test sandbox has ports of its own, which no other one takes. A full run once failed in `test_port_and_token_are_reused` this way.
- **Fixed** Ctrl-C during `tests/run.sh` stops the dashboards and headless Chrome the running tests started, and leaves no temp folder behind. Before, a dashboard stayed up for 15 minutes.

## 2026-09-26 · A tidy header when an update is waiting
- **Fixed** With an update waiting, the dashboard header no longer breaks into a loose, staggered second line. From 1100 px up it stays on one line, as tall as without the update. On a narrower window the right-hand buttons move together to a second row of their own, lined up on the right, and the first row stays as it was. Ocean Breeze's blue band and Steampunk's trim follow a two-row header.
- **Changed** The right-hand buttons are shorter. **Update · 7** (the tooltip says "A new version is available: 7 changes"). The version shows only its commit, with a dot while auto-update is on; the date and "auto-update on" are in its tooltip. **Buy me a coffee** shows only its cup on a window under 1240 px and while the Update button shows; its name is in the tooltip. The theme button is round, as tall as the buttons next to it.

## 2026-09-26 · Resolved comments count as a change
- **Added** When someone else resolves one of your review comments, the PR needs your pass again: it moves to **Your turn** with "lena resolved your comment on src/app.py" (several: "lena resolved 3 of your comments"), with a notification and a line in Recent and the events log. With automatic review on, it starts a pass like a reply does, so the pass can drop that finding, check what is left and approve. More comments resolved by the same people only update the card's count: no new notification and no new pass, as with a second reply.
- **Changed** GitHub does not say when a comment was resolved, so marking a PR after a pass now also keeps which of your comments are resolved, and later checks compare with that. For PRs marked before this update, counting starts at the first check after it. When GitHub does not answer that question (it has its own rate limit), the other PRs and reasons still show and the pass is still marked.

## 2026-09-26 · Two header fixes
- **Fixed** "Watched by session …" no longer stays after that session ended. A session that was killed, or whose terminal was closed, left its event monitor running, and that monitor kept sending heartbeats. The monitor now stops by itself within a minute once its session is gone, and only then: it keeps going when Claude's own background service restarts for an update.
- **Changed** The header says **Watched by session 5e55a0b1** only while that session's heartbeat is at most 3 minutes old. Otherwise it says **Nobody is watching**, with "(last seen 14:02)" on the next line when a session watched before. Hover it for the session, the pid and the last heartbeat.
- **Changed** While a check runs, the chip says **checking now** and nothing else, no longer "OK · 2 min ago · checking…". The same happens when the countdown reaches zero. Between checks it says **OK · 15 s ago**, counted from the end of the last check, next to the countdown. A **Stopped** or **Slow** chip no longer says a check is running when none is.

## 2026-09-26 · Stale-main note on your own finding
- **Changed** When your own change request already blocks a PR whose checks ran on an old main (or that conflicts), the Stale-main guard leaves one plain comment with the words a hold would have, once per push, instead of doing nothing. Your finding is never lifted: no hold goes on top of it and none comes off from under it; the card says "stale main: noted in a comment".

## 2026-09-26 · Theme picker in two groups
- **Changed** The theme picker has two groups, as in Discord: **Default** (Auto, Light, Dark) and **Colour themes** (Ocean Breeze, Cosmic Purple, Steampunk). The theme button's menu has a heading over each group; ⚙ Settings → **Theme** has a labelled row for each. The arrow keys still move across all six. The menu stays open when you pick a theme, so you can try them one after another; Escape or a click outside closes it.

## 2026-09-26 · Steampunk theme
- **Added** Theme **Steampunk**: dark, in metals. A gunmetal page and cards, brass buttons and links, copper for "your turn", steel-grey secondary text, a faint brass and verdigris glow and a thin copper-and-brass trim under the header; verdigris green, brass amber and rust red for the states. No bright white anywhere, the setup page included. It passes the same contrast checks as the others. Order in the picker: Auto, Light, Dark, Ocean Breeze, Cosmic Purple, Steampunk.
- **Changed** The README's theme picture has a fifth slice, Steampunk: Light, Ocean Breeze, Steampunk, Dark, Cosmic Purple.
- **Fixed** Auto is now the only theme that turns dark when macOS is dark: no other theme can pick up Dark's colours by mistake.

## 2026-09-26 · Theme preview with every theme
- **Changed** The README's first picture shows every theme: Light, Ocean Breeze, Dark and Cosmic Purple. `docs/make-theme-preview.sh` takes them from one list, so a new theme is one more line.
- **Fixed** Changing the theme no longer moves the page: every theme leaves the same room around the header (Ocean Breeze paints its blue band into it).

## 2026-09-26 · Ocean Breeze theme
- **Added** Theme **Ocean Breeze**: light sea blue. A blue band runs across the top with white text on it (dashboard and setup page); white cards sit on a page that fades from sky blue to sea foam. It stays light when macOS is dark, and its colours pass the same contrast checks as the others, the band included. Order in the picker: Auto, Light, Dark, Ocean Breeze, Cosmic Purple.
- **Changed** ⚙ Settings → **Theme** shows three themes a row (two on a narrow window).

## 2026-09-25 · Themes
- **Added** Themes **Light**, **Dark** and **Cosmic Purple** (deep-space violet with a faint starfield), and **Auto**, the default, which follows macOS between Light and Dark. Pick one with the button next to ⚙ Settings or in ⚙ Settings → **Theme**; this browser keeps it, and the pages still work when browser storage is off. `&theme=cosmic` in the address shows one without keeping it.
- **Fixed** Every theme's colours are checked for contrast: text, pills, badges, dialogs and focus rings stay readable in each. Filled buttons in Dark now have dark text.
- **Added** The README opens with the dashboard in the three themes (`docs/themes.png`, rebuilt by `docs/make-theme-preview.sh`).

## 2026-09-25 · Buy me a coffee
- **Added** **Buy me a coffee** in the header, on the setup page's last step and in the README: the maintainer's details from `support.json`, with a Copy button for the phone number. Hidden when the file is missing or empty; nothing is sent anywhere.
- **Changed** "Watched by session" sits under the title, so the header keeps to one line.

## 2026-09-25 · Check presets
- **Added** **1m 5m 15m 30m 1h** next to the countdown, the current one lit. A click saves `check_interval` and reloads the watcher the way ⚙ Settings does ("checking every 5 min"); a watcher paused until you resume takes it on Resume.

## 2026-09-25 · Recent in pages
- **Changed** Recent shows 5 entries a page, newest first, with **Previous** / **Next** and page numbers. The page stays through the 10-second refresh; a repo tab filters the same list, from page 1.

## 2026-09-25 · One session per review pass
- **Fixed** Two sessions no longer review the same PR. A session claims the PR before it posts the reviewing lock (`bin/watch-prs.py claim`); a second session is refused, with the holder's name, and skips the event. A claim expires after 2 hours and is then taken over; only its holder can release it.
- **Changed** Only one session follows the events. The session hook tells a session to arm the monitor (`bin/watch-events.sh`) when nobody watches, and otherwise to wait in the background, silent. The owner's monitor sends a heartbeat every minute; 3 minutes after it stops (the session closed), a waiting session takes over; its monitor first prints the PRs waiting for a pass, so an event logged in between is not lost. A monitor that is re-armed by the same session resumes the logs where it stopped reading (`bin/follow.py` keeps the offsets per session), so nothing written while it was down is lost; the logs are no longer followed with `tail -n 0`, which missed a line written in the instant the monitor started. The monitor no longer wakes the session for blank lines. A session id with odd characters is made safe (`_`).
- **Fixed** The review skill releases its claim on every stop after it, not only at the end: a pass that finds the PR merged or already reviewed no longer blocks that head for 2 hours. A claim that fails for another reason than "held" says so instead of skipping quietly.
- **Added** The dashboard shows who claimed a running review on its card, and which session watches in the header.

## 2026-09-25 · 130081b · Your own finding stays, uninstall asks in a terminal
- **Fixed** Your own change request shows on its card also under a hold of the Stale-main guard. The guard never posts a hold on top of it, and Unblock, release and the automatic release never dismiss a hold that sits on it (that would lift your finding). A finding that only uses the word "reviewing" is no longer read as a review lock.
- **Fixed** `./uninstall.sh` lists the guard's holds and asks **Release them now?** in a terminal; `--release-holds` and `--keep-holds` answer without asking.
- **Fixed** A renamed or missing repo says **api: repo not found or no access**, not "GitHub down". A failure goes to the actions log once, then at most every 30 minutes while it goes on, and once when it works again. A card's age comes from a line after your last review pass.
- **Fixed** The tests leave no temp folders behind; `tests/run.sh` fails if they do.

## 2026-09-25 · 3fcd205 · Release asks everywhere, a hook typo stops early
- **Fixed** Turning the Stale-main guard off asks **Also release the PRs it blocked?** everywhere: the switch (also with the top switch off), ⚙ Settings, **Undo last save**, the setup page, and **Uninstall**. The list is read fresh from GitHub.
- **Fixed** A finding of yours that starts like a hold ("Checks ran against the old schema…") is a finding: no **Unblock**, never released, and the guard holds the PR by its own words.
- **Fixed** A wrong session-hook folder is shown in red as you type it, and the setup (or `./install.sh --claude-hook`) stops before it installs anything. A hook that fails later no longer skips the first check; the page says **Installed, one step failed**.
- **Fixed** A card's age is the time of what its sentence says (the reply, the hold, the change request, the red run, your last look), not of the newest log line.

## 2026-09-25 · dc1df63 · The guard asks first, an honest health chip
- **Fixed** The Stale-main guard lists the PRs it would hold before it holds any, however it is turned on: the switch, ⚙ Settings, Undo last save, the setup page, the first run in a terminal. Release dismisses only the PRs its dialog listed. Unblock and release refuse under another `gh` login.
- **Fixed** The first check after install reviews nothing by itself and uses up none of the daily limit ("notify only (first look)"). The setup page says **Installed and working** in a few short lines; the full output stays under "All output".
- **Fixed** The chip turns amber from the first failed check and never says OK while the banner shows an error. The last good cards survive a dashboard restart. Recent shows no raw `gh` text.
- **Fixed** Settings and dialogs keep the keyboard focus inside and give it back when they close. A refused automatic update is tried and notified once, not after every check. `pr-watch-ctl.sh` help names the Stale-main guard.

## 2026-09-25 · 38a09be · Setup page and automatic updates
- **Added** Double-click `Install PR Watch.command`: a setup page checks your Mac (with a Fix button), lists your repos to tick, sets the options, Jira and the coding-agent extras, installs, and ends with the first check and a test notification. In a terminal, `./install.sh` asks three questions on its first run.
- **Added** Install updates automatically (Settings, off by default): only when it is safe, once per new version, with one notification of what changed.
- **Changed** `install.sh` adds the coding-agent session hook itself (with a backup), `--rules` prints the permission rules with real paths, `--jira` saves your token (the Jira site now lives only in config.json).
- **Fixed** `--check` reports example values and skips repo checks when gh is not logged in; `--help` lists `--check`; no leftover temp file; `uninstall.sh --dry-run` no longer says it removed anything.

## 2026-09-25 · 38a09be · Your turn first
- **Changed** One list: Your turn (smallest first), Reviewing now, Author's turn, Quiet. One colour per card, one plain sentence with its age ("james replied · 48 min"), and every pill and Recent row opens its page on GitHub.
- **Added** A running review shows its step, a progress bar and what it waits for; a lock with no update for 10 minutes turns red.
- **Added** One health chip ("OK · 30 s ago", "GitHub down since 14:02", "Stopped"); a failing repo keeps its last cards, greyed. With terminal-notifier, a click on a notification opens the PR.
- **Changed** Check now says what it found. Pause for 1 hour or until you resume, and it survives a restart; an open page reconnects after sleep. Switches and links work from the keyboard; Settings asks before dropping edits.

## 2026-09-25 · 38a09be · Safer Stale-main guard
- **Fixed** Unblock dismisses only the guard's own hold, never your review findings or a running review's lock, and first lists what it will dismiss (Cancel focused).
- **Fixed** A wrong "Your login" is refused on Save ("gh is logged in as X, not Y"), and the watcher posts nothing while gh posts as someone else.
- **Changed** "Rebase blocker" is now the **Stale-main guard**: it holds a PR until its checks have run on the latest main. Turning it on lists the PRs it will hold now; turning it off offers to release them. The config key stays `blocker`.

## 2026-09-25 · 03765bb · Review status: no leaks, no overwrites
- **Fixed** The reviewing lock showed every workflow running in the session, so an unrelated build's steps appeared on other people's PRs. Only workflows attached to the review (`<status-file>.workflows`) are shown now.
- **Fixed** The status loop could write over the finished table after the verdict. It now stops by itself once its lock is dismissed.
- **Changed** pr-review: before claiming a PR, check for another session's live lock or a finished record (two sessions can wake on the same event).

## 2026-09-25 · 85582e0 · Review skill: the author can overrule a comment
- **Changed** pr-review: the review advises and never has the last word. Findings are COMMENT reviews and never block; only the stale-main guard and the short reviewing lock may block.
- **Changed** pr-review: every comment ends with "Wrong or disagree? Resolve this thread and the review won't hold the PR on it." A thread the author resolves is withdrawn: never reopened, never posted again, and it no longer holds the approval.
- **Changed** pr-review: a "done" reply is checked against the diff; a half-done fix keeps the thread open with only what is left.

## 2026-09-25 · 19e7ff8 · Review skill: references for every claim
- **Changed** pr-review: every claim links its source inside the sentence that makes it, pinned to a commit (code permalink, ticket AC, ADR, CI run, earlier thread, or the exact command and result). Unverified facts are labelled and asked, not stated.

## 2026-09-25 · eba7107 · Automatic review on, off, or limited
- **Added** An "Automatic review" switch in the dashboard, and one per repo. Off: new events only notify you, and a coding-agent session is never woken.
- **Added** Limits in Settings: review automatically only PRs up to a size, and only so many a day ("3 / 5 today" in the top bar).
- **Changed** Every event, notification and PR card says what happens next: "review: auto" or "notify only" with the reason.

## 2026-09-25 · eba7107 · Update from the dashboard
- **Added** The watcher looks for a new version every 30 minutes (`update_check_interval`, 0 turns it off) and notifies you once per new version.
- **Added** "Update available" in the dashboard: read what changed, then update in one click. Only a fast-forward is done; local changes or diverged commits are refused, with the reason.
- **Added** After an update the Desktop app, the watcher and the skill links are refreshed where needed, and the dashboard restarts on its own.
- **Added** This changelog. Click the version in the dashboard to see what's new.

## 2026-09-25 · 570de2d · Settings, dependency check and review skills
- **Added** Settings in the dashboard for every config key: checked before saving, saved safely, with undo.
- **Added** `install.sh --check`: every dependency with OK or MISSING and the command that fixes it.
- **Added** Review skills (pr-review, jira-ticket, simple-message) that read their values from `config.json`.
- **Changed** Each repo can have its own GitHub host and login.

## 2026-09-25 · 7ac6dfa · Watcher, rebase blocker, dashboard and installer
- **Added** A background watcher: new PRs, pushes and replies show up within a minute, with a macOS notification.
- **Added** Rebase blocker (now the Stale-main guard): asks for a rebase when a PR's checks ran on an older main, and lifts the request once they run on the latest.
- **Added** Dashboard: a card per PR, a tab per repo, a countdown to the next check, and Unblock.
- **Added** `install.sh` and `uninstall.sh` for any macOS user.
