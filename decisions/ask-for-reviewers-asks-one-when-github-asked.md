---
name: ask-for-reviewers-asks-one-when-github-asked
date: 2026-10-13
section: product
state: in force
---

# Ask for reviewers asks one when GitHub asked nobody; a push that loses someone's review asks them again.

Two
switches, on by default, in Settings › Automation (`bin/reviewask/`). Ask for reviewers (Settings ›
Automation, `tickets.ask_reviewers`) works at the check after PR Watch's session's PR is first seen. GitHub has
requested its code owners by then. When GitHub requested nobody and no person reviewed it, one person is
requested. The one is a person who reviewed the repo's PRs merged in the last 30 days. They go in turn by login, so
the next PR asks the next one. This happens once per PR. Ask again after
fixes (Settings › Automation, `ask_again.on`) works at each check, inside the working hours. Whoever's approval or
change request a push lost is requested again, once per push, after their comments on the card are answered. Lost
reads as Merge reads it, with one helper (automerge's `stands()`). It means a review given at an earlier head the
head did not only rebase, or one GitHub dismissed at an earlier head. A head the compare cannot tell yet waits.
Never a bot or you, never a draft; a bot GitHub requested is nobody asked. A request is the REST
`requested_reviewers` call, not `gh pr
edit`. One GitHub refuses (no collaborator, someone gone) is passed. Ready asks the next in turn, and Ask again
keeps it asked for that push. Only no answer is an error. pr-fix's push note for a push that only rebased
says "rebase only, same changes". The page grows about 1 KB (two fields' help, two tour stops).
`dashboard_bytes` raised to 1069430, which also takes in 1.9 KB that grew on main before, unrecorded.
Why. On 2026-10-13, the maintainer mapped out the whole automatic flow waiting for an approval and merging by itself. They asked to model it consistently on ticket workflow and confirmed queuing everything. Before, Ready only ran `gh pr ready`, nobody was requested, and a push that dropped an approval stalled the PR.
Then (2026-10-29) Ask again also asks a teammate who only commented. It does so once a push carries the fixes of all
their comments and each has its reply. They are requested again, once per push, as one whose approval a push lost.
Why. In orders #170, on 2026-10-29 Lena's 8 comments were fixed and answered at 17:01, but GitHub had dropped their
request when they commented. Ask again asked nobody. The maintainer approved adding this.
