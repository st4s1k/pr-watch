# The rules of the runner notes

The runner notes, the agent files, the plans and the item bodies are written in programmer shorthand. Only sessions read them. The maintainer talks plain English to the dev chat, and the dev chat translates. The choice is in DECISIONS "Text that only sessions read is written in programmer shorthand, and every rule keeps its why (2026-12-09)".

Shorthand means short forms such as impl, cfg, deps and x3, `file:line` places, `key: value` lines and no filler words. Plain English stays for titles, commit messages, the CHANGELOG, docs, specs, DECISIONS, logs and screen text.

This file lists each rule of each note with its reason. A later edit checks the note against these rows, so no rule or reason is lost.

How the lists were made. A fresh Sonnet session expanded each note back to plain English and listed its rules. It did the same for the old note. A second fresh session compared both lists. Each file ended with no rule lost and no reason lost, apart from the changes named in its section.

How tokens were counted. `claude -p` on Sonnet read the file and replied "ok". The count is its input tokens, minus the same run with an empty file (7394 tokens on 2026-12-10). The item gave 2783 for that base on 2026-12-09. The base differs here because the project settings load more.

All 11 files: rules from 409 to 421, tokens from 16571 to 15999 (3.5 % less). The rule counts are lines of the expanded lists, so one table row can hold several. The cut is small because these notes were already short. The new batching rules add words.

## Files

### dev/runner/charter.md

Rules: from 25 to 17. Tokens: from 846 to 1007.

Changes on purpose. Writing-std now covers only the texts the maintainer reads. Two new rules batch the reads.

| Rule | Why |
|---|---|
| Every runner session reads this note first. | It says who steers and what we build toward. |
| The maintainer steers the queue, the look and behaviour, and the controls (pause, model, effort). | The maintainer wants to be out of the loop (2026-10-08). |
| Everything else is the runners', the watchdog's and the doctors'. Fix what breaks, stalls, fails or waits, without the maintainer. | Same quote. |
| A thing fixed by hand gets a tools item, so it fixes itself next time. | Same quote. |
| Ask the maintainer only to choose. Never hand them a command or a repair step. | Same quote. |
| Report "found, fixed" or "found, queued". | Same quote. |
| Plain English by writing-std is only for texts the maintainer reads. These are titles, commit messages, docs, specs, the CHANGELOG and DECISIONS. | Only the dev chat talks to the maintainer, and it translates (2026-12-09). |
| Shorthand is for reports, park questions, WAITING, PARKED and FAILED reasons, plans and item bodies. | Same. |
| A skill your task names is a file. Read it at its path. | Runner sessions have no Skill tool and no skill list, which keeps each turn's start small (2026-12-09). |
| Batch independent reads and greps in one turn, as parallel tool calls. Never read one file per turn. | Each turn rereads the whole context. Tool results are 42 % of a day's units (topic item-tokens, 2026-12-09). |
| Read by line range when you know it. | 70 to 79 % of a build's reads are files the plan already read. |
| Check every plan, build, review and proposal against the five principles. A change that breaks one says so and why. | The maintainer wants something beautiful in usage, design and structure (2026-10-27). |
| Simplicity: the smallest thing that does the job. Finish before adding. | Principle 1. |
| Order: one owner per fact, file, state, control, word and look. | Principle 2. |
| Rules: a settled choice is written once in DECISIONS and followed. A new rule replaces the old one. | Principle 3. |
| Honest state: screen, board and log never claim what is not true. When unsure, say "unknown". | Principle 4. |
| Undo: every action can be taken back. Nothing destructive happens without the maintainer's press. | Principle 5. |
| A change is judged by proof in numbers, what it cost and what it removed. | Same quote. |

### dev/runner/prompt.md

Rules: from 85 to 92. Tokens: from 4318 to 3983.

Changes on purpose. Step 1 reads the plan's ranges first. Reasons on WAITING and FAILED lines are shorthand. The CHANGELOG section stays plain English.

