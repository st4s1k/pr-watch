---
name: tour-follows-features
description: "Every pr-watch item that adds, removes or changes a visible part updates the in-app tour (TOUR in dashboard/index.html); stops are tooltips: ≤4-word title, ≤15-word line, writing-std"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 65149248-2342-4d7b-844d-eacd25cff784
  modified: 2026-10-08T22:52:53.483Z
---

When a build adds, removes or changes a part of the dashboard, the guided tour (`TOUR` in dashboard/index.html)
changes in the same commit. Each stop is a tooltip, not a manual: a title of up to 4 words, one line of up to 15
words, written to the writing-std skill (screen text). The tour walks the page in reading order, never jumping back,
and an empty part shows an Example.

**Why:** the maintainer, 2026-10-01: "dont forget to update the tour while adding/removing features". Then
2026-10-09: "what are you writing romances? did you even use writing-std? ... those are explanation tooltips not
manuals": builds had grown the cards to 15–143 words because the build prompt sent only release notes through
writing-std; the tour also jumped around, showed no Your turn example and skipped most of Settings and the app.

**How to apply:** step 5 of `dev/runner/prompt.md` says it (limits added 2026-10-09). Six items
queued 2026-10-09 rebuild it in chapters (Main page, My PRs, Panels and menus, Settings with every setting,
Menu-bar panel), pinned after "The pulse page". For a spec written by hand, name the tour change and the word
limits. Related: [[autonomous-queue-work]], [[writing-std-on-ship]].
