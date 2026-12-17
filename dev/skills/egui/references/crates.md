# Third-party egui crates

Read before adding any crate beyond egui, eframe, egui_extras, egui_plot and egui_kittest, or before building a
widget yourself (DECISIONS "Reuse what time has tested": name the tested crate first, build our own only when none
fits). Source: https://github.com/emilk/egui/wiki/3rd-party-egui-crates, checked 2026-10-29.

Rule: take a crate only when its latest release depends on our egui minor (see VERSIONS). One that lags pins the
whole window to an old egui. Check with
`curl -s -A pr-watch https://crates.io/api/v1/crates/<crate>/<version>/dependencies` (the egui and eframe `req`).

## Taken (2026-10-29, the maintainer: "yes, add both")

| Crate | Version | egui | For |
|---|---|---|---|
| egui_commonmark | 0.26.0 | 0.37 | an item's fenced code blocks only (the rest of the Markdown text is drawn by `markdown.rs` with `pulldown-cmark`) |
| egui_tiles | 0.18.0 | 0.37 | panels dragged to resize and rearrange; for later: the board stays one column, like the terminal board |

## Looked at, not taken

| Crate | Why not (2026-10-29) |
|---|---|
| egui_table 0.11 | egui_extras' TableBuilder does our tables; this one is for very large virtual tables |
| egui_dock 0.21 | still on egui 0.36; egui_tiles does the same on 0.37 |
| egui-notify 0.23 | still on egui 0.36; the board's Notifications card is a list, not toasts |
| egui-phosphor 0.14 | icons, still on egui 0.36 |
| iconflow 2.1 | icons, on egui 0.33 |
| catppuccin-egui 5.7 | a theme, on egui 0.33 and older |

Recheck a "not taken" row when the need comes back; these move to new egui releases within weeks.
