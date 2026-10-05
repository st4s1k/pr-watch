# The review writes its whys

The maintainer (2026-10-01), on billing #66's "What the review did" after v1.36.0: "there's no why here". The
installed skill has the rule (skills/pr-review/SKILL.md, "Every description is "<what it does> — to <why>"", line
~638), and the session loaded it, but none of its 30 Bash descriptions had a why ("Read BillingMetrics at the PR
head"): a rule deep in a long skill loses to Claude Code's own wording for descriptions. The Code table also showed
its Why heading squeezed to "Wh / y" with every cell empty.

Build:
- Say it where the session reads it first: the background prompt (`PROMPT` in bin/background.py, and the private
  review's prompt in bin/selfreview.py) gets one line: every Bash description is "<what it does> — to <why>", the why
  being what you want to know, never what you found. Move the skill's rule up to its first section on commands too.
- A backstop that costs nothing when followed: pr-watch's background sessions get a PreToolUse hook (passed with
  the session's own settings, never the user's ~/.claude/settings.json) that refuses a Bash call whose description
  has no " — to ", with the reason "Add ' — to <why>' to the description: what you want to know". pr-watch's own
  commands (watch-prs.py, review-status.py, refs.py, the jira helper) are let through without one.
- review-status.py: a table where no row has a why shows without the Why column (old passes, a step of only
  bookkeeping), so the heading never squeezes.
- Tests: the prompt has the line; the hook refuses "Read X" and lets "Read X — to see Y" and watch-prs.py through;
  the hook is in the session's settings only; a table with no whys has two columns, one with a why three.
