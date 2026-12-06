---
name: acli-analytics-on
description: acli (Atlassian CLI) sends analytics to as.atlassian.com and has no off switch; the maintainer chose to leave it on (2026-12-05)
metadata:
  node_type: memory
  type: user
  originSessionId: 380ba5e5-ce85-4f74-b85a-6a1715352d77
  modified: 2026-12-05T21:57:23.072Z
---

acli 1.3.42 was installed on 2026-12-05 for the app item "Jira goes through acli". It sends analytics to `as.atlassian.com` (analytics-go, an `anonymous_id` in `~/.config/acli/global_config.yaml`). Its help and config have no off switch. The maintainer answered [acli-telemetry-1] with "Leave it on" on 2026-12-05 (answered by 23:57), over blocking the host in `/etc/hosts`.

**Why:** the telemetry-off rule in the global CLAUDE.md would otherwise make a later chat block the host or ask again.

**How to apply:** do not raise acli's analytics again. If acli gains an off switch, say so once. Related: [[machine-and-tools]].
