---
name: reviewers
description: "Who to ask for review on the maintainer's PRs: only their team's Java developers, never .NET/DevOps; how to tell them apart"
metadata:
  type: user
---

"Add my team as reviewers" = only people working in the Java service repos, never .NET or DevOps (2026-10-29). GitHub's team list mixes all 3; its language stat calls some .NET repos Java.
Why: 1st request went to the whole team: 3 people outside the Java repos emailed, then removed.
How: list team (`gh api orgs/<org>/teams/<team>/members`), then each member's PRs per repo (`gh search prs --author <login> --owner <org> --json repository`); keep those w/ PRs in service repos; leave out "-dotnet" repos + gitops/infra repos. Say the list before requesting.
