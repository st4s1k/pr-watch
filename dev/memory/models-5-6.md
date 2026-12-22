---
name: models-5-6
description: Opus 5.6 and Sonnet 5.6 (out 2026-12-21) are the models for all work; how they are pinned on this Mac and in the cloud launcher
metadata:
  node_type: memory
  type: project
  originSessionId: 787a1902-5e8c-4957-ad88-da01b630794e
  modified: 2026-12-21T23:47:35.295Z
---

Since 2026-12-22 01:4x the maintainer wants every model on Opus 5.6 (`claude-opus-5-6`); Sonnet 5.6 is `claude-sonnet-5-6`. CLI 2.1.354 (newest on npm that night) still mapped the alias "opus" to 5.5, so the aliases are pinned by env ANTHROPIC_DEFAULT_OPUS_MODEL / ANTHROPIC_DEFAULT_SONNET_MODEL in ~/.claude/settings.json (the maintainer's `!` line; Claude may not edit its own settings). The cloud launcher ~/.pr-watch-dev/cloud/launch.sh passes `--model claude-opus-5-6 --effort medium`.

**Why:** their FrontierCode 2.0 chart (12-22): Opus 5.6 at medium 56 % vs Opus 5.5 31 %, at a lower cost per rollout; medium scores about the same as high.

**How to apply:** a new launcher, agent or lane setting names the 5.6 id or an alias the env pins; check `grep ANTHROPIC_DEFAULT ~/.claude/settings.json` before saying which model runs. See [[fable-role]], [[usage]].
