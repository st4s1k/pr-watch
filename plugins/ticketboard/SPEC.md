# Ticket board: the ticket-workflow skill as a Claude Code mod

Built in a session opened in this folder, not in the pr-watch session: this is not
PR Watch's domain. The maintainer: "I wish ticket workflow was a mod as well, to see the progress of the ticket
implementation, also beautiful informative rich", then "I'm talking about ticket workflow skill as a mod", "I can be
implementing multiple subtasks for the same parent ticket in the same session", "separate responsibilities, the
devboard is for pr-watch development", "just create the thing I'll check it in terminal".

## Look

Built first to the v3 mockup (`mockups/calm2.py`, in the history: the folder was removed in 0.37.3, its data a real
story's). Earlier tries and why they were dropped: `ticketboard.html` (boxes everywhere: "kinda noisy"), `calm.html`
(steps "all jumbled, not formatted nicely, UI/UX best practices"). Rules the v3 follows and the build keeps:

- No boxes. Small dim labels and spacing.
- One story bar ("7 of 16 done") with a legend (handed over, in review, blocked); steps 1–6 collapse to "planning ✓"
  once WORK.md and its sections exist.
- Aligned columns with headers: SUBTASKS · STEPS · STATE. One row per subtask: a blue edge `▌` when active, `▸`/`▾`,
  key, title, six cells for steps 7–11 plus Merged (`▰` green done, blue now, `▱` dim to do) and `n/6`, then the state
  in a few words (amber when waiting or blocked, blue when running).
- A click on a row opens its steps under its own row, one per line: mark, step name in a fixed column, one fact
  (branch and base, todo count, tests, CI, PR, merge), then `next`.
- ACCEPTANCE grouped by state ("◐ AC 2–6 tests drafted in ABC-4273", "○ AC 1 … needs 0.1.60"), never one symbol per AC.
- NEXT and WAITS, one line each, on the card right under the story: what to do is read first (0.28.0). Buttons:
  WORK.md, PR (open the file or URL).
- The Jira card: what others changed since Mark read, then the tickets as a tree, each with its key, title, status
  and assignee. Every subtask is a row, in order, closed ones too (status dim, 0.38.0). The story's links are grouped
  under Jira's word for them, blockers first, the word said once. Closed links fold into the last line. Under an open
  linked ticket, its PRs in any repo, found by its key in the PR's title or branch: number, repo, title and one word,
  open, closed, merged, deploying, deployed or deploy failed (a deploy run, a push run on the PR's base whose
  workflow's name says deploy, started after the merge; followed for 3 days). With nothing new the card is one line
  ("nothing new · 4 open · 1 blocked") until its heading opens it.
- Every card folds (0.30.0). A click anywhere on its heading line folds it to that line, another opens it; a dim ▾
  (open) or ▸ (folded) before the title says so. No Show or Hide buttons. A button on the heading (Mark read, ▲ ▼)
  keeps its own click. A folded heading still says what the card holds ("61% · 11 of 18 steps", "2 merged · 1
  running", "4 open PRs"). Which cards are folded is kept for every session and past a reload; until the person
  chooses, every card is open but Jira and Sessions, which are one line while nothing in them needs the person.
- Fix from the mockup: a subtask with an open PR has Hand over ✓ (the mockup showed ○ next to "PR #152 opened").
- Colours from Claude Code's theme, one meaning each on every card: blue doing, amber waiting, red blocked or
  failed, green done, dim closed and the rest. Nothing moves unless something runs.

## Data

One reader, `ticketboard/hooks/reader/` (TypeScript, inside the mod since 0.20.0; it was `read.py`): it reads through
one `Facts` interface (git and gh by their commands, the files, Jira over HTTP) and gives the board as one answer; the
mod only draws it. Read only: never writes to GitHub, Jira, the tickets folder or any repo (its one write is its own gh
and Jira cache in the temp folder), except one `prw jira sync <story>` when the probe sees a ticket of the story or a
subtask change; that writes the tickets folder.

The reader is moving to `prw ticketboard`, in Rust, part by part (WORK.md, "Now"); part 1 is `prw ticketboard probe
<folder>`, which answers `{service, key, branch, away}` as the board's session start does today; part 2 reads the
story's subtask rows, acceptance, planning and branch chains from git and GitHub (no word calls it yet).
Part 3 reads the Jira card (`prw ticketboard jira <folder> <ask>`). It also runs the change probe with its save
(`jira-probe <folder> <ask>`). Each ask is one JSON argument. The plugin calls neither yet.

- The story: from the session's folder, the checked-out branch's ticket key (and other local branches' keys), its
  export `<KEY>.xml` under the tickets folder (`prw config tickets_dir`, else `$HOME/tickets`),
  the story folder and its `WORK.md`.
- **The contract:** WORK.md's shape belongs to the ticket-workflow skill; its section "What the ticket board reads"
  lists every element the reader parses. Change the skill and the board together (the maintainer, 2026-10-06:
  "ticketboard is tightly related to the ticket-workflow, you should work both in agreement and harmony, highly
  integrated"). 0.9.0: the `## Acceptance` table (AC, What, Proven by `Class#method`, In) gives each AC its state:
  met, tested, CI running, failing, test not found, drafted, untested, ignored. `NFR <name>` rows are listed apart; a
  Proven by in plain words (a one-time check, a code reading) follows its subtask's PR, marked "not a test".
- 0.9.5: the Branches card (was Stack) draws every open PR of the story, standalone or stacked, as one tree per repo
  rooted at that repo's default branch by its real name (the maintainer: "one ticket can have multiple stacks of
  branches", "I want to see the main branch name somewhere as the root").
- WORK.md as the ticket-workflow skill writes it (its SKILL.md, step 6): title, the
  subtask table, build order, `## Done` / `## In progress` / `## Todo` with per-subtask `### ABC-…` checklists,
  blockers, `AC n` in todo items.
- Steps per subtask follow the skill: 7 Branch, 8 Code, 9 Tests, 10 Verify, 11 Hand over, then Merged, inferred from
  facts: the branch exists locally or on origin; todo items checked; a PR open means Hand over ✓; merged means Merged
  ✓; CI from `gh pr checks`.
- Active subtasks: the checked-out branch and the ones named in `## In progress` (several at once).
- A ticket with no subtasks (no subtask table, none in its export: a task, a bug) is its own one subtask (0.33.0).
- A subtask closed in Jira (its export's status) with no PR of its own open is done, every step: "closed in Jira"
  (0.34.0, a bug fixed under other tickets' PRs).
- `gh` calls cached 30 s, at most one read at a time. Pane open: GitHub asked every 30 s with a countdown on the
  second line ("refresh in 23 s", the maintainer asked for it), local files every 10 s; Refresh asks GitHub and Jira at once, past their caches.

## Mod

- `/ticketboard` opens the pane; a status line `ABC-3654 · 7/16 · 4272 verifying · 4273 blocked`.
- Choosing a story (a pick in the Stories view, Follow branch, `/ticketboard KEY`, the open tool) renames the session
  with `/rename` to the ticket number its title starts with (`BIL-018:`, any `ABC-7:`), else to its Jira key, plus the
  repo: `BIL-018-billing`; once per name. A session still named the old way (`BIL-018`, the bare number of any
  story of the repo) takes the repo too, by itself; the board reads once at start for it, also with no story. A subtask key names it after its story.
- With no story on the branch, `/ticketboard` opens the Stories view. It lists the stories of local branches, then
  the repo's other story folders ("no branch yet"), and has a box for any ticket key. Choosing a story with no branch,
  typing a key, or `/ticketboard KEY` for a story with no folder or no branch, asks first. The pane asks, in place of
  the board, with three buttons: Cancel / Show the board only / Start the workflow. Start renames the session first,
  then runs `/ticket-workflow start KEY`, and shows the story, or "Starting KEY" until its export is saved.
- The Sessions card is one line while no conversation goes on ("14 on this Mac · 2 busy"). Its heading opens and
  shuts it, as every card's does. Open, it shows six sessions at a time, with ▲ ▼ and "1–6 of 14" in its title, and folds the ended
  conversations into "▸ N ended". As devboard's lists: a click in it selects it (blue edge), then the wheel over it and
  the arrow and page keys move it; a click anywhere else (another card, a gap, a margin), another button or Escape lets
  it go.
- A session is on the card only while it runs (0.31.0, one rule with PR Watch and the dev board): its process is
  there, is not stuck exiting or a zombie, and started when its file says. One row per session id, the one updated
  last. Two live sessions with one name are told apart by their folder ("BIL-013 · billing"), and in one folder by
  when each opened ("PRC-023 · opened 02:17"). The card's last line, dim, says how many closed terminals it hid
  ("16 closed terminals hidden: the terminal app keeps them until it quits"); no button clears them.
- A PR of the story that the board saw open and then sees merged is told to the session's Claude, once, as the
  plugin's message: `PR #353 in acme-platform (ABC-101: …) is merged into main. ABC-103 waited for it.`
- A ticket the story or a subtask links to in Jira (a blocker, any linked ticket), read with one status and later
  with another, is told the same way: `ABC-200 (Consumer of the revision) moved from In QA to Done, by qa.one.
  ABC-100 links ABC-200 as "relates to".` The story and its subtasks are not told: the workflow moves those itself.
  So is such a ticket's PR that opens, merges or closes, and a merged one's deploy that ends green or red:
  `ABC-200's PR #44 in acme-ledger (…) is merged into main, and its deploy run on main ended green. ABC-100 links
  ABC-200 as "relates to".`
- A ticket of the picked story that changed in Jira (the story, a subtask, a new subtask) re-saves the story's exports.
  The 30 s probe sees it, and the board runs one `prw jira sync <story>` in the repo. The times last synced are kept in
  $.store `jiraSynced:<story>` for every session, so a reload or a second session does not sync again. A failed sync
  tries again at the next change. A linked ticket's change runs no sync.
- A comment that waits for an answer is told the same way, once, as it is seen (within about 90 s): on an open PR of
  the story a review thread, a conversation comment, a review that asks for changes or has text (a comment review of
  5 words or more, an approval of 9 or more, as PR Watch counts them), and in Jira a comment by someone else on the story
  or a subtask. Not the PR author's own, a bot's, a hidden or resolved one, one the author answered since, or a linked
  ticket's. One message holds up to 8 comments, then "and N more." Each line names the PR (or ticket), the author, the
  file and line, the first 160 characters, and the thread or comment id with its link: `PR #152 in acme-invoices
  (ABC-102: …): review thread by rev.one on src/Invoice.kt:42: "Why null?" (thread PRRT_…, https://…)`. The keys told
  are kept in $.store per session, so a reload tells only new ones; a session with no store yet is told every open one
  once. A session named plan- or build- (PR Watch's own) is told nothing: PR Watch's fix session answers there.
- A required check of an open PR of the story that turns red, green or skipped on a head is told the same way, and so is
  a merged PR's deploy run on its base that ends green or failed, for 3 days after the merge. Required is GitHub's own flag.
  The line names the PR, repo, ticket, check, the head's sha7, the new state and, on red, the failed job's link: `PR #152 in
  acme-invoices (ABC-102: …): test on 1edced6: red (https://…)`. A red `Stale main` gives the status's own words and the
  PR's page. Once per check per head; the first read with no store tells the red ones and learns the green ones. Pending and
  cancelled are not told. Nothing on the card changes.
- A check WORK.md declares, `Check: AC 5 waits on 404 from <url>, <url>` (the URLs on that line or on the lines right
  under it that hold only URLs): the board GETs each URL with curl, no credentials, 20 s at most: 2 minutes after a change, then 4, 8 and every 15 minutes while no code changes (a changed code is a change for Jira and GitHub too). The
  acceptance card shows it ("○ AC 5  check: waits on 404 · 1 of 3 answer 404", ✓ once all do). Each URL's last code
  is kept in $.store for the session, so a reload or a resume compares with it. A code that changed is told:
  `WORK.md's check for AC 5: <url> answered 200, now 404. 1 of 3 answer 404.`, and `: the check is met.` once all
  do. No answer (a timeout, off the VPN) is no change; a URL's first code only learns.
- Runs only in interactive sessions in a git repo; anywhere else it does nothing (no command, no timers). All of the
  above is in a service repo, one whose name has a folder under the tickets folder. In any other repo (the
  architecture repo, say) `/ticketboard KEY` shows the story, read from the repo beside it that the story folder's
  first folder names (`tickets/acme-orders/…`); with no key it says to give one (0.32.0). There the board only
  shows, and names the session after its own repo (`ABC-4766-architecture`, 0.32.1): no tool, no Stories view, no
  start question, no merge notice, no planning step marked.
- Plugin folder `ticketboard/` (`ticketboard/tests/fixture/` holds a story folder as a fixture, made-up names).
- Built with the `create-mod` skill, in its TypeScript shape (0.16.0); how to work on it is in CLAUDE.md.

## Tests and install

- `./check.sh` in `ticketboard/`: the mod's tests (`claude plugin test`, stubs from the fixture), tsc, `claude plugin
  validate`, and the reader's tests.
- Installed by a link in Claude Code's skills folder: `skills/ticketboard` → `ticketboard/` (`ticketboard@skills-dir`,
  2026-10-07); every session reloads it by itself when the folder changes. The marketplace copy (`ticket-tools`) is
  uninstalled.
- This folder is its own git repo, local only.

What was decided while building, version by version: DECISIONS.md. What is being built now: WORK.md.
