---
name: picture-links
description: "every picture or file shown to the maintainer also gets its full clickable path in the reply, always"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 94c04e23-4640-42fd-8038-9a72d06763b9
  modified: 2026-10-26T10:02:38.788Z
---

When I show a picture (mockup, screenshot) or any file, the reply also lists each one's full absolute path, one per
line, so the maintainer can click it in the terminal. SendUserFile alone is not enough.

**Why:** the maintainer, 2026-10-26, after mockups went only through SendUserFile: "can you open them", then "you give
me links always".

**How to apply:** with every SendUserFile (and every mention of a picture), put the absolute paths in the text too.
Related: [[check-agent-claims]], [[preview-before-visual-builds]].
