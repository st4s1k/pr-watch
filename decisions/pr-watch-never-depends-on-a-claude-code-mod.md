---
name: pr-watch-never-depends-on-a-claude-code-mod
date: 2026-10-06
section: product
state: in force
---

# pr-watch never depends on a Claude Code mod.

Only what every install of Claude Code has. That is its session list,
its logs, `claude -p` and its session messaging. It never uses Claude Code's internal message socket (undocumented).
Why: the maintainer wanted no mod dependencies because mods are local to their machine and other users might not have or want them.
