"""What each switch did since the check began, or waits for (acts.py), from the files the switches keep. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from checksteps import acts  # noqa: E402
from core import files  # noqa: E402
from kit import Kit  # noqa: E402

SINCE = "2026-10-20T10:00:00Z"
LATER, EARLIER = "2026-10-20T10:00:30Z", "2026-10-20T09:00:00Z"
CONFIG = {"repos": [{"name": "api"}, {"name": "web"}]}


class Acts(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(config=CONFIG)
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir

    def keep(self, *where, data):
        path = os.path.join(self.state, *where)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        files.write_json(path, data)

    def lines(self, listing=None):
        found = acts.lines(self.kit, self.kit.config(), self.state, SINCE, listing or {"sessions": {}, "queue": {}})
        return [(line["text"], line["amber"]) for line in found]

    def test_each_switch_says_nothing_when_it_did_nothing(self):
        self.assertEqual(self.lines(), [("Auto-rebase: nothing to move", False), ("Reviews: nothing new", False),
                                        ("Auto-merge: nothing new", False), ("Auto-push: nothing new", False)])

    def test_each_switch_says_what_it_did_or_waits_for(self):
        self.keep("rebase", "api.json", data={"12": {"state": "rebased", "newHead": "abc1234def", "at": LATER},
                                              "13": {"state": "skipped", "why": "a conflict", "at": LATER},
                                              "14": {"state": "rebased", "newHead": "0000000", "at": EARLIER}})
        self.keep("automerge", "tries.json", data={"api#15": {"merged": LATER, "method": "squash", "at": LATER},
                                                   "web#16": {"refused": "not mergeable", "at": LATER},
                                                   "web#17": {"merged": EARLIER, "at": EARLIER}})
        self.keep("fixpush.json", data={"api#18": {"pushed": {"sha": "fedcba9876", "at": LATER}},
                                        "web#19": {"held": {"why": "your checkout is on another branch", "at": LATER}}})
        listing = {"sessions": {"api#20": {"startedAt": LATER}, "web#21": {"startedAt": EARLIER}},
                   "queue": {"api#22": {}, "api#23": {}}}
        self.assertEqual(self.lines(listing),
                         [("Auto-rebase: api #12 pushed abc1234", False),
                          ("Auto-rebase: api #13 skipped: a conflict", True),
                          ("Reviews: api #20 started · 2 in line", False),
                          ("Auto-merge: api #15 merged · squash", False),
                          ("Auto-merge: web #16 not merged: not mergeable", True),
                          ("Auto-push: api #18 pushed fedcba9", False),
                          ("Auto-push: web #19 waits: your checkout is on another branch", True)])


if __name__ == "__main__":
    unittest.main()
