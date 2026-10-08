"""Rules in four groups, the switches the lowest rule of their kind, checked as they are edited, with the effective grid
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
        self.assertTrue(prwatch.pr_settings(cfg, platform, "zed")[prsettings.AUTO])
        self.assertEqual(prwatch.review_decision(cfg, platform, 10, 0, hours=False, author="zed"), (True, "auto"))
        self.assertEqual(found(cfg, 0), [("wins", 'wins over "In platform, PRs are reviewed only when you ask" for '
                                                  'every author')])

    def test_a_repo_on_with_not_reviewed_is_not_reviewed_and_review_now_refuses(self):
        cfg = config([{"repo": "auth", "review_level": "none"}])
        auth = repo(cfg, "auth")
        settings = prwatch.pr_settings(cfg, auth, "zed")
        self.assertEqual((settings["review_level"], settings[prsettings.AUTO]), ("none", False))
        pr = {"state": "OPEN", "isDraft": False, "author": {"login": "zed"}, "additions": 5, "deletions": 1}
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(background, "listing", return_value={"sessions": {}, "queue": {}}), \
                mock.patch.object(background.prwatch, "live_claims", return_value={}), \
                mock.patch.object(background.prwatch, "gh", return_value=pr):
            ok, said, _ = background.review_now(cfg, auth, 7)
        self.assertFalse(ok)
        self.assertIn("auth #7 is Not reviewed", said)

    def test_only_when_you_ask_starts_nothing_by_itself_and_review_now_runs_a_full_review(self):
        cfg = config([{"repo": "auth", "review_level": "ask"}])
        auth = repo(cfg, "auth")
        settings = prwatch.pr_settings(cfg, auth, "zed")
        self.assertEqual((settings["review_level"], settings[prsettings.AUTO]), ("ask", False))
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

    def test_the_built_in_rules_sit_last_in_their_group_and_read_as_the_switches_say(self):
        cfg = config([{"repo": "auth", "review_level": "comments"}], off=("auth",), enabled=False, auto_approve=True)
        layers = prsettings.matching(cfg, repo(cfg, "auth"), "zed")
        self.assertEqual([layer[3] for layer in layers], [prsettings.GLOBAL, prsettings.OWN, 0],
                         "the repo's switch below the rule on that repo, Everyone's below all")
        self.assertEqual(rulemodel.said(cfg, layers[1]), "In auth, PRs are reviewed only when you ask")
        self.assertEqual(rulemodel.said(cfg, layers[0]),
                         "PRs are reviewed only when you ask · approval auto · conflicts on · checks on")
        self.assertEqual(rulemodel.said(config(), prsettings.matching(config(), repo(config(), "auth"), "zed")[0]),
                         "PRs get Full review · approval manual · conflicts on · checks on")
        self.assertEqual([g["line"] for g in rulemodel.PAGE["groups"]][2:],
                         ["wins over Everyone · the repo switches last", "the fallback"])
        self.assertEqual([value for value, _ in rulemodel.PAGE["levels"]], ["full", "comments", "ask", "none"])
        self.assertEqual(rulemodel.sentence(cfg, {"repo": "auth", "author": "mia", "review_level": "ask"}),
                         "In auth, PRs by mia are reviewed only when you ask")

    def test_a_switch_every_pr_of_its_repo_overrides_says_so(self):
        cfg = config([{"repo": "auth", "review_level": "none"}, {"group": "dotnet", "review_level": "comments"}])
        notes = rulemodel.table(cfg)["builtins"]
        self.assertEqual(notes["repos"], {"api": {"on": "full", "note": ""},
                                          "auth": {"on": "full", "note": "the rules above win for every auth PR"},
                                          "platform": {"on": "full", "note": ""}})
        self.assertEqual(notes["everyone"]["note"], "", "it decides api and platform")
        one = rulemodel.table(config([{"repo": "auth", "review_level": "none"}]))["builtins"]["repos"]["auth"]
        self.assertEqual(one["note"], "the rule above wins for every auth PR")
        mobile = rulemodel.table(config([{"repo": "auth", "group": "mobile", "review_level": "none"}]))
        self.assertEqual(mobile["builtins"]["repos"]["auth"]["note"], "", "it still decides everyone else's PRs in auth")

    def test_an_old_config_resolves_as_before_but_for_a_repo_rule_over_its_switch(self):
        """A pass runs at the level it ran at before (pass_level); AUTO is what automatic review took by itself."""
        cases = [  # (rules, repos off, Automatic review on, Settings › Reviews, author) -> (pass level, AUTO) in auth
            ([], (), True, "full", "zed", ("full", True)),
            ([], ("auth",), True, "full", "zed", ("full", False)),
            ([], (), False, "full", "zed", ("full", False)),
            ([], ("auth",), True, "comments", "zed", ("comments", False)),
            ([], ("auth",), True, "none", "zed", ("none", False)),
            ([], (), False, "none", "zed", ("none", False)),
            ([{"group": "dotnet", "review_level": "comments"}], ("auth",), True, "full", "dan", ("comments", True)),
            ([{"group": "dotnet", "review_level": "comments"}], (), False, "full", "dan", ("comments", True)),
            ([{"repo": "auth", "auto_approve": True}], ("auth",), True, "full", "zed", ("full", False)),
            ([{"repo": "auth", "review_level": "none"}], (), True, "full", "zed", ("none", False)),
            ([{"repo": "auth", "review_level": "comments"}], ("auth",), True, "full", "zed", ("comments", True)),   # the pair
        ]
        for rules, off, enabled, level, author, want in cases:
            with self.subTest(rules=rules, off=off, enabled=enabled, level=level):
                cfg = config(rules, off=off, enabled=enabled, review_level=level)
                settings = prwatch.pr_settings(cfg, repo(cfg, "auth"), author)
                self.assertEqual((settings["pass_level"], settings[prsettings.AUTO]), want)
        own = config(repos=("auth",), enabled=False)
        own["repos"][0]["review_level"] = "comments"
        settings = prwatch.pr_settings(own, own["repos"][0], "zed")
        self.assertEqual((settings["pass_level"], settings[prsettings.AUTO]), ("comments", False),
                         "a repo's own level never starts reviews while Automatic review is off for all, but stays")
        own["review_level"] = "none"                                         # Settings › Reviews: Not reviewed
        settings = prwatch.pr_settings(own, own["repos"][0], "zed")
        self.assertEqual((settings["pass_level"], settings[prsettings.AUTO]), ("comments", False),
                         "its own level still wins over Everyone's Not reviewed")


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

    def test_only_when_you_ask_where_a_switch_or_a_rule_says_it(self):
        cfg = config(off=("auth",))
        self.assertEqual([row[0]["text"] for row in rulemodel.table(cfg)["grid"]["cells"]],
                         ["Full review", "Only when you ask", "Full review"])
        cfg = config([{"group": "dotnet", "review_level": "comments"}], groups={"dotnet": ["dan"]}, off=("auth",), enabled=False)
        grid = rulemodel.table(cfg)["grid"]
        self.assertEqual([[cell["text"] for cell in row] for row in grid["cells"]],
                         [["Comments only", "Only when you ask"], ["Comments only", "Only when you ask"],
                          ["Comments only", "Only when you ask"]])
        self.assertEqual(grid["cells"][1][1]["decided"], "decided by: In auth, PRs are reviewed only when you ask")


class Drag(unittest.TestCase):

    def test_a_drag_into_another_group_is_refused_with_its_reason(self):
        self.assertEqual(rulemodel.refused(3, 3), "")
        self.assertEqual(rulemodel.refused(2, 1), "An author's rule always wins over a repo's, wherever it sits: it "
                                                  "stays in Authors or Repo + author.")
        self.assertEqual(rulemodel.refused(3, 2), "A login's rule always wins over a group's, wherever it sits: logins "
                                                  "stay above groups.")
        self.assertIn("it stays in Each repo. Pick an author", rulemodel.refused(1, 4))
        self.assertIn("it stays in Repo + author. Clear its repo", rulemodel.refused(5, 3))
        self.assertTrue(rulemodel.refused(4, 0).startswith("Everyone holds only the built-in rule:"))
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
        self.assertFalse(rows["auto_review.enabled"](asked), "and with automatic review off: Only when you ask")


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
            self.assertEqual(background.switched_off(off, repo(off, "auth"), dict(zed, asked=True), self.NOW), "",
                             "the global switch too: Only when you ask")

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
