"""The top the app passes to the short passes (bin/shorttop.py, the plugin's Top: bin/shortpasses/top.py): it gives
every part Top names, with Top's arguments, each goes to the top's own module at call time (a test's patch reaches
it), and importing it registers the app's two kinds (bin/shortpass.py). No sandbox, nothing started: the top's
modules patched."""
import inspect
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import background  # noqa: E402
import prwatch  # noqa: E402
import shorttop  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

CONFIG = {"state_dir": "/nowhere"}
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}


class Parts(unittest.TestCase):

    def test_it_gives_every_part_of_top_with_its_arguments(self):
        """A part it lacks, or one that takes other arguments, would fail only when a short pass reaches it."""
        wanted = {name: part for name, part in vars(shortpasses.Top).items()
                  if not name.startswith("_") and inspect.isfunction(part)}
        self.assertEqual(len(wanted), 7)
        for name, part in wanted.items():
            with self.subTest(part=name):
                given = getattr(shorttop, name, None)
                self.assertTrue(callable(given), f"bin/shorttop.py has no {name}()")
                self.assertEqual(list(inspect.signature(given).parameters),
                                 list(inspect.signature(part).parameters)[1:], "Top's arguments, but self")

    def test_each_part_goes_to_the_top_s_own_module(self):
        cases = [("review_decision", (CONFIG, API, 40, "ann"), prwatch, "review_decision"),
                 ("count_auto", (CONFIG,), prwatch, "count_auto"),
                 ("put_in_line", (CONFIG, CONFIG, API, 12, 40, "auto", False, {"checks": {}}), background, "queue"),
                 ("own", (CONFIG, "api", 12), background, "home"),
                 ("begun", (CONFIG, "s1"), background, "begun"), ("ended", (CONFIG, "s1"), background, "ended")]
        for part, args, module, name in cases:
            with self.subTest(part=part), mock.patch.object(module, name, return_value="given") as patched, \
                    mock.patch.object(background, "tell"):
                answer = getattr(shorttop, part)(*args)
                self.assertEqual(patched.call_count, 1)
                self.assertIn(answer, ("given", None), "an answer passed on, or none for a part that gives none")

    def test_a_pass_in_line_goes_to_the_queue_by_the_switches_now_and_what_it_changed_is_said(self):
        with mock.patch.object(background, "queue", return_value=["a wait starts"]) as queued, \
                mock.patch.object(background, "tell") as told:
            shorttop.put_in_line(CONFIG, {"state_dir": "/now"}, API, 12, 40, "hours", True, {"checks": {"head": "a"}})
        queued.assert_called_once_with({"state_dir": "/now"}, API, 12, 40, "hours", private=True,
                                       short_pass={"checks": {"head": "a"}})
        told.assert_called_once_with(CONFIG, ["a wait starts"])

    def test_only_a_decision_outside_the_working_hours_waits_for_them(self):
        self.assertTrue(shorttop.waits_for_hours(f"{prwatch.OUTSIDE}08:00–19:00)"))
        self.assertFalse(shorttop.waits_for_hours("notify only (over 500 lines)"))

    def test_importing_it_registers_the_app_s_two_kinds(self):
        """A caller that passes this Top has the kinds: without them a conflict-start is an unknown command."""
        self.assertEqual(shortpasses.kinds(), ["conflict", "checks"])
        self.assertEqual(shortpasses.noun({"conflict": {"files": ["a"]}}), "conflict pass")

    def test_the_conflict_pass_is_the_rebase_feature_s_built_with_the_app_s_host_and_this_top(self):
        """Its kind moved into bin/rebase/: it gets the host and this Top from here, never by an import of the top."""
        found = shortpasses.module({"conflict": {"files": ["a"]}})
        self.assertEqual((type(found).__module__, found.host, found.top), ("rebase.conflictpass", prwatch.HOST,
                                                                            shorttop))


if __name__ == "__main__":
    unittest.main()
