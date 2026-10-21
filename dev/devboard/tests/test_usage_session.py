"""usage.py --session: the units of the named sessions alone (queue.log's cost per session), not the Mac's total: each
one's log and its agents' logs; two sessions at the same time each get their own sum; an unknown id is 0. A temp HOME
with made-up transcripts: nothing real is read.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
USAGE = os.path.join(os.path.dirname(os.path.dirname(HERE)), "usage", "usage.py")


def write(path, n, output):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(json.dumps({"timestamp": "2026-10-20T21:%02d:00Z" % n, "requestId": "r%d" % n,
                            "message": {"id": "m%d" % n, "model": "claude-opus-5-5",
                                        "usage": {"output_tokens": output}}}) + "\n")


class SessionCost(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.home, True)
        self.root = os.path.join(self.home, ".claude", "projects")
        write(os.path.join(self.root, "clone-a", "aaa.jsonl"), 1, 1000000)                      # 5 M units
        write(os.path.join(self.root, "clone-a", "aaa", "subagents", "agent-1.jsonl"), 2, 400000)   # 2 M
        write(os.path.join(self.root, "clone-b", "bbb.jsonl"), 3, 200000)                       # 1 M, at the same time

    def cost(self, *sids):
        env = dict(os.environ, HOME=self.home)
        return subprocess.run(["/usr/bin/python3", USAGE, "--session", *sids], env=env, capture_output=True,
                              text=True).stdout.strip()

    def test_each_session_its_own_sum_with_its_agents(self):
        self.assertEqual(self.cost("aaa"), "7.00 M units (2 replies)")
        self.assertEqual(self.cost("bbb"), "1.00 M units (1 replies)")

    def test_several_ids_add_up(self):
        self.assertEqual(self.cost("aaa", "bbb"), "8.00 M units (3 replies)")

    def test_no_log_is_zero(self):
        self.assertEqual(self.cost("nope"), "0.00 M units (0 replies)")


if __name__ == "__main__":
    unittest.main()
