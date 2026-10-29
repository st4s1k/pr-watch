"""A switch turned off takes the PRs it stops off the review queue at once (bin/reviews/switchoff.py): which PRs each
switch stops is its caller's to say (bin/autotakes.py rows()), each one leaves with one actions.log line, and since
when settings.log says a switch is off. Save tells it through the host's save.done point, and compares the kinds of
review as sessions read them (save.compare). Plain functions and the test kit, a temporary folder. Seconds. The
switches' own rows: tests/test_minereview.py, tests/test_rules.py."""
import gzip
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from reviews import api, switchoff  # noqa: E402
from kit import Kit  # noqa: E402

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
        switchoff.drop(self.config, {"auto_review.mine.on"}, ROWS)
        self.assertEqual(self.left(), [OTHERS, "not an entry"])
        with open(os.path.join(self.tmp, "actions.log")) as log:
            said = log.read()
        self.assertIn("api PR 199: background review dropped from the queue: Auto review is off for My PRs", said)
        self.assertEqual(said.count("dropped from the queue"), 1)
        switchoff.drop(self.config, {"repos.web.auto_review", "auto_review.enabled"}, ROWS)
        self.assertEqual(self.left(), [OTHERS, "not an entry"], "no row for the key, or nothing it stops: kept")

    def test_no_queue_and_a_queue_that_does_not_read_are_left_as_they_are(self):
        os.remove(self.queue)
        switchoff.drop(self.config, {"auto_review.mine.on"}, ROWS)
        self.assertFalse(os.path.exists(self.queue), "none made")
        with open(self.queue, "w") as out:
            out.write("{not json")
        switchoff.drop(self.config, {"auto_review.mine.on"}, ROWS)
        with open(self.queue) as source:
            self.assertEqual(source.read(), "{not json")


class SaveHooks(unittest.TestCase):
    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        api.register(self.kit, lambda config: ROWS)
        self.config = {"state_dir": self.kit.state_dir}
        self.queue = api.home(self.config, "queue.json")
        files.write_json(self.queue, [MINE, OTHERS])

    def test_a_save_that_turns_a_switch_off_takes_what_it_stops_off_the_queue(self):
        self.kit.fire("save.done", self.config, [("auto_review.mine.on", False, False), ("title", "a", "b")])
        with open(self.queue) as source:
            self.assertEqual(json.load(source), [MINE, OTHERS], "off before too, or no switch: nothing leaves")
        self.kit.fire("save.done", self.config, [("auto_review.mine.on", None, False)])
        with open(self.queue) as source:
            self.assertEqual(json.load(source), [OTHERS], "on by default before: it went off now")

    def test_save_compares_the_kinds_of_review_by_the_model_and_effort_they_run_with(self):
        compared = self.kit.fire("save.compare", {"state_dir": self.kit.state_dir, "auto_review": {"model": "sonnet"}})
        self.assertEqual(compared, [api.models_as_read({"state_dir": self.kit.state_dir,
                                                        "auto_review": {"model": "sonnet"}})])
        self.assertNotIn("model", compared[0]["auto_review"], "the old key reaches a session only through its kind")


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
        self.log("2026-10-06T14:02:00Z config changed: auto_review.enabled: true → false (dashboard: Settings)",
                 "2026-10-07T09:00:00Z config moved: auto_review.enabled: false → auto_review.on (update)")
        self.assertTrue(api.off_since(self.config, "auto_review.on").startswith(" since "),
                        "a line from before the key was renamed counts, and the update's move line does not")
        self.log("2026-10-06T14:02:00Z config changed: auto_review.enabled: true → false (dashboard: Settings)",
                 "2026-10-08T15:00:00Z config changed: auto_review.on: false → true (dashboard: Settings)")
        self.assertEqual(api.off_since(self.config, "auto_review.on"), "", "on again under the new key")
        self.log("not a stamp config changed: auto_review.enabled: true → false")
        self.assertEqual(api.off_since(self.config, "auto_review.enabled"), "", "a line that does not read")

    def test_a_switch_turned_off_yesterday_says_since(self):
        os.makedirs(os.path.join(self.tmp, "archive"))
        with gzip.open(os.path.join(self.tmp, "archive", "settings-2026-10-28.log.gz"), "wt") as out:
            out.write("2026-10-28T14:02:00Z config changed: auto_review.enabled: true → false (dashboard: Settings)\n")
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-29T10:00:00Z"}):
            self.assertTrue(api.off_since(self.config, "auto_review.enabled").startswith(" since "))


if __name__ == "__main__":
    unittest.main()
