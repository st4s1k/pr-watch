"""What the queue, the cards and Review now make of the rules and the switches (bin/autotakes.py,
bin/reviews/switchoff.py, bin/background.py, dashboard/mine.py); the rules themselves, their check, its address and
the grid: bin/settings/tests/. The maintainer: "how can we guarantee they are not contradictory?", "the toggle is just
a heuristic, a shortcut", "I don't want to worry about global rules when I set a specific rule". No sandbox: plain
functions of a config, nothing written."""
import os
import sys
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import autotakes  # noqa: E402
import background  # noqa: E402
import mine  # noqa: E402
import prwatch  # noqa: E402
from reviews import ready, switchoff  # noqa: E402
from settings import api as settings_api  # noqa: E402

GROUPS = {"java": ["dora", "ana"], "dotnet": ["dora", "dan"], "mobile": ["bo", "bea"]}


def config(rules=(), groups=None, repos=("api", "auth", "platform"), off=(), enabled=True, review_level="full", **more):
    """An expanded config: repos acme/<name>, `off` their Auto review off, Automatic review `enabled`, Settings ›
    Reviews at `review_level` (Full review, as these cases were written; None: never set, its default)."""
    level = {} if review_level is None else {"review_level": review_level}
    return prwatch.expand(dict({"me": "me", "github_host": "github.com", "auto_review": {"enabled": enabled},
                                "repos": [dict({"repo": f"acme/{name}"}, **({"auto_review": False} if name in off else {}))
                                          for name in repos],
                                "groups": GROUPS if groups is None else groups, "rules": list(rules)}, **level, **more))


def repo(cfg, name):
    return next(entry for entry in cfg["repos"] if entry["name"] == name)


def found(cfg, index):
    return [(f["kind"], f["text"]) for f in settings_api.rules_table(cfg)["rules"][index]["findings"]]


