# Step 4: find, disprove, then check it is not a decision already taken

Read before step 4 of SKILL.md.

## 4. Find, disprove, then check it is not a decision already taken

**What to raise: logic and flow, not small stuff.** Raise what changes behaviour or misleads: an acceptance criterion
not met, wrong or missing logic, a broken flow, data loss, races, security, a test that cannot fail, and what the
merge itself breaks (a setting renamed while an override still sets the old name, a migration that loses or locks
data, a contract a caller still uses). Two kinds of text must
match the ticket exactly and are findings when they do not: the format of a log line the ticket asks for, and a
metric's name, type and labels. Everything else about form is not raised, not in a comment, not in the triage
note, not in a private review: code style and formatting, naming, wording, the order of imports, how the
description is phrased. Why: the maintainer (2026-10-03): "we try to not annoy our devs with small stuff, only
logic and flow stuff, I close my eyes on code style sometimes, and wording, it is important that log format matches
the ticket requested format, as well as metrics, but other namings/wordings, not as critical".

**A small cleanup near the change is the boy-scout rule, not scope creep.** A stale comment fixed, an unused import
gone, a name made clear, a copy made one helper, in the files the PR touches: not raised. Raise it only when it
changes behaviour (the "behaviour changed" check below) or rewrites far past the change, such as another class or a
rename across files. Why: the maintainer, 2026-10-19: "let's adopt the boy-scout rule of coding".

**Someone else's PR: its description is not reviewed.** Never an ask about it, empty or not: no thread, no ask in
the triage note, no "(description)" finding in the record; also on a recheck. What it should have warned about is
raised as itself when it is a real merge risk: a thread on the line that makes it, or, with no line, an ask in the
note ("BatchSize is renamed to MaxRowsPerRun: an existing BatchSize override stops working on deploy"). It is an
ask like any other, under the rule above. With no ticket, the description still says what the PR means to do: review
the code against it. Your own PR (private mode) is the exception: its review still reads the description against
the code, and one that misstates what the code does, what was tested or what is risky to merge is a minor finding
(`"where": "description"`). Why: a pass asked for an empty description to be filled in, the code right; the
maintainer, 2026-10-13: "since when it's so important that a PR has a description, that we are reviewing?".

**An ask on the title holds nothing.** It goes in the triage note only, in words (the text has no line for a
thread), and in the record's Findings marked "(title)". When it is all that is open (no thread of yours open, no
other ask in the note), your file starts with that line: "One ask on the title." ("Two asks on the
title."), the ask under it, and the pass ends as with nothing outstanding: `--verdict approve` where
start-pass's `verdict:` line allows it, else `--verdict comment` ("ready for approval"). `end-pass` refuses
`--verdict request` then (nothing done). A PR not into `main` keeps its change request: it is never
approved (§5). Why: a pass held a PR with a change request for a description that did not name its new migration,
the code right; the maintainer: "the reviewer session didn't approve cause of the PR description, it's not that
critical should be a blocker". Your own PR (private mode): unchanged.

A finding may be posted only after a pass whose sole job is to **disprove** it:

- "unused" → `pr-watch read pr <repo> <n> grep <pattern>` for the PR head, `pr-watch read code <repo> <pattern>` for `main`, and in tests
- "does not exist" → grep for it
- "behaviour changed" → three-dot diff against `main`
- "this test cannot fail" → name the production line you could delete with the test still green;
  if it is the claim that matters, mutate and run once, and keep the test runner's line
- "this PR broke a test it does not touch" → **check the job attempts before blaming the PR.** A run
  whose conclusion is `success` can still contain a failed first attempt, and `gh pr checks` shows
  whichever it likes. Get the job's own run and compare attempts (`$JOB` = the failing job's name):
  ```bash
  gh api "repos/$REPO/actions/jobs/$JOB_ID" --jq '.run_id'
  gh api "repos/$REPO/actions/runs/$RUN_ID" --jq '.run_attempt'
  gh api "repos/$REPO/actions/runs/$RUN_ID/attempts/<attempt>/jobs" --jq '.jobs[] | [.name, .conclusion]'
  ```
  One call for each attempt.
  Same commit, same base, red then green = a flaky test, and the PR is innocent. Real case: a red
  build was blamed on a PR that only bumped a framework's patch version; attempt 2 passed unchanged,
  and the flake was in a test already on `main`. One green run on `main` is not a baseline for a test
  that can flake — comparing a single green run against a single red one proves nothing.
- "the contract says X" → read the schema or OpenAPI, not its examples; trace the value to the
  producer. Real case: every doc example showed an id field as `<prefix>-<uuid>`, the schema said
  `type: string`, and the producer emitted a bare UUID. The finding would have been wrong.