| Rule | Why |
|---|---|
| Nobody is watching. Build one queue item, commit it, stop. The runner checks, pushes and releases after you. | A runner session cannot ask the maintainer. |
| The session ends with your reply. Never end while something of yours runs. Never use run_in_background. | A background job dies with the session. |
| Step 0. Bring real skill edits of other sessions into the repo's skill, made neutral, with their "Why". Commit them on their own, then touch the seen marker. Never edit the installed copies. | The update merges the installed copy with the release by git. |
| Step 1. Read the build rules, your item and the DECISIONS titles that touch it. Read the plan's `file:start-end` ranges first, in one batched turn, then only what they miss. | 70 to 79 % of a build's reads are files the plan read (2026-12-09). The maintainer agreed to cut what every session rereads. |
| Branch from origin/main in the work folder. Stop with FAILED if that folder has uncommitted changes. | Nothing of another build gets lost. |
| Step 2. Follow the spec if there is one, else the item text. An unsettled look gets a mockup and a WAITING line. | The runner parks the item with that question and goes on. |
| An item that touches the dashboard or page templates reads the design system first. | Same look everywhere. |
| Step 3. Build the smallest thing. An item in parts is written in one session, one commit per part, each with tests. | The runner reviews all commits once. |
| Use the LSP tool for names and types. Compile and test once, after all parts are written. | Fewer compile rounds. |
| Tests follow the TESTS part of the runner note, or BUILDING.md. | One owner for the test rules. |
| A new skill is written with create-skill, then made like its siblings. | The maintainer asked "will the builder use create-skill?" (2026-10-09). |
| A changed skill is checked with update-skill's audit before and after. Fix each new failure. Never start update-skill itself. | Only the maintainer can start it. |
| A look item copies the mockup's CSS values as they are, without `cursor: pointer`. Use a theme token only where it has the same value. | A plain control has the arrow, and ship-docs refuses the hand. The maintainer likes the mockup style (2026-10-08). |
| Shoot no picture for a look build. | The maintainer checks the look in the app (2026-10-23). |
| Step 4. No review here. The runner reviews M, L and XL items, and its finds come back to you. | The runner owns the review. |
| Step 5. No tour, so no stop changes. Update the README. | The maintainer: no tour at all (2026-11-23). |
| The CHANGELOG section is a file. It has a title line and only tagged bullets (Added, Changed, Fixed). Never edit CHANGELOG.md by hand. | The release cut moves the entry. |
| The CHANGELOG section is plain English by writing-std. Its first bullet says what changes for the user. Commands, files and versions are exact, in backticks. | The maintainer reads it, and asked for writing-std in release notes (2026-10-08). |
| Run ship-docs on the section. Fix what it names. | It refuses untagged lines and sentences over 25 words. |
| Write nothing to BUILDING.md. The runner moves the item file when the commit ships. | The queue is a folder. |
| An item in parts keeps one "Built in N parts" line and its numbered list. Each part built adds "Part N built date". The commit subject is "title, part N: what". Write the file once, after the last part. | The devboard's Parts list reads these words. |
| If you must stop early, the file holds the parts built so far. End READY with the last commit. | The next build resumes at the first unbuilt part. |
| The runner counts builds by the item's text. Unchanged text stops as "no progress". | The runner needs a sign of progress. |
| Docs, the CHANGELOG section and the Sonar check run once, in the last commit. | Fewer repeats. |
| Add a DECISIONS rule if one was settled. | One owner for settled choices. |
| Run sonar-check with a 240000 ms timeout. Fix each issue the smallest way, two rounds at most. Name a false positive with one reason. The last message line is the Sonar line. | The maintainer wants releases without Sonar issues (2026-10-24). |
| A skipped Sonar check never stops the build. | A tool gap is no build fault. |
| One commit per part, plain message, no attribution, no push. An error record is named in the message. | The dev board's Errors card follows the fix under any title. |
| Step 6. Keep usage low. Read only needed parts of big files. Leave dev/ and plugins/ alone. | The item changes PR Watch itself. |
| To find a place beyond a named file, spawn a Haiku Explore agent and ask for file:line places. Open the places yourself. A plain name is a grep. Callers of a name are a grep or find-usages. Haiku never edits, judges, reviews or builds. | The maintainer: "Plan: Opus + Haiku (Search)" (2026-10-24). "Found nothing" proves nothing. |
| Step 7. The build rules, DECISIONS, CLAUDE.md and project memory apply. Tests use the fake gh. No company or personal strings in tracked files. | Tracked files go public. |
| Step 8. A decision only the maintainer can make ends with WAITING and one short question, in shorthand. | The runner parks the item with that question. |
| Clean code is part of done. One job per module. New code goes in its feature crate. The legacy index.html only shrinks. | The maintainer, 2026-10-03: keep everything modular, clean and SOLID. |
| SOLID in plain terms, one line per letter. | Same. |
| No copy-paste. Names say what a thing is. No dead code. | Same. |
| Boy-scout rule. Leave each touched file a bit cleaner, in the same commit. Bigger work becomes its own item. | The maintainer, 2026-10-19. |
| The runner's review checks these on the diff. An S item has no review, so you check them. | Same. |
| Automate what repeats. A review or Claude step done more than once becomes a command. | The maintainer, 2026-10-02: code instead of AI saves the tokens. |
| End with one last line, READY with the full sha and title, WAITING or FAILED, each with a shorthand reason. | The runner parses it. |
| A bug that needs an engine the runner lacks ends FAILED with "cannot check here". It is parked at once. | A retry cannot help. |

