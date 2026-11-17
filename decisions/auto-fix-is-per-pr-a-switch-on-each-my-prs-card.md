---
name: auto-fix-is-per-pr-a-switch-on-each-my-prs-card
date: 2026-10-07
section: product
state: in force
---

# Auto-fix is per PR: a switch on each My PRs card, with its Auto-push beside it, shown on every card (with nothing open too) while Enable Auto-fix (next to Auto-rebase on the My PRs title) is on; both off for a new PR unless its ticket was started Fully automatic (below).

`auto_fix.on` is Enable
Auto-fix: it sends nothing itself. A PR's own Auto-fix turned on sends that PR's open findings to the session on the
PR's branch at once (below). It is kept in `<state_dir>/autofix.json` (bin/myprs/autofix.py), and each flip is a
settings.log line. None marked Done, Not relevant, Left as is or fixed locally are sent. While its review runs, or
with nothing open, only the switch moves. Then each new wave of that PR goes by itself. The card's status line says
"sent to API-12 at 12:41". Enable Auto-fix off hides the switches and stops what they send. On again, each is as it
was left. The session fixes them in your checkout and runs the repo's tests. It stages the change (git add), says so
to the review with the staged diff, and stops. It makes no commit and no push of its own. Once everything is settled,
the PR's Auto-push (on by default, beside its Auto-fix) tells the session to push them in the PR's one commit (below).
Off, they stay staged for you. Off: pr-watch tells that PR's sessions nothing by itself, no message and no hook line
("Auto-fix off for this PR: nothing is sent by itself" on its telling line). So you read a wave and mark what you do
not want first. Send to my session on the card is yours and still tells the session on the branch. That session lists
the findings and asks you before it changes anything. Not in the menu-bar panel, not on the phone.
Why: the maintainer: "I want an auto-fix toggle if it is going to fix review findings automatically", "no no push,
just staged" (both stay yours, as with any change in your repo; replaced by Auto-push, below, 2026-10-07). "just
making sure Auto-fix covers the messaging part, if it's off no messaging, if it's on, fixing found issues
automatically". Then, after every new wave went to the session at once: "autofix should be per PR, a button maybe,
and the toggle should Enable Auto-fix, so that I would have some time to review the findings, maybe make some
decisions on some of them, dismiss some of them", "I think the button on the card should say Auto-fix or something
like that, cause Fix may imply only this round of issues", "can be a toggle", then "doesn't seem like the per PR card
is a toggle".
