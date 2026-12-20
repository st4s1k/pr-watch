---
name: rebase-now-and-rebase-all-behind-ask-first-the
date: 2026-10-03
section: product
state: in force
---

# Rebase now and Rebase all behind ask first; the automatic rebase never asks.

The question, in the Shut down
dialog's technical layout, says what the push does (branch, head, --force-with-lease). It also names main and how
far behind, that CI reruns, the approvals that may drop, and the check. Cancel has the focus, and Rebase is red. The
panel asks in its rows. Rebase now runs the same steps once, whatever the switches, the working hours or Manual say.
It never runs where gh is logged in as someone else. It is one run at a time. A check that meets one running leaves
its rebases to the next check. A PR it just rebased is not rebased again from the head it replaced.
Why. On 2026-10-03, the maintainer agreed a force-push that drops approvals is destructive. They asked for buttons to rebase each PR or all behind when auto-rebase is off.
