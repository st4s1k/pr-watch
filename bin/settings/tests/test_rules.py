"""Rules in four groups, the switches the lowest rule of their kind, checked as they are edited, with the effective grid
(bin/settings/rules.py, bin/settings/rulecheck.py). The maintainer: "how can we guarantee they are not
contradictory?", "the toggle is just a heuristic, a shortcut", "I don't want to worry about global rules when I set a
specific rule". Plain functions of a config filled in on the test kit, nothing written: seconds. What the queue, the
cards and Review now make of them: tests/test_rules.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settings import api, rulecheck, rules as resolution  # noqa: E402
from kit import Kit  # noqa: E402

GROUPS = {"java": ["dora", "ana"], "dotnet": ["dora", "dan"], "mobile": ["bo", "bea"]}


def config(rules=(), groups=None, repos=("api", "auth", "platform"), off=(), enabled=True, review_level="full", **more):
    """An expanded config: repos acme/<name>, `off` their Auto review off, Automatic review `enabled`, Settings ›
    Reviews at `review_level` (Full review, as these cases were written; None: never set, its default). Filled in on
    the test kit with no feature plugged in: the rules need no feature's block."""
    level = {} if review_level is None else {"review_level": review_level}
    kit = Kit()
    try:
        return api.expand(kit, dict({"me": "me", "github_host": "github.com", "auto_review": {"enabled": enabled},
                                     "repos": [dict({"repo": f"acme/{name}"},
                                                    **({"auto_review": False} if name in off else {}))
                                               for name in repos],
                                     "groups": GROUPS if groups is None else groups, "rules": list(rules)},
                                    **level, **more))
    finally:
        kit.close()


def repo(cfg, name):
    return next(entry for entry in cfg["repos"] if entry["name"] == name)


def found(cfg, index):
    return [(f["kind"], f["text"]) for f in rulecheck.table(cfg)["rules"][index]["findings"]]


class Specificity(unittest.TestCase):

    def test_the_groups_are_the_most_specific_on_top_a_login_above_a_group(self):
        self.assertEqual([(g["key"], g["ranks"]) for g in rulecheck.PAGE["groups"]],
                         [("pair", [5, 4]), ("authors", [3, 2]), ("repo", [1]), ("everyone", [0])])
        self.assertEqual([resolution.rule_rank(rule) for rule in (
            {"repo": "auth", "author": "mia"}, {"repo": "auth", "group": "java"}, {"author": "mia"}, {"group": "java"},
            {"repo": "auth"}, {"review_level": "full"})], [5, 4, 3, 2, 1, 0])

    def test_a_login_rule_beats_a_group_rule_whatever_their_order_at_both_author_levels(self):
        for repo_part in ({}, {"repo": "auth"}):
            login = dict(repo_part, author="dan", review_level="full")
            group = dict(repo_part, group="dotnet", review_level="none")
            for rules in ([login, group], [group, login]):
                with self.subTest(repo=bool(repo_part), first=rules[0].get("author") or rules[0]["group"]):
                    cfg = config(rules)
                    settings = api.pr_settings(cfg, repo(cfg, "auth"), "dan")
                    self.assertEqual(settings["review_level"], "full")
                    self.assertEqual(settings["why"]["review_level"], "auth · dan" if repo_part else "dan")

    def test_of_two_of_one_kind_the_later_wins(self):
        cfg = config([{"group": "java", "review_level": "full"}, {"group": "dotnet", "review_level": "comments"}])
        self.assertEqual(api.pr_settings(cfg, repo(cfg, "auth"), "dora")["review_level"], "comments")
        cfg = config([{"group": "dotnet", "review_level": "comments"}, {"group": "java", "review_level": "full"}])
        self.assertEqual(api.pr_settings(cfg, repo(cfg, "auth"), "dora")["review_level"], "full")


