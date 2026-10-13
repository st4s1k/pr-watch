---
name: terminals
description: "The maintainer works in Ghostty since 2026-10-09; what Ghostty, IntelliJ's terminal and Terminal.app draw (blocks, links, pictures)"
metadata:
  node_type: memory
  type: user
  originSessionId: c7cdd110-a014-4fda-b157-4295ea080e34
  modified: 2026-10-09T23:57:15.300Z
---

The maintainer moved from Terminal.app to Ghostty on 2026-10-09 (installed by brew cask) and also opens Claude in
IntelliJ's terminal. Tested that night with one printf:
- Ghostty: block glyphs drawn edge to edge (no seams; box-drawing ┃ ┇ on stacked rows join into one bar), OSC 8 links
  open on ⌘Click, pictures (the mod API's `Image`, kitty graphics). Inside the dev board the links need ⌘⇧Click (the
  board takes mouse clicks); on 2026-10-10 the maintainer declined a double-click-opens fix: "I'll use cmd shift".
- IntelliJ's terminal: links open on ⌘Click; blocks show seams between cells and rows; no pictures.
- Terminal.app: no links, blocks with seams, no pictures.

**Why:** the dev board's look depends on it (specs/board-ghostty.md: Ghostty-only block bars and a week chart, others
keep today's lines; links everywhere they work).

**How to apply:** a look that needs blocks or pictures checks the terminal (`TERM_PROGRAM`) and keeps a plain form for
the rest. Closed IntelliJ tabs leave Claude processes stuck exiting (ps "?Es") until IntelliJ quits: never count them
as sessions ([[session-names]]).
