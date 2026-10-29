"""One repo's read for a check, on a thread of its own (bin/reporead.py): the repos' order, a stop, what a look that gave up
on the host does before the cards are read. Plain functions: the look and the cards are patched."""
import json
import os
import sys
import threading
import time
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import cardread  # noqa: E402
import prwatch  # noqa: E402
import reporead  # noqa: E402
from core import commands  # noqa: E402
from stuckwatch import guard  # noqa: E402

REPO = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}


class Each(unittest.TestCase):
    def test_the_answers_come_in_the_repos_order_though_a_later_one_is_done_first(self):
        def read(name):
            time.sleep({"slow": 0.4}.get(name, 0))
            return name.upper()
        self.assertEqual(list(reporead.each(["slow", "quick", "fast"], read)), [("slow", "SLOW"), ("quick", "QUICK"), ("fast", "FAST")])

    def test_no_more_than_four_at_once_and_a_stop_starts_no_other(self):
        running, peak, started, release = [], [], [], threading.Event()

        def read(name):
            started.append(name)
            running.append(name)
            peak.append(len(running))
            if name != "a":
                release.wait(2)
            running.remove(name)
            return name
        reads = reporead.each(list("abcdefgh"), read)
        self.assertEqual(next(reads), ("a", "a"))
        threading.Timer(0.3, release.set).start()      # the ones running are let go, the ones not started are not
        reads.close()                                  # a pause: the ones not started never start
        self.assertEqual((max(peak), len(started) < 8), (reporead.REPOS_AT_ONCE, True), (peak, started))


class Run(unittest.TestCase):
    def setUp(self):
        for patch in (mock.patch.object(prwatch.github, "OUT_OF_REACH", {}), mock.patch.object(prwatch.github, "UNREACHED", {})):
            patch.start()
            self.addCleanup(patch.stop)

    def test_a_host_the_look_gave_up_on_is_given_up_on_before_the_cards_are_read(self):
        """The look says "# unreachable": the cards' calls (and the other repos') fail at once, with no retries of their own."""
        met = []

        def cards(*args):
            try:
                prwatch.reach("github.com")
            except RuntimeError as failure:
                met.append(str(failure))
            return {"prs": []}
        call = {"name": "PR list", "start": "2026-10-20T12:00:01.000+00:00", "end": "2026-10-20T12:00:02.000+00:00", "tries": 1}
        look = "\n".join(["PR 3 (4 lines): pushed a -> b", f"# call {json.dumps(call)}",
                          "# unreachable github.com gh api graphql: dial tcp: i/o timeout", ""])
        with mock.patch.object(reporead, "look", return_value=look), mock.patch.object(cardread, "read_one", cards):
            found = reporead.run(REPO, [], {}, "", False)
        self.assertEqual(met, ["gh api graphql: dial tcp: i/o timeout"])
        self.assertEqual((found["lookError"], found["cardsError"], found["cards"]), (None, None, {"prs": []}))

    def test_a_look_that_fails_or_says_nonsense_is_its_repos_failure_and_reads_no_cards(self):
        for stdout, failure in (("", RuntimeError("HTTP 502")), ("# call {not json\n", None)):
            with self.subTest(stdout=stdout), mock.patch.object(cardread, "read_one") as cards, mock.patch.object(
                    reporead, "look", **({"side_effect": failure} if failure else {"return_value": stdout})):
                found = reporead.run(REPO, [], {}, "", False)
                self.assertTrue(found["lookError"])
                cards.assert_not_called()

    def test_a_dry_run_reads_the_look_and_no_cards(self):
        with mock.patch.object(reporead, "look", return_value="PR 3 (4 lines): new PR\n"), mock.patch.object(cardread, "read_one") as cards:
            found = reporead.run(REPO, [], {}, "", True)
        self.assertEqual((found["lookError"], found["cards"]), (None, None))
        cards.assert_not_called()

    def test_a_repo_whose_look_hangs_fails_alone_and_the_next_is_still_read(self):
        """The stop was there before the item (it passed at once); it stays under the test now."""
        stuck, ok = dict(REPO, name="stuck"), dict(REPO, name="ok")
        sleeps = [sys.executable, "-c", "import time; time.sleep(30)"]
        prints = [sys.executable, "-c", "print('PR 3 (4 lines): new PR')"]

        def outside(command, timeout=60, **options):
            return commands.outside(sleeps if "stuck" in command else prints, timeout=timeout)
        with mock.patch.object(reporead, "REPO_SECONDS", 0.5), mock.patch.object(prwatch, "outside", outside):
            found = [answer for _, answer in reporead.each([stuck, ok], lambda repo: reporead.run(repo, [], {}, "", True))]
        self.assertIn("stopped, tried again at the next check", str(found[0]["lookError"]))
        self.assertIsNone(found[1]["lookError"])
        self.assertIn("PR 3", found[1]["stdout"])


class Limits(unittest.TestCase):
    def test_a_repos_read_stops_well_before_the_stuck_watch_restarts_the_watcher(self):
        self.assertEqual(reporead.REPO_SECONDS, 240)
        self.assertLessEqual(reporead.REPO_SECONDS, guard.LIMIT - 5 * 60)


if __name__ == "__main__":
    unittest.main()
