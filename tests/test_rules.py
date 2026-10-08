"""Rules in four groups, the switches as built-in rules, checked as they are edited, with the effective settings grid
(bin/prsettings.py, bin/rulemodel.py, bin/autotakes.py, bin/switchoff.py, dashboard/rulescheck.py). The maintainer:
"how can we guarantee they are not contradictory?", "the toggle is just a heuristic, a shortcut", "I don't want to
worry about global rules when I set a specific rule". No sandbox: plain functions of a config, nothing written."""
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
import prsettings  # noqa: E402
import prwatch  # noqa: E402
import rulemodel  # noqa: E402
import rulescheck  # noqa: E402
import switchoff  # noqa: E402

GROUPS = {"java": ["dora", "ana"], "dotnet": ["dora", "dan"], "mobile": ["bo", "bea"]}


def config(rules=(), groups=None, repos=("api", "auth", "platform"), off=(), enabled=True, **more):
    """An expanded config: repos acme/<name>, `off` their Auto review off, Automatic review `enabled`."""
    return prwatch.expand(dict({"me": "me", "github_host": "github.com", "auto_review": {"enabled": enabled},
                                "repos": [dict({"repo": f"acme/{name}"}, **({"auto_review": False} if name in off else {}))
                                          for name in repos],
                                "groups": GROUPS if groups is None else groups, "rules": list(rules)}, **more))


def repo(cfg, name):
    return next(entry for entry in cfg["repos"] if entry["name"] == name)


def found(cfg, index):
    return [(f["kind"], f["text"]) for f in rulemodel.table(cfg)["rules"][index]["findings"]]


class Specificity(unittest.TestCase):

    def test_the_groups_are_the_most_specific_on_top_a_login_above_a_group(self):
        self.assertEqual([(g["key"], g["ranks"]) for g in rulemodel.PAGE["groups"]],
                         [("pair", [5, 4]), ("authors", [3, 2]), ("repo", [1]), ("everyone", [0])])
        self.assertEqual([prsettings.rule_rank(rule) for rule in (
            {"repo": "auth", "author": "mia"}, {"repo": "auth", "group": "java"}, {"author": "mia"}, {"group": "java"},
            {"repo": "auth"}, {"review_level": "full"})], [5, 4, 3, 2, 1, 0])

    def test_a_login_rule_beats_a_group_rule_whatever_their_order_at_both_author_levels(self):
        for repo_part in ({}, {"repo": "auth"}):
            login = dict(repo_part, author="dan", review_level="full")
            group = dict(repo_part, group="dotnet", review_level="none")
            for rules in ([login, group], [group, login]):
                with self.subTest(repo=bool(repo_part), first=rules[0].get("author") or rules[0]["group"]):
                    cfg = config(rules)
                    settings = prwatch.pr_settings(cfg, repo(cfg, "auth"), "dan")
                    self.assertEqual(settings["review_level"], "full")
                    self.assertEqual(settings["why"]["review_level"], "auth · dan" if repo_part else "dan")

    def test_of_two_of_one_kind_the_later_wins(self):
        cfg = config([{"group": "java", "review_level": "full"}, {"group": "dotnet", "review_level": "comments"}])
        self.assertEqual(prwatch.pr_settings(cfg, repo(cfg, "auth"), "dora")["review_level"], "comments")
        cfg = config([{"group": "dotnet", "review_level": "comments"}, {"group": "java", "review_level": "full"}])
        self.assertEqual(prwatch.pr_settings(cfg, repo(cfg, "auth"), "dora")["review_level"], "full")