class Switches(unittest.TestCase):
    """The switches are the lowest rule of their kind: a repo's Auto review at the bottom of Each repo, the Automatic
    review switch and Settings › Reviews the Everyone rule, the very last. Each rule answers one question with four
    answers; off is Only when you ask. The maintainer (2026-10-08): "the locked rules will be at the bottom at lower
    priority?", then "ok" to mockups/rules-defaults A."""

    def test_a_repo_off_is_overridden_by_a_repo_and_author_rule(self):
        cfg = config([{"repo": "platform", "group": "mobile", "review_level": "full"}], off=("platform",))
        platform = repo(cfg, "platform")
        self.assertEqual(prwatch.auto_off(cfg, platform, "bo"), "", "mobile's PRs: still reviewed by themselves")
        self.assertEqual(prwatch.auto_off(cfg, platform, "zed"), "repo off")
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "zed"), "")
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="bo"), (True, "auto"))
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="zed"),
                         (False, "notify only (repo off)"))

    def test_a_repo_off_with_a_repo_rule_giving_full_review_is_reviewed_by_itself(self):
        cfg = config([{"repo": "platform", "review_level": "full"}], off=("platform",))
        platform = repo(cfg, "platform")
        self.assertEqual(prwatch.auto_off(cfg, platform, "zed"), "", "the rule sits above its repo's switch")
        self.assertTrue(prwatch.pr_settings(cfg, platform, "zed")[settings_api.AUTO])
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="zed"), (True, "auto"))
        self.assertEqual(found(cfg, 0), [("wins", 'wins over "In platform, PRs are reviewed only when you ask" for '
                                                  'every author')])

    def test_a_repo_on_with_not_reviewed_is_not_reviewed_and_review_now_queues_it(self):
        cfg = config([{"repo": "auth", "review_level": "none"}])
        auth = repo(cfg, "auth")
        settings = prwatch.pr_settings(cfg, auth, "zed")
        self.assertEqual((settings["review_level"], settings[settings_api.AUTO]), ("none", False))
        pr = {"state": "OPEN", "isDraft": False, "author": {"login": "zed"}, "additions": 5, "deletions": 1}
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(background, "listing", return_value={"sessions": {}, "queue": {}}), \
                mock.patch.object(background.prwatch, "live_claims", return_value={}), \
                mock.patch.object(background.prwatch, "gh", return_value=pr), \
                mock.patch.object(background, "queue") as queue, \
                mock.patch.object(background.prwatch, "count_auto"), \
                mock.patch.object(background.prwatch, "log_action"), \
                mock.patch.object(background.queueplace, "next_start", return_value=("said", False)):
            ok, said, _ = background.review_now(cfg, auth, 7)
        self.assertTrue(ok, said)
        self.assertEqual(queue.call_args.kwargs.get("asked"), True)
        self.assertEqual(queue.call_args.kwargs.get("full"), True)

    def test_only_when_you_ask_starts_nothing_by_itself_and_review_now_runs_a_full_review(self):
        cfg = config([{"repo": "auth", "review_level": "ask"}])
        auth = repo(cfg, "auth")
        settings = prwatch.pr_settings(cfg, auth, "zed")
        self.assertEqual((settings["review_level"], settings[settings_api.AUTO]), ("ask", False))
        self.assertEqual(prwatch.auto_off(cfg, auth, "zed"), "rule")
        self.assertEqual(prwatch.review_decision(cfg, auth, 10, 0, author="zed"), (False, "notify only (rule)"))
        self.assertEqual(prwatch.review_decision(cfg, auth, 10, 0, hours=False, author="zed", asked=True), (True, "auto"))
        self.assertEqual(settings["pass_level"], "full", "a Review now under a rule's Only when you ask: a Full review")
        self.assertEqual(autotakes.off(cfg, auth, {"repo": "auth", "pr": 1, "author": "zed", "why": "auto"}), "rule")
        self.assertEqual(autotakes.reason(cfg, auth, {"repo": "auth", "pr": 1, "author": "zed", "why": "auto"}),
                         "a rule reviews it only when you ask")
        self.assertEqual(autotakes.off(cfg, auth, {"repo": "auth", "pr": 1, "author": "zed", "asked": True}), "")

    def test_the_automatic_review_switch_off_is_everyone_only_when_you_ask(self):
        cfg = config(enabled=False, review_level="comments")
        auth = repo(cfg, "auth")
        settings = prwatch.pr_settings(cfg, auth, "zed")
        self.assertEqual((settings["review_level"], settings["pass_level"]), ("ask", "comments"),
                         "a Review now runs at what a review may do in Settings › Reviews")
        self.assertEqual(prwatch.auto_off(cfg, auth, "zed"), "off")
        self.assertNotEqual(background.active(cfg, asked=True)[1], "automatic review is off",
                            "a Review now is not stopped by the switch")
        self.assertEqual(background.active(cfg), (False, "automatic review is off"))
        self.assertEqual(prwatch.pr_settings(config(review_level="comments"), auth, "zed")["review_level"], "comments",
                         "on again: what a review may do, as it was")

    def test_the_global_switch_off_is_overridden_the_same_way(self):
        cfg = config([{"group": "dotnet", "review_level": "comments"}], enabled=False)
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "dan"), "")
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "zed"), "off")
        self.assertTrue(prwatch.anyone_on(cfg))
        self.assertFalse(prwatch.anyone_on(config([{"group": "dotnet", "review_level": "none"}], enabled=False)),
                         "Not reviewed turns nobody on")
        self.assertFalse(prwatch.anyone_on(config([{"group": "dotnet", "review_level": "ask"}], enabled=False)),
                         "nor Only when you ask")
        self.assertIn("a rule turns it on for some authors", prwatch.auto_review_line(cfg))


