---
name: the-status-bars-left-words-show-only-a-wait-or-a
date: 2026-12-03
section: how-we-build
state: in force
---

# The status bar's left words show only a wait or a failure (2026-12-03).

The words at the left of the window's status bar are for two things only: a press that still runs ("Checking…") and a
press that failed.
- A press that works says nothing there. Its result shows where it was pressed: a Copy link says "Copied" in its own
  place, Check now shows in the top bar.
- A failure shows in red with a ×. It stays until the × or until the same press works.
- A press that runs shows its marker at its own control (DECISIONS "The window never waits"). "Checking…" stays at the left
  of the status bar until the check answers, as that decision names it.

Why: on 2026-11-24, the maintainer asked UX to settle that wording. The words mixed results ("Copied the prompt") with refusals, and
a result said twice, once where it was pressed and once in the bar. The UX sweep of every egui screen, part 4, built it.
