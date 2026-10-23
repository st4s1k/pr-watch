---
name: preview-before-visual-builds
description: "Every UI change, however small, gets a rendered mockup shown before it is queued (the maintainer, 2026-10-23: ALWAYS)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 21bee1ae-0c72-4649-8d6e-f8f12cadcf70
  modified: 2026-10-23T21:21:48.664Z
---

Before building a visual change (theme palette, picture layout, UI look), render one or more quick mockups (CSS overrides on a scratch copy, shot with headless Chrome) and `open` them on the user's screen; build only after they pick.

**Why:** the user said "gotta see at least one result before deciding" and "I'd like a preview"; two full theme builds (Vintage, bronze) were thrown away because the palette was only described in words.

**How to apply:** mockups take ~15 s each and cost far less than a build + review; offer 2-4 variants side by side, name them (A/B/M1...), recommend one. See [[autonomous-queue-work]].

**Format the user liked (2026-10-01):** one picture with every state side by side, numbered, each with a one-line
caption (mockups/panel/panel.png: empty, each tile picked, errors, the question, shut down), rendered at real size
(PNG at 144 dpi so Preview shows it 1:1), one file, older variants deleted. They also want that kind of sheet in the
docs for finished parts.

**mock.py loads the dashboard's real CSS:** prefix a mockup's own classes (sp-, mk-…); a plain `.row` took the
dashboard's raised-box style and the maintainer asked "did it render correctly?" (2026-10-08). Draw on the real
card's look (their phone screenshots), not a made-up card; check the PNG's bottom is not cut (--height).

**Every mockup brief says "run the ux-check skill first" (2026-10-24):** two Sonnet mockup agents skipped it and
drew chat bubbles whose time line sat as close to the next bubble as to its own (Proximity; ux-check's 2.0 ratio
would have caught it). The maintainer answered with https://lawsofux.com/, which ux-check's references/laws.md
already cites law by law.

**Check the shot before showing it (2026-10-14):** the maintainer asked "have you seen the mockup?" when legend marks
were misaligned (▕ sits at a cell's right edge, ┆ in its middle). Before `open`, look at every column of marks and
every label against its line; draw marks as CSS bars of one width, not mixed glyphs.
