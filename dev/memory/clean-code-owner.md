---
name: clean-code-owner
description: "Claude owns keeping pr-watch and the dev board modular, clean and SOLID; the board is TypeScript + TSX components since 2026-10-06"
metadata:
  node_type: memory
  type: feedback
  originSessionId: af41a6b1-f797-44c0-b149-325e1eff46d9
  modified: 2026-10-19T10:07:01.715Z
---

The maintainer (2026-10-03): "then it would be your responsibility to keep everything modular and clean, and SOLID"
(after choosing plain CSS over Sass and a component framework over the 4,794-line index.html).

**Why:** tonight's bugs hid in four big mixed files (index.html, server.py, prwatch.py, background.py); the maintainer
wants a robust, readable base under the detailed UX work.

**How to apply:** every spec and build keeps one job per module/component; the big files only shrink (a ratchet test);
GitHub, clock, files and network each behind one swappable module; components get only the props they use; new
states go in tables, not if-chains; no copy-paste. The runner prompt carries these rules and the review subagent checks
them. See [[automate-repeats]], [[usage-conservative]].

Boy-scout rule (2026-10-19, the maintainer: "let's adopt the boy-scout rule of coding for PR Watch and devboard/tools"):
every change, mine by hand too, leaves the files it touches a bit cleaner near the change, behaviour unchanged, in the
same commit; bigger than ~one function or across other files → its own queue item. In DECISIONS.md and the three
runner prompts (prompt.md, prompt-tools.md, prompt-plan.md).

The same holds for the dev board (2026-10-06, the maintainer: "I want best practices, best fitting programming
language, components, so that it is easy to read and navigate and improve, even for you", "for short - clean code",
"go"): TypeScript + TSX components on the engine's own elements, one file per part of the board, shared pieces
written once (hooks/ui/), the data typed once (hooks/model.ts), no file over 300 lines; the Python readers stay
Python (shared with /progress and the runner), split by reader.
