---
name: a-tickets-first-pr-is-opened-by-pr-watch-on-its
date: 2026-11-03
section: how-we-build
state: in force
---

# A ticket's first PR is opened by PR Watch as a draft, on its build session's staged word, and marked ready once its private review has nothing left (2026-12-02).

The session stages
its change and writes a commit message file, a title and a description file, then says
`prw pr-staged <KEY> --title … --message-file … --body-file …`. PR Watch makes the branch named after the key from the
base the plan's `Base:` line names. It commits once with the message file, pushes the branch and opens the PR ready
for review, never a draft. A second word opens no second PR. The guard still refuses a session's `git switch`,
`git commit` and `git push`. Why: the Rust guard let a session run only `git add`, `git rm` and `git mv`, so no first
PR could open. Who pushes follows "Auto-push needs no dev session". A PR that opens ready follows "A ticket you start
is planned and built by PR Watch's own session". Queue item "My tickets in Rust: Start and the plan as the old app did
them", part 2.

Then (2026-12-02): every PR PR Watch opens for a ticket opens as a draft, not ready. PR Watch records that it
opened the draft. The private review runs on the draft. Its findings go to the
build session, which fixes them; the recheck converges. When nothing is left, PR Watch marks the PR ready. The Jira
move to review and its comment come on ready, never on the draft. A PR or draft you open by hand keeps its review as before,
and PR Watch never marks it ready. A fix loop that stops or needs you leaves the draft
a draft and asks you. Why: the maintainer, 2026-12-01: the app "opens a PR, double checks it, although it would make more sense to
check it before opening a PR". A draft gets CI and needs no new review step in delivery; drafts make no noise in the
team's Slack (the maintainer, 2026-12-02). Topic check-before-pr.
Was: "A ticket's first PR is opened by PR Watch, on its build session's staged word (2026-11-03)." It opened ready for
review, never a draft.
