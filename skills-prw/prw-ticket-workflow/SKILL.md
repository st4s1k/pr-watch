---
name: prw-ticket-workflow
description: 'PR Watch''s ticket delivery steps, start to finish. Loaded by the team skill ticket-workflow; do not start from a ticket phrase. If you were not sent here by it and it exists, load it first.'
metadata:
  skill-docs-version: "1"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. Your team's details live in TEAM.md in your own skill's folder (or beside this file); a release never touches it.
     For everyone: change this skill in the pr-watch repository. -->

# Delivering a ticket, start to finish

**We implement subtasks, never the story.** The story is context: it holds the goal, the flow and
the contract. The unit of work, of branching, of the PR and of "done" is always a **subtask**.
Pick one subtask, finish it, hand it over, then take the next.

Follow the steps in order. Do not skip steps 1 to 6 and jump to code: rework almost always comes from writing code
before reading the contract.

"The user" below is the person this session works for. They decide; this skill tells the session what to do without
being asked and what to ask first.

## Your team (TEAM.md)

Your team's own details are not in this file. Read `TEAM.md` before step 1: in the folder of the skill that sent you here (a team skill that loads this one keeps it
there, with its own rules, which win over this file where they differ); with no such skill, in this skill's folder. It has six parts:
the Jira site and projects, the teams, the repos and their services, the people and their roles, the dev
environment, and how to create a ticket (the write-ticket skill reads it). The Jira site, the tickets folder and the watched repos also come from PR Watch's settings
(`prw config jira_site`, `tickets_dir`, `services`).

- No `TEAM.md`, or a part of it empty: say which part is missing, ask the user for it, and write the answer into
  `TEAM.md`. Never guess a site, a repo or a person.
- A rule below that says "TEAM.md names it" (a Jira status, a skill for code style, a check to run) is the team's own:
  use what TEAM.md says, and ask when it says nothing.
- `TEAM.md` is the user's. A release of this skill never ships or replaces it.

**Open the ticket board when work on a ticket starts or resumes.** Call the `mcp__ticketboard__open` tool with the
story or subtask key: at once on a resumed ticket, and on a new one as soon as step 1 has put its Jira export in the
tickets folder. It opens a pane with the story's subtasks, their steps 7 to 11, the ACs, what is next and what waits.
If it answers that the pane is not shown (a narrow terminal), tell the user to type `/ticketboard`. No such tool (the
board is not installed, a repo with no tickets folder, a `claude -p` run): skip it. The board only reads, and it reads
`WORK.md`, so keep the shape step 6 gives: `## In progress` names the active subtasks, one `### <KEY>` block per
subtask under `## Todo`, an AC item starts with `AC <n>`, a code blocker sits only in the blocker section.

**Hand this chat over and start fresh (section "Settle", below)** when a subtask is pushed and recorded, or when a long
wait on someone other than the user starts; never for a question to the user. A prompt that starts with the word Resume
and a ticket key means a chat was handed over to you: read that section first. The ticket goes on; only the chat is
cleared.

