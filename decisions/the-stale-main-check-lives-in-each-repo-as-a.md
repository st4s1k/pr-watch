---
name: the-stale-main-check-lives-in-each-repo-as-a
date: 2026-10-01
section: product
state: in force
---

# The Stale-main check lives in each repo as a GitHub workflow, not in pr-watch.

pr-watch posts no hold and has no
guard, switch or Unblock. A card shows the repo's red "Stale main" status as a red pill of its own ("Author must
update the branch: main moved"; red since its check blocks the merge). It is never counted as CI red, and a review
neither waits for it nor posts a rebase request. The update that took the guard out released this install's own standing
holds once. That was never a finding, and never one on top of your own change request. A `blocker` key is ignored and dropped on
Save. A moved main is never news for the reviewer. There is no event, notification, Your turn or pass when main moves
after your approval. The author's push after the update is the event. Why: the maintainer asked to move stale-main checks into a GitHub workflow YAML since they are unrelated to the app. They queued removing the feature after branches merge (Stale main has lived in team repos since 2026-10-01).
Nothing would release a review's own rebase request any more. Red was chosen over amber because DevOps made this check merge-blocking. Once the GitHub workflow existed, the maintainer questioned keeping the check in the app. Earlier an approved PR sat in Your turn with a refusing Review now. Then (2026-10-27): the auth repo still lacks the required "test" check;
ask DevOps if it matters. Then (2026-11-19): a teammate's PR with a red Stale main waits in Author's turn, not Ready: see
[A teammate's PR with a red Stale main waits for its author](a-teammates-pr-with-red-stale-main-waits-for-its.md).
