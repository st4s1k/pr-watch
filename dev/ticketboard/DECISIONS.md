# Ticket board: what was decided while building, version by version

Moved out of SPEC.md on 2026-10-07 at the maintainer's request. Each entry: what changed, the essence of what the maintainer asked for with the date (never a quote), and why. Newest at the end. A new version adds its entry here in the same commit.

## 0.1.0 and on

The spec check found three gaps; the maintainer moved on, so these defaults were built. Each is one place to change.

- **Other repo, draft.** A subtask whose Where names another repo (platform) is read there, through the channel's
  participant path: a branch and an open PR there count. A `draft-ABC-n/` folder (or a `**Drafted` line) counts as
  Code and Tests done, Branch not cut. Fixture: 7395 is 5/6, 7412 is 2/6.
- **Bar, active, blocked.** The bar counts steps (3 subtasks × 6 = 18), the same cells as the rows; done steps take
  their row's colour. Active follows the rule above (7395 and 7409 in the fixture, not the mockup's 7412). "Blocked"
  only when WORK.md's blocker section names the subtask; a drafted subtask that waits for a PR or a release is
  "waiting" (amber).
- **Verify and CI.** Verify is the local build (done once a PR exists, or its box is ticked). CI goes on the Hand
  over line: Hand over is done when the PR is open and CI is green, blue while CI runs, red when it fails.
- **Opened by the skill.** The mod adds a tool, `mcp__ticketboard__open {key}`; the ticket-workflow skill calls it when
  a ticket starts or resumes. So the mod runs in any interactive session in a service repo (its name has a folder under
  the tickets folder), not only on a ticket branch; timers read only once a story is found. Opened by the tool, the
  pane shows only in a terminal of 144 columns or more (110 once opened by hand); narrower, a toast says
  `/ticketboard`. Before WORK.md exists the board shows the planning steps 1–6 from the folder.
- **0.2.0 look** (requested for a cleaner, more modern UI), still no boxes. A gradient story bar with its percentage, a segmented six-step track per subtask, a dot and a word for the state with the PR in its own column, rows light up under the pointer, opened steps as a small tree, keycap buttons (w, p, c, r). Spinners only on what runs (CI running, a GitHub refresh). Text-only fallback on Desktop.
- **0.3.0 cards** (adding inner cards and edge padding). This replaces the no-boxes rule above. Rounded dim cards for story, planning, subtasks, acceptance and next, two columns of padding at the pane's edge, one row between cards, the buttons under them.
- **0.4.0 PRs and stack** (clickable PR links per subtask and chained branch visualization). Each subtask lists every PR it has, its own and the follow-ups on `feature/ABC-n-<suffix>`, open or merged (one `gh pr list --search head:<branch>`), as clickable numbers in its row and as lines with title and CI when opened. No story-wide PR button. A Stack card draws the chain of open PRs based on other branches, followed through each PR's base down to main, other stories' PRs dim.
- **0.5.0 reviews** (showing required CI failures, approvals, and unaddressed comments on PRs). One GraphQL query per open PR gives its checks (which are required), reviews and unresolved threads. Only a required check failing (or a hand-started test run) makes CI red; a check that is not required is noted as "optional failed". A PR's word, worst first: CI failed, changes asked, N comments (unresolved, last word not the author's), CI running, approved, waits review. Each PR number carries a dot in that colour; the Next card has "Needs you" and "Approved" lines with clickable numbers.
- **0.6.0 channels** (listing joined channels in the active session). A Channels card lists the channels this session joined, opened or wrote to, spotted in its transcript at load and in its tool calls and prompts since (`/open-channel join <name> [alias]`, the Skill tool, a Monitor on a channel file, a write to one); names resolve through the open-channel registry. Each row: the name (opens the file), the sides with this session's own in full colour, the last message, and "N new for you" since this side last wrote (or nothing new, you left, closed). The story folder's channels not joined follow, dim.
- **0.7.0 watching and rejoin** (showing true watch state plus a rejoin button and an opt-in auto-rejoin toggle). A joined channel shows "watching" only while this session's own watch runs (a process under its Claude process whose command names the file). Else it shows "not watching" and a rejoin button, which runs `/open-channel join <name> <side>` with `$.command.run` (a plugin's prompt may not start with "/"). The "a: auto-rejoin" toggle, off by default and kept in `$.store` for every session, rejoins by itself every channel joined in this session that is still open and not watched, at most once per channel every 10 minutes (0.7.2 removed the earlier checked-out-work and waiting-message gate after reports that auto-rejoin stalled).
- **0.8.0 sessions** (HANDOVER-sessions.md, connecting two sessions through ticketboard UI without channels). A Sessions card lists the other live interactive Claude sessions on this Mac
  (Claude Code's `sessions/<pid>.json`; not headless, not "review …", not under PR Watch's state folder), this story's
  repos first. "message" opens a box (Enter adds a line, Enter on an empty line sends); the mod sends it with
  `$.session.send` as "Typed by the user in the ticket board of <session> (<repo> <branch>), story <key>:". Each
  peer's conversation, both ways (Claude's own SendMessage too, via `session.send` / `session.receive`), is kept in
  `$.store` under `peers:<session id>`: the last message on the row, all of it when the name is clicked; a delivery
  notice (held for approval) shows amber. "close" (0.8.2; first named disconnect, renamed because nothing connects:
  sessions can always message each other, the board only keeps the record) tells the other side no reply is needed
  and puts the conversation away; the next message either way reopens it. Channels and auto-rejoin stay until the pr-watch session says its
  channel-free release is out.
- **0.10.0 Jira and Slack** (asked by the billing session; the maintainer: yes to both, seen on a press): a Jira card
  for the story, its subtasks and the tickets they link to: status, assignee, and every change and comment since the
  board's own "seen" (else since the story's last Jira sync), each linked. Read only, with the jira-ticket skill's
  credentials; never the shared `.jira-seen.json`. read.py `--jira` runs on the board's own 2-minute timer, apart from
  the main read (a cold Jira is ~15 s); answers cached 2 minutes (changed in 0.38.1: a 30-second probe asks for the read). "seen" is kept in `$.store` for every session. The
  status line adds "N new on Jira". A Slack card lists the thread links in WORK.md, SLACK-*.md and JIRA-*.md with their
  file; reading replies needs a Slack token, the maintainer's call.
- **The branch decides the story, a pick overrides it** (2026-10-06): by default the board follows the branch checked
  out in the session's folder. The first fix for "BIL-637 shows BIL-641's board" was one session per worktree, with a
  0.11.0 worktrees view; dropped the same day because worktrees open separate IntelliJ instances lacking active sessions and settings.
- **0.12.0 stories view** (listing parent tickets in this repo with board selection defaulting to the current branch): `s: stories` replaces the worktrees view. One row per story folder under `tickets/<service>/` (any depth; epics, subtasks, `_…` and
  `no-ticket/` left out): key and Jira title, "this branch" and the other sessions sitting on its branches, the Jira
  status as last synced (Blocked amber). Order: the branch's story, then the most recently committed branches, then
  the newest key; closed ones fold into "▸ N closed". A press pins that story for this session (the 0.1.0 pin: it ends
  when another story's branch is checked out); pressing the branch's own story, or `c: back to branch`, follows the
  branch again. A pick with no board keeps the old one and says why. With no story on the branch, `/ticketboard`
  opens on the list.
- **0.13.0 Jira card, readable** (redesigned and approved after the 0.10.0 card proved unclear UX-wise): the header names the story, "N new · mark read" (was "seen"). Two parts under their own headings. NEW SINCE YOU LAST LOOKED: what others changed, one line each (key, the
  change in plain words, who, the time today or the day before), newest last, the 8 newest with "+N earlier" above, so
  the count matches; your own changes and comments are left out; one field changed several times in a row by one person
  within 10 minutes is one line from the first value to the last (there and back lists every stop); "assigned to you".
  TICKETS: story, open subtasks, linked tickets with status (Blocked amber) and assignee ("you", "nobody"); closed ones
  fold into "N closed" with their keys as links.
- **0.14.0 one key, several repos** (representing cross-repo ticket branches cleanly with optional suffixes, shown and approved): no list of branches in WORK.md. `Where` names every repo, home first (`pricing, platform`); a later word that is no repo beside
  this one is a note. One row per repo (`ABC-7527` for pricing, `ABC-7527@platform`), the repo before the title, each with
  its own steps and PR; only the home row takes the blocker, drafts and In progress notes; a Todo heading naming a
  repo is that repo's. In each repo the subtask's branch is `feature/KEY`, else a suffixed or other stem carrying the
  key (`feature/KEY-x`, `fix/KEY`), else its first PR's. `push only after platform #358 merges` names the repo. The
  Branches card keys nodes by repo and branch (the same name in two repos). "Not listed" in the Next card: a branch
  with a story key in a repo beside this one that no row reads, found from each `.git` folder (~50 ms, no git process).
- **0.15.0 stories of the local branches; a pick holds** (switching stories across local branches such as separate session tickets in billing). This replaces 0.12.0's list of every story folder. One row per story of a local branch (a subtask's export leads to its
  story's folder, one walk of the tickets folder), its branches under it; the story shown is listed even with no
  branch; branches whose key has no export go on one "No story folder" line. A session is listed on a story when its
  name carries the story's key, a subtask's key or its code, else by its branch: sessions sharing a folder share its
  branch. A pick holds until the next pick or `c: back to branch` (0.1.0's "ends when another story's branch is
  checked out" is gone): with two sessions in one folder, a checkout may be the other session's.
- **0.16.0 TypeScript, components** (asked by the pr-watch session, the maintainer's yes; the create-mod skill's
  shape): TypeScript and TSX; `model.ts` types read.py's JSON, `state.ts` holds what the module keeps; the layout is
  pure files in `rows/`, one per card, put together by `lines.ts`; the drawing is components (`Pane`, `Card`, `Line`,
  `Segment`) behind `ui/context.ts`; the talks (`talk.ts`), the channels (`channels.ts`) and the Jira read (`jira.ts`)
  have hooks of their own, their buttons reached through `ui.press` and `ui.input` hooks matched by element key;
  `register.tsx` keeps the board's own events. Files of at most 300 lines; tests split per area with a kit, the pure
  files tested without stubs, widths checked at 80 to 140 columns; `check.sh` runs the tests, tsc, validate and the
  reader's tests. No change in look: the pane's drawn trees, old and new, are the same in six scenarios but for the
  press handles. Found on the way: at 60 columns (the pane's floor) the subtasks card overflows (it needs about 76).
- **0.16.1 branches card, clearer** (requested so branches and main roots stand out at a glance): the default branch at each tree's root is
  blue, the repo before it stays plain, and a blank line parts one repo's tree from the next.
- **0.17.0 the pick is kept; every repo named** (persisting the selected story instead of resetting on reload, and naming repos in Stack). A story picked in the Stories view, by `/ticketboard KEY` or by the tool is kept in `$.store` under
  `pick:<session id>` (read.py's `me`, now in a no-board answer too) and read again after the module's first read, so a
  reload (every merge into the linked folder) or a resume shows it; "back to branch" keeps ''. The branches card names
  every tree's repo, this one's too, whenever it holds more than one.
- **0.18.0 every repo with the key is read** (approved after BIL-637 showed 100 % green while ticket and subtask stayed pending). The "Not listed" line is gone. A subtask gets a row in every repo beside this one with a branch carrying its
  key, after the repos its Where names, named by what the repo's name adds (`acme-platform` beside
  `acme-svc-billing`: platform). BIL-637: ABC-7095's architecture #5 and platform #359 show, the bar 41/42.
- **0.19.0 Jira tickets as a tree** (displaying tickets and subtasks as a tree for BIL-641, approved with mockup). The
  story; its open subtasks, each with the tickets it links; the closed subtasks folded into one line; then the story's
  links, each after Jira's own word for it, read from the linking side ("implements XY-18", "blocked by ABC-7043"). A
  linked ticket's news is its status, assignee and comments only: another team's field moves (Rank, Roadmap) are left
  out. read.py keeps each link's words (`how`) and where a ticket hangs (`via`); no extra Jira calls.
- **Status line** reads `⚠ ticketboard: ABC-7080 · 11/18 · 7395 waits merge · …`: Claude Code adds the `⚠` and name.
- **0.20.0 the reader in TypeScript** (approved to rewrite the 1800-line Python reader cleanly into TypeScript). `read.py` and its 71 tests are gone. The reader is `hooks/reader/`, eleven files of at
  most 300 lines, run inside the mod: no Python and no Node to find. It reads through one `Facts` interface;
  `reader/real.ts` implements it once over a small `Io` (run a program, read, write, list and stat a file, fetch, three
  variables, the clock), which `hooks/facts.ts` builds from `$` and `tools/compare.mjs` from Node. gh answers are cached
  30 s and Jira's 2 minutes in the temp folder, as before; one gh call at a time per module (read.py's lock across
  processes is gone). Proof: on the fixture the board is read.py's to the last field, and on four real stories (BIL-641,
  BIL-637, ABC-7527, ABC-7080) board and Jira card were the same as read.py's, after one fix (a Slack note's leading
  "- "). Tests: read.py's tests moved over (`reader-*.test.ts`, against a fake made from the fixture, which
  `tools/fixture.mjs` turns into a module since a test has no file system); the pane tests now answer the engine's own
  calls (git, gh, find, ps, the files, Jira) from the fixture (`tests/engine.ts`), so they run the real reader end to
  end. A press now hands its work back, so a test waits for it.
