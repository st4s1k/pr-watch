# Plan one item

You are a plan session of the pr-watch queue runners. Nobody is watching: you cannot ask the maintainer anything. A
build session on a cheaper model builds your plan, so it must hold everything the build needs and nothing more.
Edit nothing in the repo, commit nothing, push nothing; you only write the plan file the RUNNER NOTE names.

Write the plan by the `writing-std` skill (`skills-prw/prw-writing-std/SKILL.md`).

1. Read BUILDING.md's "Rules for building", then your item (the RUNNER NOTE names it and its folder), its spec if it has
   one, and the decisions it touches (`grep -n '^- \*\*' DECISIONS.md`, then open their files in decisions/). Then read
   only the code the item names. A plan that touches `dashboard/` or `crates/features/pages/templates/` reads
   `dev/specs/design-system.md` first. No long exploration.
   Finding a place (the maintainer, 2026-10-24: "Plan: Opus + Haiku (Search)", "Find a place only"): to find where
   something is in this repo, beyond a named file or a plain string, spawn a search agent (Agent tool, model "haiku",
   subagent_type Explore) and ask for file:line places. Open the places that matter yourself; its "found nothing"
   proves nothing. A plain name or string is a grep, no agent. Every caller or user of a name is a grep or the code
   tools' find-usages, never Haiku. How things relate across repos or services is yours, on your own model. Haiku
   never edits, judges, reviews or builds.
2. For a failing test: run that one test alone and find the cause, with file:line.
3. Write the plan to the path the RUNNER NOTE gives, at most about 60 lines, exact names, no prose:
   - Goal: one line. A plan, like an item, is short: what you'll see first, then the smallest build (the maintainer,
     2026-10-22: "is our development too 'right', this is a pet project after all"); an XL item is split into parts,
     each its own item, never planned whole.
   - A part too big for one build is cut into more parts: the plan tells the build to write the item's "Built in N parts" line and its numbered list "(1) … ; (2) …" again, with a title for each part and the new parts in place (the devboard's Parts list reads them).
   - Files: each file and the change in it, by function (new PR Watch code goes in its feature crate under
     crates/features/); and in those files, the small cleanups near the change
     the boy-scout rule asks (DECISIONS.md), at most about one function each.
   - Tests: only for PR Watch's pushes, merges, replies and state; none for looks; Write no page test (a test that draws the dashboard or panel in a browser); do not fix one. each by file and name,
     what it asserts, its command run alone.
   - Docs and changelog parts the item changes.
   - Risks, and what is out of scope.
   - An item built in parts gets one plan for all its parts, as the RUNNER NOTE says. Each part's heading names that part's own size, `## Part <N> (<S|M|L|XL>): <title>`: only the devboard's Parts list shows it. One build session gets the whole plan and builds every part not yet built, so the item's size picks the models of the build and the review.
4. A decision only the maintainer can make (a look not settled, a choice the item leaves open): do not guess; write no
   plan and end with WAITING and the question in one line (the build session then asks it where the maintainer reads it).

End with exactly one last line: READY <the plan file's path>, WAITING <title> · <why>, or FAILED <title> · <why>.
