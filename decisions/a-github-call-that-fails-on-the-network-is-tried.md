---
name: a-github-call-that-fails-on-the-network-is-tried
date: 2026-09-29
section: product
state: in force
---

# A GitHub call that fails on the network is tried again after about 2, 4 and 8 s; a change on GitHub only when it never reached GitHub.

A 4xx or a GraphQL error is never tried again.
Why: the maintainer asked for exponential backoff retries because the internet is spotty. A change that timed out after it
was sent may have landed, and a second try would post it twice.
Then (2026-12-17): only the first failing call to a host is tried again. Once it gives up, every later call to that
host gets one try, until the host answers. Why: with GitHub away each of a check's six calls in a row waited its own
14 s, so "can't reach GitHub" came minutes late. A check that met its time limit left error records. The dev chat added
this.
Then (2026-12-22): a 500 to 599 answer to a change counts as may have landed: it is looked up first. The dev chat
added this.