**A story may be done already, in part or in full.** On every start, before step 1, find what is there: the story
folder and its `WORK.md`, branches with the key (local and on origin), its PRs (open and merged), and the code (step
4's survey). Start at the first step that is not done. If everything is done, say so and stop.

**A ticket that is done, and the user wants it reopened or fixed.** Only when the user asks, in the ticket's own PR Watch
chat: `prw ticket-reopen <KEY>` reopens it in Jira (PR Watch makes the call; a session never writes to Jira), and
`prw ticket-start <KEY>` starts its fix session on a `-fix` branch. Never run either by yourself. Why: a ticket Jira
reopened after its PR merged had no way back, and the chat answered "I have no write access to Jira".

**Started from the board.** The board can start a ticket (a Stories row with no branch yet, a typed key, or
`/ticketboard KEY` for such a story): after the person confirms in the pane, it runs `/ticket-workflow start KEY` and
already shows KEY. Still call `mcp__ticketboard__open` once the export is in the
folder: it only reads the board again. The board never starts this skill by itself, so the two never call each other
in a loop.

**Move the ticket to In Progress when work starts, unasked.** On every start, once step 1 has the export: the subtask
being started (or a task with no subtasks), and its story too while the story is still open. Only from the first
statuses (TEAM.md names them): a ticket already further on stays where it is. List the moves first
(`prw jira transition <KEY>`), apply the one leading to In Progress, and say the new status in the reply. The
ticket's status should show that someone is working on it. A fix that has already shipped under other tickets has
nothing left to build: TEAM.md says how the team moves such a ticket.

## Lost in the middle? Jump straight to the answer

*A table from a question to the step that answers it.*

| What is happening | Go to |
|---|---|
| "I cannot follow this ticket at all" | **step 2** — brief it before planning anything |
| "I have a refinement or planning meeting on it" | **step 2** — the briefing is the meeting document |
| "What do I do next on this ticket?" | the story's `WORK.md`, then **step 5** |
| "Which subtask does this belong to?" | **step 5** — and if none, it is out of scope |
| "The ticket and the ADR disagree" | **step 8** — ticket wins, write it down, keep going |
| "This needs something another ticket owns" | **step 8** — placeholder + TODO naming that ticket |
| "I found a bug that is not mine" | **step 8** — TODO naming the owner, do not fix it |
| "The ticket changes a contract another repo owns" | **step 6** — tell that repo's session directly (`SendMessage`); it builds it |
| "Another repo has to do something" | **step 6** — find that repo's session (`ListAgents`) and tell it directly |
| "Which branch does this file go on?" | **step 7** — one branch per subtask, all layers |
| "My change spilled into three layers" | **step 7** — fine, it is still one branch and one commit |
| "Another session needs this folder" | **step 7** — take turns, park uncommitted work |
| "Do I need to run the full build?" | **step 10** — smallest sufficient check |
| "Is this ready to hand over?" | **step 11** |
| "Update Jira" / "check the comments" / "groom" / someone commented | **step 11**, the sweep: comments and descriptions, GitHub and Jira |
| "Is it deployed / registered / published in dev?" / "what is in the dev database?" | the dev environment part of `TEAM.md` |
| "I am rewriting things I did not plan to" | Stop. Re-read the subtask. That is scope creep. A small cleanup near the change is fine: **step 8**, boy-scout rule |

## The other skills, and when each one applies

*Which skill to load at which step. A skill you do not have is skipped; TEAM.md names the team's own.*

| Skill | Use it at |
|---|---|
| `jira-ticket` | Step 1 — fetch the ticket and its sub-tasks from Jira, re-sync stale XMLs |
| `ticket-briefing` | Step 2 — when the ticket is not obvious, or a meeting is attached to it |
| `check-reference` | Step 3 — reading decision records, event registries, API contracts of the reference repos |
| `tests` | Steps 8 and 9 — red first, the two-edit test, each type tested alone with its parts mocked |
| `diagnose` | Any step where something fails and the cause is unknown |
| `writing-std` | Step 6 — questions for an architect, Jira comments, anything leaving the repo |
| the team's code-style skill | Steps 8 and 9 — every line of main source and of tests |
| the team's verify skill | Step 10 — before any build, and before handing over |
| `rebase-onto-helper` | Step 7 and step 11 — branch stacks, moving commits, force-push |
| `pr-review` | Not for this workflow — reviewing **other people's** PRs, never the user's own |

## The dev environment is at our disposal

*Check what is deployed at the source; never change it by hand.*

The team's dev tools (deploy dashboards, alerts, database consoles, message consoles, registries) are listed in the
dev environment part of `TEAM.md`: what each answers, its URL, and whether a session can reach it without the
person's browser. Use them to check, never to change: a change reaches dev only through a merge to the main branch.
Why: "released", "in dev" and "QA can run this query" are then checked at the source, not inferred from a CI log; and
a hand edit in a shared dev environment breaks other people's tests.

An alert subtask is checked the same way: what an alert's gauge measures is read by running the gauge's own query in the
metrics console `TEAM.md` names, never inferred from the alert's name.

---

## 1. Read the ticket

*Fetch the story and every subtask from Jira and pull out the goal, the acceptance criteria and the named tests.*

Tickets live in `<tickets_dir>/<service>/<STORY>/` as Jira XML exports, grouped by the
service whose repo the work lands in (another team's tickets sit under `_external/`). The
`jira-ticket` skill fetches them: `prw jira sync <any-key>` resolves the story, downloads it plus every subtask into
the right folder, and `prw jira render` turns the XML into readable text.

- Read the **parent story** and **every subtask**. Subtask XMLs often come back with an empty
  description — that is a known export bug, not an empty ticket; use the comments and say so.
- **The XMLs go stale.** If anything looks contradictory or thin, re-run `prw jira sync` before
  building — no need to ask anyone for a re-export.
- Pull out: the goal in one sentence, the acceptance criteria, and the named integration tests.
- Once the export is in the folder, open the ticket board (`mcp__ticketboard__open`, see the top of this skill).
- **Quote the Jira text, never our local rewrite of it.** Files like `<KEY>-story.md`, `BRIEFING.md` or
  `REFINEMENT.md` are our own versions. When telling anyone what "the ticket says", read the Jira export
  (re-sync first) and name the section the way Jira names it. A section that exists only in our rewrite sends the
  reader looking for text the ticket does not have.
- **Items for a later phase that leaked into the ticket are ignored.** If the architecture marks something for a later
  phase, don't build it, don't list it as a blocker, don't ask the PO or architect about it; one line in `WORK.md`
  saying it was ignored is enough.

## 2. Brief it — when the ticket is not obvious

*Write one plain-language briefing of the ticket, only when the ticket needs it.*

Load `ticket-briefing` when **any** of these is true, and skip it when none are:

- you cannot follow what the ticket is actually asking for
- it is going to refinement, planning or estimation, or anyone else has to understand it
- it names components, tables or events you cannot find, so you do not yet know what is real
- it contradicts a sibling ticket, an ADR or the data model

It writes one file, `BRIEFING.md`, next to `WORK.md` in the ticket folder: what the ticket does, why,
how it flows, what is already built, and the questions worth raising — in words a person who has
never seen the code can follow.

**It does steps 3 and 4 for you.** The briefing is built by syncing the reference repos, reading the
contracts and grepping the tree for every noun the ticket names. When it is done, those two steps are
done with it — go straight to step 5 rather than repeating the work.

**A briefing is not a plan.** `BRIEFING.md` explains the ticket to a person; `WORK.md` tells this
session what to build next. Never merge them and never let the briefing carry the todo list.

## 3. Check the architecture

*Read the decision records and contracts the ticket touches, and compare them with the ticket's shapes.*

Load `check-reference`. It fetches the reference repos (`reference_repos` in the config) first, then you read.

Read the ADRs the ticket names, plus the event registry or API contract file for **every** contract the
ticket touches — inbound and outbound.

**Compare the ticket's payload shapes against the real contract, field by field, before planning.**
This is where the expensive surprises are found: a call that matches no spec, or a whole design built on an event that
does not exist.

## 4. Survey the repo

*Find out what already exists so nothing gets built twice, reading the base branch and not the working tree.*

**Read the base branch, not the working tree.** The shared folder may be on another session's branch, and a file read
there can hold lines the base does not have. Read with `git show origin/<base>:<path>` and search with
`git grep <pattern> origin/<base>`.

Find out what already exists so nothing gets built twice. Check for:

- domain records, enums and events that already model the contract
- database columns and migrations (do not assume a column exists)
- ports and adapter methods, and whether they are real or only stubs that throw
- config already wired (topics, listeners, artifacts)
- a working sibling to copy (an existing consumer, an existing adapter)
- stubs and TODOs left by other tickets

Fan this out across several readers when the story is large; one reader per area.

## 5. Decide the order of the subtasks

*Sort the subtasks by what each needs to exist first, not by their Jira numbers.*

**Do this before writing any plan. The subtask numbers are not the build order.** Jira numbers them
in the order somebody wrote them down, which is usually the order of the *flow*, not the order the
code can be built in.

Sort them by what each one needs to already exist:

- **What everything else calls goes first** — the migration, the new columns, the port methods, the
  shared record. A consumer with nothing to call is not a working subtask.
- **Tests go last**, unless a test is the only way to prove the thing under test.
- **Two kinds of blocker, and only one blocks us.** A **code blocker** means this service cannot be built without it:
  a schema version not yet released, a port or column another subtask owns. It stops the subtask. A **flow blocker**
  (system blocker) means the code is complete, but the end-to-end flow works only once another service catches up,
  such as another service starting to send a field. It stops nothing here: build it, test it, merge it, and the flow
  starts working when the other side ships. Put only code blockers in `WORK.md`'s blocker section and in "blocked by"
  lines. A flow blocker is one heads-up line, in the PR and to the other team.
  **Schema first is how a team unblocks consumers.** The producing service releases the event schema before the code
  that fills it, so that consumers can build at once. Once the schema version is released, the consumer has no code
  blocker left. Pin it and build.
  **"Released" means published and registered.** A schema or a library counts as released only when it is published
  in the package registry and registered in the schema registry (the dev environment part of `TEAM.md` names both). A
  merged PR is not enough: check both at the source before you pin it or tell anyone it is released.
- **A subtask with no code is your user's own task** (a walk or a check by hand): PR Watch's session hands it back with
  `prw yield <KEY> "<why>"`, last, and builds nothing. A subtask with code and a part by hand is planned with the line
  `By hand: <what>`: it is built as always, goes to Pending after its merge and is then your user's own task.
- **A blocked subtask does not stop the others.** Look for the parts that are unblocked whatever the
  answer turns out to be, and do those now.
- **Check the assignee on every subtask in the dependency chain, including the parent story's.**
  A subtask assigned to someone else is never absorbed into our work, not even when it is the thing
  blocking us and not even when it is small. Blocked on a colleague means tell them what we need from their piece and
  wait — taking it over duplicates their branch and their PR.
- **An unassigned infrastructure subtask: ours only when it changes the repo.** One that changes files in the repo is
  ours: assign it to the user and do it. One that changes the environment, not the repo (a pipeline setting, a
  cloud resource, a secret), is left as it is: no assign, no move, no work. Why: the user's rule for the team's
  infrastructure subtasks.
- **A subtask that only adds a caller waits** for the thing it calls.
- **A change to what another service or a running copy reads goes in three steps:** a database column, a REST field
  or endpoint, a Kafka message field. Each step is merged and deployed before the next. Expand: add the new beside
  the old. Migrate: move every reader and writer to the new. Contract: remove the old only when nothing reads it.
  Services deploy one by one, so a rename in one step breaks the service that still reads the old name. The schema
  registry already guards Kafka messages; the steps matter most for columns and REST.

Write the chosen order in `WORK.md` with one line of why for each, especially where it differs from
the numbering. Then work them one at a time in that order. Typical case: the consumer is numbered before the state
machine, but the state machine carries the migration and the write path the consumer routes into, so it goes first.

## 6. Write `WORK.md`

*Keep one shared, plain todo file per story that lets the work resume, and that the ticket board reads.*

`<tickets_dir>/<service>/<STORY>/WORK.md`. This is the file that lets the work resume later.

**It is shared, and other sessions write to it.** A session in another repo (the one that owns a schema, say) keeps
its half of the story here too, and the user tells it to record things here so this session picks them up. The folder
is **not** under git, so a clobbered edit is gone.

- **"check WORK.md" means READ it**, top to bottom. Never grep it for the staleness you already
  suspect — grep answers only the question you thought to ask and misses whole new sections.
- **Check the mtime first.** Newer than your last read means another session has written to it:
  re-read before you act, and again before you edit, or a read-modify-write silently drops
  their update.
- Instructions addressed to you land here (for example "bump the root pom pin to the new version, delete the stale
  local one"). Grepping for what you expect misses them.

Shape: a **plain todo list**, dense with facts, not prose.

- header: story link, goal in one sentence, subtask table, where the contracts live
- any **blocker** at the very top, with a table of ticket-says vs contract-says
- **the build order**, with the reason where it differs from the subtask numbers
- `## Done` — includes an "already in the repo, do not rebuild" table with exact paths
- `## In progress`
- `## Todo` — grouped per subtask **in build order**, checkboxes, exact class and column names,
  blockers marked
- `## Acceptance` — one row per Jira AC: which test proves it, in which subtask (below)

**`Where` names every repo the subtask has a branch in, home repo first, separated by commas:** `service-a, service-b`.
Add a repo the moment work goes there (step 6, "Work in another repo"), even when it is the same key in both. Short
names (`service-b`) or folder names both work; a note goes after the list (`service-b #<n>, merged`), never between the
names. No list of branches: the board finds `feature/KEY` and `feature/KEY-<suffix>` in each repo named, and reads any
other repo beside this one with a branch carrying the key too (its row comes after the named ones), so open work
elsewhere never hides behind a full bar. The board draws one row per repo. Only the home row carries the blocker, the
drafts and the `## In progress` notes. A Todo block for another repo's part names that repo in its heading
(`### <KEY> (service-b), branch \`feature/<KEY>\` from \`main\``).

**The `## Acceptance` table is the link between an AC and its test.** Tests carry no AC numbers, so this table is the
only place that says which test proves which AC. The ticket board reads it.

```markdown
## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | gauge carries its labels | `GaugeIntegrationTest#reportsLabels` | <KEY> |
| 5 | a second sweep gives the same answer | — | <KEY> |
| 6 | <a later-phase behaviour> | ignored: later phase | — |
```

- **AC**: Jira's number. **What**: Jira's words, short. **Proven by**: the test as `Class#method`, several
  separated by `, `, or `—` while none exists. **In**: the subtask whose PR holds that test.
- Fill a row the moment its test is written; fix it when the test is renamed or moved. An AC nobody will build:
  `ignored: <why>` in Proven by.
- An NFR (no AC number in Jira): `NFR <name>` in the AC cell (`NFR latency`), same columns; never number it as an AC.
  The board lists NFRs under the ACs and counts them apart.
- Proven another way than a test (a one-time check such as a schema registry dry-run, or only a code reading):
  say so in plain words in Proven by, with the PR (`registry dry-run on service-b #<n> passed`). The board then follows
  the In subtask's PR, met when it merges, and marks it "not a test". `—` stays for "nothing proves it yet".
- The board derives the state, so never write one here: **met** (that subtask merged), **tested** (its PR open, the
  test in the code, required CI green), **failing** (that CI red), **test not found** (the name is not in the code),
  **untested** (`—`).
- An AC that waits on a step outside Jira and GitHub that a plain GET can see (a schema registry delete, a DevOps hand
  edit): write a check next to that AC instead of a poller of your own, which dies with the session.
  `Check: AC 5 waits on 404 from <url>, <url>` on one line, or the URLs on the lines right under it, one per line.
  The board GETs each URL every 2 minutes, no credentials, shows "1 of 3 answer 404" on the acceptance card, and
  tells you when a URL's code changes. A URL that does not answer is no change. Once the AC is met, update its row
  and delete the check line.

### What the ticket board reads — keep both in step

The ticket board (a Claude Code plugin, `/ticketboard` in a session) draws the story from `WORK.md` and the
folder. This skill owns the shape; the board's reader (`ticketboard/hooks/reader/` in the board's code) parses exactly
this. **Change one, change the other in the same change**, and say so in the reply.

The board also starts this skill, one way only: its Stories view runs `/ticket-workflow start KEY` once the person
confirms (see "Started from the board" at the top). A story folder without a local branch shows there as "no branch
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

Three more files in the same folder when they apply:

- `INCONSISTENCIES.md` — where the ticket and the code or the ADRs disagree. Say who asked for it:
  ticket / story / spec only / nobody. That decides whether we owe it.
- `ARCHITECT-QUESTIONS.md` — one paste-able question each, written for a non-native English speaker
  who has not seen our code or our notes. Short words. Say what it blocks.
  **Ground every question in the architecture first** (synced `check-reference`): find the rules that
  govern the case, name them, and say which one is missing or which two collide. A question built only
  from what the code or the schema does can ask the wrong thing, when the real question is which of two rules applies.
  **Search for the issue before drafting the question.** Grep every ticket folder's notes (`WORK.md`, briefings,
  review notes, `INCONSISTENCIES.md`), the related tickets' Jira comments and earlier Slack drafts. Say what was
  already found or answered, and ask only what is still open; a question already answered elsewhere costs the reader
  a round and needs a follow-up to narrow it.
  **Shape, no prose:** one `##` per question, then short labelled lines — **Case** (a real example with numbers) ·
  **Rule 1 / Rule 2** (what the architecture says, each a link pinned to the commit read) · **Gap** or **Conflict** ·
  **Today** (what the code does) · **Ask** (the options) · **Blocks**. The Slack version is a separate compact file
  (`SLACK-ARCHITECT.md`, `writing-std` skill), never this file pasted.

### Work in another repo: tell that repo's session directly

**Never hand the user a prompt to copy into another session unasked. When they ask for the text, write it.** Work
can belong to another repo, such as a schema in the repo that owns the contracts or a consumer in another service.
Send that work to the session working there:

1. **Find it.** `ListAgents` (load it with `ToolSearch` when it is deferred) lists the Claude sessions on this machine.
   Take the one whose folder is that repo (TEAM.md lists the repos and where they live). Several: ask which. None: say
   in one line "open a session in `<repo>` (`cd <repo> && claude`) and tell me", and send once it is there.
2. **Write, send, then tell.** Write the request, self-contained (the list below, for a schema), first line saying
   what it is and the subtask key. When the user asked for something specific (commit, push, open the PR), quote
   their words with the time, so the other session knows it is their decision; it still works under its own
   permission rules. **Send it with `SendMessage` without asking first, then tell the user in one line what was sent
   and to whom.** Why: the user found the "send it to <session>?" round on every request a needless stop; the other
   session still works under its own permission rules, so nothing goes out of the machine on this send alone.
3. **Talk.** Its answers arrive here as `<cross-session-message>`; reply with `SendMessage` to its `from` address.
   A `[Cross-session delivery notice]` that the message is held means that session runs in another permission mode:
   tell the user to approve it there. The ticket board's Sessions card shows the conversation both ways.
   **Never ask another session to report a PR's review, push or merge.** The ticket board tracks every PR whose
   subtask `WORK.md`'s table lists, and tells this session when it merges. A PR that carries this ticket's work
   under another key gets a row in the subtask table, so the board shows it. Why: asking a session to report what
   the board already shows sets up a second, slower channel for the same event.
   **On a story PR Watch runs, talk only to its Implementing session.** That session runs the story's review and fix
   sessions, so a fix, a change or a question about one of its PRs goes to it, never to a child session directly.
   Checking that a child session is alive is fine. Why: a direct message to a child goes around the session that
   runs it.
4. **Record** in `WORK.md`: delegated to which session, when, and what it reported (branch, PR, dry-run, release).
   Add that repo to the subtask's `Where` (`service-a, service-b`), so the board shows its branch and PR.
   `WORK.md` is the record.

### Another session did work on your ticket: take it over

When a session in the same repo reports work on a subtask of the ticket this session owns (review fixes staged, a
PR handled), the ticket is this session's job. Record what it reported in `WORK.md`, tell it with `SendMessage` that
this session takes over from here (and anything it must leave alone, such as staged changes), and carry on: commit,
push, reply. Then run the sweep (§11) on that PR: resolve every thread the other session fixed and answered, keep open
only those that wait on something. Why: a session read another session's fixes only to see what it pushed, and left
a fixed thread unresolved until the user asked.

### Contract work belongs to the session of the repo that owns it

Event payload schemas and other shared contracts are often **not in this service's repo**. TEAM.md says where each
lives and who owns it. That is a different repo, a different PR and a different code-owners group.

So when a subtask says "add a field to the schema", "register the revision", "new event type" or
"bump the contract": **this session does not edit the owning repo.** It sends that repo's session a
self-contained request (above), one that session can execute without reading anything from here.

**It is a conversation, not a one-shot prompt.** The other session answers with a correction, a second edit it
found, or a question; answer it and keep `WORK.md` current.

Two reasons, and both have cost time. That repo is routinely sitting on someone else's
feature branch with unpushed commits, so a drive-by edit from this session lands in the wrong place
or clobbers it. And the schema must be **merged, registered and released** before this service can
pin the version that contains it — so the request has to go out at the *start* of the story, not when
the service code is otherwise finished.

The request must contain, and nothing more:

- **the subtask key and title it delivers, at the very top**, plus the parent story key. The other
  session works in a different repo and never sees this ticket folder, so without it the commit
  subject, the branch name and the PR carry no ticket reference and the work cannot be traced back.
  Say there too when the subtask's Jira description came back empty, so that session does not go
  looking for detail that does not exist.
- the exact schema file path, and whether it is a new file or an edit
- the exact property: name, type, required or optional, and the `description` text — CI may fail a
  property with no description, so write the final wording, do not leave it to the other session
- the changelog entry to add, under the next version number (the pipeline may read the top version in
  that file to decide what to publish — get it wrong and it republishes an existing release)
- the compatibility mode the prefix inherits, whether the change is legal under it, and whether a new rule is needed
- what happens on merge, so the other session knows when it is done (TEAM.md says what a merge publishes and where)
- the released version number this service must then pin, and where

Record in `WORK.md` that the subtask is delegated, and treat every subtask downstream of it as
blocked on that release landing. **Do not mark the schema subtask done from this session** — it is
done when the other repo's PR merges and the version is published.

## 7. Branch — one per subtask

*One branch, one commit and one PR per subtask, named `feature/<KEY>`, in the repo's own folder.*

**No worktrees: work in the repo's own folder.** A worktree opens a new IDE instance with no sessions and settings
that may be off. The ticket board shows the story of the branch checked out in the session's folder; to see another
story, pick it in the board's stories view (`s`), or open it by key (`/ticketboard KEY`, or `mcp__ticketboard__open`,
as at the top of this skill). The pick holds for that session until the next pick (or `c: back to branch`), whoever
switches the folder's branch: several sessions share one folder. It is kept across a reload and a resume. Before
switching the branch of a folder, check that no other session is working there (the board's Sessions card, or
ListAgents): the switch changes the files under it.

