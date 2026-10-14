"""No .tsx file of the dev board names anything `h`: JSX compiles to calls of the engine's `h` by that name, so a local
`h` turns every element written beside it into what that function returns. Found 2026-10-14: a helper `h` for hours
("about 6 h") made the Bar view's words row the string "about NaN h"; the box placing (layout.ts) counts elements
only, so the gate's boxes sat a row too high, and the tests found no row under its key.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_jsxname.py'
"""
import os
import re
import unittest

BOARD = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# a declaration or a parameter named h: const/let/var/function h, (h) =>, (h, x), (x, h), (h = 1), (h: number)
NAMED_H = re.compile(r"\b(?:const|let|var|function)\s+h\b|[(,]\s*h\s*[,)=:]")


def tsx_files():
    for folder in ("hooks", "tests"):
        for root, _, files in os.walk(os.path.join(BOARD, folder)):
            yield from (os.path.join(root, f) for f in files if f.endswith(".tsx"))


def named_h(text):
    """The lines that name something h, comments and quoted words left out."""
    found = []
    for n, line in enumerate(text.splitlines(), 1):
        code = re.sub(r"'[^']*'|\"[^\"]*\"|`[^`]*`", "''", line).split("//")[0]
        if NAMED_H.search(code):
            found.append(f"{n}: {line.strip()}")
    return found


class JsxName(unittest.TestCase):
    def test_the_check_finds_a_local_h_and_leaves_calls_and_words(self):
        self.assertEqual(len(named_h("const h = (n: number) => n\n.map((h) => h + 1)\nfunction h() {}")), 3)
        self.assertEqual(named_h("return h(el.Box, { ...n.props })\nconst t = 'wait (h)' // a (h) note"), [])

    def test_no_tsx_file_names_h(self):
        files = list(tsx_files())
        self.assertGreater(len(files), 20)
        found = {os.path.relpath(f, BOARD): named_h(open(f, encoding="utf-8").read()) for f in files}
        self.assertEqual({f: lines for f, lines in found.items() if lines}, {})


if __name__ == "__main__":
    unittest.main()
