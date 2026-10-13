Queue item (WORK.md): **"Actions", not "steps", and what the review did, folded under the table.**
Settled with the maintainer on 2026-09-29, by trying it on two real PRs (their finished locks were edited by hand with
`examples/example_body.py`; `examples/body-142.md` and `body-144.md` are the result the maintainer accepted). The full
conversation trail is in `specs/actions-history.md`; THIS file is the spec.

What and why
- "Step" means only the six stages (Lock, Ticket, Code, Find, Comments, Verdict: "Step 4 of 6"). The count of what the
  review did in a stage is "actions": "done, 14 actions", "working, 15 actions so far". Why: "what do steps mean? is it
  unknown how many steps are there?" (it is: an action total is not known in advance).
- The lock shows what the review did, for transparency: "for the author to understand what is being checked".
- The finished lock stays SHOWN (dismissed, so it no longer holds the merge, but not folded away), and compact.
  Only the latest finished pass's lock stays shown: older finished locks of `me` on the PR fold away when a newer pass
  finishes. Still folded away as before: released guard holds, the lock of a stopped/dead/duplicate pass.
- The dismissal message says what it means, not the time again (GitHub requires one): "Lock off: this review no
  longer holds the merge." A stopped pass: "Lock off: the review pass was stopped; it no longer holds the merge."

Finished body (review-status.py --final; exactly this shape)
  ### 🟢 reviewed: all 6 steps done · Finished 18:59 UTC (21:59 GMT+3)
  <details><summary><b>Steps and what the review did</b> (70 actions)</summary>
  <dl><dd>
  <br>
  the steps table (as today; State column "done, 11 actions" green)
  <details><summary><b>What the review did</b> (70 actions)</summary>
  <dl><dd>
  <br>
  <details><summary><b>1. Lock</b> · $\color{green}{\textsf{done, 11 actions}}$</summary>
  <dl><dd>
  <br>
  | What it did | Why | × |   (one table per step)
  </dd></dl>
  </details>
  … one fold per step that had actions …
  </dd></dl>
  </details>
  </dd></dl>
  </details>

Running body (the status loop, while a pass runs)
  headline, bar, "Waiting for" line, the steps table OPEN (as today); under it the same "What the review did" fold,
  FOLDED; inside it the running step's fold OPEN (`<details open>`), its title orange "working, 6 actions so far"; the
  finished steps' folds folded, green. (The maintainer: "keep the main spoiler closed, but the inner current step
  unfolded, this way it won't be noisy and the author can check if they want".)

Per-step table
- Columns "What it did | Why | ×" (was "Kind" until 2026-10-01, see specs/whycol.md). The why is what the review
  wanted to know, from the session's "<what> — to <why>", never a verdict; empty for file reads, searches, posts and
  old descriptions; ticket rows "to know what the PR must do", bookkeeping "to keep the lock and the status current".
- The × column of a step ADDS UP to its count ("actions don't match count and displayed" was rejected). Every action is
  counted: a command shows the plain description the session wrote for it (Bash's description; else a category like
  "read the diff"); a file read shows its repo-relative path; a search its pattern; repeats merge (× 3); pr-watch's own
  bookkeeping (setup lookups, claim, lock, status, review notes, mark, release, fold) is ONE row per step:
  "pr-watch bookkeeping (setup, claim, lock, review notes) | to keep the lock and the status current | 9".
- Never: this Mac's paths or user name; a finding's text; a subagent's finding-check description. At most ~15 rows per
  step ("and 12 more"), the whole body within GitHub's size limit.

Formatting (checked on the Enterprise host)
- Indent each level with `<dl><dd>` … `</dd></dl>`: a quote block greys the text on GitHub.
- Every fold opens with a `<br>` gap (GitHub keeps no styles: one blank line is the smallest gap).
- Summaries: the name bold (`<b>…</b>`), then the count; step titles carry the coloured state (math inside `<summary>`
  renders on GitHub).

Where
- bin/review-status.py: the running and the final body (it already counts tool calls from the session log; list them
  too, with the kinds above); steps.json per session (already tied to its log).
- The skill (skills/pr-review/SKILL.md): end of pass = final body, dismiss with the message above, keep it shown, fold
  older finished locks (`watch-prs.py hide`); describe the body.
- prwatch's release safety net and the tidy sweep: fold only OLDER finished locks, never the latest.
- dashboard/server.py parse_lock: reads both the old ("steps") and the new body ("actions", folded).
- DECISIONS.md: replace "the lock always folded away" with the rule above and its Why.
Tests: the final and running bodies from a fixture session log (grouping, kinds, × adds up, no local paths, the
bookkeeping row, the size cap); the fold/open rules; parse_lock on old and new bodies; two passes: the latest lock
dismissed and shown, the older folded; a stopped pass's lock folded; the dismissal messages.
Changelog title: "### What the review did, on the PR".
