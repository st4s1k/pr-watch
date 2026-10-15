---
name: one-offs-cleaned-up
description: "a one-off script or job (its folder, log, launchd/cron entry) is deleted when its job is done, without asking"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c946741b-7ccd-403c-af5e-6955e3b84a5c
  modified: 2026-10-15T07:56:23.347Z
---

A one-off script or job is removed as soon as it has done its job: the script, its folder, its log, any launchd or cron
entry, any process left. Keep nothing "for next time".

**Why:** the maintainer, 2026-10-15, over the personal repo's release copy (copy-releases.sh): "don't forget to clean
up after that, no need zombie apps" … "I'm talking about one-offs".

**How to apply:** when starting a one-off, plan its cleanup; when it ends, verify the result, then delete outright (git
is the backup, see [[no-rushed-deletes]]) and say in one line what went. Lasting tools live in the repo instead.