class Queue(unittest.TestCase):
    """A switch off judges each queued PR by its author: a more specific rule keeps it in line."""

    def test_the_author_of_a_queued_pr(self):
        cfg = config()
        auth = repo(cfg, "auth")
        self.assertEqual(autotakes.author(cfg, auth, {"pr": 1, "author": "dan"}), "dan")
        self.assertEqual(autotakes.author(cfg, auth, {"pr": 1, "private": True}), "me")
        with mock.patch.object(autotakes.authors, "of_pr", return_value={"login": "bo", "name": "Bo"}) as read:
            self.assertEqual(autotakes.author(cfg, auth, {"pr": 7}), "bo", "the cards' authors.json")
        read.assert_called_once_with(cfg["state_dir"], "auth", 7, "github.com")

    def test_a_switch_turned_off_drops_only_the_prs_it_decides(self):
        cfg = config([{"repo": "auth", "group": "dotnet", "review_level": "full"}], off=("auth",), enabled=False)
        rows = {key: which for key, which, _ in autotakes.rows(cfg)}
        dan, zed = {"repo": "auth", "pr": 1, "author": "dan"}, {"repo": "auth", "pr": 2, "author": "zed"}
        self.assertEqual([rows["repos.auth.auto_review"](dan), rows["repos.auth.auto_review"](zed)], [False, True])
        self.assertEqual([rows["auto_review.enabled"](dan), rows["auto_review.enabled"](zed)], [False, False],
                         "zed's PR in auth: its repo's switch decides, not the global one")
        zed_web = {"repo": "api", "pr": 3, "author": "zed"}
        self.assertTrue(rows["auto_review.enabled"](zed_web))
        asked = dict(zed, asked=True)
        self.assertFalse(rows["repos.auth.auto_review"](asked), "a Review now stays in line with its repo off")
        self.assertFalse(rows["auto_review.enabled"](asked), "and with automatic review off: Only when you ask")


class Gates(unittest.TestCase):
    """The queue and the cards judge a PR by its author's rules (bin/background.py, dashboard/mine.py)."""
    NOW = datetime(2026, 10, 8, 10, 0, tzinfo=timezone.utc)

    def test_a_queued_pr_a_rule_turns_on_starts_and_another_is_dropped(self):
        cfg = config([{"repo": "auth", "group": "dotnet", "review_level": "full"}], off=("auth",))
        auth, dan, zed = repo(cfg, "auth"), {"repo": "auth", "pr": 1, "author": "dan"}, {"repo": "auth", "pr": 2, "author": "zed"}
        with mock.patch.object(background.prwatch, "working_hours", return_value={"active": True}), \
                mock.patch.object(background.prwatch, "off_state", return_value=False), \
                mock.patch.object(ready, "active", return_value=(True, None)), \
                mock.patch.object(switchoff, "since", return_value=""):
            self.assertEqual(background.start_decision(cfg, auth, dict(dan, why="auto"), self.NOW), "start")
            self.assertEqual(background.start_decision(cfg, auth, dict(zed, why="auto"), self.NOW), "drop")
            self.assertEqual(background.switched_off(cfg, auth, dan, self.NOW), "")
            self.assertEqual(background.switched_off(cfg, auth, zed, self.NOW), "Auto review is off for auth")
            self.assertEqual(background.switched_off(cfg, auth, dict(zed, asked=True), self.NOW), "", "Review now passes it")
            off = config([{"group": "dotnet", "review_level": "full"}], enabled=False)
            self.assertEqual(background.switched_off(off, repo(off, "auth"), dict(zed, asked=True), self.NOW), "",
                             "the global switch too: Only when you ask")

    def test_your_own_card_follows_a_rule_on_your_login(self):
        cfg = config([{"author": "me", "review_level": "full"}], enabled=False)
        auth, card = repo(cfg, "auth"), {"number": 7, "head": "abc1234", "lines": 10}
        with mock.patch.object(mine.selfnews, "unseen", return_value=True):
            self.assertTrue(mine.starts_by_itself(cfg, auth, card, True), "the rule on you turns it on")
            self.assertFalse(mine.starts_by_itself(config(enabled=False), auth, card, True))


if __name__ == "__main__":
    unittest.main()
