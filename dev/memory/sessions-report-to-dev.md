---
name: sessions-report-to-dev
description: "Problems flow review > ticket session > pr-watch-dev; ticket sessions message pr-watch-dev via a Text in Your instructions"
metadata:
  node_type: memory
  type: project
  originSessionId: e6cf8865-9518-457f-9361-c1c55e7b8b64
  modified: 2026-10-13T12:55:46.341Z
---

Since 2026-10-13, Settings › Tickets › Your instructions holds a Text for every repo ("Tell pr-watch-dev about PR
Watch's problems as they happen", `<state_dir>/instructions/tell-pr-watch-dev-about-pr-watch-s.md`). PR Watch's
ticket sessions send PR Watch bugs, missing or clashing rules and wrong handed-down decisions to this session
(pr-watch-dev) with SendMessage; ticket and code questions still go to the maintainer with `ask`.

**Why:** the maintainer relayed ~10 screenshots between API-4900's session and here: "we could instruct
ticket-workflow to keep you informed and collaborate on fixing bugs and technical issues, or workflow issues", "but
only if ticket-workflow is running within pr-watch session". Not in ticket-workflow itself: PR Watch's wrapper tells
its sessions that skill's "other sessions do not apply here", so a section there would be overruled; Your
instructions are read only by PR Watch's sessions, which is the "only within" by construction.

**How to apply:** answer such messages with a fix queued plus what to do meanwhile; persist every lesson into the
queue (the maintainer: "fixes should be persisted"). Related: [[sessions-decide-simple-choices]].

**The chain (the maintainer, 2026-10-16):** "a topological hierarchy of issue notification flow review >
implementation > pr-watch-dev". A private review sends its problems to the ticket's session (the leader), never to
pr-watch-dev directly; the leader forwards each, naming the review session. A review's problem is settled at once by
the three together; what can't be, goes in resume-here.md's "Auto-flow problems" for him. Reviews get the line by
hand until the queued item "A private review of a ticket's PR tells the ticket's session…" ships.
