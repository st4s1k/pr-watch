"""The top the app passes to the updates feature (bin/updatetop.py, the feature's Top: bin/updates/top.py): it gives
every part Top names, with Top's arguments, and each goes to the top's own module at call time (a test's patch
reaches it). No sandbox, nothing started: the top's modules patched."""
import inspect
import json
import os
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import refusals  # noqa: E402
import updaterestart  # noqa: E402
import updatetop  # noqa: E402
from updates import api as updates  # noqa: E402

CONFIG = {"state_dir": "/nowhere", "label": "local.pr-watch"}


class Parts(unittest.TestCase):

    def test_it_gives_every_part_of_top_with_its_arguments(self):
        """A part it lacks, or one that takes other arguments, would fail only when an update reaches it."""
        wanted = {name: part for name, part in vars(updates.Top).items()
                  if not name.startswith("_") and inspect.isfunction(part)}
        self.assertGreater(len(wanted), 10)
        for name, part in wanted.items():
            with self.subTest(part=name):
                given = getattr(updatetop, name, None)
                self.assertTrue(callable(given), f"bin/updatetop.py has no {name}()")
                self.assertEqual(list(inspect.signature(given).parameters),
                                 list(inspect.signature(part).parameters)[1:], "Top's arguments, but self")

    def test_each_part_goes_to_the_top_s_own_module(self):
        cases = [("off", (CONFIG,), prwatch, "off_state"), ("after_hours", (CONFIG,), prwatch, "after_hours"),
                 ("running_jobs", (CONFIG,), jobfiles, "running"), ("stop_jobs", (CONFIG, []), jobfiles, "stop"),
                 ("keep_for_jobs", (CONFIG, "v1.0.0"), jobfiles, "keep"),
                 ("network_failure", ("offline", "github.com", "update check"), prwatch, "network_failure"),
                 ("network_recovered", ("github.com",), prwatch, "network_recovered"),
                 ("steps_may_work", ("/nowhere",), refusals, "may_work"),
                 ("after_update", ("/nowhere", {}, str), updaterestart, "after_update"),
                 ("notify", (CONFIG, "text"), prwatch, "notify")]
        for part, args, module, name in cases:
            with self.subTest(part=part), mock.patch.object(module, name, return_value="given") as patched:
                answer = getattr(updatetop, part)(*args)
                self.assertEqual(patched.call_count, 1)
                self.assertIn(answer, ("given", None), "an answer passed on, or none for a part that gives none")

    def test_the_next_look_is_the_next_check_or_the_release_look_whichever_comes_first(self):
        with mock.patch.object(prwatch, "check_every", return_value=60):
            self.assertEqual(updatetop.next_look(CONFIG), 60)
        with mock.patch.object(prwatch, "check_every", return_value=None):       # Off after hours
            self.assertEqual(updatetop.next_look(CONFIG), prwatch.RELEASE_LOOK)
        with mock.patch.object(prwatch, "check_every", return_value=3600):
            self.assertEqual(updatetop.next_look(CONFIG), prwatch.RELEASE_LOOK)

    def test_a_job_s_end_goes_to_jobwait(self):
        import jobwait
        with mock.patch.object(jobwait, "ended", return_value=True) as ended:
            self.assertTrue(updatetop.job_ended(CONFIG))
        ended.assert_called_once_with(CONFIG)

    def test_the_release_what_s_new_last_showed_is_the_page_s_look(self):
        """ui.json's whatsNewSeen (dashboard/looks.py), read from bin/ too, where the dashboard's folder is not on the
        path."""
        with tempfile.TemporaryDirectory(prefix="updatetop-") as state:
            self.assertIsNone(updatetop.whats_new_seen(state), "no ui.json: none kept")
            with open(os.path.join(state, "ui.json"), "w") as out:
                json.dump({"theme": "dark", "whatsNewSeen": "v1.58.0"}, out)
            self.assertEqual(updatetop.whats_new_seen(state), "v1.58.0")


if __name__ == "__main__":
    unittest.main()
