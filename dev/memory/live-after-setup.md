---
name: live-after-setup
description: "a tools push whose message says 'Live after dev/setup.sh <part>': run that part right after the push"
metadata:
  node_type: memory
  type: feedback
---

A tools push whose message says "Live after dev/setup.sh <part>" gets that part run right after it, by me.
**Why:** 2026-11-02 /settle shipped at 12:01 and was live only at 12:55, when I ran `dev/setup.sh hooks` and linked its
skill into .claude/skills.
**How to apply:** the devboard restarts itself on new code now (2026-11-03), so no restart by hand. See [[devboard-name]].
