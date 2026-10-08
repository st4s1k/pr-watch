"""Main's own CI in pulse.log: "main went red" (main-red, with the failing check) and "main green again" (main-green),
once each, from the cards' mainCi (bin/mainci.py). A run again keeps main as last settled; main's first sight, a read
that failed and a repo not read this check write no line. On the test kit, as the other pulse tests (test_pulse.py)."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from pulse import api, record  # noqa: E402
from pulse.tests import test_pulse  # noqa: E402

PAGE = "https://github.com/acme/api/runs/7"


def main(state="green", failing=None, error=None):
    """Main's CI as the cards keep it (mainCi)."""
    return {"state": state, "sha": "ccccccc", "running": 0, "redSince": None, "readAt": test_pulse.NOW,
            "error": error, "failing": [{"name": failing, "url": PAGE, "at": test_pulse.NOW}] if failing else []}


class MainMoves(unittest.TestCase):
    kit, check, lines = test_pulse.Pulse.kit, test_pulse.Pulse.check, test_pulse.Pulse.lines
    cards = test_pulse.Pulse.cards

    def seen(self, ci):
        """A kit whose first check saw main so (it writes no line)."""
        kit = self.kit()
        self.cards(kit, mainCi=ci)
        self.check(kit)
        return kit

    def moved(self, kit, ci, **more):
        kit.clock.move(minutes=5)
        self.cards(kit, mainCi=ci, **more)
        self.check(kit)
        return self.lines(kit.state_dir)

    def test_main_went_red_then_green_again_once_each(self):
        kit = self.seen(main())
        self.assertEqual(self.moved(kit, main("red", "build")), [("main-red", None, None)])
        with open(os.path.join(kit.state_dir, api.LOG)) as log:
            self.assertEqual(json.loads(log.readline()), {"at": "2026-10-08T12:35:00Z", "repo": "api", "pr": None,
                                                          "kind": "main-red", "who": None, "mine": False,
                                                          "check": "build"})
        self.assertEqual(len(self.moved(kit, main("red", "build"))), 1, "still red: no move")
        self.assertEqual(len(self.moved(kit, main("running"))), 1, "a run again: still red as last settled")
        self.assertEqual(self.moved(kit, main("green"))[1:], [("main-green", None, None)])

    def test_a_first_sight_writes_no_line(self):
        kit = self.seen(main("red", "build"))
        self.assertEqual(self.lines(kit.state_dir), [])
        self.assertEqual(self.moved(kit, main("green")), [("main-green", None, None)])

    def test_a_repo_seen_before_main_was_read_writes_no_line_for_it(self):
        kit = self.kit()
        os.makedirs(os.path.dirname(record.seen_path(kit.state_dir)), exist_ok=True)
        with open(record.seen_path(kit.state_dir), "w") as out:   # as a release before main's CI kept it
            json.dump({"api": {"prs": {}, "gone": {}}}, out)
        self.assertEqual(self.moved(kit, main("red", "build")), [], "main's first sight")
        self.assertEqual(self.moved(kit, main("green")), [("main-green", None, None)])

    def test_main_seen_running_first_then_red_is_one_line(self):
        kit = self.seen(main("running"))
        self.assertEqual(self.moved(kit, main("red", "build")), [("main-red", None, None)])
        self.assertEqual(self.moved(kit, main("green")), [("main-red", None, None), ("main-green", None, None)])

    def test_a_read_that_failed_or_a_repo_not_read_keeps_main_as_it_was(self):
        kit = self.seen(main())
        self.assertEqual(self.moved(kit, main("red", "build", error="HTTP 502")), [])
        self.assertEqual(self.moved(kit, main("red", "build"), stale=True, error="HTTP 502"), [])
        self.assertEqual(self.moved(kit, main("red", "build")), [("main-red", None, None)])

    def test_the_seen_file_keeps_main_as_last_settled(self):
        kit = self.seen(main("red", "build"))
        self.moved(kit, main("running"))
        with open(record.seen_path(kit.state_dir)) as source:
            self.assertEqual(json.load(source)["api"]["main"], "red")


if __name__ == "__main__":
    unittest.main()
