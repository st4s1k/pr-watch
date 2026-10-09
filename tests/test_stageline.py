"""A review's stages and result: what the server gives them (dashboard/ui/stageline/). The mark the start step keeps
while it gets a PR's code (bin/preparing.py: the stages' Get code), and whether automatic review takes a PR by itself
(bin/autohandled.py: a row it does not take shows no result on its review line). The maintainer: "when I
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


class AutoReviewOn(unittest.TestCase):
    """Automatic review on, up to 500 lines, on a watched repo api with its Auto review on."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-stageline-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder, "auto_review": {"enabled": True, "max_lines": 500}}
        self.repo = {"name": "api", "repo": "acme/api", "auto_review": True}


class Handled(AutoReviewOn):
    """A row's review line shows the result only when automatic review takes its PR by itself."""

    def handled(self, repo=None, pr=None, active=True):
        return autohandled.handled(self.config, self.repo if repo is None else repo, dict({"lines": 40}, **(pr or {})),
                                   active, done_today=0)

    def test_every_switch_on_and_no_limit_takes_it(self):
        self.assertTrue(self.handled())

    def test_a_repo_switched_off_a_limit_or_a_rule_keeps_it_from_review(self):
        self.assertFalse(self.handled(repo=dict(self.repo, auto_review=False)), "its repo's Auto review off")
        self.assertFalse(self.handled(repo={}), "a repo not watched")
        self.assertFalse(self.handled(pr={"lines": 900}), "over the size limit")
        self.assertFalse(self.handled(pr={"level": "none"}), "a rule: Not reviewed")
        self.assertFalse(self.handled(active=False), "no session starts: automatic review off, or not set up")
        self.config["auto_review"]["mine"] = {"on": False}
        self.assertTrue(self.handled(), "My PRs' Auto review off: others' PRs go on")

    def test_outside_the_working_hours_it_still_is_it_waits_for_them(self):
        with mock.patch.object(prwatch, "working_hours", return_value={"active": False, "window": "08:00–19:00"}):
            self.assertTrue(self.handled())
            self.assertFalse(self.handled(pr={"lines": 900}), "over a limit at night too: it never starts")
        self.assertEqual(autohandled.decision(self.config, {}, {}, 0),
                         {"auto": False, "text": "notify only (repo not configured)"})


class FirstLook(AutoReviewOn):
    """A card's review words for its PR's next event (autohandled.decision). The maintainer, on a repo just added: "why
    it is not starting, if higher overrides?". The first look reviews nothing by itself: while it is the PR's last
    event, the card says its review starts at the next push, not "review: auto"."""
    LOOK = ("2026-10-08T09:00:00Z", "new", prwatch.FIRST_LOOK)
    PUSH = ("2026-10-08T10:00:00Z", "pushed 2150000 -> 2150001", "auto")

    def setUp(self):
        super().setUp()
        hours = mock.patch.object(prwatch, "working_hours", return_value={"active": True, "window": "always"})
        hours.start()
        self.addCleanup(hours.stop)

    def decision(self, events, pr=None, repo=None):
        return autohandled.decision(self.config, self.repo if repo is None else repo,
                                    dict({"lines": 40}, **(pr or {})), 0, events)

    def test_a_pr_whose_last_event_is_the_first_look_waits_for_its_next_push(self):
        self.assertEqual(self.decision([self.LOOK]), {"auto": True, "text": "from the next push (repo just added)"})

    def test_a_push_or_any_new_event_says_what_the_rules_say(self):
        self.assertEqual(self.decision([self.LOOK, self.PUSH]), {"auto": True, "text": "auto"}, "a push")
        reply = ("2026-10-08T11:00:00Z", "new replies or reviews from james", "auto")
        self.assertEqual(self.decision([self.LOOK, reply]), {"auto": True, "text": "auto"}, "any new event")
        self.assertEqual(self.decision([self.PUSH]), {"auto": True, "text": "auto"}, "never a first look")
        for none in (None, []):
            self.assertEqual(self.decision(none), {"auto": True, "text": "auto"}, "no event read: the rules")

    def test_rules_that_keep_it_from_review_say_so_after_the_first_look_too(self):
        self.assertEqual(self.decision([self.LOOK], pr={"lines": 900}),
                         {"auto": False, "text": "notify only (over 500 lines)"})
        self.assertEqual(self.decision([self.LOOK], repo=dict(self.repo, auto_review=False)),
                         {"auto": False, "text": "notify only (repo off)"})
        with mock.patch.object(prwatch, "working_hours", return_value={"active": False, "window": "08:00–19:00"}):
            self.assertEqual(self.decision([self.LOOK]), {"auto": False, "text": "notify only (outside 08:00–19:00)"})


if __name__ == "__main__":
    unittest.main()
