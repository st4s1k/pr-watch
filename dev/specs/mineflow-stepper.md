# My PRs' flow as a stepper, names only (2026-10-09)

Accepted look: specs/mineflow-stepper-accepted.png (left: the flow; right: hover on Review). Mockup source:
mockups/flowfix2 (body.html, extra.css: `.ff-step-row`, `.ff-step`). The maintainer picked A of mockups/flowfix, then:
"no need for those hints under the names, make the names hoverable as tooltips".

## What is wrong today

At a band about 600 px wide (the maintainer's window, v1.132.10) the four steps squeeze into one row: each step's
words wrap onto 2 or 3 lines ("your / session / fixes"), the steps sit at uneven heights, and the lines between
them are short stubs. Why: `.flowstep { flex: 0 1 auto }` lets each step shrink and its words wrap, and the
`.flowlink`s take what is left.

## What you will see

- Four equal columns across the band. Each column: the slim switch centred on top, the step's name under it, one
  line, centred. No words under the names any more ("each push, privately", "your session fixes", "once all is
  settled", "approved and green" go, here and in the stacked phone layout).
- A name's hover and focus show its tooltip: the switch's "?" words (ui/switchhelp/, bin/switchhelp.py), as today.
- The four switches on one level. The line between two switches runs from one switch's right edge to the next
  one's left edge (about 10 px gap at each end): green with its glow when both are on, dashed grey otherwise. Same
  colours as today.
- Unchanged: the names, Push greyed and locked while Fix is off ("Turn Fix on first"), a click on the switch (or its
  name) turns it. The flow's place under the summary line
  and its faint top line.
- Narrower than 560 px (phone, gallery, a narrow column): one step per row, the lines vertical, as today, names only.

## Where

- dashboard/ui/mineflow/mineflow.css: `.mineflow` becomes a 4-column grid; `.flowstep` a centred column; the line
  drawn between columns (a pseudo-element of each step but the last, or `.flowlink` placed absolutely), from switch
  edge to switch edge at the track's middle height. The input over the track moves with it (common.css puts it at
  `left: 0`). Keep the 560 px container query for the stacked layout.
- dashboard/ui/mineflow/mineflow.js: STEPS lose `words`, the `<small>` goes; the link may move into the step; keep
  the gallery states. Docs (docs/using/my-prs/README.md) and tests that quote the old words follow.
- DECISIONS.md, "My PRs' switches are one flow": add that the switches sit in one row joined end to end, each name
  centred under its switch, no words under it, its "?" words on hover (the maintainer, 2026-10-09: "I don't like how
  this looks", "A", then "no need for those hints under the names, make the names hoverable as tooltips").
- Tour: the flow's stop says the names show what each step does on hover (≤15 words, writing-std).

## Tests

- At a flow 600 px wide: each step's name is one line, with no words under it; the four tracks' centres are level;
  each line between two steps starts and ends within 14 px of the tracks beside it.
- At 900 px: the same, the columns equal.
- At 500 px: one step per row, as today.
- Hover and focus on a name show its "?" words. The lit/dashed rule and the lock as today (the existing tests).
