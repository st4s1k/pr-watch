---
name: a-test-waits-for-what-it-checks-never-for-a-time
date: 2026-10-03
section: how-we-build
state: in force
---

# A test waits for what it checks, never for a time, and holds on a busy Mac.

`box.wait_for` and `page.wait` give up
only after 60 s. `box.within` is the one way to say "nothing happens in that time". Files a running dashboard or
watcher reads are written whole. A test that sets the page's state drops a read on its way. A failed suite names each
failed test and its first error line in queue.log.
Why: 39 suite runs in two days needed a rerun of about 10 min each. All were for tests that passed alone (the
maintainer agreed to fix them, 2026-10-03).
