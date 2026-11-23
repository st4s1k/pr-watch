---
name: each-action-has-one-place-in-the-window
date: 2026-11-24
section: product
state: in force
---

# Each action has one place in the window (2026-11-24).

Each action or view has one control in the window, in one predictable place. A second control that does what another
already does is removed, and the one that stays is the one in its place.
- A new control first looks for the control that already does the same. It never adds a second way.
- The UX sweep (queue item "UX sweep of every egui screen, part by part") applies it on every screen. Each part names the
  control it keeps, the one it removes and why.

Why: the maintainer, 2026-11-24, after seeing Activity and Errors both in the icon bar and in the status bar: "there are
too many ways to do the same thing, gotta keep it in one predictable place". A second way costs a reader a choice that
means nothing, and the window is easier to learn when each thing is in one spot. Where each view lives is not part of
this rule. This rule goes with "The window's controls list is its feature map", where each control is listed once.
