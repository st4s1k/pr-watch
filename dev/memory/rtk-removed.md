---
name: rtk-removed
description: rtk (command-output filter and LLM proxy) was removed from this Mac on 2026-10-16 at the maintainer's wish; sessions talk to Anthropic directly
metadata:
  node_type: memory
  type: reference
  modified: 2026-10-16T00:00:00.000Z
---

On 2026-10-16 the maintainer said "I want to remove rtk". Removed: `ANTHROPIC_BASE_URL` (127.0.0.1:8080) from
~/.claude/settings.json env, both `rtk hook claude` hooks (SessionStart, PreToolUse Bash), the `@RTK.md` line in
~/.claude/CLAUDE.md and ~/.claude/RTK.md. Sessions now reach Anthropic directly and Bash output is no longer condensed.

The last step, ~/Workspace/rtk-remove-final.sh, is the maintainer's to run once every Claude Code session
has restarted: it unloads launchd `app.rtk-ai.rtk-proxy`, deletes its plist, uninstalls the brew `rtk` formula and
the `rtk-ai/tap` tap, deletes /opt/homebrew/bin/rtk-proxy and the rtk and rtk-proxy folders in Application Support.

**How to apply:** do not suggest rtk, `rtk bypass`, `rtk gain` or the proxy again. A session still started before the
change keeps 127.0.0.1:8080 until it restarts; ECONNREFUSED in such a session after the final script means restart it.
