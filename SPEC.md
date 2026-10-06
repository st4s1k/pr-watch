# Ticket board: the ticket-workflow skill as a Claude Code mod

Built in a session opened here (`cd ~/Workspace/ticket-board && claude`), not in the pr-watch session: this is not
PR Watch's domain. The maintainer: "I wish ticket workflow was a mod as well, to see the progress of the ticket
implementation, also beautiful informative rich", then "I'm talking about ticket workflow skill as a mod", "I can be
implementing multiple subtasks for the same parent ticket in the same session", "separate responsibilities, the
devboard is for pr-watch development", "just create the thing I'll check it in terminal".

## Look

Build to the v3 mockup: `mockups/calm2.py` (it renders `mockups/calm2.html` and `calm2.png`), collapsed and opened.
Earlier tries and why they were dropped: `ticketboard.html` (boxes everywhere: "kinda noisy"), `calm.html` (steps
"all jumbled, not formatted nicely, UI/UX best practices"). Rules the v3 follows and the build keeps:

- No boxes. Small dim labels and spacing.
- One story bar ("7 of 16 done") with a legend (handed over, in review, blocked); steps 1–6 collapse to "planning ✓"
  once WORK.md and its sections exist.
- Aligned columns with headers: SUBTASKS · STEPS · STATE. One row per subtask: a blue edge `▌` when active, `▸`/`▾`,
  key, title, six cells for steps 7–11 plus Merged (`▰` green done, blue now, `▱` dim to do) and `n/6`, then the state
  in a few words (amber when waiting or blocked, blue when running).
- A click on a row opens its steps under its own row, one per line: mark, step name in a fixed column, one fact
  (branch and base, todo count, tests, CI, PR, merge), then `next`.
- ACCEPTANCE grouped by state ("◐ AC 2–6 tests drafted in API-4273", "○ AC 1 … needs 0.1.60"), never one symbol per AC.
- NEXT and WAITS, one line each. Buttons: WORK.md, PR, Channels (open the file or URL).
- Fix from the mockup: a subtask with an open PR has Hand over ✓ (the mockup showed ○ next to "PR #152 opened").
- Colours from Claude Code's theme (green done, blue now, amber waiting or blocked, dim the rest); nothing moves
  unless something runs.

## Data

One reader, `read.py --json` (stdlib Python); the mod only draws. Read only: never writes to GitHub, Jira, the tickets
folder or any repo.

