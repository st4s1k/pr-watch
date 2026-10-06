"""testsjob.py's reader of the tests job, from state files and log lines made up here: nothing real is read.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("testsjob", os.path.join(HERE, "..", "..", "board", "testsjob.py"))
tj = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tj)

NOW = datetime.datetime(2026, 10, 6, 2, 10)
ITEMS = [                                             # an item's lines, as the runner writes them since 2026-10-06
    "2026-10-06 00:00   suite a78a35e: ALL CHECKS PASSED (Ran 1179 tests in 2194.884s OK ) · 36 min",   # an item's, before
    "2026-10-06 00:40 start: The next item (while the item before is tested)",
    "2026-10-06 01:10   build session: READY 4a37ba8aaaa The next item · 2.00 M units since 2026-10-05T21:40:00Z (90 replies)",
    "2026-10-06 01:10   4a37ba8 parses (the tests job tests its release)",
    "2026-10-06 01:10   pushed 4a37ba8 to main",
    "2026-10-06 01:14   released v1.77.1",
]
PASSED = [
    "2026-10-06 00:41 tests v1.77.0: the full suite, beside the builds",
    "2026-10-06 01:19   suite 91b411f: ALL CHECKS PASSED (Ran 1190 tests in 2280.1s OK ) · 38 min",
    "2026-10-06 01:19 tests v1.77.0: passed",
]
FAILED = [
    "2026-10-06 01:20 tests v1.77.1: the full suite, beside the builds",
    "2026-10-06 02:01   suite 5d6e7f8 (41 min): failed test_pages.Pages test_x.A - rerunning 3 alone",
    "2026-10-06 02:01     FAIL test_pages.Pages.test_one: AssertionError: 1 != 0",
    "2026-10-06 02:01     ERROR test_x.A.test_two: KeyError: 'a'",
    "2026-10-06 02:01     FAIL test_x.A.test_three: AssertionError: never true",
    "2026-10-06 02:05   rerun failed too (see sessions/suite-5d6e7f8.log.rerun)",
    "2026-10-06 02:05     FAIL test_pages.Pages.test_one: AssertionError: 1 != 0 alone",
    "2026-10-06 02:05     ERROR test_x.A.test_two: KeyError: 'a'",
    "2026-10-06 02:05   tests v1.77.1: test_pages.Pages.test_one: place 3 of 40: after 'x', before 'y'",
    "2026-10-06 02:05   tests v1.77.1: test_x.A.test_two already queued",
]
FLAKY = [
    "2026-10-06 01:20 tests v1.77.1: the full suite, beside the builds",
    "2026-10-06 02:01   suite 5d6e7f8 (41 min): failed test_x.A - rerunning 1 alone",
    "2026-10-06 02:01     FAIL test_x.A.test_three: AssertionError: never true",
    "2026-10-06 02:03   rerun passed: flakes under load",
    "2026-10-06 02:03   flaky test_three: place 1 of 40: after '(top)', before 'One reader'",
    "2026-10-06 02:03 tests v1.77.1: passed",
]
iso = lambda hm: f"2026-10-06T{hm}:00"


class Parse(unittest.TestCase):
    def test_the_jobs_lines_are_named_apart_from_the_items_even_when_they_interleave(self):
        log = ITEMS[:2] + PASSED[:1] + ITEMS[2:] + PASSED[1:]
        runs, job = tj.parse(log)
        self.assertEqual([l for i, l in enumerate(log) if i not in job], ITEMS)   # the item's old suite stays an item's
        self.assertEqual([(r["tag"], r["state"], r["minutes"], r["tests"]) for r in runs], [("v1.77.0", "passed", 38, 1190)])

    def test_a_failed_run_has_its_tests_errors_queued_and_already_queued(self):
        runs, job = tj.parse(ITEMS + FAILED)
        r = runs[-1]
        self.assertEqual((r["state"], r["rerun"], r["minutes"]), ("failed", "failed", 41))
        self.assertEqual(r["queued"], ["test_pages.Pages.test_one"])
        self.assertEqual(r["already"], ["test_x.A.test_two"])
        self.assertEqual(r["errors"]["test_pages.Pages.test_one"], "AssertionError: 1 != 0 alone")   # the rerun's words
        self.assertEqual(len(job), len(FAILED))

    def test_a_rerun_that_passes_is_a_pass_with_its_flakes(self):
        r = tj.parse(FLAKY)[0][-1]
        self.assertEqual((r["state"], r["rerun"], r["flaky"]), ("passed", "passed", ["test_three"]))

    def test_the_last_full_suite_gives_the_expected_minutes(self):
        self.assertEqual(tj.suite_minutes(ITEMS), 36)
        self.assertEqual(tj.suite_minutes(ITEMS + PASSED), 38)
        self.assertEqual(tj.suite_minutes(ITEMS + PASSED + FAILED), 41)


class Block(unittest.TestCase):
    def test_running_says_its_minutes_of_the_last_full_suite_and_when_it_ends(self):
        state = {"state": "running", "tag": "v1.77.1", "since": iso("01:58"), "at": iso("01:58"), "failed": [], "queued": []}
        b = tj.block(state, ITEMS + PASSED + FAILED[:1], NOW, True, {"failed": 1}, "v1.77.2")
        self.assertEqual((b["state"], b["tag"], b["minutes"], b["expected"], b["ends"], b["failing_now"], b["next"]),
                         ("running", "v1.77.1", 12, 38, "02:36", 1, "v1.77.2"))
        self.assertAlmostEqual(b["fraction"], 12 / 38)
        self.assertEqual(tj.words(b), "Tests job: v1.77.1, the full suite, 12 of ~38 min, ends about 02:36; "
                                      "1 failed so far (rerun alone at the end). v1.77.2 is next.")

    def test_passed_and_then_idle_keep_the_last_result(self):
        state = {"state": "passed", "tag": "v1.77.0", "since": iso("00:41"), "at": iso("01:19"), "minutes": 38,
                 "failed": [], "queued": [], "lastDone": {"tag": "v1.77.0", "state": "passed", "at": iso("01:19")}}
        b = tj.block(state, ITEMS + PASSED, NOW, True, None, "v1.77.0")
        self.assertEqual((b["state"], b["result"], b["at"], b["minutes"], b["tests"]), ("passed", "passed", "01:19", 38, 1190))
        self.assertEqual(tj.words(b), "Tests job: v1.77.0 passed (38 min, 01:19).")
        idle = tj.block(dict(state, state="idle", at=iso("02:09")), ITEMS + PASSED, NOW, True, None, "v1.77.0")
        self.assertEqual((idle["state"], idle["result"], idle["at"]), ("idle", "passed", "01:19"))
        self.assertEqual(tj.words(idle), "Tests job: waits for the next release; last v1.77.0 passed (38 min, 01:19).")

    def test_failed_names_its_tests_and_which_were_queued(self):
        state = {"state": "failed", "tag": "v1.77.1", "since": iso("01:20"), "at": iso("02:05"), "minutes": 45,
                 "failed": ["test_pages.Pages.test_one", "test_x.A.test_two"], "queued": ["test_pages.Pages.test_one"],
                 "lastDone": {"tag": "v1.77.1", "state": "failed", "at": iso("02:05")}}
        b = tj.block(state, ITEMS + FAILED, NOW, True, None, "v1.77.1")
        self.assertEqual([(f["test"], f["queued"], f["already"], f["error"]) for f in b["failed"]],
                         [("test_pages.Pages.test_one", True, False, "AssertionError: 1 != 0 alone"),
                          ("test_x.A.test_two", False, True, "KeyError: 'a'")])
        self.assertEqual(tj.words(b), "Tests job: v1.77.1 failed (45 min, 02:05): test_one, test_two; "
                                      "1 queued as bug item; 1 already queued.")

    def test_with_no_state_file_the_log_says_it(self):
        b = tj.block(None, ITEMS + FAILED, NOW, True, None, "v1.77.1")
        self.assertEqual((b["state"], b["tag"], b["result"], b["minutes"], b["queued"]), ("failed", "v1.77.1", "failed", 41, 1))
        self.assertEqual(tj.block(None, ITEMS, NOW, True, None, "v1.77.1")["state"], "idle")

    def test_not_running_is_off_with_its_last_result_or_where_it_stopped(self):
        state = {"state": "idle", "tag": "v1.77.0", "minutes": 38, "lastDone": {"tag": "v1.77.0", "state": "passed", "at": iso("01:19")}}
        b = tj.block(state, ITEMS + PASSED, NOW, False, None, "v1.77.1")
        self.assertEqual((b["state"], b["result"], b["next"]), ("off", "passed", "v1.77.1"))
        self.assertTrue(tj.words(b).startswith("Tests job: not running, so new releases go untested"))
        mid = tj.block({"state": "running", "tag": "v1.77.1", "since": iso("01:20")}, ITEMS, NOW, False, None, "v1.77.1")
        self.assertEqual((mid["state"], mid["stopped"]), ("off", True))
        self.assertIn("it stopped during v1.77.1", tj.words(mid))


if __name__ == "__main__":
    unittest.main()
