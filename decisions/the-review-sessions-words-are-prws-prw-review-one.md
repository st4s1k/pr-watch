---
name: the-review-sessions-words-are-prws-prw-review-one
date: 2026-10-27
section: how-we-build
state: in force
---

# The review session's words are prw's: `prw review ...`, one lock, one footer (prw, 2026-10-30).

A pass runs `prw
review start-pass <repo> <pr>` (the claim, then one lock). The lock is a change request whose body is "Reviewing ·
step N of 6". From step 1 it has "How this review works" as its own closed fold. Its other words are `heartbeat` (the
step and detail; the check also refreshes a live lock after a minute). `post <file>` posts the findings, one COMMENT
review, never a change request or an approval. The rest are `threads`, `resolve`, `hide`, and `end-pass --head <sha>
--verdict approve|request|comment|none [--note <file>]`. End-pass gives the lock its final body, dismisses it, posts
the verdict and the triage note (the note before is deleted). It marks the head reviewed only when both went up, and
always frees the claim. It starts the posting as a program of its own and answers within 30 s; past that it says the
posting goes on. A post GitHub refuses or does not answer in time is exit 1 and one line, marks nothing and frees the
claim. A lock left on comes off with its final body at the next check (`prw review tidy`). What a pass may end with
follows the PR's rule. The most specific wins: a repo and a login, a repo and a group, a login, a group. After those
come a repo, the repo's own entry, then Everyone's `review_level`. Comments only, also when no rule answers, refuses
an approval and a change request with nothing posted. Full review with `auto_approve` off refuses an approval and
offers the head instead. Approve on the card (`POST /api/approve`) then posts it once, at that head. Every comment prw
posts on GitHub ends with `<sub>🤖 Written by AI. It can be wrong.</sub>` (inline comments of a review: `<sub>🤖 Written
by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>`); `prw_core::footer` adds it,
once, and an edit keeps one.
Why: the item "Reviews in prw" part 2, after the 2026-10-27 AI footer request. On 2026-10-30, the maintainer approved bigger items with no intermediate releases. On 2026-10-28 end-pass marked PRs reviewed with no verdict posted.
It said "final status pushed" when GitHub refused it, and ran past the 120 s Bash limit. Known gaps: the lock's
stepper and "What the review checked" fold, approving again after the dismissal dropped an earlier approval. Also no
approval on a PR that conflicts with main, and a stacked PR never approved.
Then (2026-11-09 20:06), PR Watch writes the whole frame, the triage note's first line too. It cleans the session's
progress and waiting lines like its questions. The lock's words stay in Rust, with no template file, because rebuilding either way was fine with the maintainer. A built-in template still needs a rebuild to reword. Item bugs pr-lock-frame.
Then (2026-11-09): the stepper and an open "How this review works" fold are back; see that entry's Then of 12:50.
Then (2026-11-04), see "The review lock shows its six steps as rows from step 1": the lock holds one row per step from
step 1, and "How this review works" is no fold. Was: "How this review works" as its own closed fold, from step 1.
Then (2026-12-17, topic security-outside-text): a review session's words work only on its own PR.
