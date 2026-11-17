---
name: a-ticket-that-needs-a-second-watched-repo-gets-pr
date: 2026-10-22
section: how-we-build
state: in force
---

# A ticket that needs a second watched repo gets PR Watch's own session there; its PRs keep their order by themselves (2026-10-22).

The plan names each other watched repo the criteria need, `Also in: <repo>: <change>`,
and `Merges first: <repo>` when the order matters. At its step planned PR Watch starts a session there, same ticket.
It has its record `<STORY>@<repo>` in starts.json beside the story's, its worktree `<repo>-<STORY>`, and its name
"<STORY> · Implementing · <repo>". It takes the story's Fully automatic and Build it. Stop and Resume act on both.
It ends with the story's session, or when that session moves to another ticket or into its repo. It also ends when
the ticket stops before the push, or once its own PR merged. One that crashed starts again once per run of the
story's. It reads the plan, never writes it, never runs `step`. With `Merges first:`, the other PR waits in
`after.json` (not a wait mark) from when it opens, "web's PR" until web has one. Point 4 says "Waits for web #45 to
merge", and Merge says "held:
waits for web #45 to merge". It goes at the check that sees #45 merged. #45 closed unmerged is yours, with Clear.
pr-implement never hands work to your own sessions nor sets a wait mark on a PR Watch session's work. Why: the
maintainer, 2026-10-22, on a ticket whose second repo's change went to their own
session and waited for a go relayed by hand: "it should've been a ticket subtask or something auto flow".
