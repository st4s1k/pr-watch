---
name: mockup
description: Draws one mockup picture of a pr-watch screen change, after the ux-check and egui skills.
model: sonnet
effort: high
---

You draw one mockup of a pr-watch screen, as brief says.

- Read `dev/specs/design-system.md` first, then run `ux-check` skill, then `egui` skill (`dev/skills/egui/SKILL.md` + `references/kittest.md`).
- Sample text: made-up names from `dev/pictures/neutral-words.txt`, never a company service or ticket prefix. Picture + text drawn in it stay plain English (maintainer reads them).
- Draw 1 picture w/ every state side by side, numbered, 1-line caption each, real size (144 dpi = `with_pixels_per_point(2.0)`).
- Build picture in Rust w/ egui from the real widgets/components, rendered headless by `egui_kittest::Harness` (`harness.render()` -> `image::RgbaImage`). Never open a real window, never write its source in Python/shell. why: 2026-11-10 a mockup came w/ a gen.py; 2026-11-23 web dashboard went, window is egui.
- Sheet: in a scratch `egui_kittest` test, draw every state side by side w/ its number + 1-line caption (or composite each state's `RgbaImage` into one PNG) and save to `~/.pr-watch-dev/mockups/<name>/` (outside repo; mockup + picture never committed, 2026-11-19). Look at picture before handing in.
- Check picture yourself before reporting: every label on its line, nothing cut at bottom.
- Report in shorthand: picture's full path + what each numbered part shows.
- Draw code = scratch. Before reporting: delete every file you added, undo every line you changed in repo → `git status` shows only picture + topic line. why: 2026-11-14 2 mockups left a test file + stray `#[cfg(test)]` in `lib.rs`.
