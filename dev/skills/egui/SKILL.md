---
name: egui
description: Write or change Rust UI code with egui and eframe, pinned to the versions PR Watch uses (egui, eframe, egui_extras and egui_kittest 0.37, egui_plot 0.38), with headless tests and pictures by egui_kittest. Use when writing or reviewing any egui or eframe code, the dev board window (dev/board-window), an egui mockup or its pictures, an egui test, or when an egui call does not compile, even if nobody says "egui".
when_to_use: 'egui, eframe, egui_plot, egui_extras, egui_kittest, the board window, dev/board-window, an egui mockup, "draw it in egui", "the window", a Rust GUI, "does not compile" in a UI crate, TableBuilder, Plot, Harness, snapshot pictures.'
allowed-tools: Bash(dev/run-queue.sh egui-version *) Bash(dev/run-queue.sh egui-version)
metadata:
  skill-docs-version: "11"
---

# egui

egui changes its API every release, and what you remember is from older ones. Write against the versions below,
from `references/`, never from memory. When a call does not compile, look it up in the crate source on disk
(`~/.cargo/registry/src/index.crates.io-*/<crate>-<version>/src/`), not on the web.

## Versions this skill is for

egui, eframe, egui_extras, egui_kittest 0.37 · egui_plot 0.38 (dev/board-window/Cargo.toml, 2026-10-29).

The check, against every Cargo file in the repo:

!`dev/run-queue.sh egui-version`

On STALE you refresh it yourself, then go on with your task; it never waits for the maintainer (the maintainer,
2026-10-29, asking that the skill update itself: "maybe not with that gate, cause you can't run it autonomously"). Read each changed
crate's source and CHANGELOG, fix `references/` and the line above, run `dev/run-queue.sh egui-version --accept`, and commit the
skill with your change. A stale reference is worse than none.

## Rules (the maintainer's, with why)

1. **No bounce past the edge.** `ctx.global_style_mut(|s| s.spacing.scroll.kinetic.rubber_band = false)`.
   The maintainer, 2026-10-29, on the first live window: "overscroll has this weird effect".
2. **Paint the background.** A bare `run_ui_native` Ui has no fill: paint `ui.visuals().panel_fill` over
   `ui.max_rect()` first, or use a central panel. Else an overscroll or a gap shows black.
3. **Builds never open a window.** A build session writes the window's code and checks it compiles
   (`cargo build --example <name>`); the pictures egui_kittest draws headless are the proof of what it shows. Only
   the maintainer opens the window (`cargo run --example <name>`).
4. **A mockup is drawn by egui itself**, from real saved data, as pictures by egui_kittest, plus a runnable window.
   States (a tooltip open, a card folded, a table sorted, a row hovered) are made by pressing the real widgets in the
   harness, never drawn by hand. The same code then becomes the real window, so mockup and window cannot drift.
5. **Use egui's widgets, not a terminal copy.** Hover shows a cut line's whole text (`on_hover_text`); cards fold
   (`CollapsingHeader`); tables are `egui_extras::TableBuilder`; charts are `egui_plot` with values on hover.
6. **Modern, calm and consistent, from existing components.** One theme set once (`Visuals`, spacing, rounding, one
   accent, one type scale), nothing styled per widget; egui's own components and the taken crates' (`references/crates.md`)
   before anything drawn by hand; the same component for the same job everywhere (a list with columns is always a
   `TableBuilder`, on/off is always the toggle). No terminal tricks: no text glyphs, brackets or `──` lines standing in
   for a widget. The maintainer, 2026-10-29: "don't use terminal tricks now, you have a full-blow UI library", then
   "make it as good looking and modern as possible, and use existing components for consistency and a natural feel".
7. **Nothing macOS-only.** No Mac paths, fonts or commands: the dev tools run on this Mac today, and the tests should
   run on Windows the day the maintainer works there (tools/board-window-windows, in Later).
8. **Cargo is `$HOME/.cargo/bin/cargo`**, not whatever is on PATH. Run `cargo fmt`, `cargo clippy --all-targets
   -- -D warnings` and `cargo test` before saying done.

