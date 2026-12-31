---
name: prw-write-ticket
description: 'Write or rewrite a Jira ticket body (story, subtask, bug) as one markdown file. Never on your own initiative. Loaded by your own write-ticket, or by PR Watch''s sessions directly.'
metadata:
  skill-docs-version: "4"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

# Write a ticket

One markdown file, in one fixed structure. A ticket only when the user asks for one. The user either pastes it into
Jira or asks for it to be created: then create it with `ticket-workflow jira create` (section 9) and change a
ticket that exists with `ticket-workflow jira description` (jira-ticket §4d), never with hand-built REST calls.

Work nobody owns still goes to the person who decides first (a finding, a message); a ticket only when they ask.

## 1. Gather — real sources only

1. The ticket, if it exists (`jira-ticket` skill: `ticket-workflow jira sync`, `ticket-workflow jira render`). For a subtask, the parent story's
   acceptance criteria and its sibling subtasks.
2. What people decided: the thread, the Jira comments or the notes the user pasted. Note the dates; a newer
   ticket or decision wins over older notes.
3. The code and tests: real codes, field names, and numbers taken from test cases.
4. The reference repos (the `check-reference` skill: the config's reference repos, at their latest main) when the
   ticket rests on a rule there.
5. The user.

Every line of the ticket traces to one of these. A line that traces to nothing is cut. A gap that
matters goes into Open questions as "not known / to confirm". Never guess owners, environments,
deployments or decisions. Do not name a production environment the sources do not name: a ticket
that says "in production" claims a deployment nobody showed you.

**A ticket that claims a technical problem is checked before it is written**, not taken from the review comment
that raised it. Check the premise in the code, the libraries the service really uses (resolved version, not
`main`) and the reference repos, and state the impact they give it. Example: a review said the shop's order service
runs all its timers in one pool and a ticket was asked for. The check confirmed it (one pool, no other scheduler,
a new library version adds two jobs), found a 9th job the review missed, and found what the ticket lacked: the
reference repo calls the lock an efficiency measure, so the impact is repeated work, not a wrong refund.

## 2. Write — this structure, this order

Drop any section with no real content. Never fill one because templates usually have it.

```markdown
# <KEY> · <Jira title, as the project writes them>

Subtask of [<PARENT>](<link>) · <n> of <m>, after [<KEY>](<link>), before [<KEY>](<link>)

## User story

**As a** <role that exists>  
**I want** <one thing>  
**So that** <the outcome for them>

**Words used here**
- *<term>:* <a few plain words>

## Context

<What happens today, in 2–4 short sentences.>
<One real example with real numbers: from dev data, a test or the thread.>

## Behaviour

<One table when there are several cases (rows = cases, columns = what happens).>
<Or a short numbered list of the changes, for a technical subtask.>
- **<Term or rule>:** <only what the table doesn't already say>

## API change

<Old response → new response. Who calls it and must adapt.>

## Acceptance criteria

1. **<Short title>**  
   **Given** <state, with numbers>  
   **When** <one action>  
   **Then** <observable result, with numbers>  
   **And** <more observable result>

## Dependencies

- **Covers:** [<STORY>](<link>) AC <n>
- **Depends on:** [<KEY>](<link>) (<what it gives this ticket>)
- **<Other team>:** a matching ticket for <what they build>
- **QA:** retest [<KEY>](<link>) against <what changed>

In the New ticket chat, each ticket named here (the parent aside) is also one Jira link, set with `link=`: must finish first "is blocked by", this one first "blocks", same area "relates to". Both say the same tickets.

## Open questions

- <Question in one line>

## References

- **Reference repo** (`<repo>` @ `<sha7>`): [<§ name>](<link pinned to the sha>) · …
- **Decision records:** [<record title>](<link>) · …
- **Tickets:** [<KEY>](<link>) <what it is> · …
```

Section rules:

- **Subtask line**: only when the ticket really is a subtask. A standalone ticket has none.
- **User story**: stories and standalone tickets. A subtask skips it; the parent carries it.
- **Words used here**: only terms a tester or a new developer would not know. 2–6 of them.
- **Behaviour**: each rule lives in one place. If the table says it, the bullets and criteria don't
  restate it. Work that another team builds (another team's screen) is not described here; it goes to
  Dependencies as "a matching ticket".
- **API change**: its own section whenever a request or response changes. A breaking change never
  hides inside QA notes or a criterion. It comes with an examples file (step 6).
- **Where to start** (optional, dev tickets only): the entry point and the existing pieces to reuse,
  as links. No code design; that is the developer's.
- **Done when** (optional): only what the criteria don't cover (API description updated, examples attached).
- **Out of scope**: only items someone said, or a sibling ticket owns (link it).
- **Open questions**: a ready ticket has none. The detail goes to the person in one Jira comment on the ticket;
  this section only lists the questions, with no pointer to the comment.

## 3. Acceptance criteria

*Write the criteria as numbered Given / When / Then items with real numbers.*

- Numbered. Bold short title on the number line. **Given / When / Then / And** bold, each on its own
  line, indented under the number (3 spaces; 4 from item 10), each line ending in two spaces.
- No bullets under the title, no code block, no `Feature:` / `Scenario:` Gherkin block.
- One **When** per criterion. Two actions → two criteria.
- Real numbers a tester can check: "2 orders and 1 refund", "paid 58.50, corrected to 18.50, delta −40.00".
  Never "the counts", "some orders", "live counts".
- **Then** states what can be observed: response code, field values, message published, what the
  record reads. No class or method names.
- A refusal ends with **And** nothing changes.

## 4. Wording

*Plain short words, linked sources, and the writing-std rules for every sentence.*

- Follow the `writing-std` skill for every sentence. Short plain words. Three sharp points beat thirty.
- Links, never bare paths. Reference-repo and code links pinned to a commit.
- **Every named source is a link where it is named**, not only in References: a decision, a write-up, a test, a
  question asked in a thread, another ticket. A source with no address of its own (a PDF, a reply) links to where
  it was shared, such as the thread. No address known: ask the user before creating the ticket, not after.
  Example: "the write-up", "our test" and "asked in the thread" went into Jira as plain words; the description was
  edited twice after creation to add the links.
- No "owner" or "the team decides" without a name.
- Never mention Claude or AI.
- The title stays the Jira title. Commit and PR titles are ticket-workflow's business.
- A new ticket's title starts as the sibling's does (a service tag, if the project uses one), so the dev doesn't
  guess.

## 5. The "best BA" pass — before showing it

Answer each one; fix what fails:

1. Can a tester check every criterion with the numbers written there?
2. Exactly one **When** per criterion?
3. Is any rule stated twice (table, bullets, criteria)? Keep one.
4. Is a breaking change anywhere but its own section?
5. Is there a line nobody said, or a section filled for the template's sake?
6. Is any person, owner or team named without being real?
7. Could each line be read aloud in a meeting?
8. Line breaks intact: `grep -c '  $' <file>` counts at least 3 per user story + criterion lines.
9. Read the body once for names only: every decision, document, test, thread and ticket key it mentions
   is a link at that spot. List any that is not, and get its address before creating.

When the user asks "is this the best BA you can be?", run this pass honestly and list the real
problems, not formatting.

## 6. API examples — whenever there is an API change

`<KEY>-API-EXAMPLES.md` next to the ticket body, for the user to attach to Jira. One request and
response per row of the Behaviour table, plus 400/404 where they apply, then a short table of the
messages each call publishes.

Build every line from the code, never from memory:

- **Path**: the base path the service is served under + the route. A ticket once missed the base path's prefix.
- **Headers**: the ones the endpoint and filters really require.
- **Error body**: what the error handler returns, fields in the order they come out. In one ticket the order
  changed when the code moved from a details entry to a field of its own, and the examples had to be fixed twice.
- **Message text**: copied from where the code builds it, with realistic ids and counts.
- **Real bodies for 400/404**: a bare status line looks unfinished; show what the handler returns.

## 7. Keep it in sync

The body is pasted into Jira more than once. One ticket changed three times after the first paste (a new
refusal, a new criterion, a review fix).

- After a code change, a review fix or a new decision: update the ticket file and the API examples
  in the same pass.
- Tell the user exactly which parts changed ("table row 3, bullet 3, criterion 7, Notes removed"),
  so they re-paste only those.
- An update after Jira itself changed: re-sync the ticket first, then edit the same file.

## 8. Save

*Save the body and its API examples next to the ticket's other files.*

- Existing key: `<tickets_dir>/<service>/<EPIC>/<ROOT>/<KEY>.md` (`ticket-workflow config tickets_dir`) and
  `<KEY>-API-EXAMPLES.md` (jira-ticket §3).
- Not created yet: `TICKET-BODY.md` (and `API-EXAMPLES.md`) in the folder of the ticket it came from.
  Once it is created and has a key, move both to the new ticket's own folder as `<KEY>.md`
  and `<KEY>-API-EXAMPLES.md`. A body that stays in another ticket's folder needs a note in its `WORK.md` to
  explain where it is.
- Say the path in one line and stop.

## 9. Create it in Jira — when asked

*Create the ticket in Jira from the saved body, only when the user asks.*

**Read the team's ticket rules first.** The part "Creating a ticket (write-ticket)" of the `ticket-workflow` skill's
`TEAM.md` has the title tags, the type, the team fields and the labels of the team's tickets. Read it before you create
a ticket. No such part, or it is empty: ask your user and write the answer there. Never guess a tag, a field or a label.
Why: a ticket was created with a sibling's title form, without the tags the team's rules ask for, and had to be renamed.

```bash
ticket-workflow jira create <body.md> --project <KEY> --type Task --like <recent sibling> --parent <epic> --relates <KEY>,<KEY> [--dry-run]
```

- **Parent**: the epic of the ticket the work came from (the one in `--relates`), when the user names none. A sibling
  copied for fields can have no parent. Why: a follow-up task was created without an epic and the user asked for its
  related ticket's one.
- **Project**: the story's key prefix; else the start of `ticket-workflow config jira_team` ("ABC" of "ABC-Owls"); else ask.
- **Type: Task** unless the user names another.
- **Fields come from a recent sibling ticket** (`--like`): same epic, same team. It copies whatever that ticket set
  on the target type's create screen (team, work-stream, labels, priority …) and leaves assignee and sprint empty:
  those are planning choices, say so. A field the screen lacks is left to Jira's default.
- `--dry-run` first: check the summary, the copied fields, and the unwrapped text.
- After: re-read the issue (fields, links, criteria line breaks), move the body to `<service>/<EPIC>/<ROOT>/<KEY>.md` (section 8), fetch the
  XML there, and link the key where the work came from (the review thread, WORK.md). When the new ticket has an
  `is blocked by` link, transition its status to `Blocked` right after creation (e.g. `ticket-workflow jira transition <KEY> 23`),
  because a blocked ticket left in `Open` looks ready to pick up on the board (the maintainer, 2026-12-31).
- A later change to the body of a ticket that exists: follow `jira-ticket` §4d, which says what may be edited and how.

## In PR Watch's New ticket chat

When PR Watch started this session for its New ticket chat (its first prompt says so), you draft with
`ticket-workflow ticket-draft`, and PR Watch creates or edits the ticket when your user presses Create it (or Update)
or asks you in chat. Never run `ticket-workflow jira create` or `ticket-workflow jira description put` there, and never write to Jira. Sections
1 to 8 apply; use these commands instead of section 9, with the chat's id from your first prompt:

- `ticket-workflow ticket-draft <id> set <field>=<value>...`: the type (a Task unless your user says otherwise), the
  project, the parent, the waiting ask it answers (`answers=<ask id>`, listed by `show`), the summary, labels, priority, and the ticket to copy fields from (`like=<KEY>`: the newest
  ticket of the epic, as section 9 says). Assignee and sprint stay empty unless your user asks; then pass the id and the
  words, `"sprint=1234 (Sprint 42)"`. An assignee is the person's Jira name, `assignee="Ann Lee"`: PR Watch looks it up,
  and when nobody or two people have the name it refuses and lists names; ask your user in the chat. Many fields in one call make one "Changed" line in the chat.
- `... body "<markdown>"`: the markdown body, whole, in one quoted argument. A body with backticks, `$` or
  apostrophes cannot be quoted safely: write it to a file, then `... body @<file>`.
- `... needs`: the fields Jira requires that nothing fills, with their allowed values. Ask each as a numbered question in
  the chat, never guess.
- `... show` last: it prints the draft (each field with its id, what Create sends, what is missing; read it before you
  say it is ready) and posts the draft card that shows the draft row with Create it, once for each version of the draft. A ticket that may be the same: name it first and
  `set looks-like=<KEY>`.
- `... edit <KEY>` when your user asks to rewrite a ticket that exists: its summary and body then show before and after.
  An edit takes the summary, body and sprint only.
- `... create` (or `... create anyway` when a similar ticket exists) and `... update`: create or update the ticket in
  Jira when your user asks in chat. Right after creation, if the ticket has an `is blocked by` link, run
  `ticket-workflow jira transition <KEY> 23` so its status is `Blocked` (the maintainer, 2026-12-31).

Why: on 2026-10-17, seeing too many fields, the maintainer asked to rely on `write-ticket` to fill values automatically.

## QA version

When asked for QA notes on a ticket: `<KEY>-QA.md`, title says QA ("QA notes: …"), short enough
for a Jira comment. Behaviour only, in terms QA can observe: endpoints, topics, log lines, SQL.
No class, test or file names. Say "developer tests (unit and integration)", never "automated tests"
(QA has an Automation role and will read it as their work).

## Gotchas

- **Invented Out of scope**: added because templates have one. "Don't make things up if
  you don't know." Drop the section.
- **Gherkin code block**: rejected in Jira. Plain bold lines.
- **Bullets under Given/When/Then**: rejected. Indented lines, no bullets.
- **User story in one sentence**: must be the three bold lines.
- **Parent line on a standalone ticket** (it stopped being a subtask): remove it.
- **Editor trims trailing spaces**: the two-space line ends vanish and the criteria collapse into one
  paragraph in Jira. Check with the grep in step 5.
- **The same rule in the table, a flow and the criteria**: say it once.
- **Another team's flow described as this ticket's work**: move it to Dependencies.
- **A hidden second action in When** ("a corrected result lowers it … and the shop accepts the refund"):
  move the enabling condition into Given ("and a shop that accepts every refund").
- **Open questions that point at "criterion 5"**: each question must stand alone when read aloud.
- **A paraphrased measurement moves its start point**: Jira said "p99 from claim to recorded parcel"; the
  rewrite said "from the correction being published". The test followed the rewrite, timed the queue and the poll
  wait too, and failed CI at 2.16 s. Copy a budget's start and end points word for word from the source.
- **A blocker naming someone after the user said to proceed** ("implement as if the lead said ok"):
  remove the line; the ticket gets updated if the answer changes.
- **Read the description back after creating**: Jira can append its own template. Extra blocks are never "formatting".

## Reference

- `references/example.md` — a worked ticket in this structure. Read it when
  unsure about layout, spacing or tone.

## This skill is unfinished on purpose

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
Say plainly, in the reply, that the skill was updated and what changed, so the user can veto it. Two things are
still worth raising rather than deciding alone: a new rule that contradicts one already written here, and
anything that would rewrite an instruction the user gave in their own words.