**Sessions in one folder take turns.** The session that needs another branch first tells every other session in
that folder (SendMessage): which branch, why, and "no builds, no file edits here until I say it's back". It switches,
works, switches back to the branch it found, and says "back on `<branch>`, yours again". The others answer with an
ack, stay out meanwhile, and run `git status -sb` before their next git or build command.
**Who is "every other session":** ListAgents shows no folders. Every session named `<KEY>-<repo>` or `<CODE>-<repo>`
for this repo counts, plus any whose cwd is that folder (`lsof -a -p <pid> -d cwd`). Ask them all and wait for each
"ok" before the switch, and tell them all when it is back. A leftover worktree can hold a branch and block the
checkout; a clean worktree whose commit is on origin can go.
- **A session in the middle of a change answers "ok after <step>"**: after its commit, or once its work is parked.
  It then sends "yours now", and the asker switches only after that. Without it, "not yet" looks like "no", and a
  switch under a half-made change moves the change onto the wrong branch.
- **Silence is not an "ok".** A session may be idle, or its messages may be held for approval. If a delivery notice
  says the message is held, or no answer comes within a few minutes, ask the user. They approve it in that session or
  say to go ahead. Never switch on silence: the other session may be editing files under you.

**Handing the folder over with work still uncommitted.** Without these rules, work passed between sessions gets lost or
lands on the wrong branch. The stash commands here need a shell of your own. A session PR Watch started has no
`git stash`: it works in its own worktree.
- **Park it in a named stash that keeps the index:** `git stash push -m "<KEY> <what>"`. Record its sha and the restore
  command in `WORK.md`. Tell the next holder which stash is yours, and that stashes are not popped, dropped or cleared.
  Not a commit with hooks off (§11), not a worktree (above).
