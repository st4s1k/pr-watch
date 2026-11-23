---
name: the-windows-controls-list-is-its-feature-map-one
date: 2026-11-23
section: how-we-build
state: in force
---

# The window's controls list is its feature map: one test presses each listed control by label

Each line of `dev/specs/controls-list.md` names the pane and the label of its control in the egui window. One kittest test
reads the list. It opens each pane over the test worlds with the `Fixed` `Prw`, finds the control by its label, presses it and
checks what reached `Prw`. A line marked "asks first" must show its question before anything is sent. A control in the list that
no pane has fails the test with its line. The test runs headless, so nobody opens the window for it. It proves that a control
is there and sends what its line says. It does not judge the look, which stays with the UX sweep and the maintainer's eye. It
takes the place of the two web tests that read `dashboard/`: `pages.rs` block `controls` and the `settings.rs` test
`every_danger_button_in_the_page_is_bound_to_an_ask`. They go with `dashboard/`, in the part of "The window moves to egui, a
native Rust window with docked tabs, screen by screen" that deletes it. A part that moves or renames a control edits its line in
the same commit.
Follows "Every irreversible act has its own test, and the page's controls are listed before the switch", which listed the page's
controls once, and "Every dangerous action asks first", whose test now reads the window.
Why: the maintainer, 2026-11-23, picked "B: controls list test (Recommended)" in the slop-video quiz (`dev/topics/slop-video.md`,
"## Dig"). Four ports lost parts in four weeks. They lost the usage boxes on 2026-10-29, seven Settings parts on 11-05, the "Model per
review ›" link on 11-07 and eleven look rules on 11-12. The egui move is the biggest port yet, and its only guard on lost
controls was one prose line in its item.
