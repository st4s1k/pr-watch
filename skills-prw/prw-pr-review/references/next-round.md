# Step 7: next round, keep old comments honest

Read before step 7 of SKILL.md.

## 7. Next round: keep old comments honest

A news pass prints `since:`, up to 10 `new:` lines, and `after the rebase:` when applicable. If it prints
`the head moved to <sha>`, stop and run the `end-pass … --no-mark` it names. Decide only the `new:` words; never ask or
answer again a thread an earlier pass decided.

If the author resolved your comment, that overrules the finding (see table); check whether anything else is open and
approve when clean. List threads and check each against the **new** head (`outdated` only means the line moved):

<!-- one plain command per Bash call -->
```bash
pr-watch review threads <repo> <pr>
```

**Only comments that still ask for something stay open on the PR.** Resolve fixed, withdrawn, corrected or informational
threads; keep the reasoning in `WORK.md`.

- **Fixed, no longer applies, or you were wrong** → resolve (withdrawn and never raised again):
  ```bash
  pr-watch review resolve <repo> <thread-id>
  ```
- **A teammate's reply you must answer** → write to a file and reply in-thread (never a `COMMENT` review):
  ```bash
  pr-watch review reply <repo> <pr> <thread-id> <file>
  ```
- **The `COMMENT` review those comments hung off** → fold it away once its threads are resolved:
  `pr-watch review hide <repo> <pr> <review-id>`.
- **Still true, badly worded** → re-state in this round's review, then resolve the old thread once the new one is up.

**Correct it, do not narrate the correction.** Own a mistake in one clause only if the author saw it and may have acted
on it; otherwise just fix it.

**Every answered thread gets a decision, every round.** **Threads from your own account (`pr-watch config me`) are ours**,
whether posted by this skill or typed by hand:

| The author's answer | Action |
|---|---|
| Fixed in the code at the new head | Resolve |
| "done", but only part of the ask is in the code | Keep open; state only what is left with link and snippet. Never resolve on the word "done" — read the diff |
| "ok" / "will do", code unchanged | Leave open; check at next push |
| A question of ours, answered | Resolve |
| **The author resolved our thread** without a fix | The finding is withdrawn: do not reopen, repost or repeat in triage. Record as "withdrawn by the author" in `WORK.md`. Only a new push worsening it in a new place is a new finding |
| Declines a nit, with a reason | Resolve |
| Declines a real problem, reason holds | Resolve; note withdrawal in next triage note |
| Declines a real problem, reason does not hold | Keep open; give the deciding fact once |
| Contradicts an earlier decision of the reviewer's | Do not resolve; report to the reviewer — their call |

A pass that only answers replies still ends with `end-pass <repo> <pr> --head <head>`, and must record one
`pr-watch review ask`/`answer` per answered thread ("fixed in d911570", "withdrawn") or one `pr-watch review limit`
(`references/post.md`).

Before judging an answer, search for the decision behind the line (a removal may reverse an earlier reviewer request,
which goes to the reviewer, not to a resolve).

**Stale change requests are PR Watch's to clear.** GitHub keeps every `CHANGES_REQUESTED` review until dismissed.
`end-pass` clears this pass's lock and `pr-watch review tidy` clears abandoned locks; report any other stale change
request with `pr-watch report`.

Threads opened by other reviewers (not this account) are theirs to close; list open ones under **Other reviewers** by
link, never resolved ones.

**The triage note is replaced, never edited.** `end-pass --note <file>` posts the fresh note at the bottom of the
timeline and deletes the old one so it stays current and visible.

Do not spend a mutation run re-proving a fix you can verify by reading, except re-running the same mutation once on a
previously vacuous test to confirm it now fails.
