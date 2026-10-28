---
name: github-settings-out-of-reach
description: "The company GitHub repos' settings cannot be changed by anyone we can reach; never propose a fix that needs a repo setting"
metadata:
  node_type: memory
  type: project
  originSessionId: 8765c77a-4cce-43dc-ab6a-ea2ba801c010
  modified: 2026-10-28T22:25:14.111Z
---

The company repos on the company's GitHub server (all of them) have auto-merge, "update branch"
and "delete branch on merge" off (checked 2026-10-29), and nobody can turn them on.

**Why:** the maintainer, 2026-10-29: "we can't change github settings, repo admins are non existent for all intents
and purposes, we can't even enable the delete merged branch option, we hand to make an workaround with a github
action, so you see... that is not an option".

**How to apply:** PR Watch keeps its own rebase, merge and branch clean-up; a GitHub Action added through a PR is the
only lever inside the repos. Never propose asking the admins. Related: [[reuse-tested-designs]].
