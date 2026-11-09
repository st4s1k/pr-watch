---
name: reviewers
description: "Who to ask for review on the maintainer's PRs: only their team's Java developers, never the .NET or DevOps people; how to tell them apart"
metadata:
  type: user
---

"Add my team as reviewers" means only the people who work in the Java service repos, never .NET or DevOps (2026-10-29). GitHub's team list mixes all three, and its language stat calls some .NET repos Java.

**Why:** the first request went to the whole team and three people outside the Java repos were emailed, then removed.

**How:** list the team (`gh api orgs/<org>/teams/<team>/members`), then each member's PRs per repo (`gh search prs --author <login> --owner <org> --json repository`). Keep those with PRs in the service repos. Leave out "-dotnet" repos and the gitops and infra repos. Say the list before requesting.