- **"this is redundant, the value is already carried over there"** → redundancy is about **readers**,
  not about the value existing twice. A header and a body field are different channels with different
  consumers: a filter, a gateway or a mesh policy can act on a header without ever parsing the body.
  Name who reads each channel before calling either one redundant. Real case: a PR added a tenant id
  header to the client of one service, and the comment argued "the tenant is already a required body
  field". The user pushed back — correctly — that a header and a body are not the same thing. The
  finding survived only after checking consumers: the sibling services reject a call without the
  header (a filter in the shared tenancy library), the called service has no such filter and no mesh
  policy reads the header, and its service design puts the tenant in the body on purpose. Same
  conclusion, sound reason — and the comment had to be rewritten in place.

Then search the repo's own history. "The ticket says X, the code does Y" is the exact shape of a
finding that has usually already been argued out and settled the other way:

```bash
gh api "repos/$REPO/pulls/comments?per_page=100&sort=created&direction=desc&page=1" --jq '.[] | [.html_url, .body[0:300]]'
```

Page by page, then `grep` the names, flags and rules you are about to flag in what you read.

A class that existed and was **deleted** is a decision, not an oversight — find the comment that
removed it. Real case: `app.region` vs `app.default_region` was raised across two rounds; PR 1
had settled it weeks earlier and deleted the override on that decision.

What does not survive goes in "Checked and clean" in the record, never on the PR.

**Settle each question, never half-way.** One line with what decided it: yes, or no. A question you could not settle
is answered no with "not settled: <why>", and its why is also a limit of the review, never a yes. Each such answer,
and each thing you did not check, then goes through the merge question below. Before the verdict,
write down the broad search (the changed files and lines you read for anything else, and how many new problems that
found) and each thing you did not check. They go in `WORK.md`, not on the PR.

### Standards check

The second check asks whether the code follows the house rules, whatever the ticket says.

- Read the `code-style-rules` skill first. A finding names the rule it breaks.
- Then code smells, each marked "possible", in the comment and in the record. A smell is a doubt, never a fact.
- The rule on small stuff above holds. A point of style that changes no behaviour or flow is not raised.
- It is never mixed with the Spec check (step 3). The record and the triage note keep each under its own head.

### Blast radius

On a risky diff only. A migration, a changed contract, a shared library, a setting or a deleted class makes it risky.

- Write the one fact the change is safe because of. Prove it by running code when that is cheap, else by reading.
- Look where grep stops. That means database columns and migrations, Kafka messages and event schemas, OpenAPI contracts and feature flags.
- Keep a list of what you checked and cleared in the record's "Checked and clean". None of it goes on the PR.
- Name the cheapest test to run before the merge, in the triage note.
- This is the deep look the merge question takes on a risky diff.

### The merge question

The verdict comes from one question, answered last. In good conscience, would a reviewer of this repo let this head
merge now? An approval needs a reason, as a finding needs a source. Why: on 2026-11-24 a pass approved a chart change
with two questions not settled, and the PR merged 10 minutes later. Both open questions asked whether the service's
logs still arrived. On 2026-11-25 the maintainer asked the review to judge the merge as a reviewer of the project
would, in good conscience. A list of findings rewards finding more, and a merge decision weighs what the merge does.

Answer as a reviewer of this repo who lives with the change in production. Write down the worst thing that happens if
the merge goes wrong, and where. Then answer the question with one line.

- A yes says "Safe to merge because <one fact, with its source>". With no such fact, the answer is no.
- A no says "Not ready to merge: <what must happen first>, <who does it>". It is an open ask in the triage note, so the pass does
  not approve.

In good conscience means with your own limits in view. Nothing outstanding is not yet a yes. Read the yes next to each
question you could not settle and each thing you did not check. If one of them would stop you from signing the
approval, the answer is no, or a check you run now. A no in good conscience names its doubt and the source of it. A
doubt you cannot name is not a no.

Weigh each question you could not settle, and each thing you did not check, by what its bad answer could break.

- One cheap read or run settles it. Do it now. An example is the values file that turns a feature on in each
  environment.
- The failure would be loud, or a revert undoes it. It does not stop the merge. The triage note names the check to run
  after the deploy, such as "Check the service's logs on dev after the deploy (AC 1)".
- The failure would be silent and would last, such as lost logs, wrong data, a migration, or a message other services
  read. The answer is no until something shows it works.
- Its bad answer changes nothing. It stays a plain limit of the review.

The bar is this repo's, not yours. Judge by the ticket, the ADRs, the sibling services and the earlier review threads
that the history search above read. Style never stops a merge ("What to raise", above). A no never blocks by itself.
It holds back the approval and names who must act, as every open ask does.
