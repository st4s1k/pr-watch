"""The stepper the lock on GitHub opens with, under its line of words: one bar per step, the step's name under it, both
in its state's colour, as one line of inline math. GitHub Enterprise strips inline SVG and data: images, but draws
math, and \\color works in it.
What the tries on GitHub showed (2026-10-12, mockups/lockstepper in the maintainer's tools): $`…`$, since $…$ around
\\begin{array} stays text and $$…$$ centres it with a gap above; \\cr, since \\\\ loses a backslash; mid-tone colours,
since math colours do not follow the dark theme (a light grey reads as white there); no bold, since \\textbf around
\\textsf shows none."""
from __future__ import annotations

from typing import Sequence, Tuple

COLOURS = {"done": "#2da44e", "now": "#0969da", "waits": "#bf8700", "next": "#8c959f", "skipped": "#8c959f"}
BAR = "\\rule{72px}{6px}"                              # as wide as "Comments", the longest name: every gap is equal


def stepper(states: Sequence[Tuple[str, str]]) -> str:
    """The math line of (step name, state) pairs. A state is a key of COLOURS: "done", "now", "waits" (now, while it
    waits for someone), "next" (to come) or "skipped" (grey as one to come: the line of words says why)."""
    bars = " & ".join(f"\\color{{{COLOURS[state]}}}{{{BAR}}}" for _, state in states)
    names = " & ".join(f"\\color{{{COLOURS[state]}}}{{\\textsf{{{name}}}}}" for name, state in states)
    return f"$`\\begin{{array}}{{{'l' * len(states)}}}{bars} \\cr {names}\\end{{array}}`$"
