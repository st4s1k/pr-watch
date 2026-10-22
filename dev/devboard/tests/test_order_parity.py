"""The board's list order (devboard/hooks/reader/order.ts) and groom.py's give the same order: the same mixed items
(sizes, kinds, Pinned first and after, a 3-day item, an untagged one) through both, at turn 0 and 4, at a fixed time.
order.ts is groom.py's order kept the same until groom.py's list sort goes. Run by node (runner/ts.sh's find_node).

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_order_parity.py'
"""
import datetime
import json
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "runner"))
import groom as G  # noqa: E402

NOW = datetime.datetime(2026, 10, 21, 12, 0)
ORDER_TS = os.path.join(TOOLS, "devboard", "hooks", "reader", "order.ts")
SCRIPT = ("import { order } from " + json.dumps("file://" + ORDER_TS) + ";"
          "let s = ''; process.stdin.on('data', (d) => (s += d)).on('end', () => {"
          "const { blocks, turn, now } = JSON.parse(s);"
          "const [y, mo, d, h, mi] = now;"
          "console.log(JSON.stringify(order(blocks, turn, new Date(y, mo - 1, d, h, mi))))})")


def ago(hours):
    return f"   Queued: {(NOW - datetime.timedelta(hours=hours)):%Y-%m-%d %H:%M}"


def item(n, title, tag, more="", *extra):
    return [f"{n}. **{title}.** *({tag})* Text." + (f" {more}" if more else ""), "   More.", *extra]


BLOCKS = [
    item(1, "S bug", "S · bug"),
    item(2, "S polish", "S · polish", "", ago(30)),
    item(3, "M feature", "M · feature", "", ago(2)),
    item(4, "L behaviour", "L · behaviour", "", ago(73)),
    item(5, "Pinned L", "L · behaviour", "Pinned: first, until it is built."),
    item(6, "Here", "XL · feature", "Pinned: after the foundation."),
    item(7, "Follower", "M · docs", 'Pinned: right after "M feature".'),
    ["8. **No tag.** Text."],
    ["9. **Move-out: a part.** *(S · bug)* Text."],
    item(10, "XL docs", "XL · docs", "", ago(100)),
    item(11, "S feature", "S · feature", "", ago(50)),
    item(12, "M bug", "M · bug", 'Pinned: after "Not in the list"'),
]


class Parity(unittest.TestCase):
    def node(self):
        for line in subprocess.run(["/bin/bash", "-c", f'. "{TOOLS}/runner/ts.sh"; find_node'],
                                   capture_output=True, text=True).stdout.splitlines():
            return line
        return None

    def test_the_same_order_in_python_and_typescript(self):
        node = self.node()
        if not node:
            self.skipTest("no node that runs .ts files")
        for turn in (0, 4):
            asked = json.dumps({"blocks": BLOCKS, "turn": turn, "now": [2026, 10, 21, 12, 0]})
            r = subprocess.run([node, "--no-warnings", "-e", SCRIPT, "--input-type=module"], input=asked,
                               capture_output=True, text=True, timeout=60)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(json.loads(r.stdout), G.order(BLOCKS, turn, NOW), f"turn {turn}")


if __name__ == "__main__":
    unittest.main()
