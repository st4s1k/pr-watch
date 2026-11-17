---
name: a-fix-session-that-stalls-shows-it-on-the-card-and
date: 2026-11-16
section: how-we-build
state: in force
---

# A fix session that stalls shows it on the card, and a missing skill fails loud (2026-11-16).

A fix session can sit
idle for 10 minutes after its ack, with items open. Then the Fix step reads "idle N min" instead of "on it", and
the keep-going message goes out. While the session's waits mark is set (a Maven run), the step
stays "on it". The Fix step's "n of m" counts settled teammate comments too, not only review findings. A session
started with an unknown skill name fails loud at launch and is restarted. It does not wait for a person.
Why: on orders#209 (API-5108) the first fix session got "Unknown skill" for `prw:prw-pr-fix` and waited 42
minutes (15:02 to 15:44), while the card said "on it". The maintainer, 16:19: "Both B and C", then "just fix the
problems". Topic: `dev/topics/fix-stuck-5108.md`.
