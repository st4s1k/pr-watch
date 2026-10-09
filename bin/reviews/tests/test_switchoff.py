"""A switch turned off takes the PRs it stops off the review queue at once (bin/reviews/switchoff.py): which PRs each
switch stops is its caller's to say (bin/autotakes.py rows()), each one leaves with one actions.log line, and since
when settings.log says a switch is off. Plain functions, a temporary folder. Seconds. The switches' own rows:
tests/test_minereview.py, tests/test_rules.py."""
import json
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from reviews import api  # noqa: E402

MINE = {"repo": "api", "pr": 199, "why": "auto", "private": True}
OTHERS = {"repo": "api", "pr": 215, "why": "auto"}
ROWS = [("auto_review.mine.on", lambda entry: bool(entry.get("private")), "Auto review is off for My PRs"),
        ("repos.web.auto_review", lambda entry: entry.get("repo") == "web", "Auto review is off for web")]


class Drop(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": self.tmp}
        self.queue = api.home(self.config, "queue.json")
        files.write_json(self.queue, [MINE, OTHERS, "not an entry"])

    def left(self):
        with open(self.queue) as source:
            return json.load(source)

    def test_only_the_keys_turned_off_drop_what_their_row_stops_each_with_a_line(self):
        api.drop_switched_off(self.config, {"auto_review.mine.on"}, ROWS)
        self.assertEqual(self.left(), [OTHERS, "not an entry"])
        with open(os.path.join(self.tmp, "actions.log")) as log:
            said = log.read()
        self.assertIn("api PR 199: background review dropped from the queue: Auto review is off for My PRs", said)
        self.assertEqual(said.count("dropped from the queue"), 1)
        api.drop_switched_off(self.config, {"repos.web.auto_review", "auto_review.enabled"}, ROWS)
        self.assertEqual(self.left(), [OTHERS, "not an entry"], "no row for the key, or nothing it stops: kept")

    def test_no_queue_and_a_queue_that_does_not_read_are_left_as_they_are(self):
        os.remove(self.queue)
        api.drop_switched_off(self.config, {"auto_review.mine.on"}, ROWS)
        self.assertFalse(os.path.exists(self.queue), "none made")
        with open(self.queue, "w") as out:
            out.write("{not json")
        api.drop_switched_off(self.config, {"auto_review.mine.on"}, ROWS)
        with open(self.queue) as source:
            self.assertEqual(source.read(), "{not json")


class Since(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": self.tmp}

    def log(self, *lines):
        with open(os.path.join(self.tmp, "settings.log"), "w") as out:
            out.write("".join(line + "\n" for line in lines))

    def test_since_when_the_settings_log_says_a_switch_went_off(self):
        self.assertEqual(api.off_since(self.config, "auto_review.enabled"), "", "no settings.log")
        self.log("2026-10-06T14:02:00Z config changed: auto_review.enabled: true → false (dashboard: Settings)")
        self.assertTrue(api.off_since(self.config, "auto_review.enabled").startswith(" since "))
        self.log("2026-10-06T14:02:00Z config changed: auto_review.enabled: true → false (dashboard: Settings)",
                 "2026-10-06T15:00:00Z config changed: auto_review.enabled: false → true (dashboard: Settings)")
        self.assertEqual(api.off_since(self.config, "auto_review.enabled"), "", "on again: its last line counts")
        self.log("not a stamp config changed: auto_review.enabled: true → false")
        self.assertEqual(api.off_since(self.config, "auto_review.enabled"), "", "a line that does not read")


if __name__ == "__main__":
    unittest.main()