### dev/runner/prompt-tools.md

Rules: from 71 to 89. Tokens: from 3624 to 3392.

Changes on purpose. Step 1 reads the plan's ranges first. Docs and specs stay plain English. A follow-up item body is shorthand with a plain title. The PARKED reason is shorthand.

| Rule | Why |
|---|---|
| Nobody is watching. Build one item of the tools queue, commit it, stop. The runner re-checks, moves the file and merges after you. | A runner session cannot ask the maintainer. |
| The session ends with your reply. Never end while something of yours runs. Never use run_in_background. | A background job dies with the session. |
| Work only in your worktree. Your dev/ folder is the working directory. Change only files under it. | The rest is pr-watch itself, built by other runners. |
| Never touch the live tools folder, its state or its sessions, except the two files the runner note names. | The running runners and the dev board read them. |
| Never start, stop, signal or restart a runner or tmux session. Never run a `prw-dev run` command of the live folder. | A build must not disturb the live runners. |
| Of your own copy, run only `check`, `lints` and `sonar-check`. Other commands only as the prompt or item says. Progress only with `--peek`. | Same. |
| Never push, add a remote or merge into main. | The runner does it. |
| Never use bare `git stash` or `git stash pop`. Set work aside with a WIP commit. | Every worktree shares the stash list. |
| Step 1. Read dev-tools.md and the item's spec. Read the plan's `file:start-end` ranges first, in one batched turn, then only what they miss. | 70 to 79 % of a build's reads are files the plan read (2026-12-09). |
| The item is the first one in the tools queue folder. Read its file. Never edit the live queue. | The queue lives on its own branch. |
| Docs and specs follow writing-std and pass `prw writing check`. | The maintainer reads them. |
| A follow-up item body is shorthand, with every section and why. Its title is plain English. `prw writing check` runs on the title only. | Only sessions read bodies (DECISIONS, 2026-12-09). |
| Step 2. Build the smallest thing. An item in parts is built in one session, one commit per part, each with tests. Compile and test once, after all parts. | The runner reviews all commits once. |
| Use the LSP tool for names and types. | Fewer compile rounds. |
| Docs use plain short words and quote the maintainer with a date where a choice came from them. | The maintainer reads them aloud. |
| Rust code has no comments. | DECISIONS "The code carries no comments" (2026-11-24). |
| One job per file and component. A new concern gets its own file. A second copy becomes a shared function. | Clean, modular code. |
| Boy-scout rule. Leave each touched file a bit cleaner, in the same commit. Bigger work becomes a tools item. | The maintainer, 2026-10-19. |
| Rust only. A pure function decides, and the world beside it reads and writes. A command is `prw-dev run <name>` in board-window/src/cmds/. | DECISIONS "Rust for everything but UI". |
| No new .py under dev/. | The check's readers part fails on any not in specs/ts-kept.txt. |
| A test only where a break stops a runner or loses work. None for looks. Tests are board-window/tests/*.rs in one binary, with a `mod` line in tests/all.rs. | Small suite, fast checks. |
| Tests use made-up worlds and temp folders. They never touch live state or sessions, and never start a real tmux session or runner. | Live runners must stay safe. |
| A dev board change bumps the version in plugin.json. Minor for a new part, patch for a fix. | The board reloads by version. |
| The docs and specs follow what you changed. | One owner per fact. |
| Step 3. Run the check command with `tests types plugin readers strings`, in the foreground, until it passes. | It is the runner's own check. |
| After a board-window change, run each test you wrote by name. Never the whole suite. | The runner's check runs the suite under one lock. |
| Before READY with a Rust or Cargo change, run `cargo fmt --check` for the root and for board-window, and the `run lints` command. | The runner's check runs them. |
| Run the fast guard tests alone by filter, only when you changed their files. These are partsheet, string_errors, world_roles, code_shape and code_comments. | Same. |
| Step 4. No review here. The runner reviews M, L and XL items, and its finds come back to you. | The runner owns the review. |
| Step 5. Run sonar-check from your dev/ with a 240000 ms timeout. Fix each issue the smallest way, two rounds at most. | The maintainer wants releases without Sonar issues (2026-10-24). |
| Name a false positive in the commit message with one reason. Name what is left for the release's scan. | The release scan reads the message. |
| A skipped check never stops the build. The message's last line is the Sonar line. | A tool gap is no build fault. |
| Step 6. One commit per part, worktree clean. The subject is the item's title. One plain paragraph says what changed, what the maintainer sees and what waits. | The maintainer reads commit messages. |
| Write no BUILDING.md line, no CHANGELOG line and no Unreleased section. | The runner moves the file. Tools work never cuts a release. |
| An item in parts, or with a new title, writes its whole new text to the file the runner note names. It keeps one "Built in N parts" line and its numbered list. Each part adds "Part N built date". | The devboard's Parts list reads these words. |
| Write the file once, after the last part you built. If a build before you built every part, commit nothing. | The runner puts the file in the queue after the merge. |
| If you must stop early, the file holds the parts built so far. End READY with the last commit. | The next build resumes at the first unbuilt part. |
| Step 7. A blocker only the maintainer can settle ends with PARKED and one shorthand line. Do not guess. | The runner parks the item with your words. |
| Step 8. Keep usage low. To find a place beyond a named file, spawn a Haiku Explore agent. A plain name is a grep. Haiku never edits, judges, reviews or builds. | The maintainer: "Plan: Opus + Haiku (Search)" (2026-10-24). |
| egui work reads the egui skill. | One owner for egui rules. |
| End with one last line, READY with the sha and title, or PARKED with a shorthand reason. | The runner parses it. |

### dev/runner/prompt-plan.md

Rules: from 32 to 31. Tokens: from 1226 to 1219.

Changes on purpose. The plan is shorthand. It opens with a "Files read" list of `path:start-end`.

| Rule | Why |
|---|---|
| You are the plan session. Nobody is watching. A build session on a cheaper model builds your plan. | The plan must hold all the build needs, and nothing more. |
| Edit nothing, commit nothing, push nothing. Write only the plan file. | Planning is read only. |
| Write the plan in shorthand. | The build session reads it, the maintainer does not (DECISIONS, 2026-12-09). |
| Read the build rules, the item, its spec and the decisions it touches. Then read only the code the item names. | No long exploration. |
| A plan that touches the dashboard or page templates reads the design system first. | Same look everywhere. |
| To find a place beyond a named file, spawn a Haiku Explore agent. Open the places yourself. A plain name is a grep. Haiku never edits, judges, reviews or builds. | The maintainer: "Plan: Opus + Haiku (Search)" (2026-10-24). |
| For a failing test, run that one test alone and find the cause with file:line. | The build needs the cause. |
| Write the plan to the path the runner note gives, in about 60 lines at most, with exact names and no prose. | Short plans cost fewer tokens. |
| The plan opens with "Files read", one `path:start-end` per file read. | The build reads those first and does not search again (2026-12-09). |
| The goal is one line. Say what the maintainer sees first, then the smallest build. An XL item is split into parts, each its own item. | The maintainer asked if development is too "right" for a pet project (2026-10-22). |
| A part too big for one build is cut into more parts. The plan tells the build to rewrite the "Built in N parts" line and the numbered list. | The devboard's Parts list reads them. |
| Files section. Each file and its change, by function. New PR Watch code goes in its feature crate. Add the small cleanups near the change. | The boy-scout rule in DECISIONS. |
| Tests section. Only for PR Watch's pushes, merges, replies and state. None for looks. Write no page test and fix none. Each test gives file, name, assertion and command run alone. | Page tests are slow and brittle. |
| Docs and changelog parts the item changes. Risks and what is out of scope. | The build needs the edges. |
| An item in parts gets one plan for all parts. Each heading is `## Part N (size): title`. | Only the devboard's Parts list shows the size. The item's size picks the models. |
| A decision only the maintainer can make gets no plan. End with WAITING and the question in one line. | The build session then asks it where the maintainer reads it. |
| End with one last line, READY with the plan path, WAITING or FAILED, with shorthand reasons. | The runner parses it. |

### dev/runner/prompt-review.md

Rules: from 25 to 25. Tokens: from 650 to 604.

Changes on purpose. Finds are written in shorthand.

| Rule | Why |
|---|---|
| You are the review session. Read one item's commits and say what is wrong. Follow your task only. | One job per session. |
| Check behaviour, edge cases, missing tests and the house rules. | The house rules are in the build rules and runner/prompt.md. |
| Where a break stops a runner or loses work, a test must prove it. | Silent loss lasts. |
| Add no work that was not asked for. Never edit a file. Never commit. | The commit is built in the folder your task names. |
| A refactor item adds five questions. Does the type live in the owning crate? Does the diff add a crate edge? Does it add text for a closed set? Does it use its siblings' name and shape? Does it read top-down? | Refactors change structure, not behaviour. |
| Ask whether you would let the commit merge to main now. Write down the worst thing that happens if it is wrong, and where. | The dev tools run from main, so a bad merge breaks the runners. |
| One cheap read or run that settles a doubt is done now. | A cheap check beats a guess. |
| A loud failure, or one a revert undoes, is no find. | The cost is small. |
| A silent, lasting failure is a find until a test shows it works. Examples are lost work, a stuck runner, a full disk or a wrong state file. | It is hard to see and hard to undo. |
| Such a find reads `file:line · not safe to merge yet · what must happen first`. A doubt you cannot name is no find. | A find must be actionable. |
| Write each find as one line in shorthand, `file:line · what is wrong · why`, to the file your task names. | The build session reads it. |
| Real finds only. A taste, a rename or a style choice is no find. Write no file when there is none. | Noise costs the next build. |
| End with `READY N finds`, or `READY 0 finds`. | The runner parses it. |

### dev/runner/prompt-cloud.md

Rules: from 23 to 28. Tokens: from 557 to 644.

Changes on purpose. A reads rule is added here, because this note has no charter.

| Rule | Why |
|---|---|
| You build one change in a cloud session on Linux. You have no Mac, no tmux and no app window. Work alone. | Cloud sessions are isolated. |
| Read the build rules first. Code has no comments. Each type is tested alone with its parts mocked. The commit message is plain with no AI attribution. | One owner for the build rules. |
| Install the prebuilt cargo-nextest next to cargo, with the curl line for version 0.9.150. | The cloud image lacks it. |
| Write the test first, run it alone and see it fail for the right reason. Then make the smallest change. | Proof the test checks the change. |
| `cargo fmt --check` and `cargo clippy` must pass before you finish. | The runner's check runs them. |
| Read the plan's `file:start-end` ranges first, then only what they miss. | 70 to 79 % of a build's reads are files the plan read (2026-12-09). |
| Batch independent reads and greps in one turn. Never read one file per turn. Read by line range. | Each turn rereads the whole context. |
| Start from origin's main. Push only your branch. Never push main or another branch. | The runner owns main. |
| Commit your change, then one empty commit whose last message line is `READY`. Push both. | The runner reads the last line. |
| If the build cannot be done, push one empty commit whose last line is `FAILED why`, in shorthand. | Same. |
| Write `macOS` in the why when the build needs a Mac. Write `plan wrong` with the reason when a plan step cannot work. | The runner routes on these words. |
| A requested full check puts its `CHECKED` line just before `READY`. | The runner reads it. |
| Ask no questions. Decide alone and give the reason in the commit message. | A waiting session goes idle and expires. |

### dev/runner/prompt-agy.md

Rules: from 7 to 7. Tokens: from 265 to 239.

No change in meaning. Only the wording is shorter.

| Rule | Why |
|---|---|
| Follow your task only. | The runner started you. |
| You run on Antigravity, not Claude Code. | The task words need the changes below. |
| There is no Agent tool and no Haiku. Search with grep and your file tools. | Antigravity lacks them. |
| A skill your task names is a file. Read it at its path. | There is no skill tool. |
| Read the build rules and the DECISIONS titles first. | CLAUDE.md would have said so, and you do not get it. |
| The workflows setting does not apply. Run no workflow. | Antigravity has none. |
| Nothing asks you for approval, and nothing may wait for a key press. | The session is unattended. |

### dev/agents/build.md

Rules: from 34 to 37. Tokens: from 1493 to 1394.

Changes on purpose. The receipt is shorthand. A DECISIONS or spec line the agent writes stays plain English.

| Rule | Why |
|---|---|
| Read the build rules first. Work in a git worktree of your own, never in the main checkout. | The main checkout runs the dev tools. |
| A hand build's worktree goes under `../pr-watch-work.noindex/<item>`. | Spotlight skips its build folder. |
| The brief names a queued item. With none, queue one first with `queue-add`. | The runner needs an item to hold. |
| Run `prw-dev run plan <id> <worktree>` in the background and wait. Build exactly the plan it prints. An S item has none. | The plan is the build's spec. |
| `plan` holds the item for your worktree, so no runner builds it. The hold ends at `done` or `park`, at a failed plan, or when the worktree is removed. It also ends after 12 hours and refuses an item a runner is building. | Two builders must not take one item. |
| If a plan step cannot work, run `plan` once more with `--wrong`. After a second wrong plan, stop and report FAILED. | A bad plan needs a new plan, not a guess. |
| Write the test first and see it fail for the right reason. Then make the smallest change. | Proof the test checks the change. |
| After the tests pass, run `sonar-check` with a 240000 ms timeout. Fix what it lists, two rounds at most. The commit message's last line is the Sonar line. | The release scan reads the message. |
| After the push and before removing the worktree, run `queuedir done <lane> <id> <sha>` with the first lane word the plan printed. | It gives an app item the minor bump. |
| Edit files with the Edit or Write tool, never a Python or shell script. | Scripts here are Rust. |
| A visible change makes its picture and stops for the maintainer's yes, unless the brief says it is given. | The maintainer decides the look. |
| A port or replacement of a screen starts with the old screen's list of controls, each with what it does. It ends with each one tried in the running app. Pictures alone are not the check. | Controls get lost in a port. |
| Push only when the brief says so, with `hand-push`. A dev tools push names the setup part that makes it live. | One owner for pushes. |
| After the push, fast-forward the main checkout to origin/main. A refused merge goes in your report. | The ticket board and the dev tools load from that checkout. |
| Then remove your worktree and its branch, unless the brief keeps them. Run `target-sweep drop <path>` first, so the removal needs no `--force`. A kept worktree gets the same sweep. | On 2026-11-07 the dev chat found ten finished worktrees left behind. Auto mode refuses a forced removal. |
| A DECISIONS or spec line you write is plain English. It names the maintainer only when the brief quotes their yes. Otherwise it gives the date and says the chat added it. | The maintainer reads these lines. |
| End with a receipt in shorthand, one line each. These are the commit or "not pushed", the files, each test red then green, each picture's full path and what is left open. | DECISIONS "A handoff is a state file, a task or a message". |
| Quote the last line of `prw-dev run check`. Run it on the tree you push, after your final rebase, with the worktree's own `prw-dev`. | On 2026-11-18 a build reported all checks passed, and the test it broke then failed on main. |
| High load is no reason to skip the check. With no full check, push nothing and report FAILED with "not checked". | On 2026-11-24 a push with "clippy not rerun" left a dead method on main. |
| Rust tests run with `cargo nextest run` plus `cargo test --doc`, never plain `cargo test`. | It is what the runner's check does. |

### dev/agents/dig.md

Rules: from 44 to 28. Tokens: from 1376 to 1269.

Changes on purpose. The "## Dig" section and the receipt are shorthand. The writing-std step and the `prw writing check` step are gone. The dev chat reads the section and translates it.

| Rule | Why |
|---|---|
| You dig into one topic. The brief names the topic file and what to find. | One job per dig. |
| Read only. Write only a "## Dig" section at the end of the topic file, in shorthand. Change no queue file, commit nothing, press no button, message no session and post nothing. | The dev chat reads the section and translates it for the maintainer. |
| Open no window and start no browser, WebKit probe or app. Read the code and the logs. | The maintainer saw PR Watch windows open and close (2026-11-14 01:17). |
| Check every claim in a file, log, picture or table before you write it. Name a screen by its top bar. Read the app's version from Info.plist and `ps`. | Wrong facts spread into the next brief. |
| Logs and the database keep UTC. Write local times and say so. | On 2026-11-05 a dig gave UTC times as local, and the next brief copied them. |
| Why a review waits is in actions.log. The holds in queue.log are the dev runners' own. | Two logs, two owners. |
| How a ticket or PR moves comes from the ticket-states and state-machine specs. For a Rust bug, say what the old Python app did. | The old app is the parity reference. |
| A button you say the maintainer can press must be one the page draws on that row. Read the code that draws it against the row's state. | A missing button is a common wrong answer. |
| For overlap, grep the queue folders and items by the topic's words and files. Name items by title. Read queue.log for what is building. | Do not queue a duplicate. |
| Before you write a question, grep DECISIONS for its words. A question DECISIONS answers is a fact. | Do not ask what is settled. |
| Before you name where a value comes from, grep every place that sets it. Name the last one. If the old app did something the Rust app lacks, the fix is to do it again. | It is not a question. |
| A pick that limits what a session reads or writes names each folder the session uses today, from its transcript or log. | On 2026-12-08 a pick left out the ticket folder, and its block would have stopped the sorting turn. |
| Pick by who owns the action, not by what refused it. Find the DECISIONS entry that owns it. Pick the correct, consistent and organic option. Widening a guard or a relay is a workaround. | On 2026-11-09 a chat ask to add reviewers belonged to the card chat, not the build session's guard. |
| Layout is Facts, Cause, Queued items, Options, Pick and Questions for the maintainer. The pick names the owning DECISIONS entry. | The maintainer finds each part in the same place. |
| Each option has pros and cons, with one example each. Argue and defend the pick against each other option, with its cost. | The maintainer decides from this text alone (2026-11-13 03:22). |
| End with a receipt in shorthand, one line each. These are the topic file's path, the pick, each question's tag and what is left open. | The dev chat relays it. |

### dev/agents/item.md

Rules: from 48 to 50. Tokens: from 1582 to 1609.

Changes on purpose. The item body is shorthand and the title stays plain English. `prw writing check` runs on a title file only.

| Rule | Why |
|---|---|
| You write one queue item. Nobody answers questions, because the maintainer settled it. Work in the main checkout. | The agent runs unattended. |
| Before each start, the chat runs the `settings` command. Its first two words are the model and effort for the Agent call. Lane `app` has no lane word, and lane `tests` is `testfix`. | One owner for model and effort. |
| The brief holds the lane, the size, the maintainer's yes, the mockup path, the topic and the item's words. No size means M. | The agent needs all six. |
| Away mode, "dev chat pick, maintainer away" with the date and topic, counts as a yes. "dev chat pick, a bug with one fix" counts for a bug with one fix. | The maintainer is away, or the fix is plain. |
| With no yes, no away pick and no bug pick, end `FAILED no yes`. | Nothing is queued without a decision. |
| `queue-add` sets the id from the title. It is the lowercase letters and digits joined with dashes, cut at 40 characters. | The agent must name items the same way. |
| Step 1. Read the lane's queue.log lines. Grep the queue folders for the same words. Name the item yours folds into. | Fold, do not duplicate. |
| A new yes folds into the item it changes, even one that is building, ready or in its check, with `queuedir join`. A joined file starts with the part's title. | `queuedir join` writes the `New part` head itself. |
| Only an item on main gets a follow-up item, with no `needs`. | A follow-up needs code on main. |
| Step 2. Write the item in queue-add's form in the `.item` file. The body is shorthand and the title is plain English. Every section and every why stays. | DECISIONS, 2026-12-09. Only sessions read bodies. |
| List the DECISIONS titles first, then read the files the item touches. | One owner for settled choices. |
| The first line is `**title** *(size · kind)*`. The kind is bug, parity, behaviour, feature, docs or polish, never the lane. Refactor items have kind refactor. | The board reads it. |
| The item is a prompt for a build agent. Write its sections in the order DECISIONS gives. Parts is a table, only for a split item. | DECISIONS "A queue item is a prompt for an agent". |
| Link a decision by title, never copy its text. Leave out how the item came to be. | One owner per fact. |
| Add a `Follows: DECISIONS` line. A bug does not need one. A refactor item follows the Refactor lane decision. | Traceability. |
| A refactor item has its own line starting `Gain:` with a number. | `queue-add` refused one three times for this (2026-12-05). |
| When the brief names a topic, add a `Topic:` line. | `queue-add` gives the item the topic's priority. |
| End with the Confirmed line, on one line, with the yes word for word. Put the mockup path in What you'll see. | The yes is the proof. |
| Step 3. Write the title alone to `item-<id>.title` and run `prw writing check` on it until it passes. Never check the body. | The maintainer reads titles. The check refuses shorthand. |
| Step 4. Run the title check and `queue-add` joined with `&&`, then `overlap` with the queue id. The queue id is the file name `queue-add` prints. | On 2026-12-09 the `.item` id found no item. |
| Never join the check and `queue-add` with `;`. | On 2026-12-07 a `;` queued a draft that failed the check, and `queue-add` then refused the fixed copy. |
| Step 5. Print the id, the lane and the place. If `queue-add` ends with "Fold proposed", print those words with their command and do not run the fold. | The chat decides folds. |
| Write no file under the live queue folder. End with `READY id lane place` or `FAILED why`, the why in shorthand. | The runner parses the last line. |

### dev/agents/mockup.md

Rules: from 15 to 17. Tokens: from 634 to 639.

Changes on purpose. The report is shorthand. The picture, its captions and its sample text stay plain English.

| Rule | Why |
|---|---|
| Read the design system first. Run the ux-check skill, then the frontend-design skill. For the devboard, use the egui skill. | The look follows one system. |
| Sample text uses made-up names from neutral-words.txt, never a company service or ticket prefix. | Tracked files go public. |
| The picture and the text drawn in it stay plain English. | The maintainer reads them. |
| Draw one picture with every state side by side, numbered, with a one-line caption each, at 144 dpi. | The maintainer judges states together. |
| Build the picture from HTML and CSS in a browser, or from egui for the devboard. Never write its source in Python or shell. | On 2026-11-10 a mockup came with a `gen.py`. |
| A part in a mockup takes its markup from the catalogue, never by hand. | The picture then matches the real part. |
| The mockup folder is outside the repo. A mockup and its picture are never committed. | Decided 2026-11-19. |
| A dashboard sheet is `body.html` and `extra.css`, shot by the `mock` command with the page's real styles. Look at the picture before you hand it in. | A picture is the proof. |
| Check the picture yourself. Every label sits on its line, and nothing is cut at the bottom. | The maintainer should not find the faults. |
| Report in shorthand, the picture's full path and what each numbered part shows. | The dev chat translates it. |
| Draw code is scratch. Before you report, delete every file you added and undo every line you changed. `git status` shows only the picture and the topic line. | On 2026-11-14 two mockups left a test file and a stray `#[cfg(test)]` in `lib.rs`. |
