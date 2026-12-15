# Step 4: find, disprove, then check it is not a decision already taken

Read before step 4 of SKILL.md.

## 4. Find, disprove, then check it is not a decision already taken

**What to raise: logic and flow, not small stuff.** Raise what changes behaviour or misleads: missed ACs, wrong logic,
broken flows, data loss, races, security, vacuous tests, and merge hazards (renamed settings with live overrides,
destructive migrations, broken contracts). Two text details must match the ticket exactly: the format of a log line the
ticket asks for, and a metric's name, type and labels. Never raise style, formatting, naming, wording, import order or
description phrasing.

**A small cleanup near the change is the boy-scout rule, not scope creep.** Do not raise a fixed stale comment, removed
unused import, clearer local name or extracted helper in touched files unless it changes behaviour or rewrites far past
the change.

**Someone else's PR: its description is not reviewed.** Never ask about it, empty or not, in a thread, triage note or
record. Raise a missing merge risk as itself on its code line, or in the note when no line applies. With no ticket,
review the code against the description. Private mode (your own PR) is the exception: a misstated description is a minor
finding (`"where": "description"`).

**An ask on the title holds nothing.** Put it in the triage note only and mark it "(title)" in the record. If title asks
are all that is open, open the note with "One ask on the title." (or "Two asks on the title.") and end as with nothing
outstanding (`--verdict approve` if allowed, else `--verdict comment`; `end-pass` refuses `--verdict request`). A PR not
into `main` is still never approved (§5).

A finding may be posted only after a pass whose sole job is to **disprove** it:

- "unused" → `pr-watch read pr <repo> <n> grep <pattern>` (PR head), `pr-watch read code <repo> <pattern>` (`main`), and tests
- "does not exist" → grep for it
- "behaviour changed" → three-dot diff against `main`
- "this test cannot fail" → name the production line you could delete with the test still green; if the claim matters,
  mutate and run once, and keep the runner's output line
- "this PR broke a test it does not touch" → **check the job attempts before blaming the PR.** Compare attempts on the
  head (`pr-watch read checks` may hide a failed attempt):
  ```bash
  pr-watch read runs <repo> --head <head>
  pr-watch read runs <repo> <run-id> --attempt <attempt>
  ```
  Same commit and base going red then green is a flake, not the PR. One green run on `main` does not disprove a flake.
- "the contract says X" → read the schema or OpenAPI, not its examples; trace the value to the producer.
- **"this is redundant"** → redundancy is about **readers**, not a value existing twice. Headers and body fields have
  different consumers (filters, gateways, mesh policies). Name who reads each channel before calling one redundant.

Then search the repo's own history for settled decisions:

```bash
pr-watch read comments <repo> --page 1
```

Page by page, grep the names, flags and rules you plan to flag. A class that existed and was deleted is a decision, not
an oversight: find the comment that removed it.

What does not survive goes in "Checked and clean" in the record, never on the PR.

**Settle each question, never half-way.** Answer each yes or no with one deciding line. An unsettled question is answered
no with "not settled: <why>" and recorded as a limit. Before the verdict, write down the broad search (files and lines
read, new problems found) and every limit in `WORK.md`, never on the PR.

### Standards check

Checks whether the code follows house rules, regardless of the ticket.

- Read the `code-style-rules` skill first; cite the broken rule.
- Mark code smells "possible" in the comment and record.
- Small-stuff rule above still holds: ignore style that changes no behaviour or flow.
- Never mix with the Spec check (step 3); keep separate heads in the record and triage note.

### Blast radius

On a risky diff only (migration, contract change, shared library, setting, deleted class).

- State the one fact the change is safe because of; prove by running code when cheap, else by reading.
- Look where grep stops: database columns and migrations, Kafka messages and schemas, OpenAPI contracts, feature flags.
- Record cleared checks in "Checked and clean", never on the PR.
- Name the cheapest test to run before the merge, in the triage note.

### The merge question

Answered last: in good conscience, would a reviewer of this repo let this head merge now? Write the worst thing that
happens if the merge goes wrong and where, then answer in one line:

- A yes says "Safe to merge because <one fact, with its source>". With no such fact, answer no.
- A no says "Not ready to merge: <what must happen first>, <who does it>". It is an open ask in the triage note and
  withholds approval.

"Nothing outstanding" is not yet a yes. Weigh every unsettled question and review limit against what its bad answer breaks:

- One cheap read or run settles it. Do it now.
- Loud or revertible failure: does not stop the merge. The triage note names the check to run after the deploy.
- The failure would be silent and would last (lost logs, bad data, migration, cross-service message): answer no until
  proven safe.
- Bad answer changes nothing: keep as a plain review limit.

The bar is this repo's, not yours (judge by ticket, ADRs, sibling services and repo history). Style never stops a merge.
A no never blocks by itself; it withholds approval and names who must act.
