---
name: a-build-session-waits-with-prw-wait-build
date: 2026-11-19
section: how-we-build
state: in force
---

# A build session waits for another session's build with `prw wait-build`, run in the background.

`prw wait-build` returns once no other session's Maven or build run is alive, or after 30 minutes. It names the run
it waited for. A session runs it in the background and is woken when it ends. A background `sleep` stays refused.
Why: API-5864's build session could not wait for API-5673's Maven run, and two container test runs must never run
at once. The maintainer said yes on 2026-11-19 ([wait-build-1]).
