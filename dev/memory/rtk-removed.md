---
name: rtk-removed
description: rtk (command-output filter and LLM proxy) was removed from this Mac on 2026-10-16 at the maintainer's wish; sessions talk to Anthropic directly
metadata:
  node_type: memory
  type: reference
  modified: 2026-10-17T00:00:00.000Z
---

On 2026-10-16 the maintainer said "I want to remove rtk". Removed: `ANTHROPIC_BASE_URL` (127.0.0.1:8080) from
~/.claude/settings.json env, both `rtk hook claude` hooks (SessionStart, PreToolUse Bash), the `@RTK.md` line in
~/.claude/CLAUDE.md and ~/.claude/RTK.md. Sessions now reach Anthropic directly and Bash output is no longer condensed.

The last step ran on 2026-10-17 (the maintainer ran the final script; nothing left over): the launchd proxy, its plist,
the brew `rtk` formula and `rtk-ai/tap`, /opt/homebrew/bin/rtk-proxy and the Application Support folders are gone.
The script was deleted.

**How to apply:** do not suggest rtk, `rtk bypass`, `rtk gain` or the proxy again. ECONNREFUSED to 127.0.0.1:8080 in a session means it
started before the change: restart it.
