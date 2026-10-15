"""The reviews' Top as the app gives it (bin/reviewstop.py): every part the contract names (bin/reviews/top.py), with
the same arguments, each reaching its module at call time so a test's patch reaches it. Seconds."""
import inspect
import os
import subprocess
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
BIN = os.path.join(os.path.dirname(TESTS), "bin")
sys.path.insert(0, BIN)
import background  # noqa: E402
import prwatch  # noqa: E402
from reviews import top  # noqa: E402
import reviewstop  # noqa: E402


class AppTop(unittest.TestCase):

    def test_it_gives_each_part_of_the_contract_with_its_arguments(self):
        """Its own parts and QueueTop's (reviews/topqueue.py: the queue's, the starts' and the turn's)."""
        contracts = [found for found in top.Top.__mro__ if found.__module__.startswith("reviews.")]
        self.assertEqual([found.__name__ for found in contracts], ["Top", "QueueTop"])
        for contract in contracts:
            for name, part in vars(contract).items():
                if name.startswith("_") or not callable(part):
                    continue
                with self.subTest(name=name):
                    wanted = [one for one in inspect.signature(part).parameters if one != "self"]
                    self.assertEqual(list(inspect.signature(getattr(reviewstop, name)).parameters), wanted)
            for name in contract.__annotations__:
                self.assertIsInstance(getattr(reviewstop, name), str, name)

    def test_its_parts_reach_their_modules_when_called(self):
        with mock.patch.object(background, "minutes", return_value=7) as minutes, \
                mock.patch.object(prwatch, "at_once", return_value=3):
            self.assertEqual(reviewstop.minutes({}, "session_minutes"), 7)
            self.assertEqual(reviewstop.at_once({}, "prs"), 3)
        minutes.assert_called_once_with({}, "session_minutes")
        self.assertEqual(reviewstop.DONE_FILE, prwatch.DONE_FILE)
        self.assertTrue(reviewstop.fixed_locally({"mark": "fixed locally"}))

    def test_its_parts_pass_the_keywords_their_modules_take(self):
        with mock.patch.object(background, "queue", return_value=[]) as queue, \
                mock.patch.object(background, "tick", return_value=[]) as tick, \
                mock.patch.object(background, "end") as end:
            reviewstop.queue({}, {"name": "api"}, 7, ["PR 7"], "auto", "its line")
            reviewstop.tick({}, None, {"web#7"})
            reviewstop.end({}, "api", 7, "Update")
        queue.assert_called_once_with({}, {"name": "api"}, 7, ["PR 7"], "auto", event="its line")
        tick.assert_called_once_with({}, None, skip={"web#7"})
        end.assert_called_once_with({}, "api", 7, by="Update")

    def test_a_process_that_loads_only_the_old_names_knows_the_short_passes(self):
        """The `bin/jobwait.py retry` process loads no background: a conflict pass is still "the conflict pass of
        api #212" in the automatic update's wait, never "the review of api #212"."""
        code = "import jobwait; from shortpasses import api; print(api.noun({'conflict': {'head': 'abc1234'}}))"
        listed = subprocess.run([sys.executable, "-c", code], cwd=BIN, capture_output=True, text=True, timeout=60)
        self.assertEqual(listed.stdout.strip(), "conflict pass", listed.stderr)


if __name__ == "__main__":
    unittest.main()