class Switches(unittest.TestCase):
    """The switches are built-in rules: a repo's Auto review on that repo, Automatic review for everyone."""

    def test_a_repo_off_is_overridden_by_a_repo_and_author_rule(self):
        cfg = config([{"repo": "platform", "group": "mobile", "review_level": "full"}], off=("platform",))
        platform = repo(cfg, "platform")
        self.assertEqual(prwatch.auto_off(cfg, platform, "bo"), "", "mobile's PRs: still reviewed by themselves")
        self.assertEqual(prwatch.auto_off(cfg, platform, "zed"), "repo off")
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "zed"), "")
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="bo"), (True, "auto"))
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="zed"),
                         (False, "notify only (repo off)"))

    def test_a_repo_rule_does_not_beat_its_own_switch_which_sits_above_it(self):
        cfg = config([{"repo": "platform", "review_level": "full"}], off=("platform",))
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "platform"), "zed"), "repo off")
        self.assertEqual(found(cfg, 0), [("disagrees", 'Disagrees with "In platform, Auto review off" for every author: '
                                                       'the higher wins.')])

    def test_the_global_switch_off_is_overridden_the_same_way(self):
        cfg = config([{"group": "dotnet", "review_level": "comments"}], enabled=False)
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "dan"), "")
        self.assertEqual(prwatch.auto_off(cfg, repo(cfg, "auth"), "zed"), "off")
        self.assertTrue(prwatch.anyone_on(cfg))
        self.assertFalse(prwatch.anyone_on(config([{"group": "dotnet", "review_level": "none"}], enabled=False)),
                         "Not reviewed turns nobody on")
        self.assertIn("a rule turns it on for some authors", prwatch.auto_review_line(cfg))

    def test_the_built_in_rules_read_as_the_switches_say(self):
        cfg = config(off=("auth",), enabled=False, auto_approve=True)
        layers = prsettings.matching(cfg, repo(cfg, "auth"), "zed")
        self.assertEqual([layer[3] for layer in layers], [prsettings.GLOBAL, prsettings.OWN, prsettings.SWITCH])
        self.assertEqual(rulemodel.said(cfg, layers[-1]), "In auth, Auto review off")
        self.assertEqual(rulemodel.said(cfg, layers[0], prsettings.AUTO), "Automatic review is off")
        self.assertEqual(rulemodel.said(cfg, layers[0], "review_level"),
                         "Reviews are Full review · approval auto · conflicts on · checks on")


class Checks(unittest.TestCase):
    """Never applies, disagrees with, changes nothing, and the plain "wins over"."""

    def test_never_applies_when_a_higher_rule_decides_every_pr_it_matches(self):
        cfg = config([{"group": "java", "review_level": "full"}, {"group": "dotnet", "review_level": "comments"}],
                     groups={"java": ["dora"], "dotnet": ["dora", "dan"]})
        self.assertEqual(found(cfg, 0), [("never", 'Never applies: "PRs by dotnet get Comments only" decides every PR '
                                                   'it matches (dora).')])

    def test_never_applies_to_a_repo_not_watched_or_a_group_with_no_member(self):
        cfg = config([{"repo": "gone", "review_level": "none"}, {"group": "empty", "review_level": "none"}],
                     groups={"empty": []})
        self.assertEqual(found(cfg, 0), [("never", "Never applies: gone is not watched.")])
        self.assertEqual(found(cfg, 1), [("never", "Never applies: empty has no members.")])

    def test_disagrees_with_the_higher_rule_of_its_kind_for_the_person_in_both(self):
        cfg = config([{"group": "java", "review_level": "full"}, {"group": "dotnet", "review_level": "comments"}])
        self.assertIn(("disagrees", 'Disagrees with "PRs by dotnet get Comments only" for dora: the higher wins.'),
                      found(cfg, 0))
        self.assertIn(("wins", 'wins over "PRs by java get Full review" for dora'), found(cfg, 1))

    def test_changes_nothing_when_the_rules_below_give_it_already(self):
        cfg = config([{"group": "dotnet", "review_level": "comments"},
                      {"repo": "auth", "group": "dotnet", "review_level": "comments"}])
        self.assertEqual(found(cfg, 1), [("nothing", 'Changes nothing: "PRs by dotnet get Comments only" already gives this.')])

    def test_wins_over_names_the_rule_it_overrides_and_for_whom(self):
        cfg = config([{"repo": "platform", "review_level": "none"},
                      {"repo": "platform", "group": "mobile", "review_level": "full"}])
        self.assertEqual(found(cfg, 1), [("wins", 'wins over "In platform, PRs by anyone are Not reviewed" for mobile')])
        self.assertEqual(found(cfg, 0), [], "it decides for everyone else there")

    def test_a_default_says_the_value_the_rules_below_give_and_where_from(self):
        cfg = config([{"repo": "auth", "auto_approve": True}, {"repo": "auth", "group": "dotnet", "review_level": "full"}])
        given = rulemodel.table(cfg)["rules"][1]["defaults"]
        self.assertEqual(given["auto_approve"], {"value": True, "from": '"In auth, PRs by anyone get approval auto"'})
        self.assertEqual(given["suggest_conflicts"], {"value": True, "from": "Settings › Reviews"})


