"""boardstate.py's readers, from files and screens made up here: nothing real is read, no session is touched.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import datetime
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("boardstate", os.path.join(HERE, "..", "..", "board", "boardstate.py"))
bs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bs)

NOW = datetime.datetime(2026, 10, 5, 12, 40)


class Related(unittest.TestCase):
    def test_only_sessions_in_the_development_folders_are_listed(self):
        work = os.path.join(bs.HOME, "Workspace")
        for folder in ["pr-watch", "pr-watch/bin", "pr-watch-dev", "pr-watch-tools/devboard"]:
            self.assertTrue(bs.related(os.path.join(work, folder)), folder)
        for folder in ["tickets/.pr-watch/checkouts", "tickets/.pr-watch", "service-orders", "tickets", "pr-watcher",
                       "other/pr-watch"]:                       # the installed PR Watch's reviews are no development
            self.assertFalse(bs.related(os.path.join(work, folder)), folder)
        self.assertFalse(bs.related(""))


class Stuck(unittest.TestCase):
    def test_the_runner_stopped_a_failed_test_and_the_doctors_used_up_come_first_in_red(self):
        d = {"runner": {"running": False, "stopped": {"time": "00:37", "why": "the build session did not finish", "item": "x"}},
             "watchdog": {"running": True, "doctors": 3, "doctors_max": 3},
             "failing": [{"test": "test_pages.Pages.test_x", "error": "AssertionError: 1 != 0"}], "testing": None}
        rows = bs.stuck(d, NOW)
        self.assertEqual([r["tone"] for r in rows], ["error"] * 3)
        self.assertEqual([r["what"] for r in rows], ["runner stopped: the build session did not finish",
                                                    "test_x failed: AssertionError: 1 != 0",
                                                    "the watchdog used 3 of 3 doctor sessions in 12 h"])

    def test_stopped_by_you_no_row_for_the_watchdog_or_a_bug_runner_that_ended(self):
        d = {"runner": {"running": True, "stopped": None}, "watchdog": {"running": False, "doctors": 0, "doctors_max": 3},
             "bugs": {"runner": {"state": "off", "stopped": None}, "queue": {"count": 2}}, "failing": [], "testing": None,
             "stop": {"how": "after", "since": "18:02", "waits": "the runner, on their items", "ended": ""}}
        self.assertEqual(bs.stuck(d, NOW), [])
        d.pop("stop")
        self.assertEqual([r["key"] for r in bs.stuck(d, NOW)], ["bugs-off", "watchdog-off"])


class Costs(unittest.TestCase):
    def test_each_item_costs_its_build_and_a_fix_that_renamed_it_and_the_usual_build_is_the_middle(self):
        log = ["2026-10-04 22:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-04T19:00:00Z (80 replies)",
               "2026-10-04 23:05   suite 2222222: failed test_x",
               "2026-10-04 23:21   fix session: READY 3333333bbbb fix · 1.22 M units since 2026-10-04T20:00:00Z (32 replies)",
               "2026-10-05 11:15   build session: READY 4444444cccc second · 8.60 M units since 2026-10-05T07:32:34Z (356 replies)",
               "2026-10-05 12:33   build session: READY 5555555dddd third · 4.90 M units since 2026-10-05T09:00:00Z (200 replies)"]
        subjects = {"1111111": "Old name", "2222222": "Old name", "3333333": "A late read no longer puts back older cards",
                    "4444444": "The tests never show a notification", "5555555": "Third"}
        real, bs.run = bs.run, lambda *c: "".join(f"{s[:7]}\t{s}\t{subjects[s[:7]]}\n" for s in c[6:] if s[:7] in subjects)
        try:
            paid = bs.costs(log, "/repo")
        finally:
            bs.run = real
        self.assertEqual(paid["usual"], 4.9)
        self.assertEqual(paid["by_subject"]["A late read no longer puts back older cards"], 2.88)
        self.assertEqual(paid["by_subject"]["The tests never show a notification"], 8.6)
        self.assertNotIn("Old name", paid["by_subject"])

    def test_a_fix_after_a_check_that_did_not_parse_takes_the_build_with_it(self):
        log = ["2026-10-06 01:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-06T19:00:00Z (80 replies)",
               "2026-10-06 01:11   1111111 does not parse: bin/x.py",
               "2026-10-06 01:15   fix session: READY 3333333bbbb fix · 0.20 M units since 2026-10-06T20:00:00Z (12 replies)",
               "2026-10-06 01:15   3333333 parses (the tests job tests its release)"]
        subjects = {"1111111": "Old name", "3333333": "New name"}
        real, bs.run = bs.run, lambda *c: "".join(f"{s[:7]}\t{s}\t{subjects[s[:7]]}\n" for s in c[6:] if s[:7] in subjects)
        try:
            paid = bs.costs(log, "/repo")
        finally:
            bs.run = real
        self.assertEqual(paid["by_subject"], {"New name": 1.86})


if __name__ == "__main__":
    unittest.main()
