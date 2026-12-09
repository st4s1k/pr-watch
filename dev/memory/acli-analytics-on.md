---
name: acli-analytics-on
description: "acli (Atlassian CLI) sends analytics to as.atlassian.com, no off switch; maintainer left it on (2026-12-05); never raise again"
metadata:
  node_type: memory
  type: user
  originSessionId: 380ba5e5-ce85-4f74-b85a-6a1715352d77
  modified: 2026-12-05T21:57:23.072Z
---

acli 1.3.42 installed 2026-12-05 for app item "Jira goes through acli". Sends analytics to `as.atlassian.com` (analytics-go, `anonymous_id` in `~/.config/acli/global_config.yaml`); help + config have no off switch. [acli-telemetry-1] answered "Leave it on" 2026-12-05 (by 23:57), over blocking the host in `/etc/hosts`.
Why: global CLAUDE.md's telemetry-off rule would otherwise make a later chat block the host or ask again.
How: never raise acli analytics again; if acli gains an off switch, say so once. Related: [[machine-and-tools]].
