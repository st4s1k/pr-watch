# Error records close when the problem is fixed; a failed watcher reload is critical

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/pr-watchd.py ~341, ~355: a failing step's record is closed only by the same last message: "gh not logged in"
  (critical), then a VPN drop, then both fixed: the critical record never closes and the menu-bar dot stays red.
- bin/update.py ~1028: a refused `launchctl` reload after an update only adds a step text; reapply exits 0
  (~1116): "updated" is notified, nothing reported; 5 min later health says "Watcher: not loaded" without the reason.

Build: a step that works again closes every open record of that repo and step (by prefix, as server.py ~909 does); a
failed reload reports critical with launchctl's own error and the update says it did not finish. Tests: two
different failures then success close both; a refused reload reports critical and the update result says so.
