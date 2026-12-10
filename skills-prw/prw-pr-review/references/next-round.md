# Step 7: next round, keep old comments honest

Read before step 7 of SKILL.md.

## 7. Next round: keep old comments honest

A pass for news prints, after its usual lines, `since:` (the head and time of the last pass), one `new:` line per new
word (who, kind, time, link; at most 10, then `and N more`) and, after a teammate's rebase, an `after the rebase:` line.
A `the head moved to <sha>` line in its place means the PR left the locked head: read nothing more and run the
`end-pass … --no-mark` it names.
Decide only those words. Every earlier decision stands: never ask or answer again a thread an earlier pass decided.

A push, a reply, or a new PR in the same story can change an old comment's truth. An event
"`<author> resolved your comment on <path>`" is the author overruling that finding: never raise it
again (the table below), then check whether anything else of ours is still open, and approve when
nothing is. List your threads and check each against the **new** head — `outdated` only says the line
moved. Each thread: its id, `open` or `resolved by <login>`, `outdated`, path:line and its first comment's first line,
then one indented line per reply (`<author>: <text>`), so a reply is never missed:

<!-- one plain command per Bash call -->
```bash
pr-watch review threads <repo> <pr>
```

**Only comments that still ask for something stay open on the PR.** Anything the author cannot act on is
noise that hides the one thing they can: a finding they have already fixed, a comment you withdrew as
wrong, a correction about an earlier comment, a note that something is fine. Resolve its thread — the reasoning
belongs in `WORK.md`, which is where the round-by-round record lives.

- **Fixed, no longer applies, or you were wrong** → resolve the thread. A resolved thread is withdrawn and never
  raised again.
  ```bash
  pr-watch review resolve <repo> <thread-id>
  ```
- **A teammate's reply you must answer** → write the words to a file and reply in that thread; never post a
  `COMMENT` review for it, and never call `gh api` yourself:
  ```bash
  pr-watch review reply <repo> <pr> <thread-id> <file>
  ```
- **The `COMMENT` review those comments hung off** → fold it away once its threads are resolved. Its body is a
  summary of the round, which asks for nothing, and it cannot be blanked (see §5):
  `pr-watch review hide <repo> <pr> <review-id>`.
- **Still true, badly worded** → leave it. Say it better only in this round's review, and resolve the old thread
  when the new comment is up.

**Correct it, do not narrate the correction.** Own a mistake in one clause only if the author saw
the old version and may have acted on it ("my round-1 comment asked for exactly this; the ask was
wrong"). A version nobody saw is just fixed.

**Every answered thread gets a decision, every round.** Why: "is resolving answered
comments not a part of pr review skill?" — after a round that left three answered threads alone because
the reviewer had written them by hand. **Threads from your own account (`pr-watch config me`) are ours**, whether this
skill posted them or the reviewer typed them; the same `gh` account posts both. Go through each one:

| The author's answer | Action |
|---|---|
| Fixed in the code at the new head | Resolve |
| "done", but only part of the ask is in the code | Keep it open; this round's review says only what is left, with its link and a snippet. Never resolve on the word "done" — read the diff (seen once: three "done" replies, all three half done) |
| "ok" / "will do", but the code has not changed | Leave it open; check again at the next push |
| A question of ours, answered | Resolve |
| **The author resolved our thread** without a fix (disagrees, or the comment is wrong) | The finding is withdrawn: it holds nothing, is not reopened, is never posted again in a later round, and is not repeated in the triage note. Record it in `WORK.md` as "withdrawn by the author". Only a new push that makes the same problem worse in a new place is a new finding |
| Declines a nit, with a reason | Resolve (delivery over perfection) |
| Declines a real problem, with a reason that holds | Resolve; say in the next triage note that it was withdrawn |
| Declines a real problem, reason does not hold | Keep it open; this round's review gives the fact that decides it, once |
| Contradicts an earlier decision of the reviewer's | Do not resolve; tell the reviewer in the report — their call |

A pass that only answers replies still ends with `end-pass <repo> <pr> --head <the head start-pass printed>`, and it
refuses to end before the pass recorded one `pr-watch review ask` and `answer` per answered thread ("fixed in 4c37aba",
"withdrawn"), or one `pr-watch review limit`. Record them here, as you decide each thread (`references/post.md`, "Say what
the review checked").

Before judging an answer, search for the decision behind the line: a thread asking "why do we log
the ticket number?" was answered "got out" — but `ticket=` in that log came from the reviewer's own
comment on an earlier PR. Taking it out reverses that request, so it went to the reviewer, not to a resolve.

**Stale change requests are PR Watch's to clear.** Why: "don't forget to check for stale
requested changes". GitHub keeps **every** `CHANGES_REQUESTED` review of ours until it is dismissed — not only the
latest. `end-pass` dismisses this pass's lock, and PR Watch's next check (`pr-watch review tidy`) takes off a lock whose
pass is gone. A change request of ours that still stands and no longer holds: say so with `pr-watch report`.

Threads opened by other reviewers (not this account) are theirs to close — if one is fixed in the
code and `pr-watch review threads` still shows it open, name it under **Other reviewers** by its link; never name a resolved one.

**The triage note is replaced, never edited.** `end-pass --note <file>` posts the new note and deletes the previous
one, so exactly one remains, the last thing in the timeline. An edited comment keeps its original position and
timestamp, so by round three the newest assessment is dated to round one and sits buried above days of later
activity — the author stops finding it, and a reply of theirs can appear *below* it as though it answered something
newer. Inline comments are anchored to a line, and a second one reads as a separate complaint: when you say one again
better, resolve the old thread.

Do not spend a mutation run re-proving a fix you
can verify by reading — the one exception is a test that was proven vacuous: re-run the same
mutation once and confirm it now goes red.
