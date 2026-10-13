"""A plain control has the arrow, as in a Mac app: DECISIONS.md "PR Watch feels like a Mac app" (the rest has the
arrow). On 2026-10-08 a bug build took out eight `cursor: pointer` rules that four items had shipped, copied from their
mockups: tests/test_native.py finds the hand only after the release. ship.py asks refusal(): a build that adds
`cursor: pointer` under dashboard/ (dashboard/vendor/ aside) is refused, with its lines."""
import re

import builddiff

HAND = re.compile(r"cursor\s*:\s*pointer", re.I)          # what test_the_hand_is_for_links_only looks for
PAGES, VENDOR = "dashboard/", "dashboard/vendor/"         # the app's pages; vendor/ is other people's code
RULES = """ship.py: this build sets the hand cursor (`cursor: pointer`). PR Watch feels like a Mac app: a plain control
has the arrow (DECISIONS.md), and tests/test_native.py fails on the hand after the release. A link has the hand
without it. Take these lines out, a mockup's `cursor: pointer` too, then run ship.py again:
  """


def refusal(wt):
    """What ship.py says when the build adds the hand under dashboard/, else None."""
    lines = [f"{name}:{number}: {text.strip()}" for name, number, text in sorted(builddiff.added(wt, PAGES))
             if not name.startswith(VENDOR) and HAND.search(text)]
    return RULES + "\n  ".join(lines) if lines else None
