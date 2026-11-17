---
name: a-tickets-first-pr-is-opened-by-pr-watch-on-its
date: 2026-11-03
section: how-we-build
state: in force
---

# A ticket's first PR is opened by PR Watch, on its build session's staged word (2026-11-03).

The session stages
its change and writes a commit message file, a title and a description file, then says
`prw pr-staged <KEY> --title … --message-file … --body-file …`. PR Watch makes the branch named after the key from the
base the plan's `Base:` line names. It commits once with the message file, pushes the branch and opens the PR ready
for review, never a draft. A second word opens no second PR. The guard still refuses a session's `git switch`,
`git commit` and `git push`. Why: the Rust guard let a session run only `git add`, `git rm` and `git mv`, so no first
PR could open. Who pushes follows "Auto-push needs no dev session". A PR that opens ready follows "A ticket you start
is planned and built by PR Watch's own session". Queue item "My tickets in Rust: Start and the plan as the old app did
them", part 2.
