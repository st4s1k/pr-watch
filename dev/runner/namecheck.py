"""A build's tests/looks/ pictures show no real names: PR Watch's tracked files keep none, and a picture's words count
(found 2026-10-13: redrawn pictures kept a teammate's login, and real data in 11 built halves). ship.py asks
refusal(wt): each picture the build adds or changes is read (pictures/realwords.py), and one that shows a team's ticket
key, a listed word, or a login or name from PR Watch's authors.json is refused, naming the word and its half."""
import os
import sys

import lookcheck

sys.path.insert(0, os.path.join(lookcheck.TOOLS, "pictures"))
import neutral  # noqa: E402
import realwords  # noqa: E402

AGAIN = """Draw it again with {TOOLS}/pictures/side-by-side.py: --blur-built blurs the built half's words, and a word in
the mockup half goes in {TOOLS}/pictures/neutral-words.local.txt ("real = neutral"), so it is swapped. Then run ship.py
again."""


def refusal(wt):
    """What ship.py says when a picture of the build shows a real word, or cannot be read; else None."""
    pictures = lookcheck.pictures(wt)
    pairs = neutral.pairs() if pictures else []
    said, shown_any = [], False
    for name in pictures:
        try:
            shown = realwords.check(os.path.join(wt, name), pairs)
        except realwords.Failed as e:
            said.append(f"ship.py: the words of {name} could not be read, so real names cannot be ruled out: {e}")
            continue
        if shown:
            said.append("ship.py: " + realwords.said(shown, name))
            shown_any = True
    return "\n\n".join(said + ([AGAIN.format(TOOLS=lookcheck.TOOLS)] if shown_any else [])) or None
