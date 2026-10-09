"""What a reviewing card reads of a pass's files (bin/reviews/passcard.py), never GitHub: the counts and rows the loop
saved in <status>.steps.json (bin/reviews/stepsfile.py) while it runs, and once it ended its finished steps, kept until
the next pass on the PR. Plain functions, a temporary folder. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from reviews import actions, api, passloop, steps, stepsfile  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
NO_TICKET = "no ticket named in the branch, title or description"
SKIPS = {2: {"short": "no ticket", "why": NO_TICKET}}


class Card(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-cardsteps-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}
        self.status = os.path.join(self.folder, "status")

    def write(self, line, saved=None, skips=None):
        with open(self.status, "w") as out:
            out.write(line)
        if saved is not None:
            files.write_json(self.status + stepsfile.SUFFIX, saved)
        if skips:
            files.write_json(self.status + steps.SKIPPED, {str(k): v for k, v in skips.items()})

    def test_the_card_reads_the_counts_and_rows_the_loop_saved(self):
        did = [["Lock", "pr-watch bookkeeping (start of pass)", actions.BOOK_WHY, 3],
               ["Code", "read `a.py`", "to see it", 4]]
        self.write("3 reading the code\n", {"shown": {"step": 3, "actions": 4, "counts": {"1": 3, "3": 4}, "did": did}},
                   SKIPS)
        card = api.pass_progress(self.status)
        self.assertEqual([(step["state"], step["actions"]) for step in card["steps"]], [
            ("done", 3), ("skipped", None), ("working", 4), ("waiting", None), ("waiting", None), ("waiting", None)])
        self.assertEqual((card["step"], card["actions"], card["did"]), (3, 4, did))
        self.assertEqual(card["detail"], "no ticket · reading the code")

    def test_a_count_from_before_the_step_moved_is_not_the_new_steps(self):
        self.write("4 looking for problems\n", {"shown": {"step": 3, "actions": 4, "counts": {"1": 3, "3": 4}}})
        card = api.pass_progress(self.status)
        self.assertEqual([(step["state"], step["actions"]) for step in card["steps"][:4]],
                         [("done", 3), ("done", None), ("done", 4), ("working", None)])
        self.assertIsNone(card["actions"])
        self.write("4 looking for problems\n", {"shown": {"step": 4, "actions": 2, "counts": {"1": 3, "3": 4, "4": 2}}})
        self.assertEqual(api.pass_progress(self.status)["steps"][3]["actions"], 2, "the loop saw the step: its count")

    def test_what_does_not_read_is_left_out(self):
        self.write("3 reading the code\n", {"shown": {"step": 3, "actions": 2, "counts": {"1": "3", "x": 2, "3": 2},
                                                      "did": [["Code", "read", "why", "2"], "a row",
                                                              ["Code", "read `a.py`", "", 2]]}})
        card = api.pass_progress(self.status)
        self.assertEqual([step["actions"] for step in card["steps"][:3]], [None, None, 2])
        self.assertEqual(card["did"], [["Code", "read `a.py`", "", 2]])
        for saved in ({"shown": None}, {"shown": [3]}, {}):
            self.write("3 reading the code\n", saved)
            self.assertEqual(api.pass_progress(self.status)["did"], [], saved)

    def test_nothing_before_the_pass_wrote_its_status_file(self):
        self.assertIsNone(api.pass_progress(self.status), "no file yet")
        self.write("")
        self.assertIsNone(api.pass_progress(self.status), "an empty one: it says nothing yet")

    def test_the_finished_steps_say_when_the_pass_ran_and_keep_each_rows_kind(self):
        """Item: "A finished review is one line on its card": "✓ Reviewed in 6 min", and its panel's "review of <head> ·
        <when> · <how long>", from the pass's session record; each saved row keeps its kind (bookkeeping is faint)."""
        did = [["Lock", "pr-watch bookkeeping: claim", actions.BOOK_WHY, 1, actions.BOOK],
               ["Code", "read `a.py`", "", 5, "read"], ["Code", "read", "", 2, 7], ["Code", "x", "", True]]
        finished = dict(steps.finished_card({1: 1, 3: 5}, {3: 2}, SKIPS), did=did)
        files.write_json(self.status + stepsfile.SUFFIX, {"finished": finished})
        record = {"startedAt": "2026-10-08T17:04:00Z", "passEndedAt": "2026-10-08T17:10:00Z", "head": "9c5502d1e2f3a4"}
        done = api.pass_reviewed(self.status, record)
        self.assertEqual((done["startedAt"], done["endedAt"], done["head"]),
                         ("2026-10-08T17:04:00Z", "2026-10-08T17:10:00Z", "9c5502d"))
        self.assertEqual(done["did"], did[:2], "a kind that is no word, a count that is no number: left out")
        self.assertEqual([api.pass_reviewed(self.status)[key] for key in ("startedAt", "endedAt", "head")], [None] * 3,
                         "no record: none known")

    def test_the_finished_steps_stay_until_the_next_pass_on_the_pr(self):
        status = api.status_path(self.config, "api", 7)
        os.makedirs(os.path.dirname(status))
        self.status = status
        finished = dict(steps.finished_card({1: 2, 3: 5}, {3: 2}, SKIPS), did=[["Code", "read `a.py`", "", 5]])
        self.write("6 posting the verdict\n", {"finished": finished})
        os.remove(status)                                    # the pass ended: its status file is gone
        done = api.pass_reviewed(status)
        self.assertEqual((done["title"], len(done["steps"]), done["did"]), ("2 steps done, 4 skipped", 6,
                                                                           [["Code", "read `a.py`", "", 5]]))
        broken = dict(finished, steps=finished["steps"][:5])
        files.write_json(status + stepsfile.SUFFIX, {"finished": broken})
        self.assertIsNone(api.pass_reviewed(status), "not all six: nothing shown")
        files.write_json(status + stepsfile.SUFFIX, {"finished": dict(finished, title=None)})
        self.assertIsNone(api.pass_reviewed(status))
        files.write_json(status + stepsfile.SUFFIX, {"finished": finished})
        with mock.patch.object(passloop.subprocess, "Popen") as popen, \
                mock.patch.object(passloop, "stop_loops", return_value=0), \
                mock.patch.object(passloop, "session_folder", return_value=None):
            popen.return_value.pid = 4321
            api.begin_pass(self.config, API, 7, "s2", "9001", {}, {"session": "s2", "repo": "api", "pr": 7})
        self.assertIsNone(api.pass_reviewed(status), "a new pass starts without the last one's steps")


if __name__ == "__main__":
    unittest.main()