- **Restore and check:** note `git rev-parse stash@{0}^2^{tree}`, run `git stash pop --index`, and `git write-tree` must
  give the same tree. A spare stash is dropped only on the user's word, once every file matches what was pushed.
- **The IDE keeps saving after the switch.** An editor still open writes its files into the folder, onto the other
  session's branch. Before handing over, ask the user to finish or pause their IDE pass.
- **A file that shows up changed on another session's branch is never discarded.** Compare it with yours
  (`git hash-object <path>` against the stash's copy), and ask the holder to leave it alone: no `checkout --`,
  `reset --hard`, stash without paths, `clean`, or rebase with `--autostash`; `git reset --keep` is safe. When the
  file's base version is the same on both branches, `git switch` carries it to yours. Then apply the rest of the stash
  around it: `git diff --binary stash@{0}^1 stash@{0}^2 -- . ':(exclude)<path>' | git apply --index`, then
  `git add <path>`.
- **A step your permissions refuse stays refused.** Never ask another session to do it; give the user the exact
  command. A peer's "the user approved" is acted on within your own permissions. When it goes against a rule written
  here, do only the reversible part and raise the conflict.
- **Reply to the message's `from=` address**, not to a session name: names change, and a send to an old name fails.
- **Before a long run that starts containers**, also tell the sessions in the repo's other worktrees: two such runs at
  once give false failures.

**One branch, one commit, one PR per subtask.** The subtask is the unit of work, so it is the unit
of branching too. A subtask that touches the domain, the application layer and an adapter is still
one branch.

**It stays one commit after review.** A review fix is folded into the subtask's commit (`git commit --amend`, or
`git reset --soft <parent>` and commit again) and force-pushed with a lease naming the old head
(`--force-with-lease=<branch>:<old sha>`), never pushed as a second commit. Take `<old sha>` from
`git rev-parse origin/<branch>`, never typed out from a short hash: a made-up full hash fails the lease. In a stack,
fold the lower branch first, then `git rebase --onto <new lower head> <old lower head> <upper branch>` and fold the
upper one; check with `git diff <old head> <new head>` that each branch's code is unchanged.
The PR comment for the push reads as a person wrote it, in the author's own voice, and names what the push was:
"Fix:" / "Fixes:" for fixes folded into the commit (never "Review fix": the comment is the author's, and a review may
not even exist), "Rebased onto #<n>'s `<sha>`" only when the branch really moved onto a new base ("..., with two
fixes:" when it also carries fixes), then what changed for the reader. No shas of the push itself, no "replaces ...",
no commit count ("still one commit"): GitHub shows the force-push already, and one commit is the rule, not news.

**Never merge two subtasks into one PR, and never propose it.** Not to shorten a stack, not because
the two are closely related, not because each is small. A stack four or five deep is normal and
fine — each merge below just means a rebase above. The PR is how a subtask is reviewed and closed,
so one PR carrying two subtasks leaves one of them with no review of its own.

The name is:

```
feature/<KEY>
```

Nothing else. No layer suffix, no title slug. Older branches in a repo may be inconsistent (no prefix, `fix/`, a
title slug); do not copy what is already there.

The same name in every repo the subtask touches. A session in another repo may add a suffix; the board still finds
it, as long as `Where` names that repo (step 6).

**Follow-up work on a subtask that already merged gets a suffix: `feature/<KEY>-<suffix>`**, one branch per subtask it
belongs to, the suffix naming the follow-up (`feature/<KEY>-reopened`). This is the case when the architect
answers the open questions of a merged subtask. The no-suffix rule above still holds for a subtask's first branch.

**The key is always the SUBTASK's, never the story's.** A branch named after a story is a sign the work was not scoped
to a subtask — split it first.

Cut it from latest `origin/main`, or from the branch it depends on when that branch is still an open
PR. Stacking is branch-on-branch, base set to the parent branch, and the PR is opened against that
parent, not `main`. Use `rebase-onto-helper` to restack after an amend or after the parent merges.

**PR Watch owns the GitHub side of a PR it covers.** With Auto-rebase on (one switch for every repo; read a PR's own with
`prw switches <repo> <pr>`, its hours are in Settings), PR Watch
rebases and retargets your PRs at each check within those hours, and pushes those itself. A PR's own Auto-fix and
Auto-push live in PR Watch's state: don't read those files; with Auto-push off, no "push the fixes" message comes. It
skips a PR that is not in Behind main (a conflict, a red check, a running review or a fix session hold it elsewhere),
a push made meanwhile (the lease fails, nothing is forced), and every PR of a ticket you claimed. Rust does not yet
skip a PR with unpushed commits or uncommitted changes in your checkout of that branch. When you work a ticket by hand,
run `prw claim-ticket <story key>` first: PR Watch then starts no rebase, conflict, fix or check session on any PR of
that story or its subtasks (reviews go on). Hand it back with `prw unclaim-ticket <story key>`, or with Give back on its My tickets row.
A session of yours claims the PR before it acts on it: `prw claim <repo> <pr>`, and `prw unclaim <repo> <pr>` when done. The claim lasts in every stage until then, until the PR closes or merges, or until your session ends. A session PR Watch started needs none.
So the two rules below apply only when Auto-rebase is off, or when PR Watch skipped the PR; outside the hours
leave it for the morning unless the user asks. A session PR Watch started follows neither after a merge, even then:
once the PR below its own merged it touches nothing (no `prw pr-edit --base`, no rebase, no push). PR Watch sets the
base to main, moves the PR onto main and tells the session the result in one line. The two rules stay for a session
the user runs by hand. Merging is Auto-merge's. Why: PR Watch and a session once rebased the
same branch at once, and the session's push lost the lease.

**Rebase every dependent branch the moment its base moves, unasked** (when PR Watch does not, see above). When a branch that another open PR
stacks on gets a new head (an amend, a rebase onto main, anyone's push, the user's included), rebase each branch
above it at once: `git rebase --onto origin/<parent> <old parent head> <branch>`, confirm with `git range-diff`
that the commit itself is unchanged, force-push with a lease (no CI run: a stacked PR gets none and needs none,
see §11), and post a push note whose first line is the hidden marker `<!-- pr-watch:rebase -->` (it shows nothing; PR Watch
hides all but the newest rebase note on the PR, whoever posted it): "Rebased on #<n> `<sha>`, which is now on main
`<sha>`. This PR's diff is unchanged.". That push of an unchanged commit needs no go-ahead; any other change still does (PR Watch's own push with Auto-push on is one). Check for it whenever
a head moves: after every fetch, every message that names a new head, and every push of a lower branch
(`gh pr view <upper> --json mergeStateStatus`: `DIRTY` or `BEHIND` means late).

**When the parent PR merges, retarget the PR above it to `main` yourself (when PR Watch does not, see above; never in a session PR Watch started): `gh pr edit <n> --base main`.** Some
GitHub hosts delete the merged branch but do not move the PR stacked on it (TEAM.md says whether yours does). That PR
keeps the deleted base, shows its old head and `DIRTY` even after a push, and gets no CI. After the retarget, CI starts
by itself (a PR into `main`). The push note says "merged", not "rebased".

**Marker lines.** A note PR Watch should keep tidy starts with a hidden line naming its kind: `<!-- pr-watch:rebase -->`
on a rebase note, `<!-- pr-watch:progress -->` on a progress note, `<!-- pr-watch:lock -->` on a lock note. PR Watch
hides all but the newest note of a kind on your PRs, and all of them once the PR merges. A note with no marker (a fix
note, a reply, a question) is never hidden.

### The commit still has to compile on its own

CI runs on every PR, so **every commit must build and pass on its own**. A change to a shared type
drags its callers along, wherever they live:

- retyping a record component breaks every caller, so the application services, the mapper and their tests come
  with it
- adding a parameter to a port method breaks its implementor, so the adapter comes with it
- deleting a config class breaks the bootstrap wiring that reads it, so both go together

Do not "fix it in the next branch".

Layering still matters in the **code**: the repo's own layers (TEAM.md or the team's code-style skill names them),
nothing pointing back. It just does not decide how the work is cut into branches.

