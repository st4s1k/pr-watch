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
(`ticket-workflow config jira_site`, `tickets_dir`, `services`).

- No `TEAM.md`, or a part of it empty: say which part is missing, ask the user for it, and write the answer into
  `TEAM.md`. Never guess a site, a repo or a person.
- A rule below that says "TEAM.md names it" (a Jira status, a skill for code style, a check to run) is the team's own:
  use what TEAM.md says, and ask when it says nothing.
- `TEAM.md` is the user's. A release of this skill never ships or replaces it.

**Open the ticket board when work on a ticket starts or resumes.** When you have the `mcp__ticketboard__open` tool, call it with the
story or subtask key: at once on a resumed ticket, and on a new one as soon as step 1 has put its Jira export in the
tickets folder. It opens a pane with the story's subtasks, their steps 7 to 11, the ACs, what is next and what waits.
If it answers that the pane is not shown (a narrow terminal), tell the user to type `/ticketboard`. No such tool (the
board is not installed, a session on Antigravity, a repo with no tickets folder, a `claude -p` run): skip it. The board only reads, and it reads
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
chat: `ticket-workflow ticket-reopen <KEY>` reopens it in Jira (PR Watch makes the call; a session never writes to Jira), and
`ticket-workflow ticket-start <KEY>` starts its fix session on a `-fix` branch. Never run either by yourself. Why: a ticket Jira
reopened after its PR merged had no way back, and the chat answered "I have no write access to Jira".

**Started from the board.** The board can start a ticket (a Stories row with no branch yet, a typed key, or
`/ticketboard KEY` for such a story): after the person confirms in the pane, it runs `/ticket-workflow start KEY` and
already shows KEY. When you have it, still call `mcp__ticketboard__open` once the export is in the
folder: it only reads the board again. The board never starts this skill by itself, so the two never call each other
in a loop.

**Move the ticket to In Progress when work starts, unasked.** On every start, once step 1 has the export: the subtask
being started (or a task with no subtasks), and its story too while the story is still open. Only from the first
statuses (TEAM.md names them): a ticket already further on stays where it is. Apply the move leading to In Progress
with the Jira words of PR Watch's start and end, and say the new status in the reply. A session you
started by hand reads that start and end with `ticket-workflow guard words build`. The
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
| "The ticket changes a contract another repo owns" | **step 6** — tell that repo's session directly (when you have a way to message a session); it builds it |
| "Another repo has to do something" | **step 6** — find that repo's session (when you can list sessions; else ask the person) and tell it directly |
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
`jira-ticket` skill fetches them: `ticket-workflow jira sync <any-key>` resolves the story, downloads it plus every subtask into
the right folder, and `ticket-workflow jira render` turns the XML into readable text.

- Read the **parent story** and **every subtask**. Subtask XMLs often come back with an empty
  description — that is a known export bug, not an empty ticket; use the comments and say so.
- **The XMLs go stale.** If anything looks contradictory or thin, re-run `ticket-workflow jira sync` before
  building — no need to ask anyone for a re-export.
- Pull out: the goal in one sentence, the acceptance criteria, and the named integration tests.
- Once the export is in the folder, open the ticket board, when you have it (`mcp__ticketboard__open`, see the top of this skill).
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

Read `references/order.md` when you decide the order of the subtasks.

When the current subtask cannot start until one or more open sibling subtasks finish (after the user confirms, if you asked), record the wait with PR Watch's `waits-for` step instead of writing only to `notes.md` and idling. PR Watch records the order, parks `<KEY>` as waiting, ends this session, and starts the first unblocked sibling on the next check.

## 6. Write `WORK.md`

*Keep one shared, plain todo file per story that lets the work resume.*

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

Read `references/other-repos.md` when work belongs to another repo, another session did work on the ticket, or a contract changes.

## 7. Branch — one per subtask

*One branch, one commit and one PR per subtask, named `feature/<KEY>`, in the repo's own folder.*

Read `references/branch.md` when you branch, commit or push a subtask.

## 8. Write the code

*Follow the team's code-style rules, stay inside the subtask, and leave what you touch a bit cleaner.*

Read `references/code-and-tests.md` when you write the code, the tests or verify.

## 9. Write the tests

*Every new behaviour gets a test, and the test must fail without the change.*

Read `references/code-and-tests.md` when you write the tests.

## 10. Verify

*Run the smallest sufficient check once, read its output correctly, and fix a red required check even when it is not ours.*

Read `references/code-and-tests.md` when you verify.

## 11. Hand over

*Stage the work for the user, open and keep true the PR and Jira texts, and report what is left ranked by what is wrong.*

Read `references/hand-over.md` when you hand over, sweep comments or descriptions, estimate work, or learn from a correction.

## Talking about the work

*Simple short words, the answer first, the depth in WORK.md.*

The team are not native English speakers. Simple short words, short sentences, no jargon.
Lead with the answer, then the detail, and only detail that changes a decision. Keep chat answers
short; the depth belongs in `WORK.md`.

## Settle

Read `references/settle.md` when the session may clear its chat, or on `/settle` or `/handover`.

## This skill is unfinished on purpose

Read `references/unfinished.md` when you find a gap in this skill.

