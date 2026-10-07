"""Each PR card shows its review's stages on one line: what the server gives the line (dashboard/ui/stageline/). The
mark the start step keeps while it gets a PR's code (bin/preparing.py: the line's Get code), and whether automatic
review takes a PR by itself (bin/autohandled.py: a card it does not take shows no line). The maintainer: "when I
toggle Auto-review, no idea what's going on, what is being prepared, what are the stages of autoreview, at what stage
am I now?". No sandbox: plain functions, a temporary folder. The page's side: test_components; the switches' check
at once: test_server.SwitchOnChecks."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import autohandled  # noqa: E402
import preparing  # noqa: E402
import prwatch  # noqa: E402

NOW = "2026-10-06T15:10:00Z"


class Preparing(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-stageline-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        os.makedirs(os.path.join(self.folder, "background"))
        self.config = {"state_dir": self.folder}
        self.clock(NOW)

    def clock(self, stamp):
        patch = mock.patch.dict(os.environ, {"PR_WATCH_NOW": stamp})
        patch.start()
        self.addCleanup(patch.stop)

    def test_the_queue_entry_says_what_the_start_step_does_until_it_ends(self):
        self.assertEqual(preparing.of(self.config, "api#7"), {}, "no start step: no mark")
        preparing.mark(self.config, "api", {"pr": 7}, preparing.CLONE)
        self.assertEqual(preparing.of(self.config, "api#7"), {"preparing": {"what": "clone", "at": NOW}})
        self.assertEqual(preparing.of(self.config, "api#8"), {}, "another PR's card: nothing")
        preparing.mark(self.config, "api", {"pr": "7"}, preparing.START)
        self.assertEqual(preparing.of(self.config, "api#7")["preparing"]["what"], "start", "the next step")
        preparing.clear(self.config)
        self.assertEqual(preparing.of(self.config, "api#7"), {}, "the step ended: its card reads the pass")
        preparing.clear(self.config)                     # twice: nothing to clear
        preparing.mark(self.config, "api", {"pr": 7, "checks": {"names": ["test"]}}, preparing.FETCH)
        self.assertEqual(preparing.of(self.config, "api#7"), {}, "a failing check's short pass: no review's code")

    def test_a_mark_a_start_step_left_behind_is_no_mark(self):
        preparing.mark(self.config, "api", {"pr": 7}, preparing.FETCH)
        self.clock("2026-10-06T15:24:00Z")
        self.assertEqual(preparing.of(self.config, "api#7")["preparing"]["what"], "fetch", "a long first clone")
        self.clock("2026-10-06T15:26:00Z")
        self.assertEqual(preparing.of(self.config, "api#7"), {}, "older than STALE: that start died")
        for broken in ("", "[]", '{"key": "api#7", "what": "nap", "at": "%s"}' % NOW, '{"key": "api#7"}'):
            with open(preparing.path(self.config), "w") as out:
                out.write(broken)
            self.assertEqual(preparing.of(self.config, "api#7"), {}, broken)

    def test_starting_is_true_while_a_start_step_holds_its_lock(self):
        import fcntl
        self.assertFalse(preparing.starting(self.config))
        with open(preparing.path(self.config, "start.lock"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)
            self.assertTrue(preparing.starting(self.config))
        self.assertFalse(preparing.starting(self.config))


class Handled(unittest.TestCase):
    """A card shows its stage line only when automatic review takes its PR by itself."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-stageline-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder, "auto_review": {"enabled": True, "max_lines": 500}}
        self.repo = {"name": "api", "repo": "acme/api", "auto_review": True}

    def handled(self, repo=None, pr=None, active=True, mine=False):
        return autohandled.handled(self.config, self.repo if repo is None else repo, dict({"lines": 40}, **(pr or {})),
                                   active, mine=mine, done_today=0)

    def test_every_switch_on_and_no_limit_takes_it(self):
        self.assertTrue(self.handled())
        self.assertTrue(self.handled(mine=True), "My PRs' Auto review on unless off")

    def test_a_repo_switched_off_a_limit_or_a_rule_keeps_it_from_review(self):
        self.assertFalse(self.handled(repo=dict(self.repo, auto_review=False)), "its repo's Auto review off")
        self.assertFalse(self.handled(repo={}), "a repo not watched")
        self.assertFalse(self.handled(pr={"lines": 900}), "over the size limit")
        self.assertFalse(self.handled(pr={"level": "none"}), "a rule: Not reviewed")
        self.assertFalse(self.handled(active=False), "no session starts: automatic review off, or not set up")
        self.config["auto_review"]["mine"] = {"on": False}
        self.assertFalse(self.handled(mine=True), "My PRs' Auto review off")
        self.assertTrue(self.handled(), "others' PRs go on")

    def test_outside_the_working_hours_it_still_is_it_waits_for_them(self):
        with mock.patch.object(prwatch, "working_hours", return_value={"active": False, "window": "08:00–19:00"}):
            self.assertTrue(self.handled())
            self.assertFalse(self.handled(pr={"lines": 900}), "over a limit at night too: it never starts")
        self.assertEqual(autohandled.decision(self.config, {}, {}, 0),
                         {"auto": False, "text": "notify only (repo not configured)"})


if __name__ == "__main__":
    unittest.main()
