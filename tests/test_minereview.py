"""My PRs' Auto review (bin/minereview.py), its flip (bin/settings/) and what a switch turned off takes off the
queue (bin/reviews/switchoff.py, its rows: bin/autotakes.py): on unless turned off, it stops only the private reviews
in line by themselves, the flip writes auto_review.mine.on and keeps the rest, and off takes those off the queue with
one line each, told by Save's save.done point that the reviews hook. No sandbox: plain functions and the test kit, a
temporary folder (the watcher and the pages: test_sessions.PrivateReview, test_pages)."""
import json
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import autotakes  # noqa: E402
import minereview  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from settings import api as settings  # noqa: E402
from kit import Kit  # noqa: E402

MINE = {"repo": "api", "pr": 199, "why": "auto", "private": True}
ASKED = {"repo": "api", "pr": 198, "why": "auto", "private": True, "asked": True}       # Review now
CONFLICT = {"repo": "api", "pr": 197, "why": "auto", "private": True, "conflict": {"head": "a"}}
OTHERS = {"repo": "api", "pr": 215, "why": "auto"}                                     # someone else's PR


class Switch(unittest.TestCase):
    def test_on_unless_turned_off(self):
        self.assertTrue(minereview.on(prwatch.expand({})), "the default: today's behaviour stays")
        self.assertTrue(minereview.on({"auto_review": {"mine": True}}), "a hand-written value that is no switch")
        self.assertFalse(minereview.on({"auto_review": {"mine": {"on": False}}}))

    def test_it_stops_only_your_private_reviews_in_line_by_themselves(self):
        self.assertEqual([minereview.stops(entry) for entry in (MINE, ASKED, CONFLICT, OTHERS)],
                         [True, False, False, False])
        off = {"auto_review": {"mine": {"on": False}}}
        self.assertTrue(minereview.stopped(off, MINE))
        self.assertFalse(minereview.stopped({"auto_review": {}}, MINE), "on: nothing is stopped")

    def test_the_flip_writes_auto_review_mine_on_and_keeps_the_rest(self):
        raw = {"auto_review": {"enabled": True, "quiet_minutes": 5}}
        self.assertEqual(settings.flip(raw, "set-mine-review", False), "Auto review for My PRs off")
        self.assertEqual(raw["auto_review"], {"enabled": True, "quiet_minutes": 5, "mine": {"on": False}})
        self.assertTrue(settings.flip(raw, "set-mine-review", True).startswith("Auto review for My PRs on: "))
        self.assertEqual(raw["auto_review"]["mine"], {"on": True})
        with self.assertRaises(SystemExit):
            settings.flip(raw, "set-mine-review", False, "api")             # no switch per repo
        raw = {}
        settings.flip(raw, "set-auto-review", False)                        # the others, as before
        self.assertEqual(raw, {"auto_review": {"enabled": False}})


class Dropped(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = self.saved()
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        reviews.register(self.kit, autotakes.rows)    # as the app's host has it (bin/prwatch.py)
        self.queue = os.path.join(self.tmp, "background", "queue.json")
        os.makedirs(os.path.dirname(self.queue))
        prwatch.write_json(self.queue, [MINE, ASKED, CONFLICT, OTHERS])

    def saved(self, **raw):
        """The config as Save hands it to the save.done point: expanded, as it reads after the save. The state
        folder is set after expand: it is no setting (core/home.py)."""
        return dict(prwatch.expand(dict({"repos": [{"repo": "o/api"}]}, **raw)), state_dir=self.tmp)

    def turned_off(self, config, *keys):
        """A save that turned `keys` off, as Save tells it (bin/settings/save.py)."""
        self.kit.fire("save.done", config, [(key, True, False) for key in keys])

    def left(self):
        with open(self.queue) as source:
            return [entry["pr"] for entry in json.load(source)]

    def test_my_prs_auto_review_off_takes_only_your_private_reviews_in_line_by_themselves(self):
        self.turned_off(self.config, minereview.KEY)
        self.assertEqual(self.left(), [198, 197, 215])
        with open(os.path.join(self.tmp, "actions.log")) as log:
            said = log.read()
        self.assertIn("api PR 199: background review dropped from the queue: Auto review is off for My PRs", said)
        self.assertEqual(said.count("dropped from the queue"), 1)

    def test_a_repo_s_auto_review_off_and_automatic_review_off_both_keep_review_now(self):
        config = self.saved(repos=[{"repo": "o/api", "auto_review": False}])
        self.turned_off(config, "repos.api.auto_review")
        self.assertEqual(self.left(), [198])
        prwatch.write_json(self.queue, [MINE, ASKED, CONFLICT, OTHERS])
        config = self.saved(auto_review={"enabled": False})
        self.turned_off(config, "auto_review.enabled")
        self.assertEqual(self.left(), [198], "since 2026-10-08 the switch off is Only when you ask: Review now runs")

    def test_a_switch_turned_on_takes_nothing(self):
        self.turned_off(self.config)
        self.assertEqual(self.left(), [199, 198, 197, 215])


if __name__ == "__main__":
    unittest.main()
