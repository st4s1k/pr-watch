---
name: ticket-workflow
description: 'How a Jira ticket is delivered in your team''s services, start to finish: brief, survey, order subtasks, WORK.md, branch per subtask, test, hand over.'
when_to_use: '"let''s work on <KEY>", "start the ticket", "continue with <subtask>", "pick up <number>", "what''s next", "where were we", "am I done", "which branch", "is this in scope", "can I merge this yet".'
---

# Ticket workflow (the team's)

Your own small skill. Copy this file to `~/.claude/skills/ticket-workflow/SKILL.md` (a real folder, with `TEAM.md`) once
PR Watch ships the skill as `prw-ticket-workflow`; until then, the full skill below is your `ticket-workflow`.

Do these in order:

1. Invoke the `prw-ticket-workflow` skill and follow it. It is PR Watch's; a release replaces it.
2. Read `TEAM.md` in this folder (the team's Jira site, repos, people, dev environment). `prw-ticket-workflow` reads it
   from here.
3. Apply the rules below. Where they differ from `prw-ticket-workflow`, these win.

## Team rules

- Before the branch has a PR, mark a new file intent-to-add the moment it is written (`git add -N <path>`), so the
  IDE's Local Changes shows it. Once the PR is open, stage a new file normally and never `git add -N`. Why: PR Watch
  watches only a branch with a PR. There an intent-to-add file counts as uncommitted for `git status --porcelain
  --untracked-files=no`, so Auto-rebase skips the branch and the fixed-locally stash fails.

Add a rule here when the team has one the shipped skill lacks. Facts (sites, repos, people) go in `TEAM.md`.