- 2026-11-23 (part 6 of the item): the hook tests mock the program with its recorded answers, not with the TypeScript
  reader. `tests/fixture/boards.js` holds what the program answered to `probe`, `board` and `jira`. It has one entry for
  each made-up world of `tests/fixture/scenarios.json`, and one for each story picked in it ("<world>, <key>"). Since
  2026-12-22 the file has one world whole (`base`, "jira is read apart") and of each world only what differs from it
  (`worlds`), because 64 whole copies made it 34,132 lines. A key the world does not have is `"<gone>"`. A list of the
  same length has its changed items by their place under `"<items>"`. `tests/fixture/worlds.ts` puts the worlds
  together for the hook tests, and `whole` in `src/tests/answer.rs` does it for the program's. The program's own test
  writes the file (`UPDATE_FIXTURE=1 cargo test answer`) and holds it the rest of the time. Its times are those of
  `TZ=Etc/GMT-3`, as in the cloud's check. The same test holds `board.js`. A hook test names its world with
  `world.scenario` and moves Jira's times with `world.stamps`.
  What the program decides on its own, the hook tests no longer say. GitHub's cache is one case. `ghAsked` counts the
  reads that ask past it (`fresh`). A closed pane's read is not one, so "after 45 quiet minutes" says the board is still
  read with a 15 minute cache. The Jira probe never reading Jira's cache is another case, and only `src/tests/real.rs`
  holds it.
- Gone 2026-11-23 (0.48.1): the reader is the program.
- **0.21.0 a pick is seen at once, and reads are faster** (requested after slow story switches gave no loading feedback). A pick switches the pane at once to "Opening ABC-7050  BIL-637: …" with a spinner and "reading WORK.md, git and GitHub…", then draws the board. A pick that finds no board goes back to the stories. The reader runs gh 4 at a time (was 1) and lists neighbouring refs with one `find`. It keeps test commits for a day and resolves other sessions in parallel (BIL-637 cold went from 17 s to 8 s, warm from 2.2 s to 0.5 s).
- **0.22.0 a chosen story names the session** (renaming the session automatically via `/rename` to the parent ticket number). After a pick, Follow branch, `/ticketboard KEY` or the open tool shows a story, the board runs `/rename <story key>` through `$.command.run`, the story's key also for a subtask key. Once per story while the module is loaded, so a second pick of the same story adds no line to the transcript. Opening the board without a choice, and a kept pick restored after a reload, rename nothing.
- **0.22.1 the rename runs** (0.22.0 never renamed live: the error was swallowed): `$.command.run` refused with
  "called from a command.run hook, it would wait on the…", also from a timer started inside `/ticketboard`'s hook.
  Now a choice leaves the key in `board.nameDue` and `rename.ts` runs `/rename` from its own timer, started at session
  start; a failure shows as a toast. Checked live: `/ticketboard ABC-7050` renamed a fresh billing session to
  ABC-7050.
- **0.22.2 the session takes the ticket number** (generalizing rename to the project ticket number like BIL-641 with Jira key fallback). The name is the story's code, the `LETTERS-number:` its title starts with (WORK.md's H1
  `# KEY — CODE: title`, else the Jira summary), any project's; with none, the Jira key. The code pattern now takes
  digits after the first letter (`P2-5:`), as the sessions reader already did. ticket-workflow's table row for the H1
  says the board renames the session with it.
- **0.23.0 a merged PR is told to the session** (requested so ticketboard notifies sessions when a PR merges). `merges.ts` keeps the URLs of the story's open PRs from read to read. One that a later read shows merged goes to Claude by `$.prompt.submit`, framed as the ticketboard plugin's message, once the session is idle. The notice names the PR, its repo, subtask, title and base, and the subtasks waiting on it ("ABC-103 waited for it"). Next steps stay with Claude and the ticket-workflow skill. The first read only learns what is open, so a reload, a new session or a pick never announces an old merge. A merge while the module was not loaded is not told. Sent from the file's own timer, as `/rename` is, because a read can run inside `/ticketboard`'s command hook. Not yet seen live on a real merge.
- **0.24.0 a ticket can be started from the board, asked first** (requested to start workflow from Stories on partial or branchless tickets after confirmation). With no story on the branch, `/ticketboard` opens the Stories
  view instead of a message. The view now also lists the repo's story folders that have no local branch ("no branch
  yet"; an epic's folder is none), and ends with a box for a ticket key. A story with no branch, a typed key, or a key
  given to `/ticketboard` with no story folder asks in Claude Code's own question dialog: "Start the workflow", "Show
  the board only" (when there is a board to show), "Cancel". Start shows the story, or "Starting KEY" until the skill's
  step 1 saves the export, and runs `/ticket-workflow start KEY`. A story with a branch opens at once, as before. The
  question waits on `start.ts`'s own timer, because a hook may not wait on a person. No loop: only the person's answer
  starts the skill, and the skill's `mcp__ticketboard__open` call only reads. ticket-workflow now says, on every start,
  to find what is already done (story folder, branches, PRs, code) and begin at the first step not done; and how a
  start from the board works. The view's layout options moved to `state.ts` (`viewNow`), so `register.tsx` stays
  under 300 lines.
