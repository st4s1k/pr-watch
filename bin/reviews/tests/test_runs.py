"""Every run of a PR kept on its own (bin/reviews/runs.py): saved once at its end or its stop, never rewritten, listed
newest first for "What the review did"'s dropdown, trimmed at a disk guard, gone with the PR's other records, and given
to the page by /api/runs. Plain functions, a temporary folder. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from reviews import api, passend, passloop, records, runs, steps, stepsfile  # noqa: E402

SKIPS = {2: {"short": "no ticket", "why": "no ticket named in the branch, title or description"}}
DID = [["Code", "read `a.py`", "to see it", 5, "read"]]


def stamp(minute, hour=11):
    return f"2026-10-21T{hour:02d}:{minute:02d}:00Z"


class Runs(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-runs-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}
        self.status = passloop.status_path(self.config, "api", 7)
        os.makedirs(os.path.dirname(self.status))

    def record(self, minute=37, **more):
        return dict({"repo": "api", "pr": 7, "name": records.session_name("api", 7), "session": "s1",
                     "startedAt": stamp(minute - 6), "passEndedAt": stamp(minute), "head": "9c5502d1e2f3a4"}, **more)

    def finish(self, comments=None):
        finished = dict(steps.finished_card({1: 2, 3: 5}, {3: 2}, SKIPS), did=DID)
        stepsfile.save_starts(self.status, None, {}, finished=finished)
        files.write_json(self.status + ".pass.json", {"comments": comments} if comments is not None else {})

    def run_ending(self, minute, **more):
        runs.save_end(self.config, self.record(minute, **more))

    def test_a_runs_record_is_never_rewritten_by_the_next(self):
        self.finish()
        self.run_ending(10)
        first = os.path.join(self.folder, "runs", "api", "7", "2026-10-21T111000Z.json")
        with open(first, "rb") as source:
            before = source.read()
        self.run_ending(20)
        self.assertEqual(sorted(os.listdir(os.path.dirname(first))), ["2026-10-21T111000Z.json",
                                                                      "2026-10-21T112000Z.json"])
        with open(first, "rb") as source:
            self.assertEqual(source.read(), before)
        runs.save(self.folder, "api", 7, dict(runs.one(self.folder, "api", 7, stamp(10)), outcome="changed"))
        self.assertEqual(runs.one(self.folder, "api", 7, stamp(10))["outcome"], "nothing new", "left as it is")

    def test_seven_runs_all_listed_newest_first(self):
        self.finish()
        for minute in (5, 12, 9, 40, 21, 33, 1):
            self.run_ending(minute)
        listed = runs.listed(self.folder, "api", 7)
        self.assertEqual([run["at"] for run in listed], [stamp(minute) for minute in (40, 33, 21, 12, 9, 5, 1)])
        self.assertEqual(listed[0], {"at": stamp(40), "head": "9c5502d", "outcome": "nothing new", "tone": "green",
                                     "findings": 0, "kind": "full"})
        self.assertEqual(runs.listed(self.folder, "api", 8), [])

    def test_past_200_the_oldest_without_findings_goes_first(self):
        self.finish(comments=2)
        self.run_ending(1)                                   # the oldest, with findings
        self.finish()
        for minute in (2, 3, 4):
            self.run_ending(minute)
        with mock.patch.object(runs, "KEEP", 3):
            self.run_ending(5)
        self.assertEqual([run["at"] for run in runs.listed(self.folder, "api", 7)], [stamp(5), stamp(4), stamp(1)],
                         "the two oldest clean runs went, the old one with findings stayed")
        self.finish(comments=1)
        with mock.patch.object(runs, "KEEP", 3):
            self.run_ending(6)
            self.run_ending(7)
            self.assertEqual([run["at"] for run in runs.listed(self.folder, "api", 7)],
                             [stamp(7), stamp(6), stamp(1)], "the clean ones went first, whatever their age")
            self.run_ending(8)
        self.assertEqual([run["at"] for run in runs.listed(self.folder, "api", 7)], [stamp(8), stamp(7), stamp(6)],
                         "all with findings: the oldest")

    def test_a_stopped_pass_is_saved_with_its_steps_so_far(self):
        with open(self.status, "w") as out:
            out.write("3 reading the code\n")
        stepsfile.save_starts(self.status, None, {}, shown={"step": 3, "actions": 4, "counts": {"1": 3, "3": 4},
                                                            "did": [["Code", "read `a.py`", "", 4]]})
        record = self.record(0, passEndedAt=None, private=True)
        top = mock.Mock()
        top.clock.return_value = datetime(2026, 10, 21, 11, 50)
        with mock.patch.object(passloop, "stop"):
            passend.end_pass(top, self.config, record, "stopped")
        [listed] = runs.listed(self.folder, "api", 7)
        self.assertEqual((listed["outcome"], listed["tone"], listed["kind"]), ("stopped", "red", "private"))
        run = runs.one(self.folder, "api", 7, listed["at"])
        self.assertEqual([step["state"] for step in run["steps"]],
                         ["done", "done", "skipped", "waiting", "waiting", "waiting"])
        self.assertEqual(run["steps"][2]["why"], "stopped during this step")
        self.assertEqual((run["title"], run["did"]), ("stopped", [["Code", "read `a.py`", "", 4]]))
        with mock.patch.object(passloop, "stop"):
            passend.end_pass(top, self.config, dict(record, passEndedAt=stamp(51)), "ended")
        self.assertEqual(len(runs.listed(self.folder, "api", 7)), 1, "a pass that ended was saved at its end")

    def test_private_findings_and_others_comments_counted(self):
        self.finish()
        files.write_json(api.private_record_path(self.config, "api", 7), {"head": "9c5502d1e2f3a4b5", "acs": [{"ac": "AC1"}],
                                                              "findings": [{"id": "a"}, {"id": "b"}]})
        self.run_ending(10, private=True)
        self.run_ending(11, private=True, head="1111111aaaa")
        self.finish(comments=1)
        self.run_ending(12)
        self.finish(comments=0)
        self.run_ending(13)
        got = {run["at"]: run for run in runs.listed(self.folder, "api", 7)}
        self.assertEqual((got[stamp(10)]["outcome"], got[stamp(10)]["tone"], got[stamp(10)]["findings"]),
                         ("2 findings", "amber", 2))
        self.assertEqual(got[stamp(11)]["outcome"], "nothing new", "another head's findings are not this run's")
        self.assertEqual((got[stamp(12)]["outcome"], got[stamp(12)]["tone"]), ("1 finding", "amber"))
        self.assertEqual((got[stamp(13)]["outcome"], got[stamp(13)]["tone"]), ("nothing new", "green"))
        one = runs.one(self.folder, "api", 7, stamp(10))
        self.assertEqual((one["found"], one["criteria"], len(one["steps"]), one["did"]),
                         ([{"id": "a"}, {"id": "b"}], [{"ac": "AC1"}], 6, DID))
        self.assertEqual(runs.one(self.folder, "api", 7, stamp(12))["found"], [])

    def test_a_stopped_run_does_not_take_the_findings_of_an_earlier_pass(self):
        files.write_json(api.private_record_path(self.config, "api", 7), {"head": "9c5502d1e2f3a4b5", "findings": [{"id": "a"}]})
        files.write_json(self.status + ".pass.json", {"comments": 3})
        top = mock.Mock()
        top.clock.return_value = datetime(2026, 10, 21, 11, 50)
        with mock.patch.object(passloop, "stop"):
            passend.end_pass(top, self.config, self.record(0, passEndedAt=None, private=True), "stopped")
        [listed] = runs.listed(self.folder, "api", 7)
        self.assertEqual((listed["outcome"], listed["findings"]), ("stopped", 0))
        self.assertEqual(runs.one(self.folder, "api", 7, listed["at"])["found"], [])

    def test_a_pass_ending_by_its_session_saves_its_run(self):
        self.finish(comments=1)
        files.write_json(os.path.join(self.folder, "background", "sessions.json"), {"k": self.record(37, passEndedAt=None)})
        top = mock.Mock()
        top.clock.return_value = datetime(2026, 10, 21, 11, 37)
        with mock.patch.object(passend.startsoon, "freed"), mock.patch.object(passend.jobwait, "ended"):
            passend.ended(top, self.config, "s1")
        [listed] = runs.listed(self.folder, "api", 7)
        self.assertEqual((listed["at"], listed["outcome"]), (stamp(37), "1 finding"))

    def test_a_pr_number_that_is_not_ascii_digits_is_refused(self):
        self.assertEqual(runs.ROUTES["GET", "/api/runs"]({"repo": ["api"], "pr": ["\u00b2"]}, self.folder)[0], 400)

    def test_a_run_that_cannot_be_saved_never_breaks_the_passs_end(self):
        with mock.patch.object(runs, "save", side_effect=OSError("full")):
            runs.save_end(self.config, self.record())

    def test_a_closed_prs_runs_go_with_forget_gone(self):
        self.finish()
        for number in (7, 8, 9, 10):
            runs.save(self.folder, "api", number, {"endedAt": stamp(1), "findings": 0})
        runs.save(self.folder, "other", 1, {"endedAt": stamp(1), "findings": 0})
        repos = [{"name": "api", "prs": [{"number": 7}], "mine": [{"number": 8}]},
                 {"name": "other", "error": "no network", "prs": [], "mine": []}]
        merged = {"prs": [{"repo": "api", "number": 9}], "mine": []}
        runs.forget_gone(self.folder, repos, merged)
        self.assertEqual(sorted(os.listdir(os.path.join(self.folder, "runs", "api"))), ["7", "8", "9"])
        self.assertEqual(os.listdir(os.path.join(self.folder, "runs", "other")), ["1"], "a repo not read: untouched")

    def test_a_closed_prs_review_folder_goes_with_forget_gone(self):
        background = os.path.join(self.folder, "background")
        for name in ("review-api-9", "review-api-10", "pr-watch-api-10-reopened", "review-api-11", "review-other-1",
                     "review-api-2-x"):
            os.makedirs(os.path.join(background, name))
        files.write_json(os.path.join(background, "sessions.json"), {"review-api-11": {}})
        repos = [{"name": "api", "prs": [{"number": 7}], "mine": []},
                 {"name": "other", "error": "no network", "prs": [], "mine": []}]
        runs.forget_gone(self.folder, repos, {"prs": [{"repo": "api", "number": 9}], "mine": []})
        self.assertEqual(sorted(os.listdir(background)), ["review-api-11", "review-api-2-x", "review-api-7",
                                                          "review-api-9", "review-other-1", "sessions.json"])

    def test_route_lists_and_gives_one_and_refuses_bad_names(self):
        self.finish()
        self.run_ending(10)
        route = runs.ROUTES["GET", "/api/runs"]
        status, body = route({"repo": ["api"], "pr": ["7"]}, self.folder)
        self.assertEqual((status, [run["at"] for run in body["runs"]]), (200, [stamp(10)]))
        status, body = route({"repo": ["api"], "pr": ["7"], "at": [stamp(10)]}, self.folder)
        self.assertEqual((status, body["run"]["title"]), (200, "2 steps done, 4 skipped"))
        self.assertEqual(route({"repo": ["api"], "pr": ["7"], "at": [stamp(11)]}, self.folder)[0], 404)
        for query in ({"repo": ["../x"], "pr": ["7"]}, {"repo": ["api"], "pr": ["7/.."]}, {"repo": ["api"]},
                      {"repo": ["api"], "pr": ["7"], "at": ["../../x"]}):
            self.assertEqual(route(query, self.folder)[0], 400, query)
        self.assertTrue(api.run_routes is runs.ROUTES)


if __name__ == "__main__":
    unittest.main()
