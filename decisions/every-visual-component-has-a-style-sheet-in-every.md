---
name: every-visual-component-has-a-style-sheet-in-every
date: 2026-12-03
section: how-we-build
state: in force
---

# Every visual component has a style sheet in every theme, and a test holds its contrast (2026-12-03).

Every visual component of the window has a style sheet across all 14 themes.
- A sheet renders each state at real size, never shrunk.
- `PRW_PICTURES=<folder> cargo nextest run -p prw-window sheets` writes one `<id>.png` per component.
- One test walks every sheet and state in every theme. Text must hold 4.5:1 and controls 3:1 against what sits beneath.

Why: on 2026-12-03, the maintainer agreed with keeping per-component style sheets.
