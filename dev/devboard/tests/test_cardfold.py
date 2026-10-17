"""The fold of a card lives in one place: ui/Card.tsx draws every card's title line and hides its body while folded.
No other file under hooks/ draws the mark before a title or hides a body by the fold; ToolsFold asks Card's `shut` only
to skip making its lane. Sessions' own inner fold (AWAY) is the one other reader.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_cardfold.py'
"""
import os
import re
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
HOOKS = os.path.join(os.path.dirname(HERE), "hooks")
CARD = os.path.join("ui", "Card.tsx")
# state.ts and dropdownio.ts have a shut() of their own (a dropdown's); only the card's way is looked for
LEFT = re.compile(r"foldMark|MARK_WIDTH|\bfolded\(drawing\(\)")
ALLOWED = {os.path.join("components", "Sessions.tsx")}       # its AWAY fold, opened by a line of its own


class CardFold(unittest.TestCase):
    def test_only_card_reads_the_fold(self):
        found = []
        for root, _, files in os.walk(HOOKS):
            for name in files:
                if not name.endswith((".ts", ".tsx")):
                    continue
                path = os.path.join(root, name)
                if path.endswith(CARD) or os.path.relpath(path, HOOKS) in ALLOWED:
                    continue
                with open(path, encoding="utf-8") as f:
                    for n, line in enumerate(f, 1):
                        if LEFT.search(line):
                            found.append(os.path.relpath(path, HOOKS) + ":" + str(n))
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