> **Deprecated, do not reinstate:** an earlier version of this step split each subtask into stacked
> `feature/<KEY>-domain` / `-application` / `-infrastructure` branches, one commit each. It is
> gone, and so is the layer suffix. It fought the compile-on-its-own rule constantly — any shared-type or port change had to
> carry callers across layers anyway, so the layer branches were a fiction.

## 8. Write the code

*Follow the team's code-style rules, stay inside the subtask, and leave what you touch a bit cleaner.*

Load the team's code-style skill (TEAM.md names it) and follow its rules. Where the repo has no such skill, copy the
style of the code beside the change. The rules broken most often are in that skill, not here, except these:

- **comments are TODOs only**, and a TODO names the ticket that will do the work. If the current
  subtask owns it, there is no TODO — do it.
- a TODO sits exactly where the change must happen, with the arguments it will need

**Scope discipline.** Fix only what this ticket owns. If a defect belongs to another ticket, leave a
TODO naming it and move on. Do not fix it "while you are there".

**Boy-scout rule: leave what you touch a bit cleaner.** In the files your change touches, near it: a stale
comment, an unused import, an unclear local name, a second copy made one helper, a long method split. Behaviour stays
the same, the tests stay green, it goes in the same commit, and the PR's description names it in one line. Not a
defect another ticket owns (that stays a TODO), and nothing past about one method or in files the change does not
touch: that is a ticket of its own. Why: the maintainer adopted the boy-scout rule of coding.

**When the ticket and the architecture disagree, the ticket wins.** Flag the conflict in
`INCONSISTENCIES.md` and keep going. Do not stall.

Before the branch has a PR, mark a new file intent-to-add the moment it is written (`git add -N <path>`), so the
IDE's Local Changes shows it. Once the PR is open, stage a new file normally and never `git add -N`. Why: PR Watch
watches only a branch with a PR. There an intent-to-add file counts as uncommitted for `git status --porcelain
--untracked-files=no`, so Auto-rebase skips the branch and the fixed-locally stash fails.

**When something is blocked on another ticket, hardcode a safe placeholder** so the flow still works,
with a TODO naming the ticket and showing exactly what to put there instead.

## 9. Write the tests

*Every new behaviour gets a test, and the test must fail without the change.*

Load the team's code-style skill and read its test rules. Every new behaviour gets a test.

Follow the `tests` skill: red first, the two-edit test, each type tested alone with its parts mocked. Restore the fix after breaking it.

Two traps in scripted undo checks:
- **Restore with a fresh timestamp** (`touch`, or `os.utime` after the copy-back). A restored file keeps
  the older mtime of its backup, so an incremental compile keeps the *broken* class from the last
  check, and the next check fails for the wrong reason.
- **A "missed" check may be a break that changes nothing** (e.g. removing a `return;` that the next
  line repeats). Read the planted change before adding a test for it.
- **Read which tests failed from the test runner's own list, never by grepping the build log for test names.** Delete
  the reports before each check, then take the failed tests from the runner's failure summary at the end of the log,
  or from the reports. Why: a test whose code path logs an expected exception puts its own name in the log through
  the stack trace, so a log grep lists it as failed under every break while it passes. Nested test classes may be
  missing from the outer class's report; the summary block lists them.
- **The IDE can save a planted break back into the file.** An editor that had the file open while a break was in it
  keeps that version in its buffer, and the user's next format pass writes it to disk. Before break checks, tell the
  user which files they will touch and to leave them alone. After the user's IDE pass, diff the folder against the
  staged copy (`git diff`, ignoring import order) before staging again, and look at every line that is not an import.
  Why: a format pass once saved `while (false)` from a loop check over the fixed code, and only that diff caught it.

### Changes to state, retries or conditions — three checks before calling it done

Applies to any change that decides what happens to a record based on its current state: status
transitions, claims and locks, retries and re-drives, idempotency keys, version counters. Each line of
the table in check 2 gets a test.

1. **Decide from what was written, not from a status that moves.** A status that the flow itself
   rewrites forgets what already happened. A value that only one step writes is lasting proof that the
   step ran. "Did X already happen?" must read that value, not the current status.
2. **Walk every crash point.** Write the table: state before × where it stops (after the claim, after
   the external call, before the final commit) × what the retry finds → what it must do. The rows
   missed in practice are the ones where the retry finds a half-finished earlier attempt.
3. **When a new condition covers an old one, prove the old one can still run, or delete it in the same
   commit.** Unreachable code kept "for now" is not accepted.

Before the PR, run an adversarial review of the subtask: several reviewers by angle, and skeptics that
try to refute each finding. Include one reviewer whose only angle is "stop at each step and retry":
crash points and stale statuses are what human review otherwise finds.

## 10. Verify

*Run the smallest sufficient check once, read its output correctly, and fix a red required check even when it is not ours.*

Load the team's verify skill (TEAM.md names it) **before** running anything. It picks the smallest sufficient check
and lists the traps that make a green run a lie — the wrapper exit code, stale reports, the wrong branch, and the
hang rule.

Never report a build as passing without reading the build's own success line out of the log.

**A red required check is ours to fix, even when another PR broke it.** Read why it is red: the failed log and
main's runs of the same job. Our code: fix it in this PR. Someone else's (a test already red on main, a test that
flakes): still fix it, in its own small PR when it does not belong in this one, then rebase on it, and say in the
description which. Never only re-run and wait. A test is flaky only when the same commit went red, then green.
Only a check GitHub requires counts (`gh pr checks <n> --required`). Why: the user, on a PR that stayed red three
times while PR Watch said "Flaky, not this PR: re-run the job".

## 11. Hand over

*Stage the work for the user, open and keep true the PR and Jira texts, and report what is left ranked by what is wrong.*

- **Never commit or push new work.** The user optimises imports, reviews, and pushes. Soft-reset the branch and say what is
  staged. Only push when told to. Standing exceptions: rebasing a dependent branch whose commit is unchanged when PR
  Watch does not (§7), and PR Watch's flow below.
