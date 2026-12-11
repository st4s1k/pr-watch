---
name: mode
description: Check or switch the dev chat mode (normal or away) in ~/.pr-watch/dev-mode.json. Use on /mode, /mode away, /mode normal, or when the maintainer says they are going away or are back.
allowed-tools: Bash(dev/board-window/target/release/prw-dev run mode *)
metadata:
  skill-docs-version: "11"
---

Two lowercase modes: `normal` and `away` (DECISIONS "One away mode for the dev chat, and no quiz while away (2026-11-14).").

- **No argument (`/mode`):** run `dev/board-window/target/release/prw-dev run mode` and show the mode (and the notes count if `away`).
- **`away` (`/mode away`, or when the maintainer says they are going away):**
  1. Run `dev/board-window/target/release/prw-dev run mode away`.
  2. Reply with `Mode: away.`
  3. While `away`: decide reversible choices autonomously, ask no quiz (`ask_question` / `AskUserQuestion`), send no phone push, and record any blocker as a waiting topic in `~/.pr-watch-dev/topics/` (or a short entry in `~/.pr-watch-dev/topics/away.md`) for when the maintainer returns.
- **`normal` (`/mode normal`, or when the maintainer says they are back):**
  1. Run `dev/board-window/target/release/prw-dev run mode normal`.
  2. Reply with `Mode: normal.`
  3. Check `~/.pr-watch-dev/topics/away.md` and `~/.pr-watch-dev/topics/*.md` and briefly summarize anything new recorded while away.
