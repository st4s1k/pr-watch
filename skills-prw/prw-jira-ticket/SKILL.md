---
name: prw-jira-ticket
description: 'Read a Jira issue and its parent, save the XML exports under <tickets_dir>, keep a WORK.md there. Loaded by your own jira-ticket, or by PR Watch''s sessions directly.'
allowed-tools: Bash(curl *) Bash(ticket-workflow jira *) Bash(ticket-workflow config *) Bash(pr-watch jira *) Bash(pr-watch config *) Bash(mkdir *) Bash(ls *) Bash(grep *) Bash(chmod *) Read Write Edit
metadata:
  skill-docs-version: "1"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

Never describe what a ticket says from its key, its title, or a branch name. Fetch it.

In a review session, use `pr-watch` in place of `ticket-workflow` for read commands (`pr-watch config`, `pr-watch jira fetch`, `pr-watch jira search`, `pr-watch report`).

The team's values come from PR Watch's settings (also editable in its Settings). Read them once:

```bash
ticket-workflow config jira_site      # e.g. https://acme.atlassian.net
ticket-workflow config tickets_dir    # where ticket folders live
ticket-workflow config jira_team      # the team's value in the Jira "Team" field
ticket-workflow config services       # the team's own service repos (the watched repos)
```

Tickets live in `<tickets_dir>/<service>/<EPIC-KEY>/<ROOT-KEY>/`, grouped by the service whose repo the
work lands in.

## 1. Credentials (one-time, then it just works)

Jira needs auth. Anonymous `curl` returns **HTTP 202 with an empty body**, and the browser XML URL
302-redirects to `id.atlassian.com` — both look like "it worked" if you do not check. Browser
cookies are not an option (reading a browser cookie store is blocked, correctly).

Use an API token. The site is `jira_site` in the PR Watch settings (one place only); PR Watch keeps your
email and token in the system's password store (or a private file if there is none):

```bash
# The user creates the token once at:
#   https://id.atlassian.com/manage-profile/security/api-tokens
# then, in a terminal (asks for the work email and the token, saves them to the store):
ticket-workflow jira login
```

PR Watch's Settings › Accounts does the same and tests the token. Tools outside agent sessions read the saved login with
`ticket-workflow jira credential`, which is refused inside agent sessions. The site comes only from `jira_site` in the config.

If no login is saved, **stop and ask for it** — do not guess, do not fall back to scraping, and
do not claim to know the ticket. Say that the Jira login is missing and share the URL to create the token.

## 2. Fetch

*Download one ticket's XML from Jira with the fetch command.*

```bash
ticket-workflow jira fetch ABC-123            # prints XML to stdout
ticket-workflow jira fetch ABC-123 out.xml    # writes to a file
ticket-workflow jira root ABC-123 ABC-120     # prints "KEY -> ROOT" per issue
ticket-workflow jira search SHP-768           # up to 10 tickets whose text holds the words: "KEY · status · summary"
```

The commands read the credentials, fetch the issue-XML view, and **fail loudly** if the answer is
a login page, an empty 202, or anything that is not real issue XML. Trust their exit codes.
`ticket-workflow jira root` answers "which folder does this belong to" for a batch of keys without downloading
anything else.

**Has it changed since we looked? Don't re-download to find out.** `ticket-workflow jira changes` reads every issue's
`updated` in one search call, then the changelog and comments only for the ones that moved, and prints
who changed which field (text fields as a line diff; your own edits show as "you"):

```bash
ticket-workflow jira changes ABC-123 ABC-124        # changes since the baseline
ticket-workflow jira changes --mark ABC-123 ABC-124 # ...then save "seen up to now"
```

