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
Why: the maintainer (2026-10-13): "how about we finish with the plugin architecture, the moveouts, and then features
will continue to be shipped as plugins", "we have A LOT of .py in bin without packages", then "yes" to the map, the
move-outs first and their tests. Then (2026-10-15) no run before the move. Part 4 of the reviews' move-out spent
18 of its 87 minutes on it. The maintainer said "yes" to running only the failures again on the base. Then
(2026-10-15) last again: "move the moveouts to the bottom they eat too much usage, I want actual useful
features and stuff".
Before (2026-10-06): move-outs last ("to get the polished product to colleagues
fast") and parked while builders ran no tests.