class BuiltIn(unittest.TestCase):
    """The switches are the lowest rule of their kind: a repo's Auto review at the bottom of Each repo, the Automatic
    review switch and Settings › Reviews the Everyone rule, the very last. The maintainer (2026-10-08): "the locked
    rules will be at the bottom at lower priority?", then "ok" to mockups/rules-defaults A."""

    def test_the_built_in_rules_sit_last_in_their_group_and_read_as_the_switches_say(self):
        cfg = config([{"repo": "auth", "review_level": "comments"}], off=("auth",), enabled=False, auto_approve=True)
        layers = resolution.matching(cfg, repo(cfg, "auth"), "zed")
        self.assertEqual([layer[3] for layer in layers], [resolution.GLOBAL, resolution.OWN, 0],
                         "the repo's switch below the rule on that repo, Everyone's below all")
        self.assertEqual(rulecheck.said(cfg, layers[1]), "In auth, PRs are reviewed only when you ask")
        self.assertEqual(rulecheck.said(cfg, layers[0]),
                         "PRs are reviewed only when you ask · approval auto · conflicts on · checks on")
        self.assertEqual(rulecheck.said(config(), resolution.matching(config(), repo(config(), "auth"), "zed")[0]),
                         "PRs get Full review · approval manual · conflicts on · checks on")
        self.assertEqual([g["line"] for g in rulecheck.PAGE["groups"]][2:],
                         ["wins over Everyone · the repo switches last", "the fallback"])
        self.assertEqual([value for value, _ in rulecheck.PAGE["levels"]], ["full", "comments", "ask", "none"])
        self.assertEqual(rulecheck.sentence(cfg, {"repo": "auth", "author": "mia", "review_level": "ask"}),
                         "In auth, PRs by mia are reviewed only when you ask")

    def test_a_switch_every_pr_of_its_repo_overrides_says_so(self):
        cfg = config([{"repo": "auth", "review_level": "none"}, {"group": "dotnet", "review_level": "comments"}])
        notes = rulecheck.table(cfg)["builtins"]
        self.assertEqual(notes["repos"], {"api": {"on": "full", "note": ""},
                                          "auth": {"on": "full", "note": "the rules above win for every auth PR"},
                                          "platform": {"on": "full", "note": ""}})
        self.assertEqual(notes["everyone"]["note"], "", "it decides api and platform")
        one = rulecheck.table(config([{"repo": "auth", "review_level": "none"}]))["builtins"]["repos"]["auth"]
        self.assertEqual(one["note"], "the rule above wins for every auth PR")
        mobile = rulecheck.table(config([{"repo": "auth", "group": "mobile", "review_level": "none"}]))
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
                settings = api.pr_settings(cfg, repo(cfg, "auth"), author)
                self.assertEqual((settings["pass_level"], settings[api.AUTO]), want)
        own = config(repos=("auth",), enabled=False)
        own["repos"][0]["review_level"] = "comments"
        settings = api.pr_settings(own, own["repos"][0], "zed")
        self.assertEqual((settings["pass_level"], settings[api.AUTO]), ("comments", False),
                         "a repo's own level never starts reviews while Automatic review is off for all, but stays")
        own["review_level"] = "none"                                         # Settings › Reviews: Not reviewed
        settings = api.pr_settings(own, own["repos"][0], "zed")
        self.assertEqual((settings["pass_level"], settings[api.AUTO]), ("comments", False),
                         "its own level still wins over Everyone's Not reviewed")

    def test_why_a_pr_waits_for_you_to_ask_and_whether_anyone_is_reviewed_by_itself(self):
        cfg = config([{"group": "dotnet", "review_level": "comments"}, {"repo": "platform", "review_level": "ask"}],
                     off=("auth",), enabled=False)
        self.assertEqual([api.auto_off(cfg, repo(cfg, "auth"), "dan"), api.auto_off(cfg, repo(cfg, "auth"), "zed"),
                          api.auto_off(cfg, repo(cfg, "platform"), "zed"), api.auto_off(cfg, repo(cfg, "api"), "zed")],
                         ["", "repo off", "rule", "off"], "the group's rule, the repo's switch, a rule, Everyone's")
        self.assertTrue(api.anyone_on(cfg), "the group's Comments only starts its PRs by itself")
        self.assertFalse(api.anyone_on(config([{"group": "dotnet", "review_level": "ask"}], enabled=False)))
        self.assertFalse(api.anyone_on(config([{"group": "nobody", "review_level": "full"}], groups={"nobody": []},
                                              enabled=False)), "a group with no members reaches nobody")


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
        given = rulecheck.table(cfg)["rules"][1]["defaults"]
        self.assertEqual(given["auto_approve"], {"value": True, "from": '"In auth, PRs by anyone get approval auto"'})
        self.assertEqual(given["suggest_conflicts"], {"value": True, "from": "Settings › Automation"}, "a switch is there")


class Grid(unittest.TestCase):

    def test_each_cell_says_what_a_pr_gets_and_the_rule_that_decided(self):
        cfg = config([{"repo": "platform", "review_level": "none"}, {"group": "dotnet", "review_level": "comments"}],
                     groups={"dotnet": ["dan", "dee"]})
        grid = rulecheck.table(cfg)["grid"]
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
        self.assertEqual([(c["name"], c["members"]) for c in rulecheck.table(cfg)["grid"]["columns"]],
                         [("java", ["ana"]), ("dotnet", ["dan"]), ("dora", ["dora"]), ("zoe", ["zoe"]), ("anyone else", [])])

    def test_only_when_you_ask_where_a_switch_or_a_rule_says_it(self):
        cfg = config(off=("auth",))
        self.assertEqual([row[0]["text"] for row in rulecheck.table(cfg)["grid"]["cells"]],
                         ["Full review", "Only when you ask", "Full review"])
        cfg = config([{"group": "dotnet", "review_level": "comments"}], groups={"dotnet": ["dan"]}, off=("auth",), enabled=False)
        grid = rulecheck.table(cfg)["grid"]
        self.assertEqual([[cell["text"] for cell in row] for row in grid["cells"]],
                         [["Comments only", "Only when you ask"], ["Comments only", "Only when you ask"],
                          ["Comments only", "Only when you ask"]])
        self.assertEqual(grid["cells"][1][1]["decided"], "decided by: In auth, PRs are reviewed only when you ask")

    def test_the_api_gives_the_same_table(self):
        cfg = config([{"group": "dotnet", "review_level": "comments"}])
        self.assertEqual(api.rules_table(cfg), rulecheck.table(cfg), "POST /api/rules/check answers it")
        self.assertIs(api.RULE_PAGE, rulecheck.PAGE, "the page's groups and words")


class Drag(unittest.TestCase):

    def test_a_drag_into_another_group_is_refused_with_its_reason(self):
        self.assertEqual(rulecheck.refused(3, 3), "")
        self.assertEqual(rulecheck.refused(2, 1), "An author's rule always wins over a repo's, wherever it sits: it "
                                                  "stays in Authors or Repo + author.")
        self.assertEqual(rulecheck.refused(3, 2), "A login's rule always wins over a group's, wherever it sits: logins "
                                                  "stay above groups.")
        self.assertIn("it stays in Each repo. Pick an author", rulecheck.refused(1, 4))
        self.assertIn("it stays in Repo + author. Clear its repo", rulecheck.refused(5, 3))
        self.assertTrue(rulecheck.refused(4, 0).startswith("Everyone holds only the built-in rule:"))
        self.assertEqual(rulecheck.PAGE["refused"]["2>1"], rulecheck.refused(2, 1))


if __name__ == "__main__":
    unittest.main()