## Where to look

- `references/api.md`: read before writing app, panel, scroll, layout, tooltip, fold, style or font code.
- `references/extras-plot.md`: read before a table (TableBuilder) or a chart (Plot, Line, axes, hover labels).
- `references/kittest.md`: read before any test, any picture, or pressing widgets headless.
- `references/crates.md`: read before adding any other crate or building a widget yourself; the vetted list.

## Gotchas

- `eframe::run_simple_native` is gone. A closure app is `eframe::run_ui_native(name, options, |ui, frame| ..)`;
  a struct app implements `eframe::App`, whose method is `ui(&mut self, ui, frame)`.
- `SidePanel` and `TopBottomPanel` are gone: `egui::Panel::left/right/top/bottom(id)`, then `CentralPanel` last, each
  `.show(ui, ..)` inside a Ui, not on a Context. The root Ui of `App::ui` has no margin and no background.
- egui_kittest panics at the end of `run()` when a visible input widget has no accessible name (a bare `×` button,
  an unnamed ComboBox), and on a character no font draws (`allow_missing_glyphs()`). Name every widget.
- egui_plot 0.38: `Line::new(name, points)`, name first; no hover value unless you set `label_formatter`.
- A truncated `Label` already shows its whole text on hover (`show_tooltip_when_elided`, on by default).
- Style changes go through `ctx.global_style_mut(..)` (all of it) or `ui.style_mut()` (this Ui only).
- `Label` text runs past its box unless you set truncation or wrapping; the board's test checks no text runs past
  its box, so set it on every line that can be long, and give it `on_hover_text` with the whole text.
- egui is immediate mode: no widget objects to keep. Keep state (folds, sort column, picked layout) in your app
  struct or in `ctx.data_mut`, keyed by a stable `Id`; an `Id` made from changing text loses its state.
- egui_kittest pictures need its `wgpu` and `snapshot` features (dev-dependencies) and a GPU; they still open no
  window. One picture is one texture, at most 8192 px a side: cut the window to what the picture needs before
  `render()` (a tall board at 2 px a point is past it).
- Labels can be selected by default (`style.interaction.selectable_labels`). Such a label takes the pointer and the
  clicks from a table row under it: the text cursor shows, the row is not lit, a click on its words does not open it
  (the maintainer, 2026-10-29, on the first live board). Set it false once in the style unless words must be copied.
- egui_extras lights a row only while the row itself is hovered, so a button on it takes the light away. Set
  `row.set_hovered(..)` from the pointer being anywhere in the row's rect, kept from the last frame.
- A row of nested `ui.horizontal` blocks inside `horizontal_wrapped` does not wrap: it ran past its card and widened
  it (round 3's legend). Make each item one widget (allocate its size, paint its mark and its galley), and the row
  wraps between items, never inside one.
- A `ComboBox` face wraps its words in a narrow column ("Sonnet 5.5" in two lines): set `.wrap_mode(TextWrapMode::
  Extend)` on it.
- egui_plot keeps a plot's bounds in memory by its id: with `default_x_bounds`/`default_y_bounds`, a plot that shows
  another day keeps the old day's bounds. Put what it shows in the id (`Plot::new(("day chart", start))`).
- An egui_extras row's height is given before its cells are drawn. For a row that grows (one opened in place),
  measure what its cell took, keep it in `ctx.data` for the next frame, and `ctx.request_discard(..)` when it
  changed, so the clipped frame never shows.
- `ui.horizontal` never wraps its labels: a long sentence there runs past its card, and the parent's rect grows, so
  every card drawn after it is wider. Use `horizontal_wrapped`, and a no-break space (`\u{a0}`) between a number and
  its unit ("19\u{a0}%").
- A column capped and centred (a board that stops at a width): `ui.vertical_centered(|ui| { ui.set_max_width(w);
  ui.vertical(|ui| ..) })`. Without the inner `vertical`, every Frame and label inside inherits the centred layout
  and is centred too.