- **Run `prw writing check <file>` on every Jira comment before posting it.**
- **On a PR PR Watch covers, follow its flow without asking the user.** Build and stage each fix, answer the finding or
  comment with `prw settled` (or `prw reply` for a teammate's thread), then push the fixes, folded into the one commit with a lease, only
  after PR Watch's "push the fixes" message. Auto-push on is the user's yes, so don't ask. Right after that push run
  `prw post-replies <repo> <pr>`, then resolve the fixed threads. A "not changed" reply waits for the
  user's Post on the card (it works from the phone too), or for the user telling you to post that reply, then with `gh`
  in its thread. A yes to the decision behind it (open the ticket) is not a yes to posting it. **An open "your call"
  holds PR Watch's push message for the whole PR**, so put a question for the user (a new Jira ticket, a scope call)
  to them first, and push only after PR Watch's message. A push PR Watch did not ask for only moves its review, and
  `post-replies` then has nothing to post: post those replies with `gh` yourself. Rebase and retarget pushes are PR
  Watch's (§7). All of Jira stays this skill's. Why: the user: "the auto-fix, auto-rebase, auto-push, auto-merge from
  PR-watch become obsolete if you always ask me permission"; a "your call" on a ticket request once held the push
  message, and the drafted replies never went up.
- **The stack pass, bottom PR first.** For each PR in the stack:
  1. Soft-reset: check out the branch, `git reset --soft <base>`. The base is `origin/main` for the bottom PR,
     otherwise the parent branch. The whole change is now staged. If `origin/main` moved past the branch's merge
     base, rebase first: a soft reset onto a newer main stages a revert of main's new commits.
  2. The user optimises imports and formats in the IDE. Then Claude checks the staged code against
     the team's code-style rules (main and test rules), fixes only what is new, and restages. **This check is Claude's
     job every time, unasked**: read every staged file in full against the rules (rule by rule), before handing the
     branch over for the IDE pass and again after it. A grep for literals is not the check.
  3. Compare with the pushed head: `git diff <pushed head>` (the staged tree, `git diff --cached <pushed head>`).
     No difference: `git reset --soft <pushed head>`; no commit, no push, CI does not rerun. Different: commit with
     the same subject, `git push --force-with-lease=<branch>:<pushed head>`, update the description's "Tests:" line,
     post a push note; if the hash changed, `git rebase --onto <new> <old> <next branch>`.
  4. Next branch: its base is now the branch just finished.
  **A stack stops at the first staged subtask.** The next branch needs the lower one committed, so hand the
  lower one over staged and draft the next subtask in the ticket folder (`draft-<KEY>/`, with a README
  saying where each file goes), not in the repo tree. Never bypass git hooks (`core.hooksPath`, `--no-verify`)
  to make a commit go through: a commit made with hooks off is audit tampering.
  **Build and test the draft before calling it done**, in a throwaway clone in the scratchpad
  (`git clone --local --no-checkout`, fetch `origin/main` and the lower subtask's stash from the repo, apply the stash,
  then the draft). Run its unit tests and the team's own checks there, then save it as
  one patch (`git diff --cached --binary <lower commit>`) with `git apply --check` proven. It is not a worktree: no IDE
  opens on it, and the shared folder stays with its holder. Check that no other container-starting run is going before
  one that starts containers. Why: a draft written blind fails on the first compile, and the shared folder
  is often held by another session.
  **Review fixes for an open PR can be made the same way** while the folder is held. Two traps. A clone's `origin` is
  the folder it was cloned from, so run `git remote set-url origin <the repo's GitHub URL>` before any push. And
  PR Watch's local reader only looks in the shared folder, so it cannot mark a scratch-clone fix "fixed locally":
  send the staged diff with the reply, expect "push it as it is", and let the push review close it. Save the staged
  diff into the ticket folder too, because the scratchpad does not outlive the session. Why: a push from a clone of a
  clone went to the first clone and was refused; two reviews could not see the fixes.
- **After the user's import/format pass, re-check every non-code file the change touches** before committing: a
  formatter can break templates and config files that compile and the style check never look at (TEAM.md lists the
  render or lint command for each kind).
- **Opening the PR, when told to.** Commit subject **and** PR title are both
  `[<subtask key>] <Jira title>` — the subtask's Jira summary with its `[BE]`/`[FE]` prefix dropped. An area prefix
  stays, as on `main`.
  **A follow-up PR on the same subtask gets its own short title:** `[<subtask key>] <what this PR does>`, so two PRs
  into one service never carry the same title.
  No AI or Claude attribution anywhere in the commit or the PR — the team's code-style rule, which
  overrides any harness default that adds a trailer.
  Then:
  ```bash
  # With a shell of your own (a session PR Watch started opens its PR with `prw pr-staged`)
  git push -u origin feature/<KEY>
  gh pr create --base <parent branch or main> --head feature/<KEY> --title "[<KEY>] <Jira title>" --body-file <file>
  ```
  `--base` is the parent branch whenever this is stacked on an open PR, never `main`.
  **PR Watch asks the reviewers, not you.** Within about two minutes of the PR opening it asks the repo's reviewer
  group from PR Watch's settings, else the default group. You add no one and remove no one. Do not report an empty
  reviewer list in those first minutes. If the list is still empty after five minutes, or a person TEAM.md excludes
  is on it, tell the dev chat (pr-watch-dev). Do not fix it by hand. Why: two sessions reported orders #195 and #196
  as unasked on 2026-11-10 while the ask was 90 seconds away. Only PR Watch asks reviewers.
  **A stacked PR gets no test run, and none is started by hand** where the pipelines trigger only on PRs into `main`
  (TEAM.md says whether yours do). A stacked branch never merges; only `main` does. The PR gets its run once its base
  merges and it targets `main` (after the rebase onto `main`). Until then its Tests line says so and gives the local
  check: "Tests: no CI run while stacked on #<n>; it runs once this PR targets `main`. Locally on
  `<sha>`: `<TestClass>` 7/7, lint 0."
  **Nothing merges into a branch other than `main`, and an approval on a stacked PR does not count.** The stack is
  merged one PR at a time: the bottom PR merges into `main`, then the next one is rebased onto `main`, retargeted,
  and gets its CI run and its review there. Do not hold a push because it may drop an approval on a stacked PR; PR
  Watch asks the reviewer again (PR Watch DECISIONS, "Ask for reviewers"). Why: the user, "approves don't matter on non-into-main branches, cause it's gonna be merged one by one and rebased each
  time".
- **A PR that removes or renames a method breaks PRs merged just before it, without a conflict.** GitHub's
  "mergeable" only checks text: a PR merged first may add new callers of the removed method, and `main` stops
  compiling. Before it merges, rebase it on the latest `main` and compile everything, tests included, and say in
  its description which methods it removes.
- **A merge to `main` may be a deploy to dev** (TEAM.md says how your pipeline deploys). Then an ordering note never
  says "deploy after X", because nobody deploys separately. A flow blocker (see step 5) is a heads-up line saying what
  dev does until the other service catches up, never "Do not merge".
- **A story's text that no longer matches what was built by agreement gets a Jira comment, not an edit.**
  The story belongs to whoever wrote it; our own subtask texts we update. Put it in the status comment's
  "Differs from the ticket" section (next rule), not in a comment of its own.
- **The story gets one status comment, always in the same shape, kept up to date.** Post it once the first PR of
  the story is open, then edit that same comment after each change (a PR opens or merges, a blocker clears); never
  add a second one. Write it from [JIRA-UPDATE-TEMPLATE.md](JIRA-UPDATE-TEMPLATE.md) to `JIRA-COMMENT.md` in the
  story folder. The sections are always in this order: Summary, Pull requests (a table), Differs from the ticket,
  Not changed, Waiting on, For QA. Leave out "Differs from the ticket", "Not changed" and "Waiting on" when there is
  nothing to put there. "For QA" is always there, saying "No" with the reason when nothing can be tested.
  **Every AC built differently from its Jira text goes under "Differs from the ticket" without asking**: what the AC
  says, what was built, and why its goal still holds or who agreed. Post it with
  `prw jira comment <STORY> JIRA-COMMENT.md`, then edit it with `--update <comment id>`. Keep the id
  in `WORK.md`, and open the comment in the browser. A task with no story is its own story here.
  **PR links come from `gh pr view <n> --json url --jq .url`, never typed.** A typed link to the wrong host leads
  nowhere (TEAM.md names the team's GitHub host).
  **QA can use whatever TEAM.md lists** (the HTTP API, the database, the message topics). Every step is a call ready to
  send (method, path, header, body), a query that runs as given, or a topic, key and the records expected in order.
  Check the table and column names against the code, and add whatever setup a query needs (TEAM.md lists it). A query you put in the status comment is run once in the team's database console before it is posted: post it only when it ran as written and returned the values you name. In a session PR Watch started that cannot reach the console, post the query with the mark "Not run in dev", as prw-pr-implement says. Each
  Expected line names its AC and shows real values. Whatever none of these show goes under "Not visible to QA", with
  the automated test that checks it. A case that needs a write QA cannot make goes there too, with the automated test that covers it. TEAM.md says what QA can write; a read-only database is the usual case. Why: a note gave a case whose rows only a write could set up, and the tester had to ask the developer for test data.
  "When" names the merge that puts it in dev and any other team's ticket a step
  still needs. A message that is deleted right after it is sent is checked on its topic, not in the database.
  **Every id a step uses says where it comes from**, and a step that must hit the same thing again says so ("the same
  id"). **Bodies are complete**: every selection of the call, the first call and the correction both written out; a
  shortened body can send QA's call to another record. **Expected gives the API values QA reads too**, not only the
  query.
- **Subtasks close as their PRs merge; the story goes to Ready to Test with the comment for QA.** A subtask whose
  PRs all merged moves to the closed status (`prw jira transition <KEY> <move>`; TEAM.md names the status and its
  move), unasked, with a short comment first saying why it is done: what merged, what it delivered, where it is (dev
  deploy running, in dev, a release). The story is never closed: once its last PR merged and the dev deploy succeeded,
  move it through the statuses TEAM.md names, to the one QA picks up, yourself (print the moves first), with the status
  comment's For QA section up to date: that is the comment for QA. A ticket whose For QA says "Can QA test it: No"
  goes to the closed status (TEAM.md names its move), never to Ready to Test. Say the story's status in the reply.
  In a session PR Watch started, PR Watch makes these moves and the session writes no close comment.
- **A merged PR's branch is deleted, unasked, in the same step.** `git fetch -p`, then for the PR's branch:
  `git cherry -v main <branch>` must print only `-` lines (squash merges need this; `git branch -d` refuses them),
  not checked out in any `git worktree list` entry, then `git branch -D <branch>` and say its old sha in the reply.
  GitHub deletes the remote branch on merge; delete it with `git push origin --delete` only when it is still there.
  Why: a merged PR once left its local branch behind: "and about cleaning up branches that are merged?"
- **Private review findings live on the My PRs page; the session hears them only when told.** After a push, PR
  Watch's private pass files its findings on the card. It sends them to the session on the PR's branch only with that PR's Auto-fix on, or
  when the person presses Send to my session. Answer a finding with `prw settled <repo> <pr> <id> <outcome> "<why>"`.
  Before saying a PR's review is clear, read its open items (`prw open <repo> <pr>`): a later pass may have
  filed a new finding after you replied "fixed".
  Before saying a reply is stuck, or posting one with `gh`, read `prw waiting <repo> <pr>`: it says which replies are
  written, due, posted (and when) or unsure, and what push or note is staged. Why: a reply posted at 15:08 was called
  stuck at 15:20 and 15:48 because no word said "posted".
- **With a PR's Auto-push on, PR Watch pushes the staged fixes.** The user turned that switch on so the settled fixes
  go up without them. Stage them and say so with `prw fixes-staged <repo> <pr> [--note <file>]`: PR Watch
  folds them into the PR's one commit, pushes with a lease and posts the push note and the replies. Never push them
  yourself. With Auto-push off, the push waits for the user as any other.
  Why: a PR once sat with its fix staged and settled, waiting for a "yes" after PR Watch said push, with Auto-fix,
  Auto-push and Auto-merge on: "I expect it to be resolved by itself and yet something is stuck". The maintainer,
  2026-10-27: "Yes, PR Watch pushes".
- **Every push to an open PR gets a PR comment: what changed and why.** Name the commit, then one numbered line
  per change, led by the problem it fixes, then what was run. Post it in the same step as the push, not when asked.
- **A follow-up PR on a merged subtask opens with why it exists.** Name the earlier PR that merged, then what
  was decided after it, by whom and when (Slack, Jira), in two or three plain sentences. Without it a reviewer sees
  the same ticket key twice and can't tell what changed.
- **The description stays true after every push.** A review fix that changes behaviour adds its numbered line
  to the description's list, not only a PR comment; a "merge X first" note is rewritten the moment X merges, or a
  reader holds the PR for nothing.
  The "Tests:" line names the commit it ran on, or links the CI test run; a local count from before later pushes
  is out of date. A run that is still going is written "running, result to follow" and then filled in (green with the
  count, or red with where) the moment it ends. Never set a build from an older head next to the new one: it reads as
  covering commits that added tests since. A numbered item says only what this PR changes; something kept as it was
  starts with "Unchanged:", or a reviewer looks for code that isn't there.
  Anything that depends on another open PR says it is open and that both must merge ("#<n> (still open) adds
  the alert; it can fire once both #<n> and this PR are merged"), never "starts firing once this merges".
  When the Tests line cites older commits, say why the head needs no rerun (what the later commits touch).
  "Same change" holds only when range-diff marks every commit `=`: a local count from before an amend (even a
  one-word fix) or a rebase over another PR's newer commit goes, and the CI run on the head stands alone.
  A claim that a test fails without the change ("fails with main's config") must be one the committed test can show:
  a test that needs a bean the old code lacks cannot even start there.
  "Tests:" is a list: each test by `Class.method` with the numbered items or AC it backs, then the CI run line last.
  A run alone tells the reader nothing about which test proves what.
  **When a PR the story depends on merges, fix every open PR of the story in the same step, not only the one in
  hand.** Read each open PR's body, one command per PR: `gh pr view <n> --json body --jq .body`. Look in each for the
  merged PR's number and for "still open", "publishes when", "merge … first".
  The Jira status comment is part of the same sweep.
- **The description is minimal, blunt and stupidly clear.** Follow `writing-std`: short words,
  short sentences, numbered items, each one led by its conclusion as a flat fact. It is read by
  people who were not in the session and may not be native English speakers, and a long body means
  the one line that matters — usually "do not deploy this yet" — gets skipped. Cut anything that
  does not change what the reader does: no narrative of what was investigated, no list of every
  file touched, no restating the diff. The mechanism lives in `WORK.md`, not in the body.
  What earns a place: what it adds in one line, the base branch if it is not `main`, anything that
  will go wrong if someone merges or deploys it in the wrong order, why CI is red if it is, and the
  test result in one line.
- **Commentary goes in the description, measurements go in one comment.** `gh` runs from the user's
  account, so commentary on a PR they authored reads as them leaving notes for themselves. What changed,
  why, what they must decide and follow-ups all belong in the body (`prw pr-edit <repo#number> --body-file <file>`).
  Timings, CI job durations and per-class tables go in a single **"Measurements"** comment naming the
  commit they refer to — they are evidence for one commit, and keeping them out of the body stops the
  description churning on every re-measurement. Update that one comment rather than adding more.
  Move any other posted commentary into the description and delete it:
  `gh api -X DELETE repos/<owner>/<repo>/issues/comments/<id>`.
- **Keep the description true after every push.** Re-read the body and fix anything it now states
  wrongly — a description that describes the previous commit is worse than a short one. Numbers
  measured before a later commit must be re-measured or removed, not left standing.
- Update `WORK.md`: tick what is done, move what is left, record decisions taken, each with the link to where it
  was taken.
- When your user decides something about the story in this chat, keep it on the story at once with
  `prw decision <KEY> "<decision>"`, with `--link <url>` when it was decided somewhere else. PR Watch's fix and review
  sessions read the story's decisions, but never see this chat. Why: on 2026-11-12 a story's pick ("no jq, the
  integrity test in LocalStack") lived only in its chat, and the fix session pushed a PR against it.
- **A decision someone took is cited with a link to it, never with a name and a date alone.** In a PR description,
  a PR or Jira comment, a ticket text: "the architect decided in [this Slack thread](…)", not "the architect decided on <date>".
  Link the thread, or the one message when the thread is long. When the notes have no link for it, ask the user
  for the link before writing the line, and do not post the text without it. Record the link in `WORK.md` next to
  the decision the moment it arrives. On every sweep, a posted line that cites a decision with no link gets one.
  Why: a name and a date cannot be checked later. A reader cannot find the message, and the line becomes our word
  against someone's memory.
- Report: what changed, test counts, what is still blocked and on whom.
- **Triage what is left, do not just list it.** The goal is delivery, not perfection. Say which of
  the remainder means the work is **wrong** — a business rule missed, an ADR or data-model conflict,
  an operational consequence, or an AC the subtask claimed to prove and does not — and which is a
  follow-up for the story. Never report that the build passes or that nothing stops a merge; that is
  already visible and says nothing. An unranked list of everything imperfect reads as "not done" and
  stalls the hand-over. Same split the `pr-review` skill applies to review findings (section 4.5).

### The sweep: comments and descriptions, GitHub and Jira, every time something moves

Comments and descriptions on the PRs and on the tickets are part of the delivery, not an afterthought: review comments
left unanswered for hours, and replies that overclaim, both cost a reviewer's trust. Run the whole sweep, unasked, on
each of these: work on the story resumes; a push to any PR of the story; a PR of the story opens or merges; a review
lands (GitHub or PR Watch); a blocker's ticket or PR moves; before reporting a PR as "waiting for approval" or the
story as done; and when asked to "update Jira" or "check the comments".

**GitHub, every PR of the story that is open or merged since the last sweep:**
1. **Others' comments.** Read inline threads, reviews and PR comments:
   `gh api repos/<owner>/<repo>/pulls/<n>/comments` and `gh pr view <n> --json reviews,comments`. Every thread
   someone else opened ends with an answer from us: after the fix is pushed, reply in the thread
   (`gh api repos/<owner>/<repo>/pulls/<n>/comments/<id>/replies -f body=…`) with what changed, or why not. A comment
   an earlier change already settled gets a reply naming that change. Then **resolve the threads that are fixed**
   (GraphQL `resolveReviewThread`; thread ids from `reviewThreads`). **Keep open** every thread we disagree with
   (e.g. a name kept against the ask) or that waits on something (a follow-up ticket), so it stays visible; a
   waiting thread gets a reply saying what it waits on.
2. **Our own replies and push notes.** Check each claim against the code at the head. "X covers it" names the test
   that does, and only if that test really fails without the line. Not answered yet: edit it in place
   (`gh api -X PATCH repos/<owner>/<repo>/pulls/comments/<id> -f body=…`); answered: add a short reply that corrects it.
3. **The description**, by the rules above: the Tests list with the CI result filled in, every numbered item true at
   the head, no "still open" or "merge X first" left after X merged. Every decision the change rests on is linked to
   its Slack thread as a named link ("[owner thread](…)"), only the threads relevant to that PR's change, and PRs of
   one change in other repos link each other. This holds for the PRs other sessions open for us too: tell them which
   thread belongs in which PR.
4. **PR Watch's private review findings** for the PR (rule above), and the one Measurements comment if there is one.

**Jira, the story and every subtask, fetched fresh** (`prw jira fetch <KEY> <out>`, never the folder's
XML, which can be hours old):
1. **Status and assignee.** A ticket with an open PR is in the team's "pending" status (TEAM.md names it); a subtask
   whose PRs all merged is closed. A mismatch is said in one line and moved on the user's word (`jira-ticket` §4c:
   moves only when they ask).
2. **Others' comments** (QA, product owner, architect). Each gets a reply, never an edit of theirs:
   `prw jira comment <KEY> <file> --reply-to <id>` (`jira-ticket` §4b). Re-check every claim in it first.
3. **The status comment** (rule above): PR table states, "Waiting on" (re-fetch each blocker's status), "When", "For
   QA". Edit it with `--update <id>`. "In dev" only once the deploy run on `main` for the merge commit has
   succeeded (TEAM.md names the workflow; `gh run list --branch main --workflow <name>`); until then "Merged, dev
   deploy running".
4. **Our other comments** (one per follow-up PR on a closed subtask, `jira-ticket` §4c). Reread each; one that is out
   of date is edited in place (`--update <id>`), unless a reader has reacted to it: that one stays as it is and gets
   a short threaded reply under it (`--reply-to <its id>`) saying what changed (`jira-ticket` §4b). When several of
   ours moved together, one plain comment covers them all, each named by a link to it ("Both follow-ups are merged
   and in dev: [#<n>](…?focusedCommentId=<id>), [#<m>](…<id>)").
5. **Descriptions.** A subtask we wrote is kept true to what was built: edit its Jira text ourselves with
   `prw jira description <KEY> put <file>` (`jira-ticket` §4d: change only the blocks that must change, keep the backup),
   and keep its ticket file (`<KEY>.md`) in step. The story belongs to its author: a difference goes in the status
   comment's "Differs from the ticket", never an edit (rule above).
6. **QA reads one message: the status comment's For QA.** When changes land on a story QA already has (follow-ups,
   new ACs), add them to that section as scenarios, never as a comment of their own: QA steps spread over several
   comments get missed. A table (scenario, AC, PR), the calls and the query once, then per scenario numbered steps
   with real values and an Expected line per step, and "Not visible to QA" naming the test for each effect QA cannot see.
   "When" says what is in dev now and what waits for which merge; update it when that merge lands. Same QA rules as
   above (verify every endpoint and column in the owning repo). The follow-up notes (one per
   follow-up PR, step 4) keep their decision text but carry no QA steps.

**Record and report.** One `WORK.md` line: when, what changed, the comment ids. Then one line per PR and per ticket:
changed, nothing to change, or waiting on whom.

### When someone asks how much work something is

Never quote a number before these checks:
1. **Split it into pieces a subtask would be**, one line each, per repo.
2. **Compare each piece with a similar Jira subtask**: its original estimate and time spent
   (`timeoriginalestimate`, `timespent`, `aggregatetimeoriginalestimate` through the REST search).
   Name the ticket you compared with.
3. **Read what the consumer does today** in its own repo. The expensive surprises live there: a consumer that
   silently drops a second message turns a small change into a large one.
4. **Pick the comparison closest in shape, and prefer our own recent actuals.** A full end-to-end suite
   is not a one-change test subtask; a comparable that is still in progress is a floor, not an estimate.

Sizes of a day or more are written as days with the hours after them: `1d (8h)`, `1.5d (12h)`, `about 4d (30h)`;
under a day stay in hours (`6h`).

5. **Work Claude will do is sized from measured time, not from Jira.** Jira comparables are a human
   developer's hours. For our own pieces, measure recent subtasks from "you do it" to the PR (the session
   transcript has the timestamps) and give that, with the team-scale number beside it when others need
   to compare. A suite a developer would size in days can take Claude about an hour.
6. **Size every option, "do nothing" included, from today's code.** Trace it to the message the
   consumer gets. An option sized at zero can turn out to lose data the consumer never sees.

Other teams' pieces are "not ours to size": give the range of their similar tickets and say so.
Put it in a file (`<THING>-ESTIMATE.md`: the case, a table of pieces with hours and comparisons, what
makes it bigger than it looks, our recommendation). A guess dropped into a Slack draft can be off by a factor of
several once checked.

### After a correction or a review round: learn, in the same turn

Every correction from the user and every review comment we accept is checked for a **general rule**
before the work moves on. Ask: would this bite again in another ticket, another service, another
reviewer's PR? If yes, write it into the skill that governs that kind of work, with the reason:

| The lesson is about | Skill |
|---|---|
| main code: layering, naming, money, singletons, ports | the team's code-style skill |
| test code | the team's code-style skill (its test rules) |
| running checks, reading build output | the team's verify skill |
| delivering a ticket: branches, hand-over, commits, PRs | this skill |
| the team's own facts: repos, people, statuses, the dev environment | `TEAM.md` |
| messages to people: architect, Slack, Jira comments | `writing-std` |
| ticket text | `write-ticket` |
| reviewing someone else's PR | `pr-review` |

Then say in the reply which skill changed and how, so the user can veto it. A fix without the rule means the
same comment comes back on the next PR. `pr-review`, `writing-std`, `jira-ticket` and
`check-reference` ship with PR Watch; the app keeps edits made to them, so edit them the same way.

---

## Talking about the work

*Simple short words, the answer first, the depth in WORK.md.*

The team are not native English speakers. Simple short words, short sentences, no jargon.
Lead with the answer, then the detail, and only detail that changes a decision. Keep chat answers
short; the depth belongs in `WORK.md`.

## Settle

*Hand this chat over and start fresh. The ticket goes on; only the chat is cleared.*

A long ticket chat gets heavy: every reply rereads all of it. Settle writes a note in the ticket's `WORK.md`, clears the
chat, and starts a fresh one from that note. The user can also type `/settle` in a ticket session. Your team skill may
change this section, as it changes any other step.

### Can this session clear?

Clear only when the tool `mcp__ticket-settle__clear` exists. No such tool (the mod is not installed, a `claude -p` run,
a session PR Watch started): do not hand over. Work as before and say so in one line. The tool refuses by itself in a
session PR Watch started.

### When

On your own, hand over and clear:

- **After finished work.** A subtask is pushed and recorded in `WORK.md`, or a PR is opened and its notes are posted.
- **During a long wait on someone other than the user.** A reviewer, CI that takes long, the architect, another session.
  Long means more than a few minutes of real waiting.

Do not clear on your own:

- On a question to the user. They answer in this chat, so keep it.
- For a short wait. A fresh chat rereads this skill, TEAM.md and `WORK.md` (about 20k tokens), more than a short wait
  saves.
- With edits that are not committed and not recorded, a test or build still running, or a lock held on a folder.
  Finish or record them first.

When the user types `/settle`, do it now, whatever the moment. Put anything uncommitted in the note instead of
refusing.

### How

1. Record the work first, as step 6 says: `## Done`, `## In progress`, `## Todo`. The hand-over adds to those; it never
   replaces them.
2. Write `## Hand-over <name>` at the end of `WORK.md`. `<name>` is this session's name, `<CODE>-<repo>` (the ticket
   board gives it; no name yet: the story key and the repo folder). Read `WORK.md` first and check its time: another
   session may have written, and the folder is not under git. One section per session; replace yours, never another's.
3. The section holds, as short lines:
   - **Cut off:** where the work stopped, in one line.
   - **Next:** the one next step.
   - **Branch:** its name, and its state (clean, or the uncommitted files and why).
   - **Waiting on:** who, for what, since when. The open question word for word, if there is one. The chat is wiped,
     so a question only on the screen is lost.
   - **Do not redo:** what is done and checked, so the fresh chat trusts it.
4. Read the section back. Is `Next` enough for a reader who saw nothing of this chat? If not, fix it.
5. Call `mcp__ticket-settle__clear` with the story or subtask `key` and the hand-over `name`.
6. End the turn with exactly this line and nothing after it: `Handed over: <KEY>. Clearing.`

The chat clears at the end of that turn and a fresh chat starts with a prompt that begins `Resume` and the key.

### Resume

A prompt that begins with the word Resume and a ticket key means you are the fresh chat. In order:

1. Load `ticket-workflow` (the team skill) as for any ticket, then read `WORK.md` top to bottom.
2. Find the `## Hand-over <name>` the prompt names. Not there: list the hand-over sections, take the one for this repo,
   and say which. None: say so and go on from `## In progress`.
3. Call `mcp__ticketboard__open` with the key.
4. Check what moved while the chat was gone: `git status`, the branch, the PR and its CI, new review comments, the
   `WORK.md` time.
5. Do `Next`. Do not redo what `Do not redo` lists.
6. If it waits on someone, see whether the answer came. Came: act on it. Not yet: say in one line who it waits on and
   stop. Do not poll in a loop. A question to the user is asked again in full.
7. Delete your hand-over section from `WORK.md` once the work is picked up. Read the file again right before you
   write; another session may have changed it.

### The board

It ignores the section. Put nothing in it that the board should read: the subtask table, `Check:` lines and Acceptance
rows stay in their own places. A Slack link in it would show in the board's Slack card, so write links where they live.

## This skill is unfinished on purpose

*Edit this file the moment a pattern shows, without asking; keep it general.*

It is a record of what has been learned so far, not a fixed specification, and Claude should edit it during a
session rather than at the end of one. Update it the moment a pattern shows itself:

- **The user corrects the same thing twice.** One correction is a mistake; the second is a missing rule. Write
  the rule down, with the reason, so the third correction never has to happen.
- **A step turns out to be wrong, incomplete or in the wrong order** — fix the step, do not work around it.
- **Something cost real time to work out** — a non-obvious gotcha, a tool that needed a specific flag, a check
  that had to be read before it could be trusted. That belongs here while it is still fresh.
- **A decision was taken and an alternative rejected.** Record the rejected one and why, or it will be proposed
  again in a later session.
- **The user states a preference about how the work is done**, not just what the work is. That is a standing
  instruction and outlives the task.

**You have standing permission to edit this file at any time — do not ask first.** The user has said so
explicitly; treating each edit as something to be approved is the failure mode this section exists to prevent.
Edit it mid-session, the moment the pattern shows, not in a tidy-up at the end.

Write the rule plus its reason — a rule whose reason is missing gets dropped the first time it is inconvenient.
Keep both general: this skill is a set of rules for any ticket and may be shared, so no personal names, ticket keys,
file, branch or session names, dates or quotes. The case that taught the rule belongs in that ticket's `WORK.md`; the
facts of your own team belong in `TEAM.md`.
Say plainly, in the reply, that the skill was updated and what changed, so the user can veto it. Two things are
still worth raising rather than deciding alone: a new rule that contradicts one already written here, and
anything that would rewrite an instruction the user gave in their own words.