class Grid(unittest.TestCase):

    def test_each_cell_says_what_a_pr_gets_and_the_rule_that_decided(self):
        cfg = config([{"repo": "platform", "review_level": "none"}, {"group": "dotnet", "review_level": "comments"}],
                     groups={"dotnet": ["dan", "dee"]})
        grid = rulemodel.table(cfg)["grid"]
        self.assertEqual([c["name"] for c in grid["columns"]], ["dotnet", "anyone else"])
        self.assertEqual(grid["columns"][0]["count"], 2)
        self.assertEqual([[cell["text"] for cell in row] for row in grid["cells"]],
                         [["Comments only", "Full review"], ["Comments only", "Full review"], ["Comments only", "Not reviewed"]])
        cell = grid["cells"][2][0]
        self.assertEqual([cell["where"], cell["decided"], cell["over"]], [
            "for dotnet in platform", "decided by: PRs by dotnet get Comments only",
            'it wins over "In platform, PRs by anyone are Not reviewed": an author\'s rule wins over a repo\'s'])
        self.assertEqual(grid["approve"], "manual", "the same in every Full review cell: said once")

    def test_a_login_in_two_groups_or_named_in_a_rule_gets_a_column_of_its_own(self):
        cfg = config([{"group": "java", "review_level": "full"}, {"group": "dotnet", "review_level": "comments"},
                      {"author": "zoe", "review_level": "none"}])
        self.assertEqual([(c["name"], c["members"]) for c in rulemodel.table(cfg)["grid"]["columns"]],
                         [("java", ["ana"]), ("dotnet", ["dan"]), ("dora", ["dora"]), ("zoe", ["zoe"]), ("anyone else", [])])

    def test_review_now_only_where_a_repo_switch_is_off_notify_only_where_the_global_one_decides(self):
        cfg = config(off=("auth",))
        self.assertEqual([row[0]["text"] for row in rulemodel.table(cfg)["grid"]["cells"]],
                         ["Full review", "Review now only", "Full review"])
        cfg = config([{"group": "dotnet", "review_level": "comments"}], groups={"dotnet": ["dan"]}, off=("auth",), enabled=False)
        self.assertEqual([[cell["text"] for cell in row] for row in rulemodel.table(cfg)["grid"]["cells"]],
                         [["Comments only", "Notify only"], ["Comments only", "Review now only"], ["Comments only", "Notify only"]],
                         "Review now passes a repo's switch, never the global one")


