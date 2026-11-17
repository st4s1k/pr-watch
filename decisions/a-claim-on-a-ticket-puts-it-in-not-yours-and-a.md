---
name: a-claim-on-a-ticket-puts-it-in-not-yours-and-a
date: 2026-10-30
section: how-we-build
state: in force
---

# A claim on a ticket puts it in Not yours, and a ticket's checkout goes only when nothing is lost.

`prw
claim-ticket <KEY>` keeps the claim (the first stays). It moves the ticket and a story's subtasks at work to Not yours
and ends their sessions. It makes the session's `step`, `ask` and `question` exit 3; the check never takes a claimed
ticket back and Start refuses it. `prw unclaim-ticket` moves them to plan and their conversation goes on. A subtask
that goes to plan gets its plan session at once. A ticket's checkout is removed once all of these hold. Its step is
finishing, over or done. Every PR of it is merged or closed. No session works in the folder and `git status` is clean.
The ticket keeps its repo.
Why: the item "Tickets in prw" part 4 (the maintainer, 2026-10-30, "No releases, bigger items"). The old claims.json
and the checkout sweep lived in two files each. The removal runs `git worktree remove --force`, so unsaved work stops
it.
Then (2026-11-10): a ticket row you claimed has a Give back button on My tickets; an own task has none. With your own
open PR, Give back moves the ticket to PR open and starts no plan; PR Watch then rebases and watches that PR. A
teammate's PR or branch still refuses it. With no PR, it goes to plan as before. A card of a claimed ticket's PR names
you, not PR Watch: "Behind main · you claimed API-5412". Why: API-5412 was claimed by Start in my session, and its PR #194
sat behind main. The unclaim refused because of the ticket's own PR, and the card said PR Watch should act. The
maintainer, 00:59: "a button that restores the ownership to the app"; picked at 01:05.
Then (2026-11-13 03:03, give-back-name): Give back is named Claim, and a claim is ownership, with one owner at a time.
A move hands it over and the old owner is told. Claim is a red word on the row and asks first. The server words the
question. It says which session has the ticket, working or idle since when, and that PR Watch may then rebase and push
its PRs. On yes the old session's hold on the PRs ends at once, as the fix hold's take. Its words on them are refused
with "is taken". It keeps running and gets one message, and may claim again. A session's `prw claim-ticket` still ends
PR Watch's session with no question. The row names the owner ("Claimed by ORD-034-orders · idle"), and a claim names
the Claude session that ran the word again, as the Python app did. A `Claim` type reads the note into an owner enum,
and the planning steps' door asks for no claim. App item, folded into mytickets-row-words. Why: "Give back" read as
letting go, while it hands the ticket to PR Watch. It also moved nothing from a running session of yours, asked
nothing, and named nobody, since the Rust port lost the claimer's name. The maintainer, 02:31: "name it just Claim",
"there should be safeguards, maybe a confirmation dialog", 02:32 "remember borrowchecker?", then 03:00 picked keep the
session running and told, and keep a session's claim with no question.
Then (2026-11-15 01:22, claimed-pr, the dev chat, the maintainer away): a claimed PR is read only on My PRs. It
counts for a claim on the PR's ticket or its story. The card says "Claimed by ORD-034-orders · idle since 01:22",
and a closed row says "claimed by ORD-034-orders". Claim is the red word at the bar's right, with the same question
and move as on My tickets. Auto-fix, Auto-push and Review now stay, grey, with the reason on hover. The fold's rows
name the claim's session as owner and draw no act. What only reads stays. The private review at a new push still
runs. A `prw claim <repo> <pr>` alone keeps today's card. Third part of the Claim item, after the two htmx items. Why:
the maintainer, 2026-11-14 23:41, "if my session claimed a PR, it should be read only in My PRs with a mention
somewhere that it is claimed and by what (session name), also the Give back ... in My PRs as well". DECISIONS puts a
running session's controls on My PRs. Open: whether re-run, the reviewer ask and Auto-merge stop under a claim.
