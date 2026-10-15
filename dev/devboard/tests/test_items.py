"""The board and the runner read a list's items the same: the board's reader (devboard/hooks/reader/items.ts, by node)
and runner/queuefile.py count the same items in the same text, with the same titles, a title that runs onto its next
line included (2026-10-13: three tools items wrapped at 116 columns were missing from the board, while the runner
built them). The board's own tests: reader-items.test.ts.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "runner"))
import queuefile  # noqa: E402

NODE = subprocess.run(["/bin/bash", "-c", '. "$1" && find_node', "_", os.path.join(TOOLS, "runner", "ts.sh")],
                      capture_output=True, text=True).stdout.strip()    # a node that runs .ts files, "" for none
ITEMS = os.path.join(TOOLS, "devboard", "hooks", "reader", "items.ts")
READ = ("import { listed } from %s; let t = ''; process.stdin.on('data', (d) => { t += d });"
        " process.stdin.on('end', () => console.log(JSON.stringify(listed(t))))")

WORK = """# Tools queue

## Queue (in order)

1. **The dev board drops a tools item whose title wraps onto a second line; the runner still builds
   it.** *(S · bug)* Found 2026-10-13.
   More text.
2. **A short one.** *(M · feature)* Text.
3. **A title that wraps right before its
   tag.**
   *(S · polish)* Text.
4. **No tag yet.** Text.
5. **Its story first.** Then its tag. *(M · behaviour)*
6. **A title holding "- **" after a space.** *(S · behaviour)* Its closing ** follows no space.

## Done
"""


@unittest.skipUnless(NODE, "no node that runs .ts files")
class SameItems(unittest.TestCase):
    def board(self, body):
        r = subprocess.run([NODE, "--no-warnings", "--input-type=module", "-e", READ % json.dumps("file://" + ITEMS)],
                           input=body, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)

    def test_the_board_counts_the_runners_items_with_their_titles_and_tags(self):
        _, _, items, _ = queuefile.read(WORK, "queue")
        start, end = queuefile.bounds(WORK, "queue")
        board = self.board(WORK[start:end])
        self.assertEqual(len(board), len(items))
        self.assertEqual([i["title"] for i in board], [queuefile.title(b).rstrip(".") for b in items])
        tags = [queuefile.TAG.search(" ".join(b)) for b in items]
        self.assertEqual([[i["size"], i["kind"]] for i in board], [list(m.groups()) if m else ["", ""] for m in tags])
        self.assertEqual(board[0]["title"], "The dev board drops a tools item whose title wraps onto a second line; "
                                            "the runner still builds it")
        self.assertEqual(board[5]["title"], 'A title holding "- **" after a space')


if __name__ == "__main__":
    unittest.main()