- The story: from the session's folder, the checked-out branch's ticket key (and other local branches' keys), its
  export `<KEY>.xml` under the tickets folder (`~/.claude/skills/open-channel/config.sh tickets_dir`), the story folder
  and its `WORK.md`.
- **The contract:** WORK.md's shape belongs to the ticket-workflow skill; its section "What the ticket board reads"
  lists every element read.py parses. Change the skill and the board together (the maintainer, 2026-10-06:
  "ticketboard is tightly related to the ticket-workflow, you should work both in agreement and harmony, highly
  integrated"). 0.9.0: the `## Acceptance` table (AC, What, Proven by `Class#method`, In) gives each AC its state:
  met, tested, CI running, failing, test not found, drafted, untested, ignored. `NFR <name>` rows are listed apart; a
  Proven by in plain words (a one-time check, a code reading) follows its subtask's PR, marked "not a test".
- 0.9.5: the Branches card (was Stack) draws every open PR of the story, standalone or stacked, as one tree per repo
  rooted at that repo's default branch by its real name (the maintainer: "one ticket can have multiple stacks of
  branches", "I want to see the main branch name somewhere as the root").
- WORK.md as the ticket-workflow skill writes it (`~/.claude/skills/ticket-workflow/SKILL.md`, step 6): title, the
  subtask table, build order, `## Done` / `## In progress` / `## Todo` with per-subtask `### API-…` checklists,
  blockers, `AC n` in todo items.
- Steps per subtask follow the skill: 7 Branch, 8 Code, 9 Tests, 10 Verify, 11 Hand over, then Merged, inferred from
  facts: the branch exists locally or on origin; todo items checked; a PR open means Hand over ✓; merged means Merged
  ✓; CI from `gh pr checks`.
- Active subtasks: the checked-out branch and the ones named in `## In progress` (several at once).
- Channels in the story folder: name, sides, last message time, anything unanswered.
- `gh` calls cached 30 s, at most one read at a time. Pane open: GitHub asked every 30 s with a countdown on the
  second line ("refresh in 23 s", the maintainer asked for it), local files every 10 s; Refresh asks at once.

## Mod

- `/ticketboard` opens the pane; a status line `API-3654 · 7/16 · 4272 verifying · 4273 blocked`.
- Runs only in interactive sessions whose folder has a branch with a ticket that has a story folder; anywhere else it
  does nothing (no command, no timers).
- Plugin folder `ticketboard/` (started: `ticketboard/tests/fixture/` holds API-3654's folder as a fixture, names
  kept); a local marketplace here, `.claude-plugin/marketplace.json`, name `ticket-tools`.
- Build with the `create-mod` skill.

## Tests and install

- `claude plugin test` with stubbed `process.run` from the fixture: collapsed and opened at 80 and 95 columns, every
  line fits, steps inferred from facts, two active subtasks, a blocked one, ACs grouped. A test for `read.py` on the
  fixture.
- Install at user scope: `claude plugin marketplace add ~/Workspace/ticket-board --scope user`, then
  `claude plugin install ticketboard@ticket-tools --scope user`; version 0.1.0. The maintainer checks it in an orders
  session with `/reload-plugins`, then `/ticketboard`.
- This folder is its own git repo, local only.

## Decided while building (0.1.0)

The spec check found three gaps; the maintainer moved on, so these defaults were built. Each is one place to change.

- **Other repo, draft.** A subtask whose Where names another repo (platform) is read there, through the channel's
  participant path: a branch and an open PR there count. A `draft-API-n/` folder (or a `**Drafted` line) counts as
  Code and Tests done, Branch not cut. Fixture: 4271 is 5/6, 4273 is 2/6.
- **Bar, active, blocked.** The bar counts steps (3 subtasks × 6 = 18), the same cells as the rows; done steps take
  their row's colour. Active follows the rule above (4271 and 4272 in the fixture, not the mockup's 4273). "Blocked"
  only when WORK.md's blocker section names the subtask; a drafted subtask that waits for a PR or a release is
  "waiting" (amber).
- **Verify and CI.** Verify is the local build (done once a PR exists, or its box is ticked). CI goes on the Hand
  over line: Hand over is done when the PR is open and CI is green, blue while CI runs, red when it fails.
- **Opened by the skill.** The mod adds a tool, `mcp__ticketboard__open {key}`; the ticket-workflow skill calls it when
  a ticket starts or resumes. So the mod runs in any interactive session in a service repo (its name has a folder under
  the tickets folder), not only on a ticket branch; timers read only once a story is found. Opened by the tool, the
  pane shows only in a terminal of 144 columns or more (110 once opened by hand); narrower, a toast says
  `/ticketboard`. Before WORK.md exists the board shows the planning steps 1–6 from the folder.
- **0.2.0 look** (the maintainer: "please make a better UI something more modern"), still no boxes: a gradient story
  bar with its percentage, a segmented six-step track per subtask, a dot and a word for the state with the PR in its
  own column, rows light up under the pointer, opened steps as a small tree, keycap buttons (w, p, c, r). Spinners
  only on what runs (CI running, a GitHub refresh). Text-only fallback on Desktop.
- **0.3.0 cards** (the maintainer: "would be nice to have some structure inside, cards, padding around the edges"):
  this replaces the "no boxes" rule above. Rounded dim cards for story, planning, subtasks, acceptance and next, two
  columns of padding at the pane's edge, one row between cards, the buttons under them.
- **0.4.0 PRs and stack** (the maintainer: "I wish I could click on each pr next to the subtask", "if the story
  branches have a chain structure I want to see it as well"): each subtask lists every PR it has, its own and the
  follow-ups on `feature/API-n-<suffix>`, open or merged (one `gh pr list --search head:<branch>`), as clickable
  numbers in its row and as lines with title and CI when opened. No story-wide PR button. A Stack card draws the
  chain of open PRs based on other branches, followed through each PR's base down to main, other stories' PRs dim.
- **0.5.0 reviews** (the maintainer: "I also want to see if there are required CI failures, approves, and
  unaddressed comments in my PRs"): one GraphQL query per open PR gives its checks (which are required), reviews and
  unresolved threads. Only a required check failing (or a hand-started test run) makes CI red; a check that is not
  required is noted as "optional failed". A PR's word, worst first: CI failed, changes asked, N comments (unresolved,
  last word not the author's), CI running, approved, waits review. Each PR number carries a dot in that colour; the
  Next card has "Needs you" and "Approved" lines with clickable numbers.
- **0.6.0 channels** (the maintainer: "ticket board should list joined channels in current session"): a Channels card
  lists the channels this session joined, opened or wrote to, spotted in its transcript at load and in its tool calls
  and prompts since (`/open-channel join <name> [alias]`, the Skill tool, a Monitor on a channel file, a write to
  one); names resolve through the open-channel registry. Each row: the name (opens the file), the sides with this
  session's own in full colour, the last message, and "N new for you" since this side last wrote (or nothing new,
  you left, closed). The story folder's channels not joined follow, dim.
- **0.7.0 watching and rejoin** (the maintainer: "why does it show that I'm connected to the channel when I'm not",
  "can there be a button to rejoin? or even better automatically join?", "auto join toggle off by default"): a joined
  channel shows "watching" only while this session's own watch runs (a process under its Claude process whose command
  names the file); else "not watching" and a rejoin button, which runs `/open-channel join <name> <side>` with
  `$.command.run` (a plugin's prompt may not start with "/"). The "a: auto-rejoin" toggle, off by default and kept in
  `$.store` for every session, rejoins by itself every channel joined in this session that is still open and not
  watched, at most once per channel every 10 minutes (0.7.2: the earlier "checked-out work and a waiting message"
  rule is gone; the maintainer: "autorejoin doesn't seem to work").
- **0.8.0 sessions** (HANDOVER-sessions.md, from the pr-watch session; the maintainer: "connect two sessions via
  ticketboard UI, without channels"): a Sessions card lists the other live interactive Claude sessions on this Mac
  (`~/.claude/sessions/<pid>.json`; not headless, not "review …", not under PR Watch's state folder), this story's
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
  the main read (a cold Jira is ~15 s); answers cached 2 minutes. "seen" is kept in `$.store` for every session. The
  status line adds "N new on Jira". A Slack card lists the thread links in WORK.md, SLACK-*.md and JIRA-*.md with their
  file; reading replies needs a Slack token, the maintainer's call.
- **The branch decides the story, a pick overrides it** (2026-10-06): by default the board follows the branch checked
  out in the session's folder. The first fix for "API-013 shows API-018's board" was one session per worktree, with a
  0.11.0 worktrees view; the maintainer dropped it the same day: "I don't like worktrees, cause they open new intellij
  idea instances with no sessions and configs may be off".
- **0.12.0 stories view** (the maintainer: "I want to see in the same manner parent tickets that are in this repo, and
  view ticketboard for the selected one, the default should be the current branch"): `s: stories` replaces the
  worktrees view. One row per story folder under `tickets/<service>/` (any depth; epics, subtasks, `_…` and
  `no-ticket/` left out): key and Jira title, "this branch" and the other sessions sitting on its branches, the Jira
  status as last synced (Blocked amber). Order: the branch's story, then the most recently committed branches, then
  the newest key; closed ones fold into "▸ N closed". A press pins that story for this session (the 0.1.0 pin: it ends
  when another story's branch is checked out); pressing the branch's own story, or `c: back to branch`, follows the
  branch again. A pick with no board keeps the old one and says why. With no story on the branch, `/ticketboard`
  opens on the list.
- **0.13.0 Jira card, readable** (the maintainer, on the 0.10.0 card: "I don't understand this jira board", "don't
  understand it UX-wise"; the redesign shown and approved): the header names the story, "N new · mark read" (was
  "seen"). Two parts under their own headings. NEW SINCE YOU LAST LOOKED: what others changed, one line each (key, the
  change in plain words, who, the time today or the day before), newest last, the 8 newest with "+N earlier" above, so
  the count matches; your own changes and comments are left out; one field changed several times in a row by one person
  within 10 minutes is one line from the first value to the last (there and back lists every stop); "assigned to you".
  TICKETS: story, open subtasks, linked tickets with status (Blocked amber) and assignee ("you", "nobody"); closed ones
  fold into "N closed" with their keys as links.
- **0.14.0 one key, several repos** (the maintainer: "there are branches related to the same ticket but in different
  projects, how shall we represent them?", then "it can have suffixes"; the proposal shown and approved): no list of
  branches in WORK.md. `Where` names every repo, home first (`trading, platform`); a later word that is no repo beside
  this one is a note. One row per repo (`API-4546` for trading, `API-4546@platform`), the repo before the title, each with
  its own steps and PR; only the home row takes the blocker, drafts and In progress notes; a Todo heading naming a
  repo is that repo's. In each repo the subtask's branch is `feature/KEY`, else a suffixed or other stem carrying the
  key (`feature/KEY-x`, `fix/KEY`), else its first PR's. `push only after platform #358 merges` names the repo. The
  Branches card keys nodes by repo and branch (the same name in two repos). "Not listed" in the Next card: a branch
  with a story key in a repo beside this one that no row reads, found from each `.git` folder (~50 ms, no git process).
- **0.15.0 stories of the local branches; a pick holds** (the maintainer: "by stories in the repo, I mean local
  branches, may belong to different stories, I have two sessions API-018 and API-013 in billing repo, I want to be
  able to switch ticketboard view to API-013 in the API-013 session from that page", "it was just an example"): this
  replaces 0.12.0's list of every story folder. One row per story of a local branch (a subtask's export leads to its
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
- **0.16.1 branches card, clearer** (the maintainer: "would be nice to have a separation between branches, or coloring,
  blue for main, it's unclear a bit when you look at it the first time"): the default branch at each tree's root is
  blue, the repo before it stays plain, and a blank line parts one repo's tree from the next.
- **0.17.0 the pick is kept; every repo named** (the maintainer: "it would be nice to persist the state of the opened
  story, it resets to branch by default"; "if we have multiple repos involved, mention the name of the repo always in
  stack"): a story picked in the Stories view, by `/ticketboard KEY` or by the tool is kept in `$.store` under
  `pick:<session id>` (read.py's `me`, now in a no-board answer too) and read again after the module's first read, so a
  reload (every merge into the linked folder) or a resume shows it; "back to branch" keeps ''. The branches card names
  every tree's repo, this one's too, whenever it holds more than one.
- **0.18.0 every repo with the key is read** (the maintainer: "don't understand why API-013 new branches are displayed
  like this", "the ticket is in pending and the subtask too, but the ticketboard shows 100% green", then yes to the
  fix): the "Not listed" line is gone. A subtask gets a row in every repo beside this one with a branch carrying its
  key, after the repos its Where names, named by what the repo's name adds (`acme-platform` beside
  `acme-billing`: platform). API-013: API-3853's architecture #5 and platform #359 show, the bar 41/42.
- **0.19.0 Jira tickets as a tree** (the maintainer: "in API-018 it's unclear what's up with so many tickets", "would
  like to see tickets and subtasks displayed in a tree", then yes to the mockup and to leaving roadmap moves out): the
  story; its open subtasks, each with the tickets it links; the closed subtasks folded into one line; then the story's
  links, each after Jira's own word for it, read from the linking side ("implements JS-18", "blocked by API-3326"). A
  linked ticket's news is its status, assignee and comments only: another team's field moves (Rank, Roadmap) are left
  out. read.py keeps each link's words (`how`) and where a ticket hangs (`via`); no extra Jira calls.
- **Status line** reads `⚠ ticketboard: API-3654 · 11/18 · 4271 waits merge · …`: Claude Code adds the `⚠` and name.
