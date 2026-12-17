---
name: acli-analytics-on
description: "acli (Atlassian CLI) sends analytics to as.atlassian.com, no off switch; left on by choice (2026-12-05); never raise again"
metadata:
  node_type: memory
  type: feedback
---

acli 1.3.42 installed 2026-12-05 for app item "Jira goes through acli". Sends analytics to `as.atlassian.com` (analytics-go, `anonymous_id` in `~/.config/acli/global_config.yaml`); help + config have no off switch. [acli-telemetry-1], settled 2026-12-05: stays on, over blocking the host in `/etc/hosts`.
Why: the telemetry-off rule of this Mac would otherwise make a later chat block the host or ask again.
How: never raise acli analytics again; acli gains an off switch → say so once. Related: [[machine-and-tools]].
