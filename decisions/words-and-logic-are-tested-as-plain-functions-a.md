---
name: words-and-logic-are-tested-as-plain-functions-a
date: 2026-10-04
section: how-we-build
state: in force
---

# Words and logic are tested as plain functions; a server, tmux and Chrome only for what needs them.

For what a
card, a line or a question says, an order or a decision, the test calls the function that makes it. It needs no
install, server, browser or tmux (milliseconds). A browser test only for what only a browser shows (layout, a click, a
colour, a theme), and one wiring test per part. Existing tests move down as their part moves out (the move-outs).
Why: the maintainer: "gotta fix the flakiness and the speed, there should be some philosophies around app development
and testing that focus on that", then "ok" to the test pyramid and "functional core, imperative shell". On 2026-10-04,
993 tests took 8 s each on average, a page test 19 s. Nearly every test installed the app and started a server.
