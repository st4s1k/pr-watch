---
name: reviewers
description: "Who to ask for review on the maintainer's PRs: only their GitHub team's Java developers, never the .NET or DevOps people; how to tell them apart"
metadata:
  node_type: memory
  type: user
  originSessionId: 6160b046-7a42-4cec-b5a9-8f6db92613e7
  modified: 2026-10-29T12:41:19.534Z
---

When the maintainer asks to add their team as reviewers, they mean only the people who work in the Java service
repos, not the .NET people or DevOps (the maintainer, 2026-10-29: "remove dotnet guys and dev ops, only java team",
"only guys working in java repos"). GitHub's team list mixes all three, and GitHub's language stat calls some .NET
repos Java, so it cannot tell them apart.

**Why:** the first request went to the whole GitHub team; three people outside the Java repos were emailed and then
taken off again.

**How to apply:** list the team (`gh api orgs/<org>/teams/<team>/members`), then each member's PRs per repo
(`gh search prs --author <login> --owner <org> --json repository`). Keep those whose PRs are in the service repos;
leave out those whose PRs are in a "-dotnet" repo and its siblings, or in the gitops and infra repos. Say the list
before requesting. [[talking-to-the-maintainer]]
