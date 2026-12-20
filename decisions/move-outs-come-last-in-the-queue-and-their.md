---
name: move-outs-come-last-in-the-queue-and-their
date: 2026-10-06
section: how-we-build
state: in force
---

# Move-outs come last in the queue, and their builders run the tests of the code they move.

A move-out changes no
visible thing. So its builder runs every test module that covers the moved code after the move, big ones too. It runs
each test that fails alone on its base commit. One that fails there too was broken before (runner/prompt.md
step 3). runner/groom.py ranks a move-out after every other item. First came the map. It named each loose file in bin/
and dashboard/ core or its plugin (docs/development/architecture.md). That map also says which parked move-outs (dev/parked/move-outs/)
go back in. New features ship as plugins.
Why: on 2026-10-13, the maintainer noted many loose `.py` files in `bin/` lacked packages. They asked to finish plugin move-outs before shipping new features as plugins, approving the map, move-outs first, and their tests. Then (2026-10-15), part 4 of the reviews' move-out spent 18 of 87 minutes on pre-move runs. The maintainer agreed to rerun only failures on the base. Later on 2026-10-15, they moved move-outs to the bottom to save usage for useful features.
Before (2026-10-06): move-outs last ("to get the polished product to colleagues
fast") and parked while builders ran no tests.
