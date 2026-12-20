---
name: a-runners-session-row-says-where-it-runs-and-on
date: 2026-10-31
section: how-we-build
state: in force
---

# A runner's session row says where it runs and on which model (2026-10-31).

Each running session's row in
Sessions › Runners and its lane's In flight line say where it runs and on which model at its effort. Examples are
"Antigravity · Sonnet 5.5 high" and "Claude · Sonnet 5.5 high". A Claude session that took over from a refused
Antigravity one adds "(Antigravity out till HH:MM)". The pid moves into the row's hover. A session whose source or
model the read cannot tell shows "source unknown" in red. It builds on the Rust read of the sessions (part 4 of the
devboard's read in Rust). Why: the maintainer wanted to see which model Antigravity uses, and chose showing it on each session's row in a quiz (tools item session-row-source-model).

The first word names the source: Subscription, API credit or Antigravity, from the step the runner wrote in the
session's `.source` file. Claude stays only for a session with no step written. Why: the maintainer, 2026-11-23, yes
to the fix (a session on the API credit costs money and the card hid it).
