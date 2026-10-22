---
name: tech-agnostic
description: "PR Watch assumes nothing about a repo's language, build tool or framework; only Git, GitHub, Jira, Claude Code, tmux, macOS"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 1180bd14-7826-4a2c-96fc-b1fa5d19183b
  modified: 2026-10-19T11:08:38.405Z
---

The maintainer (2026-10-19), after "is PR watch java-centric?": "I want PR Watch to be agnostic of everything except
the technologies it is using, like jira, git, github". In DECISIONS.md (Product, second entry).

**Why:** a session's Maven-only wait hung; jarentry.py and the review heartbeat only knew Maven.

**How to apply:** any new code, skill text or example that touches a repo's tooling goes through a table with one row
per tool (bin/guard/buildcommands.py is the model); examples in several languages or none; no team names or ticket keys in
shipped files. Presets stay as data. Queued 2026-10-19 as inbox items 20 (builds of any tool + buildwait), 21
(library files from any cache, as the first Rust command: the trial), 22 (neutral examples + architecture test). See [[clean-code-owner]].
