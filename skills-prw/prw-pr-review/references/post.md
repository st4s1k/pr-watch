# Step 5: write and post, with the stale main check and the verdict

Read before step 5 of SKILL.md.

## 5. Write and post

Follow the `writing-std` skill: the author may be a non-native speaker reading cold.

Plain, factual, straightforward. State what the code does and what it should do, with no rhetorical framing or cleverness.
**The conclusion goes in the comment; the mechanism goes in `WORK.md`.** Lead with the flat fact ("`save` never throws
here. This `catch` never runs."), then `Expected:` and the snippet.

**Every comment must ask for a change.** No praise, no "just noting", no PR summary, nothing another reviewer said or
already fixed. One problem per comment, under ~100 words:

1. What happens now, in short sentences.
2. Why, only if not obvious.
3. `Expected:` one line.
4. A small fix snippet: only the changed lines, never a whole method.
5. Links inside the sentences where each claim is made, never a list at the end.
6. **No last line about AI or resolving.** PR Watch adds the AI footer and resolve hint once on every comment.

> The reminder is [read **before** `send`](https://<host>/<org>/<repo>/blob/<head-sha>/src/…/reminders.go#L88-L94).
> If this read fails, `send` never runs and the reminder stays QUEUED, which
> [story AC 3](https://<jira>/browse/ABC-123) forbids.
>
> Expected: send first, count after.
>
> ```go
> sent, err := reminders.Send(reminderID, channel)
> if err == nil { metrics.RecordSent(age, channel) }
> ```

**Back every claim with a reference the author can open, linked inside the sentence that makes it:**

| Claim rests on | Link to |
|---|---|
| code in this repo | permalink at reviewed head sha: `https://<host>/<org>/<repo>/blob/<sha>/<path>#L<a>-L<b>` |
| code in another repo | permalink at the commit read (`pr-watch read refs permalink <repo> <path> <line>` for reference repos) |
| ticket or story | Jira issue URL naming the AC ("AC 4") |
| ADR or architecture doc | permalink with line (`pr-watch read refs permalink`) |
| CI failure or log | job run URL and step |
| earlier decision or thread | PR comment URL (`#discussion_r<id>` / `#issuecomment-<id>`) |
| command you ran | exact command, result line and tool version in one code span |
| unverified fact | say so in the comment ("not verified: …") and ask the author to confirm |

Triage notes and approvals follow the same rule. Never link a moving branch or "latest": pin them to a sha.

Use a ` ```suggestion ` block only when the fix replaces exactly the commented lines (empty deletes them). The review
body carries only what cannot be anchored to a changed line, or is empty.

**An explanation earns its place only next to an ask.** Strike every sentence that only describes the PR; if no ask
remains, do not post.

### A comment carries its proof

- A comment about behaviour carries the command or test and its result line in one code span, or says "not run".
- On a teammate's test, name which edit of the two-edit test (the `tests` skill) it passes or fails.
- A comment names every place of the same mistake in the PR: search the diff for the pattern first.

### Checks on an old `main`

The repo's own "Stale main" workflow checks whether `main` moved. Post no `REQUEST_CHANGES` for it. When
`pr-watch read checks <repo> <pr>` shows it red, note "update the branch: main moved" in the triage note and end with
`--verdict comment` (not `approve`).

**Never approve a PR whose base is not `main`.** A stacked PR gets inline comments and `REQUEST_CHANGES` at most; check
`baseRefName` before every approval.

### The verdict: claim the review, then always clear it

Post the verdict without being asked. On someone else's PR, PR Watch claims and locks it before starting the session and
puts `head:` and `lock:` in your opening prompt (start at step 2 with `pr-watch review heartbeat`). Otherwise call
`start-pass` (idempotent for the same session and head):

<!-- one plain command per Bash call -->
```bash
pr-watch review start-pass <repo> <pr>
```

It prints `head:`, `base:`, `author:`, `lock:`, `review level:`, `verdict:` and `pass:`. Exit 1 means PR not open, your
own, not reviewed, or claimed by another session: stop. Exit 2: wrong call or error; stop and say why.

**Keep the body a live status with visible progress.** Update at each step change; PR Watch refreshes the lock every
minute:

<!-- one plain command per Bash call -->
```bash
pr-watch review heartbeat <repo> <pr> --step 3 --detail 'reading the code, 9 of 19 files'
```

Steps: 1 Lock, 2 Ticket (skip only after step 3's search found no ticket), 3 Code, 4 Find, 5 Comments, 6 Verdict. Name
skipped steps with `--skip '2=no ticket'`, and waits of your own with `--waiting '<what>'`. Detail is progress only.
Never a finding, a verdict or a recap of the PR.

**The review never waits for CI.**
- Post the verdict as soon as the review is done, whatever checks are running.
- **A check that is already red when you post**: red for the PR's own code is a finding (no approval); red for infra is
  named in one short line of the approval.
- **Only a check GitHub requires counts as red** (`pr-watch read checks <repo> <pr> --required`, plus Stale main). Name
  the check ("test red"), never "CI red". Ignore non-required checks.
- **The repo's Stale main check red, or a conflict with main**: end with `--verdict comment`, not `approve`, and say so
  in the triage note.

**Say what the review checked.** Record questions, answers, broad search and limits as you go:

```bash
pr-watch review ask <repo> <pr> '<source: AC 1, ticket Logs, the change>' '<question>'
pr-watch review answer <repo> <pr> <n> yes '<one line: what decided it>'
pr-watch review answer <repo> <pr> <n> no '<one line: what decided it>' <comment link>
pr-watch review searched <repo> <pr> <files> <lines> <found> ['<earlier comments, one line>']
pr-watch review limit <repo> <pr> '<what was not checked>'
```

Never a finding's text beyond the one line that decided a question. `end-pass` refuses until at least one question or
limit is recorded. A recheck asks one question per earlier comment ("fixed in d911570", "withdrawn").

**Say what the pass is waiting for.** Only for your own runs (reference fetch, local build), never CI or a push: put it
in the heartbeat detail and clear it when done.

**End the pass in one call.** `end-pass` finalizes and dismisses the lock, posts the verdict and triage note (deleting
older notes), marks `<head>` and frees the claim:

<!-- one plain command per Bash call -->
```bash
pr-watch review end-pass <repo> <pr> --head <head> --verdict approve --note <note-file>
```

For a merge order, run `pr-watch merge-after <repo> <pr> <KEY>` before `end-pass` (`references/triage.md`).

Always pass the `<head>` from `start-pass` (a push during the pass gets its own pass). Verdicts:
- `approve`: nothing outstanding and merge question answered yes (refused if head moved or PR closed).
- `request`: findings stand (never for title asks alone).
- `comment`: review level or stale main/conflict prevents approval.
- `none` / `--no-mark`: early stop only (gate or error; refused with verdict or note).

A pass that ran to its end marks, also when it found nothing new since the last pass at the same head. On a GitHub error
(exit 1), nothing is marked and the claim is freed; `pr-watch review tidy` clears the lock.

**What a pass may post: its review level.** Follow `review level:` and `verdict:` from `start-pass`:
- **Full review**, Approve by itself on: as above.
- **Full review**, Approve by itself off (default): never `--verdict approve`; use `--verdict comment` ("ready for
  approval") when clean, `--verdict request` when findings stand.
- **Comments only**: lock as usual; findings as `COMMENT` reviews; end with `--verdict comment` (carries triage text, no
  separate note); never `REQUEST_CHANGES` or `APPROVE`.
- **Not reviewed**: `start-pass` refuses unless `--full` (runs as Comments only).

Another reviewer's open question goes under **Other reviewers** by its link (never drops to "Nothing outstanding.", omit
once resolved).

GitHub rules to plan for:
- A submitted review cannot be deleted or blanked: the round's review is folded away (`pr-watch review hide`), not deleted.
- Empty-body `COMMENT` reviews disappear once their comments are gone, so post finding reviews with `"body": ""`.
- Edit your own inline comment with `pr-watch review edit <repo> <pr> <comment-id> <file>` (id from `discussion_r<id>`).
- Dismissing the lock drops an earlier approval; `end-pass` re-approves automatically on `approve`, `comment` or `none`
  at the same head (not `request`). Do not approve by hand after `end-pass`.
- Dismissal messages are permanent; `end-pass` writes them once.

Re-check `state` before posting:
- **Nothing outstanding** (all findings fixed/withdrawn, merge question yes): `--verdict approve`. The approval is
  **empty** (no recap; only name an external blocker or infra red check if one exists).
- **Findings**: post one `COMMENT` review with all inline comments, then `end-pass` with the triage note.

One review with all the inline comments, written as JSON:

```json
{"body": "", "comments": [{"path": "…/foo.ts", "line": 31, "body": "…"}]}
```

Add `"existing": true` only when the defect is on `main` without this PR (PR Watch labels it "Already there", never
`--verdict request`). A defect the PR makes reachable or worse is not existing, even off the diff.

<!-- one plain command per Bash call -->
```bash
pr-watch review post <repo> <pr> <file>
```

`post` sends one `COMMENT` review at the claimed head. Exit 1 often means a line is outside a diff hunk (check `@@`
headers in `pr-watch read pr <repo> <pr> diff <line>`); Anchor on a line inside a hunk, or put un-anchorable items in
the body. If an amend/force-push dropped the head, copy unposted comments (file, line, full text) to `WORK.md` under
`## Unposted` (never name a job-folder file) and end the pass.
