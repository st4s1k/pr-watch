---
name: between-two-update-checks-a-quick-look-every-5
date: 2026-09-30
section: product
state: in force
---

# Between two update checks, a quick look every 5 minutes and right after a wake: a conditional request for the release list.

An unchanged answer is a 304; a changed one runs the normal look at once. The 6 h look and the 30-min
retry stay; `update_check_interval` 0 turns it off too.
Why: the maintainer asked for a push from GitHub. A push needs a public address or Apple's push service. A 304 is tiny
and, with a gh login, not counted against the API limit.
