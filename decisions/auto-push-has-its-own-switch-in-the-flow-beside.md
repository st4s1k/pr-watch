---
name: auto-push-has-its-own-switch-in-the-flow-beside
date: 2026-10-07
section: product
state: in force
---

# Auto-push has its own switch in the flow, beside Auto-fix, on by default.

The card's switch is named Auto-push (it
was Push by itself), the same name as the one in Settings. Auto-push (`auto_push.on`, each flip a settings.log line)
shows while Auto-fix is on. Off: no card shows its Auto-push, the settled fixes stay staged for your push ("all agreed
· ready to push") and your session is not told to push. On again, each PR's Auto-push is as you left it (its switch in
`fixpush.json` untouched). It shows where Auto-fix does.
Why: the maintainer (2026-10-07): "Push by itself should be Auto-push with a global toggle as well", "in my PRs".
