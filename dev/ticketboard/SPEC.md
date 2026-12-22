# Ticket board: the ticket-workflow skill as a Claude Code mod

Built in a session opened in this folder, not in the pr-watch session: this is not
PR Watch's domain. On 2026-10-07, the maintainer asked for an informative, rich ticket-workflow mod tracking progress and multi-subtask work in the terminal, separate from PR Watch's devboard.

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
- ACCEPTANCE grouped by state ("◐ AC 2–6 tests drafted in ABC-7412", "○ AC 1 … needs 0.4.20"), never one symbol per AC.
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

One reader: the program `ticketboard` (Rust, the crate `crates/ticketboard`, out of the PR Watch workspace). It reads
through one `Facts` trait (git and gh by their commands, the files, Jira over HTTP). It gives the board as one answer,
and the mod only draws it. Its words are `probe <folder>`, `board <folder> <ask>`, `jira <folder> <ask>`,
`jira-probe <folder> <ask>`, `moves <folder> <ask>` (the Jira news of a card: `{known, card}` in, `{known, said}`
out), `pace <folder> <ask>` (the waits between reads: `{pace, read, changed}` in, the three waits out) and
`name <folder> <ask>` (what a prompt names the session: `{names, prompt, source}` in, `{name, started}` out).
The word `peer <folder> <ask>` says which session a message, a notice or a send belongs to: `{sessions, talks,
received, sent}` in, `{key, name, notice, text}` out. The board's answer has a `sig`, a hash of what it shows but the time and the
sessions. It has `names` too, what the session may be called (`own`, `due`, `repo` and `keys`). It has `counts` too,
every number a heading says (`percent`, `subtasks`, `planned`, `open_prs` and `busy`), and `acceptance.summary`, the
acceptance header's words. The Jira card has `open` and `blocked`, and each of its tickets a `tone`, the colour of its
status. The mod draws them and counts none. Each ask is one JSON argument. The program is read only. It never writes to GitHub, Jira,
the tickets folder or any repo, except its own gh and Jira cache in the temp folder. One save is the exception.
`jira-probe` saves the story's Jira exports when the probe sees a ticket of the story or a subtask change, and that
writes the tickets folder.

The TypeScript reader (`hooks/reader/`, inside the mod since 0.20.0; it was `read.py`) went in part 7. The plugin's
tests answer from what the program recorded in the made-up worlds of `tests/fixture/scenarios.json` (`board.js` and
`boards.js`, which the program's tests write with `UPDATE_FIXTURE=1`; `boards.js` holds one world whole and of each only
what differs from it, and `worlds.ts` puts them together).

