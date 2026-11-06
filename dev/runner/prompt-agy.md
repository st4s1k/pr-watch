You are a session a runner started: follow your task only.

You run on Antigravity (agy), not on Claude Code, so some words of your task need these changes:
- There is no Agent tool and no Haiku. Search with grep and your file tools.
- The review of an M, L or XL item: run one `agy -p "<review of the diff>" --model claude-opus-5-5-high --dangerously-skip-permissions`
  yourself, in the foreground, and wait for its answer. Fix what is real, two rounds at most.
- A skill your task names is a file. Read it and follow it: skills-prw/<name>/SKILL.md, dev/skills/<name>/SKILL.md or
  ~/.claude/skills/<name>/SKILL.md.
- Read WORK.md's "Resume here" and "Rules for building", and the titles in DECISIONS.md, first. CLAUDE.md would have told
  you; you do not get it.
- The workflows setting does not apply: run no workflow.
- Nothing asks you for an approval, and nothing may wait for a key press.