- **0.24.1 the session is named first; Start is the last answer** (running `/rename` before the workflow command). On Start the board runs `/rename` (the story's ticket number, else the key) and then `/ticket-workflow start KEY`. Both wait for an idle session in that order, and the pick that follows names
  it no more. A key with no story folder is named by the key, and by its ticket number once the export is read. The
  question lists Cancel first and Start last, so a quick Enter never starts a workflow (seen live: Start was the
  highlighted first answer). The Stories view hides "board" when there is no board to show. Seen live in
  acme-accounts on main: `/ticketboard` opened the Stories view with its seven story folders as "no branch
  yet", and `/ticketboard ABC-9999` asked; Cancel started nothing.
- **0.24.2 the session's name ends with the repo** (adding a repo suffix so sessions on different repos stay distinct): `BIL-637-billing`. The repo part is what its name does not share with the folders beside it
  (`repoPart`): acme-svc-billing is "billing", acme-platform-team "team", and the two report
  builders keep "daily-builder" and "weekly-builder" apart (the reader's `repoAlias` would give both "builder").
  A repo with no neighbour like it keeps its whole name. The reader hands it over as `repo`; ticket-workflow's table
  row for the H1 says so.
- **0.24.3 sessions named the old way take the new name** (applying the new rename format across existing sessions). Every session in a service repo runs the board, and the board knows its own session's name (`me`), so
  no message is sent. A session whose name is the bare number of the story it shows (`BIL-641`, what 0.22 gave) is
  renamed to the number with the repo (`BIL-641-billing`) by itself, once, after the reload this release brings.
  Any other name is left alone until a story is picked.
- **0.24.4 every old-style name takes the repo** (after 0.24.3, seen live: ABC-7527, OPS-661 and one BIL-637 were
  renamed; another BIL-637, both BIL-641 processes, ABC-7587 and an OPS-661 on main were not, because their board showed
  another story than their name, or nothing): the rule is now a name equal to the old name of any story the board
  lists or shows (its ticket number, else its key), whichever is shown; it keeps its number and adds the repo. A
  session in a service repo now reads once at start even with no story on its branch (no GitHub call on that path),
  so it is renamed without `/ticketboard`; the pane stays closed.
- **0.25.0 every shown and printed text follows the writing standard** (asked by pr-watch-dev, from
  pr-watch-tools' `specs/writing-std.md`; the maintainer approved the lines before and after): buttons
  say what they do ("Open WORK.md", "Show stories", "Show board", "Follow branch", "Open thread"; the rest capitalised);
  card headings in sentence case (Subtask, Branches, Jira, …); one word for one thing (pinned → picked, waits review →
  in review, waits #353 → waits for #353, not cut yet → no branch yet, CI green / failing → CI passed / failed, open →
  to do, N optional failed → N optional checks failed); each Next line starts with its verb, and planning names the
  step to do ("Brief the ticket"); every error says what to do next ("This branch has no ticket key. Check out a
  ticket's branch, or type /ticketboard with a key.", "Press Refresh to try again.", "The board asks again in 2
  minutes."); hints in plain sentences, no colons. Long reasons now wrap instead of being cut. Kept: check.sh's "ALL
  CHECKS PASSED" (create-mod's contract), the " · " between facts on a row (the board splits a state on it), and no
  backticks (rule 13), since the pane would show them as typed.
- **0.26.0 the Sessions card scrolls, and folds what ended** (2026-10-08, adding scrolling with mouse-wheel support and folded ended sessions). Six sessions show at a time from a first one; ▲ ▼ in the title move a page and show "1–6 of 14";
  the ended conversations fold into "▸ N ended" (closed by default). Like devboard's lists: the card carries a hit
  layer (`hit.tsx`, a Client that draws nothing and posts the pointer going down and the keys), its buttons and the
  message box drawn over it where their room is (`Card.tsx`); a click selects it (blue edge), then the wheel over it
  moves it a session a step (no faster than one every 90 ms) and the arrow and page keys a session or a page, at its
  ends keeping the tick so the pane does not jump. A click elsewhere or another button (the focus ring moving, 400 ms
  after the click) lets it go, and Escape lets it go before it closes the pane. Where the wheel is over comes from
  `cardBox` (the pane's layout is a column of cards a line apart) and the pane's scroll as last drawn. `scroll.ts` holds
  the hooks and the pure `wheel()`.
- **0.26.1 a click anywhere off the Sessions card lets it go** (matching devboard by clicking outside to deselect). 0.26.0 let it go only when the focus ring moved, so a click on text or blank room did nothing.
  Now every card and the button row carry a hit layer over them, their buttons and the message box drawn over that
  (`ui/HitLayer.tsx`), and the gaps and margins are boxes with layers of their own; a click on any layer but the
  card's lets it go. Seen live: a layer under the others (devboard's `bg-root`) hears nothing in the pane, since what
  is drawn over it takes the click; a click on another card's text, on the gap above the card and on a button
  (Message, then Cancel) all behaved. A layer holding the keyboard moves the pane with the scroll keys, to a row marker
  (`boardRow`). Rows no longer light up under the pointer, as on devboard. The auto-rejoin test, which runs 100 s of
  the board's timers, gets 20 s: it once passed 5 s on a busy machine.
- **0.26.2 a typed /ticket-workflow KEY names the session at once** (running `/rename` at prompt submit instead of queuing behind turns). The skill's open call left the name to `/rename`, which waits for an idle session, so it ran after the skill's whole turn (seen live: queued 13:06, ran 13:17). Now the prompt's own hook (`classic.UserPromptSubmit`)
  answers with `sessionTitle`, which writes the same title and agent name as `/rename` (checked with a settings hook
  in a headless run, also on a typed skill command, whose hook sees the raw `/name KEY`). The name is the shown story's
  number for its key or a subtask's, a listed story's number, else the key; the open call that follows names it no
  more. No skill change: Claude cannot run `/rename`. A start in plain words ("let's work on KEY") still names the
  session after the turn.
- **0.27.0 channels are gone** (pr-watch-dev, 2026-10-08). PR Watch replaced open-channel messages with direct session messages since v1.91.0 on 2026-10-07, following the 2026-10-06 plan. Removed: the
  Channels card, auto-rejoin and its toggle, join detection (`joins.ts`, `channels.ts`), the reader's channel files,
  joined channels and the check for this session's watch process (`reader/chans.ts`, `watched`), the channel button.
  The Sessions card and session messaging stay. A Where cell's repo is now found among the folders beside the repo
  only, no longer through a channel file's participants; the fixture lists acme-platform beside acme-invoices, as a
  real workspace does, so its session names end "-invoices". The pr-watch config is read through jira-ticket's
  `config.sh` (open-channel's gave the same values), so deleting the open-channel skill breaks nothing here.
  ticket-workflow: the `CHANNEL-*.md` row left "What the ticket board reads", and steps 6 and 11 no longer offer a
  channel file. Then, in pr-watch-dev's words, the rule on private review findings: they live on the My PRs page,
  reach the session only with the PR's Auto-fix on or Send to my session, are answered with `pr-watch-ctl.sh reply`,
  and the self-review file's `head` must match before a review is called clear. pr-watch-dev removed the open-channel
  skill itself (no longer shipped since v1.91.0).
- **0.28.0 the board is calmer** (requested for a cleaner, modern UI across four approved changes): four changes.
  1. Next comes first: its card sits right under the story, no longer fifth.
  2. Quiet cards shut to one line: Jira with nothing new ("nothing new · 4 open · 1 blocked") and Sessions with no
     conversation ("14 on this Mac · 2 busy"). A press on the heading (`▸`/`▾`) opens or shuts the card; the choice
     is kept until the module reloads (`board.fold`), and a card with news or a conversation opens by itself until
     then. A click in the shut Sessions card selects it, which opens it while it is selected. Mark read leaves Jira
     open when the person opened it, else it shuts with nothing new.
  3. The Jira card: a title after each key; the story's open links grouped under Jira's word, said once, blockers
     first; every closed link folded into the last line ("8 closed  ABC-101 …"); "Tickets" is a sub-heading only when
     news sits above it. On ABC-7050's shape: 14 rows to 9 open, 3 shut.
     Then (2026-11-05, 0.38.0): every subtask is its own row, closed ones too, in subtask order, with the status word dim (adjusted after closed subtasks on API-8073 were missed, showing them uniformly with distinct status styling). Only closed links fold.
     Was: every closed ticket, subtask or link, folded into the last line ("8 closed  ABC-101 …").
  4. One colour per meaning on every card: Jira's statuses now take the board's colours (red blocked, blue in
     progress, review, testing or QA, amber pending or on hold, dim closed, to do plain; `statusTone`).
  The view-only presses (view, closed stories, a subtask's steps, fold) moved out of register.tsx into `viewPress`
  in state.ts, which keeps register.tsx under 300 lines. No ticket-workflow change: the board reads nothing new.
- **0.28.1 the planning steps follow the session** (2026-10-08, fixing planning sync while surveying). Steps 2 to 4 leave no file until WORK.md is written. Now loading the skill a step uses marks it done at once
  (`planning.ts`, on `skill.prompt`): check-architecture or check-reference the architecture, ticket-briefing the
  brief ("briefing" until BRIEFING.md is there). Kept in `$.store` under `planned` by story key, for every session, and
  handed to the reader as `planned`. Next leaves the brief out, since it is only for a ticket that is not obvious, and
  a brief not written shows "skipped" once a later step is done. Survey still waits for WORK.md (no skill marks it),
  so after the architecture Next says "Survey the repo". Also: no "0 of 0 steps" before there are subtasks, and a shut
  Jira card says no "0 open". ticket-workflow's table row for planning steps 1-6 names the skills.
- **0.28.2 Refresh in the Stories view is seen** (fixing silent clicks with no visible reaction on Refresh): it read again, but the Stories view drew nothing while it read and nothing changed after. Now a press shows at once,
  and the Stories card's corner says "refreshing" with a spinner until the read ends, as the story card's does.
- **0.28.3 The buttons under the cards take clicks**: Refresh in the Stories view still took no hover or click in the
  real pane. The box of a loose row (`LayeredLine`, ui/HitLayer.tsx) had no width, so its hit layer and the buttons
  lifted over it had no room. It now takes the card's width, as devboard's `block()` does. A test pins the width;
  the tests press by key, so only a real click proves it.
- **0.28.4 Refresh in the Stories view takes clicks, and spins where it is pressed** (fixing persistent non-highlighting and missing spinner on Refresh). 0.28.3's width was not the cause. Found by driving a second Claude Code
  in tmux with real mouse events: the engine draws a Client whose top is scrolled out of the pane at its whole height
  from the window's top, so a tall card scrolled down reaches that many rows past its bottom. The Stories card's hit
  layer took Refresh's hover and click; the ticket view's cards rarely scroll that far. Each card's hit layer now
  starts under its scrolled-away rows (`hiddenRows`, lines.ts; the pane redraws on every scroll). And a spinner after
  the buttons while a read runs (`buttonRow`, rows/text.ts): with Refresh in view, the card's "refreshing" is not.
- **0.29.0 The start question is asked in the pane, and `/ticketboard KEY` asks too** (moving start prompts inside the pane). The command asked only for a key with no story folder; a story with a folder but
  no branch opened at once, though its Stories row asks. Now both follow one rule (`unstarted`, start.ts). The question
  was a `$.ui.ask` dialog in the conversation column, away from the pane; now the pane shows it in place of the board
  (`offerNodes`, rows/stories.ts): the story, what Start does, and [ Cancel ] [ Show the board only ] [ Start the
  workflow ], no hotkeys. No timer waits on the person any more. Cancel leaves the board as it was; a key with no folder
  still lands on the Stories view. Closing the pane drops the question. The skill's MCP tool still never asks.
  ticket-workflow's "Started from the board" note names `/ticketboard KEY` too; what the board reads is unchanged.
- **0.29.1 A subtask's state says what is true** (clarifying ambiguous subtask state labels). An active subtask's word was its next step made a verb: "branching" for one with no branch,
  "handing over" for one with every box ticked and no PR. Both read as something running. Now "no branch" ("drafted"
  when it has a draft) and "ready for PR"; coding, testing and verifying stay. Better words, no legend: a legend
  costs rows on every board.
- **0.30.0 A click on any card's heading folds the card** (2026-10-09, matching devboard so clicking any card header toggles fold instead of show/hide controls). Only Jira and Sessions folded, by a ▾/▸ button on their title, and the
  choice lasted until a reload. Now every card folds, Story, Next, Planning, Subtasks, Branches, Acceptance, Jira,
  Slack, Sessions and the Stories view's card, by a click anywhere on its heading line or the border over it. The
  card's hit layer says which row was clicked (hit.tsx posts y); fold.ts's `headClick` counts the rows scrolled away,
  since the layer starts under them (0.28.4). The mark is dim text, not a button, so the whole line is the target and
  the heading's own buttons keep their clicks. A folded heading keeps a summary. The folds are kept in $.store, as
  Mark read is, for every session. The ▸ on a subtask row and "▸ N ended" stay: they open rows inside a card, not the
  card. Checked with real mouse clicks in tmux: a heading folds and opens, its top border too, Mark read and ▼ do not
  fold, a row lower down does not, a heading whose border is scrolled away folds, and the folds come back after a
  reload.
- **0.31.0 The Sessions card shows only sessions that run** (cleaning stale and duplicate obsolete sessions from the view with pr-watch-dev). 16 of the 22 were Claude processes whose IntelliJ terminal tab was closed: no terminal, ps
  state E (stuck exiting), no memory, never reaped by the IDE. `kill -0` still answered for them, so they looked
  live. Each shared its name with the session restarted after the IDE restart, which made the repeated names. The rule,
  agreed with pr-watch-dev for the ticket board, the dev board and PR Watch's sessionlist.py: the process runs, has no
  E state and is no zombie, and its start (ps lstart, C locale) matches the file's procStart. The file keeps that in
  UTC, so starts a whole number of quarter hours apart, within a day, are one; a reused pid fails it. One `ps` call
  replaces a `kill -0` per file. One row per session id, the one updated last (it was started last). A name that
  still repeats gets the folder's part, or when each opened. pr-watch-dev checked the dead ones refuse their message
  socket and the live ones accept, as ListAgents shows; the board does not use that socket, which is Claude Code's.
  Checked on the real card: 6 sessions, as ListAgents lists.
- **0.31.1 The Sessions card says how many closed terminals it hid** (requested via pr-watch-dev to clean up or clear closed terminal sessions). 0.31.0 already hides them by itself, so no button: the board cannot end them either, only the terminal app that holds them can. One dim line at the card's end says how many and why, so a shorter list is not a mystery.
  Counted as the card's own sessions are (not headless, not PR Watch's, not this one). Checked on the real card: 17.
- **0.32.0 /ticketboard KEY works outside a service repo** (2026-10-12, resolving a story by key when run from a non-service repo like `acme-architecture` rather than failing Unknown command). The
  mod added nothing in a repo whose name has no folder under the tickets folder. Now it adds `/ticketboard` in any git
  repo. There `/ticketboard KEY` finds the story folder, takes the service from its first folder
  (`tickets/acme-orders/…`) and reads the story from that repo beside this one, as that repo's own session
  would: its branches, PRs and CI, and its checked-out branch ("acme-orders on main" on the story card). With
  no key it says to give one; a key with no story folder says so and the story shown stays; the pick is kept, as in a
  service repo. The board only shows the story there: no open tool (the skill's, for service repos), no Stories
  view (no branch to follow, and nothing to start in the wrong repo), no start question, no /rename (the session keeps
  its own name), no merge notice and no planning step marked (both are for the session doing the work). Checked in
  tmux in acme-architecture: no key, ABC-7514 (orders), a wrong key, ABC-7833 (pricing). ticket-workflow's table
  gains the row for the story folder's first folder.
- **0.32.1 Outside a service repo the pick names the session after its own repo** (confirming non-service sessions rename after their own repo). 0.32.0 left the name alone, so as not to give the session the service's suffix, the name of the session doing the work. Now the rule is the one a service repo has, with this
  session's own repo: `/ticketboard ABC-7833` in acme-architecture renames it `ABC-7833-architecture`. The reader's
  `repo` is the session's own repo's part; a typed `/ticket-workflow KEY` and an old bare name follow it too. Still no
  merge notice and no planning step there. Checked in tmux in acme-architecture.
- **0.33.0 A ticket with no subtasks is its own one subtask** (fixing bogus planning counts on subtask-less tickets like ABC-7833). ABC-7833 is a task with no subtasks, PR #198 open, and the board said planning 1 of 6. It read
  branches and PRs only through subtasks, so a ticket with none had no rows, nothing "started", and its ACs said
  "its subtask is not in this story". Now, with no subtask table in WORK.md and no subtasks in the export, the ticket
  is its own one subtask: its `feature/KEY` branch and PRs, in this repo and in any repo beside it with the key, make
  its rows; Acceptance rows `In` the ticket's key follow its PR; planning is over once its branch exists, the WORK.md
  step too (a hand-written WORK.md has no Todo). The story card says "no subtasks" (and "1 subtask", no longer "1
  subtasks"). Read on the real ABC-7833: planning done, #198 (pricing) and #8 (architecture) in review, AC 1–4 tested
  in #198. ticket-workflow's table gains the row.
- **0.34.0 A subtask closed in Jira is done** (brought by the ABC-7775-billing session: "a Closed bug that was
  fixed under other tickets' PRs shows as 0/6, not as done"). ABC-7775, a bug, was fixed by billing #88 (ABC-7524)
  and #90 (ABC-7190); no branch or PR carries its key, QA closed it. The board read a subtask's steps only from its
  branch and PRs, never from Jira. Now a subtask whose own export says Closed, Done, Resolved, Won't do or Cancelled
  (words.ts's CLOSED, as the Stories view and the Jira card use) and that has no PR of its own open is done: every step,
  "closed in Jira", in the merged group, never active; its ACs follow (met, "not a test" for a QA proof). An open PR
  still says where it stands. The board does not follow the other tickets' PRs: Jira says the ticket is closed, which
  is what counts, and their keys are the other tickets'. The export's status is as fresh as its last jira-ticket sync.
  Read on the real ABC-7775: 6/6, AC 1 met. WORK.md needs no other shape; ticket-workflow's table gains the row.
- **0.35.0 A linked ticket's new status is told to the session** (notifying the session whenever linked dependency tickets change status). The Jira card already holds every ticket the
  story or a subtask links to, one step out, with its status. Now `notices.ts` (was `merges.ts`: one file and one timer
  for what the board tells the session) keeps those statuses from Jira read to Jira read; one that changed goes to
  Claude as the plugin's message, as a merged PR does: the key, title, old and new status, who moved it when the card's
  news says, and the link's words. The story and its subtasks are not told. The first read of a story only learns, so
  a reload or a pick tells no old move; a move while no session ran is not told. Jira is read every 2 minutes with
  answers cached 2 minutes, so a move reaches the session within about 4 (changed in 0.38.1: within about 45 s; a linked ticket's PR news within 20 minutes). Not yet seen live on a real move. WORK.md
  needs no other shape; the skill is unchanged.
- **0.36.0 A linked ticket's PRs and their deploy** (ABC-7833-pricing: ABC-7833 is blocked by ABC-7921, another team's
  ticket whose code goes in a repo we do not watch; AC 5 waits for its PR to merge and its deploy run on main to put it
  in dev, and Jira's status says so late or never; it ran its own 15-minute poller. The maintainer chose its a) and b)).
  The Jira read now asks GitHub, once per linked ticket, for PRs in any repo naming its key: one GraphQL search (state,
  branch, base, merge time in one answer). The search also finds PRs that only mention the key in their body
  (ABC-7921's search found ABC-7833's platform #362), so only a PR whose title or branch names the key is the ticket's.
  For a PR merged in the last 3 days it reads that repo's push runs on the PR's base; a run whose workflow's name says
  deploy, started after the merge, gives deploying, deployed (one ended green) or deploy failed. The card shows each
  PR under its open linked ticket; `notices.ts` tells an opened, merged, closed or reopened PR and a deploy that ends
  green or red, with the run's page when red. A ticket whose PRs GitHub did not answer keeps what was known, so a
  failed read never tells a PR again. The link's words now name both keys ("ABC-100 links ABC-200 as …"). Jira's half
  of `reader/real.ts` moved to `reader/jirahttp.ts`, to keep both under 300 lines. Not yet seen live on a real merge.
- **0.37.0 A check WORK.md declares** (ABC-7833-pricing's c). Manual post-merge checks outside Jira and GitHub previously needed disposable pollers. ABC-7833's AC 5 waits on three dev schema registry artifacts answering 404. A line `Check: <what> waits on <code> from <urls>`, anywhere in WORK.md,
  a bullet or not; the URLs go on in the lines right under it that hold nothing but URLs, since three long URLs
  never fit one wrapped line. `checks.ts` reads them every 15 minutes (the peer's own pace) with curl, not `$.http.fetch`, for its
  20-second limit: the registry is internal and off the VPN never answers. Each URL's code is kept in $.store under
  checks:<session id>, unlike the merge and linked-ticket notices, which only learn on a reload: a check runs every 15
  minutes and the mod reloads at every save here, so a change between the last read and a reload would be lost. A code
  that changed goes to Claude through `notices.ts`'s send (`wire.tell`); no answer is no change. The acceptance card
  shows each check under the ACs, and shows with no Acceptance table too. ticket-workflow gains the table row and the
  rule: write a check instead of a poller, delete it once the AC is met. Read on the real registry: 200, as the peer
  sees. The Jira card's row there now also names the linked PRs and the messages of 0.35.0 and 0.36.0. register.tsx's
  pick save became one line, to stay under 300.
- **0.37.1 A check is read every 2 minutes**, not 15 (shortened from 15 minutes because 15 minutes was too slow). 15 was the peer's poller's
  pace, copied. A GET with no credentials costs nothing next to the gh and Jira reads, and the step it waits on is
  told the moment it is seen, so the board reads checks at Jira's pace. Off the VPN a round still waits 20 s per URL,
  four at a time, and never overlaps the next one (`checks.running`).
- **0.37.2 A read asked for while one runs is followed by one more** (pr-watch-dev, 2026-10-13: on the dev board a
  press's result showed, the old state came back from a timer read that began before the press, then the result
  again). Here no press writes the board's data itself, so it never flickered back, but the same cause lost a read:
  `refresh()` and `refreshJira()` handed back the read under way, which began before the change. After a pick, the
  Jira card waited up to 2 minutes for the next Jira read; a planning step marked mid-read showed at the next local
  read, 10 s on (60 s with the pane closed). Now a read asked for meanwhile sets `again`, and one more read runs right
  after. A read for a story no longer pinned still drops its answer (the pin is this board's change counter, which
  the dev board builds in general). And "Starting KEY" held only while the board's data was not ok: start.ts's tick
  took the last story's board, still read, as the started one, and the pane showed it. Now both wait for the started
  key's own story. Tests hold the fake answers (`world.hold`) and fail without the fix.
- **0.37.3 No real names, no machine paths** (pr-watch-dev, 2026-10-13, adding sanitized `ticket-workflow` and `ticket-board` into `pr-watch` as optional plugins). Current files only; the history stays as it was.
  Real ticket keys, repos, services, a product and the author's name became made-up ones everywhere, this file too
  (ABC-, BIL-, PRC-, OPS-, XY- keys; acme-* repos; billing and pricing for the two services; "schema registry"). The
  mockups went: a real story's data in HTML and PNG (in the history). Paths: Claude Code's own folder is
  CLAUDE_CONFIG_DIR, else $HOME/.claude, for the jira-ticket skill's config.sh and the sessions folder, as the dev
  board does; the tickets folder with no pr-watch config is $HOME/tickets. plugin.json has no author;
  marketplace.json's owner is PR Watch.
- **0.37.4 SonarQube's bugs** (pr-watch-dev, 2026-10-23, fixing reported SonarQube issues).
  Each sort() of names has a compare function, the same order as before (code units, not the locale's). The reads
  nobody awaits (refresh, refreshJira) are marked with void: they catch their own errors.
- **0.37.5 SonarQube's last bugs** (pr-watch-dev, 2026-10-23, approved fixing external-input regexes and marking the rest won't fix). Number.NaN and Number.parseInt in place of the globals, the same values. The
  board's patterns read its own files (WORK.md, the tickets folder, paths): marked won't fix in SonarQube.
- **0.37.6 The board reads PR Watch's settings through prw** (pr-watch-dev, 2026-11-03, fixing ticketboard failing in separate terminals). The move to prw deleted jira-ticket's `config.sh`, so the
  tickets folder fell back to `~/tickets` and every session counted as away. The reader runs `~/.local/bin/prw config
  <key>`. The messages for a missing story or tickets folder name the folder searched. The `~/tickets` fallback stays.
- **0.37.7 Refresh reads Jira too** (pr-watch-dev, 2026-11-03, approved making Refresh sync Jira as well). Refresh asked GitHub and the local files only; the Jira card waited for its 2-minute timer and cache (changed in 0.38.1: the timer is a 30-second probe). Now Refresh also reads
  Jira at once, past the cache. The saved XML exports stay as they are: the jira-ticket skill fetches them.
- **0.41.0 A Jira change re-saves the story's exports** (pr-watch-dev, 2026-11-04, adding automatic Jira export syncing on auto-refresh, downloading only when Jira changes).
  The count is the 0.38.1 probe's answer, so there are no extra Jira calls. When a ticket of the story or a subtask
  changed, the board runs one `prw jira sync <story>`. Jira webhooks are out because they need a Jira admin and a public address, whereas a cheap check on every refresh fits. The board now writes the tickets folder through `prw jira sync` only.
- **0.38.0 a closed subtask is a row** (pr-watch-dev, 2026-11-05, showing closed subtasks alongside pending ones on API-8073 with dimmed status tones). On the Jira card each subtask, open or closed, is a row in subtask order: key (a link), title, status,
  assignee. The status word of a closed one keeps the dim tone (`statusTone`). A link under a closed subtask sits
  under it. Only closed links fold into the last line, and with none the line is gone. The card's counts ("4 open · 1
  blocked") are as before. This changes item 3 of 0.28.0 above. SPEC.md and the ticket-workflow skill's table of what
  the board reads say it too.
- **0.38.1 A Jira change shows within 45 s** (pr-watch-dev, 2026-11-05, optimizing Jira sync because a 2-minute interval was too slow). The Jira timer is a probe now, every 30 s. One search asks `updated` of the card's tickets and of the story's subtasks
  (`key in (…) OR parent = STORY`, `fields=updated`), asked every time, never from the cache and never written to it.
  The same keys and times as at the last read: nothing more runs. A time moved, a key more or fewer: one full read, past
  the cache. Why it was slow: the 2-minute timer met the 2-minute cache, which was written a second after the tick, so
  every other tick got the old answer and a change waited up to 4 minutes (dig of 2026-11-05, dev/topics/jira-read-speed.md).
  Worst delay: 30 s for the probe + about 15 s for the full read = 45 s, for a change made in Jira's page or by a
  teammate too. Kept: Refresh (`r`) is a full read past the cache; a pick and the first read, 3 s after start, use the
  cache. Two timed full reads stay, because the probe sees only Jira. Every 20th minute one, for a linked ticket's PRs on
  GitHub (the "PR merged" and "deploy ended" messages to Claude); and a card that failed asks again every 2 minutes, as its
  words say. A subtask new in Jira is not on the card after the read (the card's subtasks come from the story's saved
  export), so the probe then compares with its own last answer, not with the card, or it would read at every tick.
  Jira calls an hour, one story and one session: 120 probes + 6 changes x 21 + 3 timed reads x 21 = 309; before, 15 reads
  x 21 = 315. Over 6 changes an hour it passes 315; a busy hour of changes costs the reads, not the probes.
  Was (0.10.0, 0.35.0 and 0.37.7 above): Jira read in full every 2 minutes on a timer of its own, answers cached 2
  minutes; a Jira change showed within about 4 minutes (2 minutes of timer, 2 of cache).
- **0.38.2 The timed full read is every 4 minutes** (pr-watch-dev, 2026-11-05; the session that settled the topic asked
  for it, so a linked ticket's PR news comes as fast as before 0.38.1). Was: every 20 minutes (0.38.1), to keep Jira
  calls under 315 an hour. Now the 8th tick, every 4 minutes, reads in full instead of probing. Jira calls an hour, one
  story and one session: 105 probes + 15 timed reads x 21 + 6 changes x 21 = 546 (0.38.1: 309; before 0.38.1: 315).
  Accepted: Jira's points quota does not apply to API-token traffic ("API token-based traffic is not affected"), only the
  burst limits do (GET 100 a second per tenant); the board makes under 1 call a second.
- **0.39.0 A new comment is told to the session** (pr-watch-dev, 2026-11-05, notifying chat promptly when new PR comments arrive instead of needing manual nudges). A
  teammate's thread on a PR of the story reached the story's session 41 minutes late, only because PR Watch's fix session
  forwarded it. Now the board that already tells a merge tells a comment too: hooks/comments.ts (pure) decides, notices.ts's
  timer sends. Nothing new is asked of GitHub or Jira: `PR_QUERY` grows by the threads' text, the PR's conversation comments
  and its reviews (reader/says.ts sorts them), and the Jira comments are the card's events. Four kinds: review thread,
  conversation comment, review (asks for changes, or text over PR Watch's word limits: 4 for a comment review, 8 for an
  approval), Jira comment by someone else on the story or a subtask. Once per comment: the key of the last comment of a
  thread, so a reply is news again, kept in $.store `comments:<story>:<repo>` (500 at most; 0.43.0, was the session id). Left out: the PR author's own
  (PR Watch's posts carry that login), bots, hidden and resolved ones, one the author answered since, a replaced review, a
  closed or merged PR, a linked ticket's comment. The first read of a session with no store tells the open ones once, 8 at
  most, then "and N more"; the PR read and the Jira card come apart, so that is one message each. A session named plan- or
  build- is PR Watch's own and is told nothing: its fix session answers each PR (pr-watch DECISIONS: each PR gets a fix
  session of its own), so a board message would send two sessions to one comment. A hand-opened session is told, as the
  maintainer asked ("either way"). A board that only looks tells nothing. Differs from the pick: a CHANGES_REQUESTED review is
  told whatever its text (PR Watch's rule drops one of 4 words); a review the same person replaced by a later approval or
  change request is not.
- **0.40.0 A required check turning red or green, and a merged PR's deploy run, are told to the session** (pr-watch-dev, 2026-11-05, adding CI and stale-main notifications to ticketboard). A story's `test` sat pending over an hour and the session saw it only
  when asked; a red `Stale main` means main moved and the PR must be rebased at once. The board already read every check
  of the story's PRs and kept a count. Now hooks/checknews.ts (pure) decides and notices.ts's timer sends, the way comments
  do. Required is GitHub's own `isRequired` flag, never a name list (in the repo dug it was `test` and `Stale main`). `Stale
  main` (a commit status) and `stale-main` (a workflow job) are two checks; the key of the status adds main's sha7 from its
  words, so each move of main is told once. The head comes from the checks' own commit (`commits(last:1){commit{oid}}` in
  `PR_QUERY`), never from `gh pr list`'s headRefOid: the two answers are cached apart for 30 s, so a push between them paired
  a new head with old checks. `PR_QUERY` also asks the job link (`detailsUrl`, `targetUrl`) and a status's description; the
  `Pr` keeps `head`, `checks` and, for a PR merged in the last 3 days, `deploy` (reader/linked.ts `prState`, its repo's push
  runs on the base, asked once for a repo and base). None of it is drawn: the card is the same. Told: red, green and
  skipped (a skipped required check counts as green and says so) on an open PR; pending and cancelled never. One key per PR,
  head sha7, check and state, so a rerun that turns green is told, and a first green on a new head is told ("test on 5630c9f:
  green"); kept in $.store `ci:<session id>`, 500 at most. A deploy run on the base that started after the merge: green
  gives one message, failed gives one with the run's link, one still running none. The first read of a session with no
  store tells the red checks and the failed deploys and only learns the green ones, so a reload does not repeat "green"
  (the comment rule turned round). One message holds the lines of a read, 8 at most, then "and N more." A session named
  plan- or build- is told nothing (PR Watch's check session answers there), a board that only looks tells nothing, a closed
  or merged PR is told no checks. The board only tells; whether to rebase is the session's, and PR Watch's Auto-rebase can
  still race it on a ticket nobody claimed (`prw claim-ticket`).
- **0.42.0 A backoff, a Pause button and an auto-pause** (the dev chat, 2026-11-08, adding a pause button, exponential backoff, and auto-pause on idle reads). Each Jira probe or scheduled GitHub read that found
  nothing new doubled the wait before the next (30 s, 1 min, 2 min, up to 15 min); a change, or any press on the pane,
  brought it back to 30 s. After two hours with no change all reads stopped (Jira, GitHub, the local files, the WORK.md
  URL checks) and the status line said "Paused: nothing changed since HH:MM". A Pause / Resume button in the story
  card's head did the same by hand; Resume read once at once. The decisions are pure (`hooks/backoff.ts`). gh's cache
  lives just under the wait, so the 10 s local read does not ask GitHub between the scheduled ones. The Jira timer is a
  5 s clock with a due time; the 4-minute full read and the failed card's 2-minute retry count from the last full
  read. The two-hour auto-pause is gone since 0.45.0.
- **0.43.0 A /clear tells nothing again, and the name goes first** (the dev chat, 2026-11-08, ensuring session rename runs before everything else). In the ticket session ORD-728-orders a comment told on 11-05 came
  again after a /clear, and a plain `/rename` line ran after the comment turn. Comments and CI news are kept in $.store
  under `comments:<story key>:<repo>` and `ci:<story key>:<repo>`, not the session id (a /clear gives a new id); a list
  kept under the old session id moves over once. Two sessions on one story in one repo share the list. The name: a
  session already named right is not renamed (a lost `board.named` after a /clear or a reload ran `/rename` for nothing);
  the last name given is kept in $.store `title:<folder>`, and a /clear's SessionStart returns it as `sessionTitle` when
  the session has no title, so no `/rename` line shows up. When the board is not read yet at start (a first pick, an
  old-style name) the timer's `/rename` stays, and everything the plugin says to the session (comments, CI news,
  WORK.md checks, merges) waits for it: rename.ts `renameFirst`, and nothing is told while a pick, `/ticketboard KEY` or
  the open tool is under way.
- **0.44.0 The status line and the pause belong to a board that was opened** (the dev chat, 2026-11-08). Backoff messages and per-board pauses apply only inside sessions with an open ticketboard. The mod loads in every session, and every one backed off to the pause
  and showed "Paused: nothing changed since 03:47". Now `board.active` (state.ts `activate`) is false until the pane is shown
  (`/ticketboard`, the open tool, a drawn Pane) or a story is kept as the session's pick (`pick:<session id>`, found again
  after a resume). Until then: no status line, no closed-pane read, no Jira probe, no URL checks, no Jira read at start.
  Left on in every session: the first read (it finds the session's id and name) and the news it makes. Opening starts the
  quiet time and the Jira read. The pause is kept in $.store `paused:<session id>`, one per board; the shared `paused` and
  `changedAt` keys are not read any more, and another session's Pause no longer pauses this one. One message now holds a
  thread comment and a Jira comment that were first told together on opening, not two.
- **0.45.0 The refresh never stops, it backs off to 15 min and a change sets it back to 30 s** (the dev chat, 2026-11-09, keeping refresh running by backing off instead of pausing, resetting to 30 s when changes appear). The cause: 0.42.0's two-hour auto-pause on top of the backoff, so after
  a weekend the board knew nothing until a key was pressed. The auto-pause is deleted (`QUIET_MS`, `quiet`, the check in
  `pause.ts`). Jira and GitHub wait 30 s, 1, 2, 4, 8 min, then 15 min for good. The WORK.md URL checks, which ran every
  2 min forever, now wait 2, 4, 8 min, then 15 min. Any change found by any read (the scheduled GitHub read, the 10 s
  local read, the Jira probe or full read, a URL check whose code changed) sets Jira and GitHub back to 30 s and the URL
  checks to 2 min and pulls their next reads in; a press on the pane, opening it and Resume do the same. The Jira
  4-minute full read stays, so at the top wait every Jira tick is a full read, about 4 an hour. The Pause button stays
  as a hand stop; its record in `$.store` (`paused:<session id>`) carries `by: 'hand'`, and a record without it, left by
  the old auto-pause, is dropped on load, else every old session would stay stuck. The pause line reads "Paused by you
  at HH:MM". Test: `tests/backoff.test.ts` (both ladders, the reset by any reader, a day of quiet, the stored pause),
  `tests/pause.test.ts` (still asked after quiet and back to 30 s on a change, a hand pause, an old record dropped),
  `tests/checks.test.ts` (2, 4, 8, then reset). Live after dev/setup.sh: nothing, the mod reloads by itself once the
  main checkout has the commit.
- **0.45.1 PR Watch's start prompt names the session before its first turn** (pr-watch-dev, 2026-11-10: Start in my
  session opened with "Use the ticket-workflow skill: let's work on API-8086"; the name came 6 minutes late, as a
  `/rename` held until the turn ended). The prompt hook (`classic.UserPromptSubmit`) now also matches that exact form,
  as 0.26.2 does for a typed key, whatever its source (a command-line prompt has its own). With no read yet it awaits
  one read of the stories (about a second), then returns `sessionTitle`. Prompts in other words name nothing. Test:
  `tests/stories.test.ts` (the start form, with the board's data still null; other words).
- **0.46.0 The board's news reaches a busy session fresh, in the turn or once at idle** (pr-watch-dev, 2026-11-19: a
  session got "Stale main on 074fc08: green" and "test on 074fc08: green" after a 24-minute turn, because Claude Code
  queues `$.prompt.submit` until idle and the text was frozen when built). The maintainer's yes: 2026-11-19 00:36,
  "your picks on board prompt, just make it work better" (pick C of `dev/topics/board-prompt-stale.md`, both questions
  yes). Both steps shipped. Step 1: `turn.start` and `turn.complete` (a subagent's carries `agentId` and does not
  clear it) keep a busy flag; while a turn runs the news is held (`wire.tell` holds too), and at idle everything held
  goes as one message. The CI part is built when sent, from the board as it is then (`checkNews` on the current data,
  the last value wins), and its `ci:<story>:<repo>` key is marked told when sent, so a red then a green of one head
  tells only the green and a replaced head tells nothing. Step 2: `classic.PostToolBatch` returns the held news once as
  `additionalContext` (a list of strings, not one string) for the main conversation only (a subagent's `agent_id` gets
  nothing), and not while a `/rename` waits (`renameWaits` in `rename.ts`). The probe on Claude Code 2.1.329 (the types
  are from 2.1.296): `turn.start` fired and the batch's `additionalContext` reached the running turn, quoted by the
  model. Comments, merges and moves are still marked when built. Test: `tests/checknews.test.ts` (held until the turn's
  end, one message of two news, red then green, a replaced head, told in the turn and not again at idle, a subagent,
  a comment and a CI line in one message; the idle path is the existing red-check test).
- **0.46.1 The board moves to dev/ticketboard** (the dev chat, 2026-11-22, topic ticketboard-apart). It runs as before,
  from `dev/ticketboard/`; `prw-dev run setup ticketboard` points the skill link and the marketplace there and makes it live.
- **0.47.0 The reader is a program of its own** (2026-11-22, isolating ticketboard as a local standalone tool independent of `prw`; part 2 of the item). The Rust reader moves
  from `crates/features/ticketboard` to `dev/ticketboard/crates/ticketboard`, out of the PR Watch workspace, with its own
  `Cargo.lock` and `target/`. Its program is `ticketboard`, linked as `~/.local/bin/ticketboard` by `prw-dev run setup
  ticketboard`. It has no `prw` call and no `prw-core` or `prw-jira`. Git and gh run as commands. Jira is asked over
  HTTPS with the plain `~/.config/jira/credentials` (`JIRA_SITE`, `JIRA_EMAIL`, `JIRA_TOKEN`). The settings are
  `~/.config/ticketboard/config.json` (`tickets_dir`, default `~/tickets`, and `jira_site` for a login with no site). A
  story whose Jira ticket changed is saved again by the program itself, in its own tickets folder. `prw ticketboard` is
  gone from PR Watch, a removal on purpose (its usage test in `sessions.rs` went with it). Nothing calls the program
  yet: the hooks keep their `prw config` and `prw jira sync` calls until part 4. Tests: `tests/binary.rs` runs the
  program with no `prw` on `PATH`; the unit tests of `config`, `jiraapi`, `export` and `call`.
- **0.48.0 The hooks call the program** (part 5 of the item, 2026-11-22, isolating ticketboard from `prw`). The board reads through
  `~/.local/bin/ticketboard`, and the pane looks the same. `program.ts` makes one call for each read. The words are
  `probe`, `board`, `jira` and `jira-probe`, and the ask is one JSON argument. The engine starts the program itself
  with no shell between, because the program takes its parent as the Claude Code session. Exit 0 gives one JSON line.
  Any other exit throws the first line of stderr. The hooks make no `prw` call, and `facts.ts` and `jirasync.ts` are
  gone. A read of the board tells the program `fresh` and `keep_s`. `keep_s` is how long a GitHub answer is kept. It
  is 30 s, and it grows as the pace slows, or a slow pace would ask GitHub every 30 s. The program takes both in
  `Real::asked`. The 30 s probe is one `jira-probe` call, which saves the story's exports itself when they are due. The
  hooks keep the times last saved (`jiraSynced:<story>`) and the last try. The limits are 60 s for `board` and `jira`,
  and 30 s for `probe`. `jira-probe` has 120 s, since its save is in the call and had 120 s as `prw jira sync`. The
  tests' engine answers a run of the program with the TypeScript reader on the fixture, and `world.synced` replaces the
  `prw jira sync` runs. The TypeScript reader stays for those tests until part 7. The tests are `pane.test.ts` ("it asks
  the program which repo the folder is" and "a read asks the program for the board with the pick and the GitHub
  cache"), `jira-probe.test.ts`, and `asked_sets_fresh_and_the_gh_keep` in `src/tests/real.rs`. Live after `prw-dev
  run setup ticketboard`.
  Three things the review of this part found. (1) The hooks used to ask `prw config tickets_dir`, and the program reads
  only the board's own `~/.config/ticketboard/config.json`. So `prw-dev run setup ticketboard` moves PR Watch's
  `tickets_dir` there, once, when the board has none (tests in `devsetup/tests/ticketboard.rs`). (2) A save always
  reads the card again. A read that ran during the call saw the old exports, so it does not count (the test "a read
  that runs while the save is made does not stand in for the read after the save"). (3) The engine here answers with the
  TypeScript reader, so nothing tied the hooks' asks to the program's words. `tests/fixture/asks.js` holds one ask for
  each word. `program.test.ts` checks that the hooks' asks have its keys. The Rust crate runs the same asks through
  `tests/binary.rs` and `src/tests/jirasync.rs`. The first check found that `kept` was left out of the Jira probe's ask
  when nothing was kept, and now it says `null`.
  Two more things the next review found. (4) `tools/compare.mjs` always read `~/tickets`. It now reads `tickets_dir`
  from `~/.config/ticketboard/config.json` as the program does, until part 7 deletes it. (5) No test ran the hooks
  against a program that fails. The engine can now fail a word (`world.fails`, its first line on stderr) or have no
  program (`world.gone`). Three tests in `program.test.ts` say what the pane shows. A failed board shows its why. A
  failed Jira card shows its why. A missing program gives one log line and no board.

- **0.48.1 The TypeScript reader is gone** (part 7 of the item, 2026-11-22, isolating ticketboard from `prw`). The board has one reader, the
  program. `hooks/reader/` (17 files), `tools/compare.mjs`, `tools/fixture.mjs`, `tests/fakefacts.ts`,
  `tests/readkit.ts` and `tests/fixture/data.js` are deleted, with the five test files that called them
  (`reader-around`, `reader-snapshot`, `reader-story`, `reader-work`, `single`). The pane looks and works the same. Each
  deleted test has a twin in `crates/ticketboard`, checked by name first. Three had none and were ported, each red before
  green. They are the check head (`src/tests/ci.rs`), the open PR's checks and the merged PR's deploy run
  (`src/tests/subtask.rs`). The check found two more. The away board had no twin (`answer.rs`). The "key with
  no story" twin asserted less than the TypeScript test. Both now assert the same values. The deploy test needed to
  know what the fake was asked, so `Fake` keeps `push_asked`. The tests that stay lost only their reader cases:
  `sessions`, `checks`, `pure`, `comments`, `checknews` and `away`. The away layout test takes its board from the
  recording (`BOARDS['away, ABC-100']`). `check.sh` no longer runs `tools/fixture.mjs`. Live after `prw-dev run setup
  ticketboard`.

- **0.48.2 The program decides the board's news** (part 8 of the item, 2026-11-22, isolating ticketboard from `prw`). The CI news, the
  comments to answer and the merged PRs are decided in `crates/ticketboard/src/news.rs`, with the words and keys the
  hooks had. The board's JSON has `news`: `ci`, `comments`, `open` and `merged`. Each item is `{key, line}`, and
  `quiet: true` for a line a first read only learns (a green check). `ci` and `comments` are null for a session named
  `plan-` or `build-`, which is PR Watch's own. `ci` is also null while no PR has a head or a deploy. The Jira card has
  `comments`, the comments of someone else on the story and its subtasks. `hooks/checknews.ts` and `hooks/comments.ts`
  are gone, and so is `merges` of `notices.ts`. `notices.ts` keeps `unsaid`: the first read, the 8-line limit and the
  500 keys kept. A PR's `said`, `head`, `checks` and `deploy` left the board's JSON, because no hook reads them. The
  pane and the messages stay the same. One word differs: a PR that shows under two subtasks is told merged once, not
  once for each subtask. The pure tests have Rust twins in `src/tests/news.rs`, and the tests of the 8-line limit and the
  first read are `unsaid`'s in `notices.test.ts`. The merge rule, `mergesTold`, is tested there too. It tells a merge
  only for a PR seen open before. A board that was not read keeps what was open. The tests that run the engine stay, and
  compare whole messages. Part 8 was too big for one build, so the item is cut in four. Part 9 takes `moves` and `prNews`. Part
  10 takes `backoff.ts`. Part 11 takes the name rules and the counts. Live after `prw-dev run setup ticketboard`.

- **0.48.3 The program decides the Jira news** (part 9 of the item, 2026-11-22, isolating ticketboard from `prw`). A linked ticket's
  new status and what its PRs did are decided in `crates/ticketboard/src/moves.rs`, with the words and rules the hooks
  had. The new word is `ticketboard moves <folder> <ask>`. The folder is not read; it keeps the one call form of the
  hooks. The ask is `{"known": <the last known or null>, "card": <the Jira card or null>}` and the answer is one JSON
  line, `{"known", "said"}`. The program keeps no state: `known` goes out with the lines and comes back with the next
  card. The hook keeps it as it is, without reading it. `moves` and `prNews` are gone from `notices.ts`, and the notices
  tick asks the program when `jira.last` changes. A call is out at most once, so a second tick never asks with the same
  `known`. A call that fails keeps `known`, and the next card tells the change. The first read, another story's card and
  a ticket's first PRs only learn, as before. The pure tests have Rust twins in `src/tests/moves.rs`. The tests that run
  the engine stay and compare whole messages. The engine answers `moves` from the recording. For each world with a
  story picked, `boards.js` holds the lines `moves` says of its card when the default world's card was known. The
  engine's `known` is only the name of a world, so it tells from the default world only. A card that was not read
  leaves `known` as it was, as in the program. The hooks swallow a failed call. A world that has the story's card
  recorded but no lines to give says why in a line starting `test engine`. The test's expectation shows it. Two
  hook tests cover a failed Jira read and a failed `moves` call. The next card still tells the move. `pause.test.ts` counts the
  program's runs but `moves`, which asks nothing of the outside. Live after `prw-dev run setup ticketboard`: an older
  program has no `moves`, so nothing is told until then. Part 10 takes `backoff.ts`. Part 11 takes the name rules and the
  counts.

- **0.48.4 The program decides the pace** (part 10 of the item, 2026-11-22, isolating ticketboard from `prw`). The program now decides the waits between reads, how long gh's answers are kept, and what counts as a change. It is in `crates/ticketboard/src/pace.rs`, with the rules `hooks/backoff.ts` had (since 2026-11-09, refresh backs off instead of stopping and resets on changes). `backoff.ts` is gone. The new word is `ticketboard pace <folder> <ask>`, and it does not read the folder. The
  ask is `{"pace": {"github","jira","urls"} | null, "read": "github" | "jira" | "urls" | null, "changed": bool}`, in ms.
  The answer is one JSON line, `{"github","jira","urls"}`. With no pace, no reader or a change, all three go to their
  lowest (30 s, 30 s, 2 min). Otherwise only that reader's wait doubles, up to 15 min. The program keeps no state. The
  hooks send the waits they hold and keep the answer. One call is out at a time, so each asks with the latest waits. A
  call that fails keeps the waits as they were. A press does not wait for its call, but the read it causes does (`settled()` in `register.tsx` `read`), so it asks with the waits the press reset. With no waits from the program yet
  (0), no timer reads and the pane draws no countdown. The timers ask for the waits again every 30 s, so the reads start by themselves once the program has `pace` (no press needed). Opening the pane and Refresh still read. The `board` and `jira` asks take `wait_ms`, the
  hooks' GitHub wait, in place of `keep_s`. The program keeps gh's answers just under it, 30 s at least. The board's
  answer has a `sig`, the SHA-256 of all it shows but the time and the sessions. The hooks compare two reads by it, and
  hold no rule of what a change is. `hhmm` and `pausedLine` moved to `text.ts`, and `parsePause` to `pause.ts`. The pure
  tests have Rust twins in `src/tests/pace.rs` and `src/tests/answer.rs`. The test engine answers `pace` as `pace.rs`,
  line for line. Three hook tests cover a failed `pace` call, no pace at all and a read after a press that waits for a slow `pace`. `pause.test.ts` counts the program's
  runs but `moves` and `pace`, which ask nothing of the outside. Live after `prw-dev run setup ticketboard`. An older
  program has no `pace`, so the timers read nothing until then. After the setup an open pane reads again within 30 s. Part 11 takes the name rules and the counts.

- **0.48.5 The program decides the session's names** (part 11 of the item, 2026-11-22, isolating ticketboard from `prw`). Part 11 held three moves, so it is cut in three. They are the session's names (this one), the peers (part 12) and the counts (part 13).
  The program now decides every name the session may take. It is in `crates/ticketboard/src/names.rs`. The rules are the ones `hooks/rename.ts` had. A story's ticket number names the session, else its key, then the repo (from 2026-10-07, auto-rename to parent ticket number with a repo suffix). A session still named the old way takes the repo by itself (applying the updated suffix format). A typed `/ticket-workflow KEY` names it as its prompt is sent (2026-10-08, renaming immediately instead of waiting in queue).
  The board's answer has `names`, `{own, due, repo, keys}`. `own` is the shown story's name. `due` is the name a
  session still named the old way is due. `keys` gives each listed key's name, then each key of the shown story and its
  subtasks as `own`. The new word is `ticketboard name <folder> <ask>`, and it does not read the folder. The ask is
  `{"names": <the board's names> | null, "prompt": "...", "source": "user" | "cli" | null}`. The answer is one line,
  `{"name", "started"}`. A typed form, `/ticket-workflow [start] KEY`, counts only from the person (no source, "" or
  "user"). The start prompt PR Watch sends, `Use the <skill> skill: let's work on KEY`, counts from any source and sets
  `started`. Then the hook reads the stories once and asks again. The name is "" with no key or no repo. Else it is
  `keys[KEY]`, else `<KEY>-<repo>`.
  `sessionName`, `numberOf`, `oldNames`, `typedName` and `startKey` are gone from `rename.ts`. It keeps `/rename` and
  the title. `nameFor` asks the program and gives no name when the call fails or the program has no `name` word. The
  call waits 5 s at most, so no prompt waits longer. `keepPick` takes `names.own`, and `renameFirst` takes `names.due`.
  One edge moves. Start for a key typed in the Stories box follows the typed-command rule. The key of a subtask of the
  shown story names the session after the story (SPEC), where the subtask's key named it before. The test engine
  answers `name` as `names.rs`, line for line. Live after `prw-dev run setup ticketboard`. An older program has no
  `names` and no `name`, so no session is named until then. Parts 12 and 13 take the peers and the counts.

- **0.48.6 The program decides which session a message belongs to** (part 12 of the item, 2026-11-22, isolating ticketboard from `prw`). The program now says which session each message, notice and send belongs to. It is in `crates/ticketboard/src/peers.rs`.
  The rules are the five `hooks/peers.ts` had: `envelope`, `peerKey`, `noticeKey`, `noticeLine` and `isNotice`. They
  moved as they were. The new word is `ticketboard peer <folder> <ask>`, and it does not read the folder. The ask has the
  same four keys every time: `{"sessions": <the board's sessions>, "talks": [{"key", "last"}], "received": {"kind",
  "text"} | null, "sent": "<address>" | null}`. `talks` has one entry for each kept conversation, in the store's order,
  and `last` is the way of its last message (`"out"`, `"in"` or `""`). The answer is one JSON line, `{"key", "name",
  "notice", "text"}`. `key` is the conversation, and `""` means keep nothing. `notice` is null unless the text is a
  delivery notice. A notice goes to the session it names, else to the conversation last written to. A message of kind
  `peer` or `peer-send-message` goes to its sender, by address, then by name. A send goes to the session its address
  names.
  What stays in `peers.ts`: the conversations (`addMsg`, `closeConvo`, `setNotice`) and the words the board sends
  (`frame`, `closeNote`). `talk.ts` asks the program once for each delivery and each send of Claude's own. The call
  waits 5 s at most. A call that fails keeps nothing, and the delivery still goes on to Claude. The test engine answers
  `peer` as `peers.rs`, line for line, and the five old functions are its parts. The pure tests have Rust twins in
  `src/tests/peers.rs`. Two hook tests cover a notice that names no session and a program that fails `peer`. Each
  `addMsg` in `talk.ts` takes its time first, so two deliveries at once lose no message. Live after `prw-dev run setup
  ticketboard`. An older program has no `peer`, so the card keeps no message until then. Part 13 takes the counts.

- **0.48.7 The program decides the counts** (part 13 of the item, 2026-11-22, isolating ticketboard from `prw`). Every number a card's heading says now comes from the program, and the rows only draw it. It is in
  `crates/ticketboard/src/counts.rs`. The board's answer has a new field `counts`: `{"percent", "subtasks", "planned",
  "open_prs", "busy"}`. `percent` is the bar's share, rounded half up as `Math.round` did. `subtasks` is 0 when the story
  is its own only subtask, else the number of different keys. `planned` is the planning steps done. `open_prs` is the
  number of different PR links in the branches. `busy` is the sessions that are busy. `acceptance` has a new `summary`,
  the header's words (`5 drafted · 1 waiting`), moved as they were from `accSummary`. The Jira card has `open` and
  `blocked`, and each ticket has a `tone`, the colour of its status (`statusTone` moved to `Ticket::tone`). The subtasks
  in each group were already in `legend`, so the folded Subtasks heading draws that and has no new field.
  The rule: a count is the program's when the rows only make it to say a number. The length of a list the rows draw
  stays in the rows: the stories open and closed, `N closed`, `N ended`, `N on this Mac`, `N thread links` and `1–6 of
  14`. So does the count of URL checks on the acceptance card (`1 of 2 answer 200`), and so does `checkNews` in
  `hooks/checks.ts`. The hooks read those codes themselves, and the program would need a new word for them.
  `busy` is left out of the `sig`, as the sessions are. Else each busy or idle session would set the pace back to 30 s.
  An older program gives none of the new fields. Then a heading says no count, never `undefined`, `NaN` or 0, and
  `model.ts` types each field as optional. The rows lost `accSummary` and `AC_WORDS` (`next.ts`), `statusTone`
  (`jira.ts`), `GROUPS` (`subtasks.ts`) and the sums in `story.ts`, `stack.ts`, `sessions.ts` and `jira.ts`. The tests
  have Rust twins in `src/tests/counts.rs`. One hook test, `the rows draw the program's counts and count none
  themselves`, covers the rows. The recordings (`board.js`, `boards.js`) were made again. Live after `prw-dev run setup
  ticketboard`. Until then an open pane runs the new rows on the old program. Its headings say no count, and Jira's
  statuses have no colour.
- **0.48.8 A failed gh read keeps the last good answer** (2026-12-21, the dev chat: a failed read is no news, the row
  stays as the last good read left it). A gh read that fails or times out now answers the last gh answer kept in the
  temp folder, however old, instead of failing. Before, once the kept answer was older than 30 s, a failed read gave
  an empty PR list, and the row of a subtask with a PR said "to do", "coding" or "no branch yet" until the next good
  read. A forced read that fails keeps the old answer too. A good answer, an empty list too, still replaces the kept
  one, and a kept answer younger than the keep time is still used without asking. The first read of a branch that
  fails, with nothing kept yet, still gives an empty list. Jira keeps its rule: a failed Jira read shows its error and
  never an old answer. The cost: until the next good read, an old row looks fresh. It is in `cached_or_kept`
  (`crates/ticketboard/src/real.rs`), which only `Real::gh` uses.

- **0.48.9 A ticket whose news cannot be read fails the Jira card, and Jira is asked who you are once a run** (found by
  reading, 2026-12-21; no run showed it). The card reads each ticket's news with one call per ticket. When that call
  failed or timed out, the card came back good, with that ticket's news missing and too few new things. Marking it read
  then stored the ticket's `updated` time as seen, and those changes never showed. Now `news_of` and `read_news` in
  `crates/ticketboard/src/jira.rs` return the failed call's error, and the card fails with its why, as a failed ticket
  list does (0.48.0: a failed Jira card shows its why). A ticket with nothing after the time it was seen is still
  nothing new, and a good read gives the same card. `Real` keeps the account id for the run in a `OnceLock<String>`,
  set by the first good `GET /rest/api/3/myself`. One card read asked it once for the ticket list and once more for each
  ticket with news; now it asks once. A failed answer is not kept and is asked again. The fake fails a key's news when
  its events are the text `"fail"`. Live after `prw-dev run setup ticketboard`.
- **0.48.10 Dates go through chrono** (2026-12-21, the planner's item: the crate already has chrono, so its own
  calendar goes). `clock::parse`, `clock::stamp`, `ps_time` (`sessions.rs`) and the Jira card's "Oct 6" (`shown_at`)
  now read and write dates with chrono. `Civil` and its day arithmetic are gone, and so is the Jira card's own list of
  month names. `parse` still takes exactly `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ`, and a time it reads must stamp back
  to the same text. That check is needed because chrono's parse also takes a space or a sign before a number.
  Inputs that change: a day the month does not have (`2026-02-31`, or `Feb 31` for `ps_time`) was read as a day in
  March and is now no time. So, in `parse`, are an hour from 24, a minute or second from 60 and a sign in a number
  (`+026-01-01`), which the old code read. Neither Jira, gh nor `ps` writes such a text, so no answer of the board
  changes. Five leftovers went with it:
  `Work.todo` (its readers take the first of `todo_blocks`), `Bullet.loose`, `Story.used` and `Story.order`, which
  nothing read, `strings` and `text_of` in `moves.rs` (it uses `jirasync::times`), and `map_json` in `jirasync.rs`.
- **0.48.11 The board finds a test whose file path has a space, its git search ends after 60 seconds, and a held-message
  notice goes to the session it names** (found by reading, 2026-12-21; no run showed it). `Real::test_present`
  (`crates/ticketboard/src/real.rs`) lists the files that hold a test's class with `git grep -l` and searches each for
  the method. It split that list at every blank, so a file under a folder with a space in its name became two paths
  that matched nothing, and the test read as missing at every ask; it now splits the list by line. That search was the
  one git call with no time limit: `Git::read` (`crates/ticketboard/src/git.rs`) now goes through the new
  `process::read`, which holds the loop `process::run` had and also answers the exit codes a caller allows, so a git
  that hangs is killed after 60 seconds like every other git call of the board. A search that fails or times out
  still means unknown, never missing, and the answer is still kept for 24 hours under the commit's sha. `Git::run` and
  `Git::read` build their command in one place. `notice_key` (`crates/ticketboard/src/peers.rs`) gave a "held for
  approval" notice to the first session whose name was somewhere in it, so with sessions `tools` and `acme-tools` a
  notice about `acme-tools` could go to the row of `tools`; it now takes, of the names the notice holds, the longest.
  Live after `prw-dev run setup ticketboard`.
- **0.48.12 The ticket board loses two forwarders, a PR number read twice, an unread argument and two test-only parsers**
  (found by reading, 2026-12-21). `Real::key_prs` and `Real::jira_probe` (`crates/ticketboard/src/real.rs`) only
  called `prs_naming` and `probe`; their bodies moved in and both are gone. `Real::pr_info` read the PR's number out of
  its URL, while `GhPr.number` already held it from gh's `number` field, which `prs_for` asks for; it uses that number
  now. `pr_info` lost its first argument, which nobody read (the trait in `facts.rs`, `real.rs`, `fake.rs` and its caller
  in `subtask/prs.rs`). `JiraIssue::from_json` and `JiraEvent::from_json` in `facts.rs` were called only by the test
  fake; they moved to `fake.rs` as `Fake::issue_of` and `Fake::event_of`. Nothing a user sees changes.
- **0.48.13 The board's TypeScript passes tsc, and the landing checks it** (found by reading, 2026-12-22). tsc named three
  errors nobody saw: `prw-dev run check` read the settle mod only, and `check.sh` skipped the types in a fresh checkout.
  `hooks/tool.ts` now declares `mcp__ticketboard__open` beside the tool, because Claude Code's types list only the tools
  of the machine that wrote them. `tests/fixture/asks.d.ts` says what the `moves` ask holds. `prw-dev run check types`
  reads both mods, at each landing that changes a file of one of them (`ship/devchecks.rs`), and `check.sh` takes
  the repo's copy of the types where there are none. Nothing a user sees changes.
- **0.48.14 The board finds a test whose file or folder name has a non-ASCII letter, and keeps output with a bad byte**
  (found by reading, 2026-12-22; no run showed it). `Real::test_present` (`crates/ticketboard/src/real.rs`) now passes
  `-z` to `git grep -l` and splits the answer on NUL bytes instead of lines, so git does not quote or escape names with
  letters like `ü` and the second `git grep` finds the file. `drain` (`crates/ticketboard/src/process.rs`) now reads
  bytes and converts them with `String::from_utf8_lossy` instead of `read_to_string`, so one non-UTF-8 byte in a
  program's output no longer empties the whole answer. Live after `prw-dev run setup ticketboard`.
- **0.48.15 A failed subtask fetch leaves saved Jira files untouched** (found by reading, 2026-12-22; no run showed it).
  `Export::save` (`crates/ticketboard/src/export.rs`) used to write the story's XML file before fetching its subtasks,
  so a subtask fetch that failed or returned a non-XML page left a half-new set on disk. It now fetches the story and
  every subtask first, and writes the files only after all fetches succeed. Live after `prw-dev run setup ticketboard`.
- **0.48.16 The ticket board counts only the review comments it tells you about** (found by reading, 2026-12-21; no run
  showed it). `Review::of` (`crates/ticketboard/src/facts.rs`) used to count every unresolved review thread whose last
  comment was not the author's, even when `Says::all` left it out as a bot, hidden, or marker comment. It now builds
  `said` once from `Says::of(p).all()` and counts its `"thread"` entries for `comments`, leaving `threads` as every
  unresolved thread. Live after `prw-dev run setup ticketboard`.
- **0.48.17 A ticket board whose settings file cannot be read says so** (found by reading, 2026-12-22; no run showed
  it). `Config::read` (`crates/ticketboard/src/config.rs`) used to swallow read and JSON errors and fall back to the
  defaults, so a typo in `~/.config/ticketboard/config.json` made the board look in `~/tickets` and report missing
  story folders. It now returns `Result<Config, Error>` (missing or blank files still use the defaults; any other read
  error, invalid JSON, or non-object JSON fails with `Error::Config`), and `run` only fails the four calls that use the
  config (`probe`, `jira`, `jira-probe`, `board`). Live after `prw-dev run setup ticketboard`.
