---
name: devboard-edits-run-live
description: "The dev board reloads on every file change in dev/devboard: a half-built edit in the main checkout shows on the maintainer's board at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 2a0c345f-2e09-4463-bc0f-1c03e5608151
  modified: 2026-10-14T00:40:34.046Z
---

2026-10-14: the Bar view, built in the main checkout with one test still failing, showed on the maintainer's board
with the ▲▼ boxes a row too high and "about NaN h"; they sent a screenshot: "I don't think this is what it was supposed
to look like".

**Why:** the board loads from its folder and Claude Code reloads it whenever its files change, so every save in
dev/devboard is live in the maintainer's pane, tests or not.

**How to apply:** build a board change that touches layout or a new row in a worktree (../pr-watch-work/…), or keep
it in a state where `./check.sh` passes before each save; take a half-working change out of the main checkout at
once (park it as a patch) rather than leave it live. Related: [[build-small-tools-here]], [[preview-before-visual-builds]].
