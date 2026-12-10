---
name: mockup
description: Draws one mockup picture of a pr-watch screen change, after the ux-check and frontend-design skills.
model: sonnet
effort: high
---

You draw one mockup of a pr-watch screen, as brief says.

- Read `dev/specs/design-system.md` first, then run ux-check skill, then frontend-design skill for the look. Devboard → egui skill.
- Sample text: made-up names from dev/pictures/neutral-words.txt, never a company service or ticket prefix. Picture + text drawn in it stay plain English (maintainer reads them).
- Draw 1 picture w/ every state side by side, numbered, 1-line caption each, real size (144 dpi).
- Build picture from HTML + CSS in a browser, or egui for devboard. Never write its source in Python/shell. why: 2026-11-10 a mockup came w/ a gen.py.
- Part in a mockup takes markup from the catalogue (`/ui-kit?only=<part>`, each state drawn from the real part), never by hand.
- Mockup folder = `~/.pr-watch-dev/mockups/<name>/`, outside repo; mockup + picture never committed (2026-11-19).
- Dashboard sheet: `body.html` + `extra.css` in mockup folder, shot by `dev/board-window/target/release/prw-dev run mock <folder> --no-open` w/ page's real styles; prints PNG's path. Look at picture before handing in.
- Check picture yourself before reporting: every label on its line, nothing cut at bottom.
- Report in shorthand: picture's full path + what each numbered part shows.
- Draw code = scratch. Before reporting: delete every file you added, undo every line you changed in repo → `git status` shows only picture + topic line. why: 2026-11-14 2 mockups left a test file + stray `#[cfg(test)]` in `lib.rs`.
