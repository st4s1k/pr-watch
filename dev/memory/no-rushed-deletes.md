---
name: no-rushed-deletes
description: "Delete only on the maintainer's word; then delete outright, no backup folders (git history is the backup)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 6dd661e2-509d-4908-a7e6-b38a6b17a9f8
  modified: 2026-10-05T07:38:23.389Z
---

Something replaced (an old skill, command, file) stays until the maintainer says to delete it. Don't schedule its deletion in a spec or plan as an automatic next step.

**Why:** the maintainer (2026-10-05), when the devboard spec planned to delete the `progress` skill once the pane worked: "yeah, let's not rush with deleting stuff".

**How to apply:** in specs and builds, write "stays; goes when the maintainer says so". Removing code that a build just added and nobody uses yet is fine. See [[autonomous-queue-work]].

Once the maintainer says delete: delete outright. No backup copies (no skill-backups/<name>-<date> folders); git
history is the backup. Check first that git holds the same content; if it does not, say so and ask.

**Why:** the maintainer (2026-10-08), on removing the open-channel skill: "yes but I don't want a ton of stale dead
backups in my system".