class Drag(unittest.TestCase):

    def test_a_drag_into_another_group_is_refused_with_its_reason(self):
        self.assertEqual(rulemodel.refused(3, 3), "")
        self.assertEqual(rulemodel.refused(2, 1), "An author's rule always wins over a repo's, wherever it sits: it "
                                                  "stays in Authors or Repo + author.")
        self.assertEqual(rulemodel.refused(3, 2), "A login's rule always wins over a group's, wherever it sits: logins "
                                                  "stay above groups.")
        self.assertIn("it stays in Each repo. Pick an author", rulemodel.refused(1, 4))
        self.assertIn("it stays in Repo + author. Clear its repo", rulemodel.refused(5, 3))
        self.assertTrue(rulemodel.refused(4, 0).startswith("Everyone holds only the built-in rules"))
        self.assertEqual(rulemodel.PAGE["refused"]["2>1"], rulemodel.refused(2, 1))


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
        rows = {key: which for key, which, _ in switchoff.rows(cfg)}
        dan, zed = {"repo": "auth", "pr": 1, "author": "dan"}, {"repo": "auth", "pr": 2, "author": "zed"}
        self.assertEqual([rows["repos.auth.auto_review"](dan), rows["repos.auth.auto_review"](zed)], [False, True])
        self.assertEqual([rows["auto_review.enabled"](dan), rows["auto_review.enabled"](zed)], [False, False],
                         "zed's PR in auth: its repo's switch decides, not the global one")
        zed_web = {"repo": "api", "pr": 3, "author": "zed"}
        self.assertTrue(rows["auto_review.enabled"](zed_web))
        asked = dict(zed, asked=True)
        self.assertFalse(rows["repos.auth.auto_review"](asked), "a Review now stays in line with its repo off")
        self.assertTrue(rows["auto_review.enabled"](asked), "but not with automatic review off")


class Gates(unittest.TestCase):
    """The queue and the cards judge a PR by its author's rules (bin/background.py, dashboard/mine.py)."""
    NOW = datetime(2026, 10, 8, 10, 0, tzinfo=timezone.utc)

    def test_a_queued_pr_a_rule_turns_on_starts_and_another_is_dropped(self):
        cfg = config([{"repo": "auth", "group": "dotnet", "review_level": "full"}], off=("auth",))
        auth, dan, zed = repo(cfg, "auth"), {"repo": "auth", "pr": 1, "author": "dan"}, {"repo": "auth", "pr": 2, "author": "zed"}
        with mock.patch.object(background.prwatch, "working_hours", return_value={"active": True}), \
                mock.patch.object(background.prwatch, "off_state", return_value=False), \
                mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(background.switchoff, "since", return_value=""):
            self.assertEqual(background.start_decision(cfg, auth, dict(dan, why="auto"), self.NOW), "start")
            self.assertEqual(background.start_decision(cfg, auth, dict(zed, why="auto"), self.NOW), "drop")
            self.assertEqual(background.switched_off(cfg, auth, dan, self.NOW), "")
            self.assertEqual(background.switched_off(cfg, auth, zed, self.NOW), "Auto review is off for auth")
            self.assertEqual(background.switched_off(cfg, auth, dict(zed, asked=True), self.NOW), "", "Review now passes it")
            off = config([{"group": "dotnet", "review_level": "full"}], enabled=False)
            self.assertEqual(background.switched_off(off, repo(off, "auth"), dict(zed, asked=True), self.NOW),
                             "automatic review is off", "never the global switch")

    def test_your_own_card_follows_a_rule_on_your_login(self):
        cfg = config([{"author": "me", "review_level": "full"}], enabled=False)
        auth, card = repo(cfg, "auth"), {"number": 7, "head": "abc1234", "lines": 10}
        with mock.patch.object(mine.selfnews, "unseen", return_value=True):
            self.assertTrue(mine.starts_by_itself(cfg, auth, card, True), "the rule on you turns it on")
            self.assertFalse(mine.starts_by_itself(config(enabled=False), auth, card, True))


class Endpoint(unittest.TestCase):

    def test_the_check_answers_the_form_as_edited_and_refuses_a_request_without_one(self):
        self.assertEqual(rulescheck.check({})[0], 400)
        status, answer = rulescheck.check({"config": {"me": "me", "repos": [{"repo": "acme/auth"}, {"repo": "typing"}],
                                                      "groups": {"dotnet": ["dan"]}, "rules": [
                                                          {"group": "dotnet", "review_level": "comments"}, "junk"]}})
        self.assertEqual(status, 200)
        self.assertTrue(answer["ok"])
        self.assertEqual(answer["grid"]["repos"], ["auth"], "a repo still being typed is left out")
        self.assertEqual([rule["rank"] for rule in answer["rules"]], [2, 0])
        self.assertEqual(rulescheck.ROUTES, {("POST", "/api/rules/check"): rulescheck.check})


if __name__ == "__main__":
    unittest.main()
