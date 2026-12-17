---
name: reviewers
description: "Team asked for as reviewers on a job PR = only its developers working in that PR's kind of repo, never another stack or DevOps; how to tell them apart"
metadata:
  type: feedback
---

Asked to add the team as reviewers = only people working in service repos of the PR's own language, never another stack (.NET) or DevOps (2026-10-29). GitHub's team list mixes all of them; its language stat is wrong for some repos.
Why: 1st request went to the whole team: 3 people outside those repos emailed, then removed.
How: list team (`gh api orgs/<org>/teams/<team>/members`), then each member's PRs per repo (`gh search prs --author <login> --owner <org> --json repository`); keep those w/ PRs in such service repos; leave out "-dotnet" repos + gitops/infra repos. Say the list before requesting.