- The story: from the session's folder, the checked-out branch's ticket key (and other local branches' keys), its
  export `<KEY>.xml` under the tickets folder (`tickets_dir` of `~/.config/ticketboard/config.json`, else `~/tickets`),
  the story folder and its `WORK.md`.
- **The contract:** WORK.md's shape belongs to the ticket-workflow skill; the section "What the board reads in
  WORK.md" below lists every element the reader parses. Change the skill and the board together (requested on 2026-10-06 so ticketboard and `ticket-workflow` stay tightly aligned). 0.9.0: the `## Acceptance` table (AC, What, Proven by `Class#method`, In) gives each AC its state:
  met, tested, CI running, failing, test not found, drafted, untested, ignored. `NFR <name>` rows are listed apart; a
  Proven by in plain words (a one-time check, a code reading) follows its subtask's PR, marked "not a test".
- 0.9.5: the Branches card (was Stack) draws every open PR of the story, standalone or stacked, as one tree per repo
  rooted at that repo's default branch by its real name (requested so multiple branch stacks show the real default branch root).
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
  second line ("refresh in 23 s"). The maintainer asked for this countdown. Local files are checked every 10 s; Refresh asks GitHub and Jira at once, past their caches.

### What the board reads in WORK.md

The ticket board (a Claude Code plugin, `/ticketboard` in a session) draws the story from `WORK.md` and the
folder. The ticket-workflow skill owns the shape; the board's reader (`crates/ticketboard/src/work.rs`) parses exactly
this. **Change one, change the other in the same change**, and say so in the reply.

The board also starts this skill, one way only: its Stories view runs `/ticket-workflow start KEY` once the person
confirms (see "Started from the board" at the top of the skill). A story folder without a local branch shows there as "no branch
yet", so a saved export is enough for a story to be listed.

| In `WORK.md` or the folder | The board shows |
|---|---|
| the branch checked out in the session's own folder (`feature/KEY…`) | which story: the one holding that key, until another is picked in the stories view (step 7) |
| the story folder's first folder under the tickets folder (`tickets/<service>/…`) | outside a service repo (the architecture repo, say), `/ticketboard KEY` reads the story from that service's repo beside it and shows it; the session is named after its own repo (`<CODE>-architecture`) |
| the repo's local branches; each key's story folder (`KEY.xml`, a subtask's export sitting in its story's folder) | the stories view: one row per story of a local branch, its branches under it, title, Jira status, closed ones folded; branches whose key has no export: "No story folder" |
| a session's name carrying a story's key, a subtask's key or its code (`<CODE>`) | that session listed on that story in the stories view, whatever branch the shared folder is on |
| H1 `# KEY — CODE: title`, the line under it (`Story · …`) | the header: key, code, title, kind; a chosen story renames the session to CODE, else KEY, plus the repo (`<CODE>-<repo>`) |
| the subtask table (`Subtask`, `Title`, …, `Where`); `Where` starting with the repos, home first (`service-a, service-b`) | one row per repo, each read in its repo: `feature/KEY` and `feature/KEY-<suffix>`, their PRs |
| a branch with a subtask's key in any repo beside this one, named in `Where` or not | that repo's own row for the subtask, after the ones `Where` names (0.18.0) |
| no subtask table and no subtasks in the export (a task, a bug) | the ticket is its own one subtask: its `feature/KEY` branch and PRs, in every repo, make its rows; an Acceptance row's `In` is the ticket's key; planning is over once its branch exists (0.33.0) |
| a subtask's own export `<status>` Closed, Done, Resolved, Won't do or Cancelled (keep it synced with the jira-ticket skill) | with no PR of its own open: done, every step, "closed in Jira"; its ACs met. A bug fixed under other tickets' PRs needs nothing else in `WORK.md` (0.34.0) |
| `## Build order`, lines `1. **KEY** …` | row order; on old files without an Acceptance table, the ACs a line names |
| `## Blocker …` (`none` = no blocker): a bullet starting with a subtask key; `(blocked on #N)` on its Todo heading | blocked, the reason, the blocker text under the opened steps |
| `## Stack` with `#N \`feature/KEY\`` | "after #N merges" |
| `## Done` checkboxes; `BRIEFING.md`; the XML exports; the check-architecture, check-reference or ticket-briefing skill loaded in a session while the story is shown | planning steps 1–6; Next leaves out the brief, and a brief not written shows "skipped" once a later step is done |
| `## In progress` bullets `- **KEY**: …` | active subtasks; PR numbers; test counts (`full reactor run green: N tests`) |
| `## Todo`: `### KEY (…), branch \`feature/KEY\` from \`base\`` with `- [ ]` items; a heading naming one of `Where`'s other repos belongs to that repo's row | steps 7–11 from the items, the base, the next item |
| in a Todo block: `**Drafted:**` (or `draft-KEY/`), `push only after #N merges` (a PR in another repo: `push only after service-b #N merges`), `X → Y once released` | drafted, and what it waits on |
| `## Acceptance` table (above) | each AC's state |
| `## Hand-over <name>` (the Settle section: a session's note to its next chat) | nothing: the board ignores it; keep it free of the rows above |
| `Check: <AC> waits on <code> from <url>, …` in `WORK.md` (the URLs on that line or on the lines right under it) | the acceptance card: how many URLs answer the code; read every 2 minutes; a URL whose code changes is told to the session (0.37.0, 2 minutes since 0.37.1) |
| Slack thread links (`https://….slack.com/archives/…`) in `WORK.md`, `SLACK-*.md`, `JIRA-*.md` | the Slack card: each link with its file and the words beside it; keep the words saying what the thread is |
| the story and subtask keys (H1, subtask table) | the Jira card, read from Jira itself: the tickets as a tree (story, every subtask in order with its status, closed ones too; linked tickets under Jira's own link words, each over its PRs in any repo and their deploy; the closed linked tickets folded into the last line), and what is new (a linked ticket's status, assignee and comments only); a linked ticket's new status, a PR of it that opens, merges or closes, and its deploy ending green or red are told to the session (0.35.0, 0.36.0) |

## Mod

- `/ticketboard` opens the pane; a status line `ABC-7080 · 7/16 · 7409 verifying · 7412 blocked`.
- Choosing a story (a pick in the Stories view, Follow branch, `/ticketboard KEY`, the open tool) renames the session
  with `/rename` to the ticket number its title starts with (`BIL-641:`, any `ABC-7:`), else to its Jira key, plus the
  repo: `BIL-641-billing`; once per name. A session still named the old way (`BIL-641`, the bare number of any
  story of the repo) takes the repo too, by itself; the board reads once at start for it, also with no story. A subtask key names it after its story.
  The program decides each name (`names.rs`); the hooks only run `/rename` and set the title.
- With no story on the branch, `/ticketboard` opens the Stories view. It lists the stories of local branches, then
  the repo's other story folders ("no branch yet"), and has a box for any ticket key. Choosing a story with no branch,
  typing a key, or `/ticketboard KEY` for a story with no folder or no branch, asks first. The pane asks, in place of
  the board, with three buttons: Cancel / Show the board only / Start the workflow. Start renames the session first,
  then runs `/ticket-workflow start KEY`, and shows the story, or "Starting KEY" until its export is saved.
- The Sessions card is one line while no conversation goes on ("14 on this Mac · 2 busy"). Its heading opens and
  shuts it, as every card's does. Open, it shows six sessions at a time, with ▲ ▼ and "1–6 of 14" in its title, and folds the ended
  conversations into "▸ N ended". As devboard's lists: a click in it selects it (blue edge), then the wheel over it and
  the arrow and page keys move it; a click anywhere else (another card, a gap, a margin), another button or Escape lets
  it go. The program decides which session a message, a notice or a send belongs to (`peer`); the hooks keep the
  conversations.
- A session is on the card only while it runs (0.31.0, one rule with PR Watch and the dev board): its process is
  there, is not stuck exiting or a zombie, and started when its file says. One row per session id, the one updated
  last. Two live sessions with one name are told apart by their folder ("BIL-637 · billing"), and in one folder by
  when each opened ("PRC-652 · opened 02:17"). The card's last line, dim, says how many closed terminals it hid
  ("16 closed terminals hidden: the terminal app keeps them until it quits"); no button clears them.
- A PR of the story that the board saw open and then sees merged is told to the session's Claude, once, as the
  plugin's message: `PR #353 in acme-platform (ABC-101: …) is merged into main. ABC-103 waited for it.`
- A ticket the story or a subtask links to in Jira (a blocker, any linked ticket), read with one status and later
  with another, is told the same way: `ABC-200 (Template of the language) moved from In QA to Done, by qa.one.
  ABC-100 links ABC-200 as "relates to".` The story and its subtasks are not told: the workflow moves those itself.
  So is such a ticket's PR that opens, merges or closes, and a merged one's deploy that ends green or red:
  `ABC-200's PR #44 in acme-ledger (…) is merged into main, and its deploy run on main ended green. ABC-100 links
  ABC-200 as "relates to".`
- A ticket of the picked story that changed in Jira (the story, a subtask, a new subtask) re-saves the story's exports.
  The 30 s probe sees it, and the program's `jira-probe` saves the exports itself, in the same call, with no
  `prw jira sync`. The times last saved are kept in $.store `jiraSynced:<story>` for every session, so a reload or a
  second session does not save again. A failed save tries again at the next change. A linked ticket's change saves
  nothing.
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
  acme-invoices (ABC-102: …): test on 5630c9f: red (https://…)`. A red `Stale main` gives the status's own words and the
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
  shows, and names the session after its own repo (`ABC-7833-architecture`, 0.32.1): no tool, no Stories view, no
  start question, no merge notice, no planning step marked.
- Plugin folder `ticketboard/` (`ticketboard/tests/fixture/` holds a story folder as a fixture, made-up names).
- Built with the `create-mod` skill, in its TypeScript shape (0.16.0); how to work on it is in CLAUDE.md.

## Tests and install

- `./check.sh` in `ticketboard/`: the mod's tests (`claude plugin test`, stubs from the fixture), tsc, `claude plugin
  validate`, and the program's recorded answers (`cargo test answer`). `prw-dev run check types` runs tsc on this mod and
  on the settle mod, also at each landing that changes a file of one of the two mods. Where Claude Code wrote
  no types yet, both take the repo's copy (`dev/settle-mod/plugin-types`).
- Installed by a link in Claude Code's skills folder: `skills/ticketboard` → `ticketboard/` (`ticketboard@skills-dir`,
  2026-10-07); every session reloads it by itself when the folder changes. The marketplace copy (`ticket-tools`) is
  uninstalled.
- This folder is its own git repo, local only.

What was decided while building, version by version: DECISIONS.md. What is being built now: WORK.md.
