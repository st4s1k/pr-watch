# What the review did says why

The maintainer (2026-10-01), on a PR's "What the review did" table: "it would be nice to see why the agent is
performing these actions, not just that it is doing them", then "why do you think making the thinking transparent is
bad?", then yes to: every row says why; the why is what the review wanted to know, never a verdict.

Today: `actions_table()` in bin/review-status.py prints "What it did | Kind | ×"; "What it did" is the Bash call's
description, and the pr-review skill says to describe "what the command does ... never what it checks for or found".

Build:
- The skill (skills/pr-review/SKILL.md, the "What the review did" part, and every place that tells the session how
  to write a description): a description is "<what it does> — to <why>", the why being what it wants to know, e.g.
  "read the REST exception handler at the PR head — to see how errors map to HTTP status". Never a verdict or a
  suspicion as fact ("broken", "a bug", "leaks"): those come only as comments, after they are verified. Change
  "never what it checks for or found" to "never what it found".
- review-status.py: split the description at " — to "; the table becomes "What it did | Why | ×" (Kind goes: it said
  "check" on almost every row). Repeats merge per (what, why). A why that matches FINDING_CHECK, or a description
  with none, leaves the Why cell empty. Rows the app writes itself get fixed whys: the ticket rows "to know what the
  PR must do", files read via Read "" (no description), searches "", pr-watch bookkeeping "to keep the lock and the status current". A worked example is live on auth#210 (review 47200, edited by hand 2026-10-01): match its whys.
- Old pass logs (no " — to ") still render: empty Why cells.
- specs/actions.md (the accepted examples) and DECISIONS.md's "A review shows on the PR what it did" rule: add the
  why, with the maintainer's words above. README's part on the table if it shows one.
- Tests: a log with "read X — to see Y" gives a row X | to see Y; a why with verdict words is dropped; two calls with
  the same what and why merge (×2); old descriptions without a why render with an empty cell; the × column still
  adds up to the step's count.
