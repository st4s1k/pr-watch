---
name: a-pr-of-yours-keeps-one-commit-and-your-session
date: 2026-10-08
section: product
state: in force
---

# A PR of yours keeps one commit, and your session replies to and resolves review comments by its own rules.

Every pr-watch message that speaks of a push says a fix is folded into the PR's one commit. It is force-pushed with a
lease on the old head, not added as a second commit. The words are in bin/fixpush/words.py ONE_COMMIT, used in the
findings' message, a teammate's comment's and Auto-push's offer. Nothing pr-watch does adds a commit to a PR of
yours. A PR of yours with more than one commit says so on its card, an amber line under the byline: "2 commits: fold
them into one". The commits' totalCount is read with the PR's checks, only when its head moved
(bin/cards/minecommits.py, ui/onecommit/). A teammate's comment's message says what the comment is and asks what was
done (the `comment` command stays, `--reply` optional). It no longer says "never commit, never push", "the reply is a
draft" or "never answer or resolve". After the push your session replies and resolves the threads that are fixed. It
keeps open, with a reply saying why, the ones it disagrees with or that wait on something (THREADS). Auto-push's
message after the push says the same. The card reads GitHub. A reply of yours last in the thread marks the comment
answered, its draft and Post gone (a Post on it is refused). A thread resolved on GitHub stays on the card as
"resolved", muted, not counted, told to nobody, nothing posted to it. pr-watch itself never resolves a thread. The
page grows by about 1.6 KB (the line's component, the resolved state and its gallery state, the tour's words).
tests/architecture.json's dashboard_bytes raised. Post and post-replies read the thread on GitHub again just before
they post. The message after Auto-push's push names only the threads with no reply of yours at that read
(bin/teamcomments/fresh.py). The check's read may be minutes old. On 2026-10-09 a session replied between its push
and pr-watch's message, and post-replies would have posted the same replies again.
Why: the maintainer (2026-10-08), on a session that replied to and resolved a PR's threads against PR Watch's
message. He said "what's up with those discrepancies". Then he asked PR Watch to learn from the maintainer's own
delivery rules, "also 1 commit per PR, not a new commit per fix". He also said "queue 123" to this. PR Watch follows
your rule, shows what happened on GitHub, never resolves itself. It replaces "neither your session nor pr-watch
resolves a teammate's thread" and Auto-push's "your own rules for the commit".
Also (2026-10-13), agreed with the api ticket-workflow session. The session rebases only when Auto-rebase is off or
PR Watch skipped the PR. Otherwise PR Watch rebases and retargets, and the session fixes, pushes on PR Watch's word,
posts replies and owns all of Jira. Why: two rebase races on api #197 (2026-10-12 and 2026-10-13). Also replies
stranded when the session pushed without PR Watch's word (an open "your call" holds that word for the whole PR). The
maintainer: "you have the authority over ticket-workflow, pr-watch-dev has the authority over the app, find a way to
play along nicely".
Then (2026-12-02, the dev chat added it from item "A fix session can reword a commit through PR Watch", with the maintainer away).
A reply says what is done or names the staged change, never a later action. A reply with "next push", "will be", "will reword",
"before merge", "later", "I'll" or "gets reworded" and nothing staged is refused with one line that names `--message-file`.
`fixed` on a thread that asks for the commit message needs a staged message. Why: accounts#187's reply said "Fixed in the next push"
and resolved the thread, and nobody reworded the commit.
Then (2026-12-02, the dev chat added it, same item). An ask in a teammate's thread that the head does not meet goes back to the fix
session. This holds when the thread is answered or resolved. PR Watch finds the ask by its words: "commit message", "commit msg", "reword" and
"squash message". It keeps the head's message when it first sees the ask. It hands one change per ask when the head still has that
message. PR Watch still never resolves a thread itself.
