---
name: sessions-report-to-dev
description: "Chain review/fix > story session > pr-watch-dev, both ways; each session knows only one level up and one down; reviews are out of my reach"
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

**Down the chain too (the maintainer, 2026-10-19):** "you are communicating with impl, and impl is communicating with
reviews, it's a hierarchy". pr-watch-dev talks only to the story's implementing session; that session talks to its
fix and review sessions. I never message a fix or review session of a story directly (on #108/#109 I sent both
Fixing sessions "hold" and "your worktree moved" myself). A fix session that writes to me gets its answer through
the story's session. See [[dev-no-orders-on-session-work]].

**What each level knows (the maintainer, 2026-10-19):** "each level in the hierarchy should know about the rules up
to the top level they answer to ... impl should know that it delegates to reviews and listens to you", then, correcting
me: "you know only down to who you can reach, basically the rule covers all sessions within reach, review is out of
your reach on hierarchy". Each session knows only the levels it reaches: the one above and the one below. Fix and
review sessions know their story's session; the story's session knows its fix/review sessions and pr-watch-dev; I
know the story's sessions and nothing below them. I don't read, message or answer fix or review sessions; what they
need from me comes as the story's session's problem. When I need something from one of them (a finding, a
report, its state), I ask the story's session; it asks them and brings me the answer (the maintainer: "impl can ask
review sessions for stuff that you need and give it to you"). PR Watch's automatic copy of a review's report to me
(bin/reporttell.py) goes against this: queued for removal in bug 36.

**Reading counts too (the maintainer, 2026-10-19, "doesn't it violate the rule about the hierarchy scope?"):** on
#108 I read Fixing #108's tmux window and the review's reply in PR Watch's state (talk.json), then relayed the
review's text and exact commands for the fix session. Out of reach, both. A stuck PR: I ask the story's session
"why no push yet?" and it finds out below. What I may read myself is PR Watch's own rules and state about the
app (pushready, handed records) to find an app bug, never a lower session's window or its messages.

**Where the chain's rules live (agreed 2026-10-19, "yes, queue it"):** the skill each session starts with holds its
rule (pr-implement, pr-fix, pr-review), the first prompt holds the names, the "Tell pr-watch-dev" Text goes to story
sessions only, never memory. Queued as bug inbox 36 ("Each PR Watch session knows the sessions it reaches").
