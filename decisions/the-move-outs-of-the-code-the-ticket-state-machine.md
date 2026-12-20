---
name: the-move-outs-of-the-code-the-ticket-state-machine
date: 2026-10-20
section: how-we-build
state: retired
---

# (Retired 2026-10-29) The move-outs of the code the ticket state machine rewrites wait until its step 6, then are planned again whole.

Replaced by "PR Watch moves to Rust one piece at a time, in a lane of its own".
The dev session, tickets' rest, and Auto-push, waits and the terminal (which import the dev session's code) are not in
the queue. Steps 4 to 6 of the ticket state machine (dev/specs/state-machine.md) rewrite that code. Moving it first is
work thrown away. After step 6 ships they are planned again from the new code, as one complete pass with
docs/development/architecture.md's map. Their old texts (kept in dev/parked/move-outs/after-state-machine/) are never used as they are.
A groom never puts them back.
Why: on 2026-10-20, the maintainer approved dropping those items and noted it clearly so the move-out work would not be half-finished. A groom had re-added them at 16:49 the same day for their imports.
Then (2026-10-27): the parked texts now live in dev/queue/parked/app/, not
dev/parked/move-outs/after-state-machine/.
Then (2026-10-29): dropped. The Rust plan rewrites that code, and the plugin layout lives in the Rust workspace (one
crate per part, the layers checked by Cargo). The five move-out waves, session-launcher and session-view are deleted
from the queue. The setup checklist of session-launcher and the look A of session-view are folded into the Rust
session pieces after the maintainer approved deleting and folding them.
Then (2026-10-29, later): the last two went too. One was Move-out bin/sessionlive.py (its live line comes back in the
Rust session pieces 17 to 27). The other was reporttell, threadsender and skilltalk into their plugins (they become
`prw send` and the reply pieces 45 to 47 after the maintainer approved dropping all three.