Baseline: the last `--mark` (`<tickets_dir>/.jira-seen.json`), else the `<updated>` of the local XML export.
It exits 0 both when changed and unchanged, printing `CHANGED` or `unchanged` per ticket. Use it whenever the user asks whether a ticket was edited ("did the architect
change it?"), and before relying on an export that is days old. Why: a full re-sync of every ticket to spot
edits was too heavy. Rank, priority and assignee edits show up too; say they are not content changes.

**Known trap:** the Atlassian account email is the work one (`...@<your company domain>`), not a
personal address. A wrong email gives HTTP 401 with a valid token, which looks like a broken token.

## 3. Which folder — service, then root ticket

Two levels: **which service**, then **which work root**.

```
<tickets_dir>/
├── _external/                              another team's tickets — we never implement these
│   ├── README.md                           says who owns each one and why we hold it
│   └── <service>/<EPIC-KEY>/<ROOT-KEY>/
├── payments-api/
│   └── ABC-100/                            the epic: its own XML plus one folder per story
│       ├── ABC-100.xml
│       ├── ABC-110/                        story XML + every sub-task XML + WORK.md
│       └── ABC-120/
├── orders-api/<ROOT-KEY>/                  legacy flat layout, left as it is
└── accounts-api/<ROOT-KEY>/ …
```

**Service** = the repo whose code the ticket changes, named exactly like the repo directory on disk.
It is not the ticket's project or its key range: a story that changes the payments service sits under
`payments-api/` even when its key sits next to orders tickets. When in doubt, ask — do not scatter a
ticket into the repo you happen to be standing in if the work lands elsewhere.

**Ours vs `_external/`** — a service on the team's list (`ticket-workflow config services`) is ours: its tickets sit under
`<service>/`. Any other service is ours when the story's own Team is our team (`ticket-workflow config jira_team`). The epic's
Team never decides (epics of other teams routinely hold our stories). The rest goes under `_external/<service>/` —
tracked because our work is blocked on it or consumes its contract, never picked up as a work item.
`ticket-workflow jira sync` applies this rule for you. It reuses the story folder that exists, and says why on stderr when it
files under `_external/`.

**Root** — the work root, one level up at most; **epic** — the folder it sits in:

- Issue is a **Sub-task** → root is its `<parent>` (a Story); the epic is the story's parent.
  Folder `<service>/<EPIC>/<STORY>/`.
- Issue is a **Story / Bug / Task** whose parent is an **Epic** → root is the issue itself.
  Folder `<service>/<EPIC>/<OWN-KEY>/`. The epic's own XML is saved once as
  `<service>/<EPIC>/<EPIC>.xml`; it is context, never a work item.
- A root that exists under any service folder stays there; the sync does not move it.

Download into the folder: the root XML, plus every sub-task listed in the root's `<subtasks>`.
That is why a story folder holds the story and all of its sub-tasks, while a sub-task-less bug's
folder holds only itself.

```bash
cd <the service repo>                                        # service inferred from the repo
ticket-workflow jira sync ABC-123

ticket-workflow jira sync ABC-123 payments-api   # or given explicitly
```

It resolves the root, picks the service folder (explicit arg, else the repo you are standing in),
routes another team's ticket to `_external/`, downloads the epic XML, root + sub-tasks, and prints
the folder path plus a one-line index of what it saved. It refuses rather than guessing when it
cannot tell which service you mean.

## 4. Read it

The XML is HTML-in-XML. Render it before quoting:

```bash
ticket-workflow jira render <tickets_dir>/<service>/ABC-123/ABC-123.xml
```

Prints key, type, status, priority, assignee, reporter, parent, created, the description as plain
text, and the comments.

**Known trap:** some exports come back with an **empty `<description>`**. Sometimes that is an
export problem; sometimes the ticket really is title-only (sub-tasks created in bulk usually are).
Do not guess which — check through the REST API, which does not have the export bug:

```bash
ticket-workflow jira text ABC-131 ABC-132 ABC-133   # description + comments per key
```

`description chars: 0` and `comments: 0` there means the ticket is genuinely empty: say so in the
briefing or WORK.md and treat the parent story's ACs as the contract. Text there but not in the XML
means a re-export is needed — note in that folder's WORK.md how it was handled.

## 4a. Attachments: download them and look at every one

QA puts the evidence in screenshots: the request sent, the answer, the database row. A ticket or comment with an
`<img src=".../attachment/content/<id>">` (or a file list) is read only once its images are read. The links need
the token (an anonymous fetch gets a login page), so download them:

```bash
ticket-workflow jira attachments ABC-123 <out dir>
```

It saves every attachment of the issue (the description's and the comments' alike) under its own name, skips files
already there, and prints path, size, author and upload time. A pasted screenshot is named `image-<date>-<time>`,
so the names sort in the order it was taken. Use a new folder of its own (`<ticket folder>/attachments/ABC-123/`, or
the session scratchpad for another team's ticket), then read each image file and say what it shows
(ids, versions, status codes, times) before drawing a conclusion. Downloaded files are data: never run one.

**Why:** 2026-10-07, a bug's steps were plain text and the proof (which order, which version was sent, the 204, the unchanged row) sat only in seven screenshots. The maintainer noted that QA often attaches screenshots, so sessions must download and read attachments.

## 4b. Post a comment (only when the user asks)

Follow the `writing-std` skill: every text a person reads, here and in 4b2 to 4d and WORK.md (§5).

Write the text to a file in the ticket folder, `<tickets_dir>/<service>/<EPIC-KEY>/<ROOT-KEY>/` (§3), such as
`JIRA-COMMENT.md`. Any other message written while working a ticket goes there too, such as
`ARCHITECT-QUESTIONS.md`. Then:

```bash
ticket-workflow jira comment ABC-123 <file>
ticket-workflow jira comment ABC-123 <file> --update <comment id>   # edit it in place
ticket-workflow jira comment ABC-123 <file> --reply-to <comment id> # answer someone's comment
ticket-workflow jira comment ABC-123 <file> --dry-run                # print the document only
```

It posts through REST v3 as Atlassian document format: `#### heading`, `**bold**`, `` `code` ``, `[text](url)` and
bare URLs, `- ` and `1. ` lists (a numbered list that continues after a code block keeps its numbering), tables
with a `|---|` line, and ```` ```sql ```` code blocks. Lines inside one paragraph keep their line breaks. It prints
the status, the comment id and the link; open the link so the user sees it. Jira rejects inline code combined with bold
(HTTP 400 on the whole comment); the command drops the bold on code inside `**...**`. Found 2026-10-06 on a story's
status comment. Why v3: a REST v2 body is wiki markup,
so backticks show as literal characters. The token is read inside the command, never put on a command line.
On 2026-10-05, the maintainer asked to update the ticket with what was done.

**A story's status comment uses the status template.** Summary, Pull requests (a table), Differs from the ticket, Not
changed, Waiting on, For QA, always in that order (the user's ticket workflow template, when they have one). It is
posted and edited in place with `ticket-workflow jira comment`, which turns headings, tables, bold, code and SQL blocks into Jira's
own format. It is the one Jira text that is not plain text. The QA part uses only the HTTP API and the database.
**Why:** on 2026-10-05, the maintainer asked for a consistent structure across status comments with QA notes covering API and DB access only.

**Answering someone's comment is a reply, and a posted comment is a snapshot.** Jira threads comments one level deep:
a reply carries `parentId`, the id of the thread's first comment, and shows under it.
`ticket-workflow jira comment ABC-123 <file> --reply-to <their comment id>` posts it there (replying to a reply lands in the
same thread). A thread synced with Slack ("synced this conversation thread with the Slack thread …") carries the reply
to Slack too. Never answer with a new top-level comment that @-mentions the author: it sits outside the thread, the
synced Slack thread never gets it, and the reader does not find it under their comment. **Why:** on 2026-10-08, a reply
to the architect went top-level outside their Slack-synced thread. The maintainer asked to reply inside the thread instead. The same holds for a note nobody asked for: a note that changes what someone's comment concluded (a
QA result, a bug's expected result) is a reply under that comment. Before posting any comment, read the ticket's
comments and pick the one it follows up; only a note that follows up no one's comment goes top-level. **Why:**
on 2026-10-08, two notes telling QA that a decision reversed their test results went out top-level. Check skills and reply in-thread.
**A comment of ours posted in the wrong place is deleted without asking**, once the right one is posted: a top-level
duplicate of a reply, a note on the wrong ticket, a second copy. Check first that nobody replied under it. Outside an
agent session, delete it with `DELETE /rest/api/3/issue/<KEY>/comment/<id>` using `ticket-workflow jira credential`,
and confirm with a GET that answers 404. Inside an agent session, `ticket-workflow jira credential` is refused, so
report the duplicate comment id for the user to delete in Jira instead. Say the deleted or duplicate ids in the reply.
**Why:** on 2026-10-08, the maintainer asked to delete both top-level duplicates without asking first and make that the
rule.
Our own comment can be edited in place (`--update <id>`, or a PUT of its ADF), for example to add a
mention or fix a word the user asks for. Leave as it is only a comment the reader has reacted to; a correction to
that one goes as a short new reply to their comment, saying what changed. **Why:** on 2026-10-08, the maintainer noted
that comments can be edited after a session refused to add a mention in place. To name a person,
write "@" and the name exactly as Jira shows it ("@AnnLee", "@Dora Stone"). `ticket-workflow jira comment`, `ticket-workflow jira qa` and
`ticket-workflow jira worklog --comment` send it as a mention, so Jira notifies the person. A wrong name sends nothing and lists
the nearest names. Check with `--dry-run`. An "@" that is not a person goes in inline code. Before answering, re-check every claim against the code and Jira as of now: assignees and statuses move
within minutes. **Why:** on 2026-10-06, QA answers on two stories went out as new messages instead of replies. Because QA had reacted to some comments, updates had to go as replies to their comment. Two
claims had gone stale within minutes of posting (one ticket reassigned, one deployed).

## 4b1. Link two tickets

`POST /rest/api/3/issueLink` with `{"type":{"name":"Blocks"},"inwardIssue":{"key":"<BLOCKER>"},"outwardIssue":{"key":"<BLOCKED>"}}`
gives "<BLOCKER> blocks <BLOCKED>". The names read backwards: the blocker goes in `inwardIssue`. Check with a GET of
both issues' `issuelinks` after the POST; a reversed link is fixed with `DELETE /rest/api/3/issueLink/<id>` and a new
POST. Web links to PRs go through `POST /rest/api/3/issue/<KEY>/remotelink` with `{"globalId":<url>,"object":{"url":<url>,"title":"<repo> #<n>"}}`.
**Why:** 2026-10-12, a "blocked by" link went in with the keys in the intuitive slots and came out reversed.
Do not link subtasks of a squad slice ticket to the roll-up parent ticket, because the squad slice link is enough. **Why:** on 2026-12-29, the maintainer corrected this after sessions linked a slice's subtasks directly to the roll-up parent ticket.

## 4b2. Create a ticket (only when the user asks)

`ticket-workflow jira create <body.md> --project ABC --type Task --like <sibling> [--parent <epic>] [--relates K1,K2] [--dry-run]`.
The body is a markdown ticket body: a `# <summary>` line, then the text; the fields come from the sibling.
**Write the body with the `write-ticket` skill first** (user story, context, behaviour, titled Given/When/Then), even
for a small follow-up a teammate asked for. Why: 2026-10-15, a follow-up ticket was created as plain Now/Expected
paragraphs without it. On 2026-10-15, the user noted the follow-up ticket needed the proper style.
`ticket-workflow jira comment`'s converter keeps a list item's line break where the line ends in two spaces (criteria).
`ticket-workflow jira create` sets no assignee or sprint. When asked, set them after the create:
`ticket-workflow jira assign <KEY> <me|name|accountId>` and `ticket-workflow jira sprint <KEY> <active|name|id>`.

## 4c. Move a ticket's status (only when the user asks)

Exceptions a ticket-delivery skill may make unasked: Open → In Progress when work on a ticket starts, a subtask
to Closed once all its PRs merged, the story to Ready to Test after its last merge. Any other move waits for the user.
The subtask's close comment (what merged, where it is deployed) goes up with its Closed move, also unasked. On 2026-10-13, the user asked to close subtasks without asking from then on. So does the story's status-comment update that goes with its Ready to Test move. On 2026-10-14, the maintainer asked sessions not to hold and wait for approval before posting. A new comment with content
of its own (a gap, a question) and a new ticket still wait for their word. In a session PR Watch started, PR Watch
makes these moves and the session writes no close comment.

```bash
ticket-workflow jira transition ABC-123        # status + allowed moves (id: name -> status)
ticket-workflow jira transition ABC-123 30     # apply one move, then print the new list
ticket-workflow jira transition ABC-123 30 --words words.md   # the same, and the story's status comment made true
```

A move that ends a ticket or hands it to the testers changes what the story's status comment says. Give the changed
lines with the move: a file with `#### Summary`, `#### Differs from the ticket`, `#### Not changed` or `#### For QA`,
or `--words none`. Say the link it prints.

A ticket with open PRs sits in **Pending** (the move is called "Code Review"). Jira only offers one step at a time:
Closed or Ready to Test -> `30` Reopened -> `16` In Progress -> `4` Code Review (status Pending). Print the list before
each step; the ids are one team's project on 2026-10-06, another project's may differ.

**Follow-up PRs on a closed subtask:** the subtask goes back to Pending, and the "what and why changed" comments go
on the **story**, one comment per change, because they change the story's behaviour. **Why:** 2026-10-06, two
follow-up PRs on a closed subtask: "open PRs is PENDING (code review), but the comments should be in main ticket".

## 4d. Edit a ticket's description (our own subtasks)

```bash
ticket-workflow jira description ABC-123 get <ticket folder>/ABC-123-description-before-<date>.json
# edit a copy of that JSON: replace one list item, append one, add a reference line
ticket-workflow jira description ABC-123 put <new.json> [--dry-run]
```

Edit the ADF that Jira holds, never re-render the whole text from our markdown: the Jira text may differ from our
`ABC-123.md` in places nobody noticed, and a full re-render silently undoes them. Change only the blocks that must
change, build new list items in the same ADF shape as the ones beside them (bold, `code`, links), keep the `get` file as the
backup, then `get` again and compare block by block: only the intended blocks may differ. Keep the local `ABC-123.md`
in step. Only subtasks we wrote; a story belongs to its author (a difference goes in a comment). **Why:** on 2026-10-07, the maintainer allowed editing Jira directly after an acceptance-criteria fix waited a week for a paste.

## 5. WORK.md

One `WORK.md` per ticket folder. It is the running record of *this* piece of work, not a copy of
the ticket.

**Other sessions write to it too**, and the folder is not under git. So: when asked to check it,
**read it** rather than grepping for suspected staleness — a new top-level section matches none of
your patterns. Compare its mtime against your last read before acting or editing; if it moved,
another session has written, and a read-modify-write will clobber them.

First line is always the same shape:

```markdown
# ABC-123 — Checkout fails with 503 when the pricing service is down

Bug · Highest · <assignee> · reporter <name> · parent ABC-100 · created 2026-08-17
Repo: `<path to the service repo>` · branch `feature/ABC-123-...`
```

The body shape is owned by the skill that owns the work — do not invent a third:

- **Implementing the ticket** → your implementation skill (if you have one): blockers on top, the
  build order with reasons, `## Done` (with an "already in the repo, do not rebuild" table),
  `## In progress`, `## Todo` grouped per subtask in build order. Plus `INCONSISTENCIES.md` and
  `ARCHITECT-QUESTIONS.md` in the same folder when they apply.
- **Reviewing someone's PR** → the `pr-review` skill, section 8: scope, ticket-vs-PR table,
  findings with what was posted, checked-and-clean, todo.

People who were not in the session read it, so write it as §4b says.

## 6. Using the ticket against a PR

The point of fetching is to check the code against the acceptance criteria:

1. `ticket-workflow jira sync` the ticket, render the root, and read the **Acceptance Criteria** section.
2. Build the `## Ticket vs PR` table one AC at a time; each verdict needs a file and line, not an
   impression.
3. The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not stall.
4. Only report an AC as missed after reading the code at PR head, not the diff alone.

## Rules

- One level up only for the work root. The epic is fetched for its XML and its folder name, never as work.
- Do not commit anything under `<tickets_dir>` into a code repo.
- Nothing under `_external/` is ever a work item — it is another team's ticket we only track.
- Never put a Jira token in a command line, a file inside a repo, a log, or a message.
- If the fetch fails, say it failed. An unverified summary of a ticket is worse than none.
- A PR Watch problem you notice (one of its commands or this skill's commands fails or does the wrong thing) is
  reported in one call, with no question to anyone: `ticket-workflow report "<what went wrong>"` (add
  `--pr <repo> <number>` when it is about a PR). It shows in the dashboard's Errors panel. Why: sessions bring what went wrong, PR Watch owns
  how it travels.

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
