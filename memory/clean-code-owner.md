---
name: clean-code-owner
description: Claude owns keeping pr-watch and the dev board modular, clean and SOLID; the board is TypeScript + TSX components since 2026-10-06
metadata:
  type: feedback
---

The maintainer (2026-10-03): "then it would be your responsibility to keep everything modular and clean, and SOLID"
(after choosing plain CSS over Sass and a component framework over the 4,794-line index.html).

**Why:** tonight's bugs hid in four big mixed files (index.html, server.py, prwatch.py, background.py); the maintainer
wants a robust, readable base under the detailed UX work.

**How to apply:** every spec and build keeps one job per module/component; the big files only shrink (a ratchet test);
GitHub, clock, files and network each behind one swappable module; components get only the props they use; new
states go in tables, not if-chains; no copy-paste. The runner prompt carries these rules and the review subagent checks
them. See [[automate-repeats]], [[usage-conservative]].

The same holds for the dev board (2026-10-06, the maintainer: "I want best practices, best fitting programming
language, components, so that it is easy to read and navigate and improve, even for you", "for short - clean code",
"go"): TypeScript + TSX components on the engine's own elements, one file per part of the board, shared pieces
written once (hooks/ui/), the data typed once (hooks/model.ts), no file over 300 lines; the Python readers stay
Python (shared with /progress and the runner), split by reader.
