---
name: rtk-proxy-required
description: Every Claude session on this Mac goes through the rtk proxy (ANTHROPIC_BASE_URL=127.0.0.1:8080); proxy down = all sessions fail with ECONNREFUSED
metadata:
  node_type: memory
  type: reference
  originSessionId: 2a0c345f-2e09-4463-bc0f-1c03e5608151
  modified: 2026-10-14T11:24:42.613Z
---

Since 2026-10-14 ~13:40 the maintainer's ~/.claude/settings.json sets `ANTHROPIC_BASE_URL=http://127.0.0.1:8080`, the
rtk LLM proxy (rtk-ai/rtk; `rtk-proxy` in /opt/homebrew/bin). Before `rtk-proxy` was installed, every session (the
runners' builds, agents, this session) failed with "API Error: Connection refused ... (ECONNREFUSED)"; the queue runner
stopped at 13:52 ("the build session did not finish").

**How to apply:** a burst of ECONNREFUSED is the proxy, not the network: `rtk llm-proxy status`. It runs as a login
service (launchd `app.rtk-ai.rtk-proxy`, KeepAlive; `rtk-proxy service status|logs|uninstall`; log in
~/Library/Application Support/rtk-proxy/). The PreToolUse hook `rtk hook claude` condenses Bash output (RTK.md); check
it with `rtk verify`, use with `rtk gain` / `rtk session`. Related: [[machine-load-limits]].
