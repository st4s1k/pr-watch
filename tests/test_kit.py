"""The host (bin/core/host.py), core's fakes (bin/core/fakes.py), the test kit (tests/kit.py), and the app's own host
(prwatch.HOST): the hook points, their contracts and what each fake keeps. No process started."""
import json
import os
import sys
import unittest
from datetime import datetime, timezone
from types import SimpleNamespace
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import fakes, files, github, host, jira  # noqa: E402
from kit import Kit  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402

AT = "2026-10-06T10:00:00Z"


def bare(**services):
    return host.Host(**dict(dict.fromkeys(("clock", "config", "notify", "github", "log")), **services))


class Host(unittest.TestCase):

    def test_the_hook_points_are_the_written_ones(self):
        self.assertEqual(sorted(host.POINTS), ["card.parts", "check", "errors", "errors.held", "pass.start",
                                               "pr.changed", "report.filed", "routes", "save.compare", "save.done", "settings"])
        with self.assertRaisesRegex(KeyError, "no hook point 'cards'"):
            bare().on("cards", print)
        with self.assertRaisesRegex(KeyError, "the points are check, pr.changed"):
            bare().fire("cards")

    def test_a_plugin_offers_its_points_named_after_it(self):
        found = bare().plug(SimpleNamespace(__name__="shop.api", POINTS={"shop.sold": "an item sold"}))
        found.on("shop.sold", lambda item: item * 2)
        self.assertEqual(found.fire("shop.sold", 4), [8])
        for name in ("sold", "cart.sold"):
            with self.assertRaisesRegex(ValueError, name):
                bare().offer(SimpleNamespace(__name__="shop.api", POINTS={name: ""}))
        with self.assertRaisesRegex(ValueError, "shop.sold"):
            found.offer(SimpleNamespace(__name__="shop.api", POINTS={"shop.sold": ""}))

    def test_plugins_plug_in_need_order_and_one_whose_need_is_off_is_skipped(self):
        order = []

        def stub(name, *needs):
            return SimpleNamespace(__name__=f"{name}.api", NEEDS=needs, register=lambda host: order.append(name))
        base, addon, sub = stub("base"), stub("addon", "base"), stub("sub", "addon")
        bare().plug(sub, addon, base)
        self.assertEqual(order, ["base", "addon", "sub"])
        order.clear()
        bare().plug(addon)
        self.assertEqual(order, [], "its need is not plugged: skipped")
        bare().offer(base).plug(addon)
        self.assertEqual(order, ["addon"])
        order.clear()
        bare().plug(base, base)
        self.assertEqual(order, ["base"], "plugged once")

    def test_a_point_runs_its_hooks_in_order_and_gives_back_what_each_gave(self):
        found = bare()
        found.on("card.parts", lambda config, repo, pr: [f"{repo} #{pr}"])
        found.on("card.parts", lambda config, repo, pr: [])
        self.assertEqual(found.fire("card.parts", {}, "web", 77), [["web #77"], []])
        self.assertEqual(found.fire("pr.changed", {}, "web", 77, None), [], "no hook: nothing")

    def test_routes_and_settings_are_one_table_and_two_features_may_not_give_one_key(self):
        found = bare()
        found.on("routes", lambda: {("GET", "/api/a"): print})
        found.on("routes", lambda: {("GET", "/api/b"): print})
        found.on("settings", lambda: {"a": {"x": 1}})
        self.assertEqual(sorted(found.routes()), [("GET", "/api/a"), ("GET", "/api/b")])
        self.assertEqual(found.settings(), {"a": {"x": 1}})
        found.on("routes", lambda: {("GET", "/api/a"): print})
        with self.assertRaisesRegex(ValueError, r"two features give \[\('GET', '/api/a'\)\] to routes"):
            found.routes()

    def test_a_report_gives_the_first_record_a_hook_wrote(self):
        found, heard = bare(), []
        found.on("errors", lambda kind, *args, **fields: heard.append((kind, args, fields)))
        self.assertIsNone(found.report("watcher", "error", "x"), "no feature took it")
        found.on("errors", lambda kind, *args, **fields: {"id": "1"} if kind == "report" else None)
        self.assertEqual(found.report("watcher", "error", "x", repo="web"), {"id": "1"})
        found.recovered("watcher", "x", repo="web")
        self.assertEqual(heard, [("report", ("watcher", "error", "x"), {}),
                                 ("report", ("watcher", "error", "x"), {"repo": "web"}),
                                 ("recovered", ("watcher", "x"), {"repo": "web"})])


class Fakes(unittest.TestCase):

    def test_the_clock_moves_only_when_told(self):
        clock = fakes.Clock(AT)
        self.assertEqual((clock(), clock()), (datetime(2026, 10, 6, 10, tzinfo=timezone.utc),) * 2)
        clock.move(minutes=11)
        self.assertEqual(clock.stamp(), "2026-10-06T10:11:00Z")

    def test_github_answers_the_longest_start_of_a_call_and_keeps_every_call(self):
        gh = fakes.GitHub({("pr", "view"): {"number": 0}, ("pr", "view", "77"): {"number": 77},
                           ("api", "user", "--jq", ".login"): "octo", ("pr", "merge"): RuntimeError("HTTP 405")})
        self.assertEqual(gh.gh("github.com", "pr", "view", 77, "--json", "number"), {"number": 77})
        self.assertEqual(gh.gh("github.com", "pr", "view", "78"), {"number": 0})
        self.assertEqual(gh.gh_text("github.com", "api", "user", "--jq", ".login"), "octo")
        self.assertEqual(gh.gh_text("github.com", "pr", "view", "77"), '{"number": 77}')
        with self.assertRaisesRegex(RuntimeError, "HTTP 405"):
            gh.gh("github.com", "pr", "merge", "77")
        with self.assertRaisesRegex(RuntimeError, "gh pr close: the fake GitHub has no answer for pr close 77"):
            gh.gh("ghe.example.com", "pr", "close", "77", payload="x")
        self.assertEqual(gh.calls[0], ("github.com", ("pr", "view", "77", "--json", "number"), None))
        self.assertEqual(gh.calls[-1], ("ghe.example.com", ("pr", "close", "77"), "x"))
        self.assertEqual(len(gh.calls), 6)


    def test_jira_answers_a_path_and_keeps_every_call(self):
        pages = fakes.Jira({"/rest/api/3/field": [{"id": "summary"}], "/rest/api/3/search/jql": lambda body: {"got": body},
                            "/rest/api/3/myself": jira.Refused(401, "HTTP 401")})
        self.assertEqual(pages.call("https://a.atlassian.net", "/rest/api/3/field?expand=all"), [{"id": "summary"}])
        self.assertEqual(pages.call("https://a.atlassian.net", "/rest/api/3/search/jql", {"jql": "x"}), {"got": {"jql": "x"}})
        with self.assertRaises(jira.Refused):
            pages.call("https://a.atlassian.net", "/rest/api/3/myself")
        with self.assertRaisesRegex(jira.Failed, "the fake Jira has none for /rest/api/3/issue"):
            pages.call("https://a.atlassian.net", "/rest/api/3/issue")
        self.assertEqual(pages.calls[1], ("https://a.atlassian.net", "/rest/api/3/search/jql", {"jql": "x"}))
        self.assertEqual((pages.login("https://a.atlassian.net"), pages.login("")), (("me@example.com", "token"), None))
        self.assertIsNone(fakes.Jira(signed=None).login("https://a.atlassian.net"), "no login saved")
        kit = Kit()
        self.addCleanup(kit.close)
        self.assertIsInstance(kit.jira, fakes.Jira, "the kit's own, with a login and no answers")


class TheKit(unittest.TestCase):

    def test_a_feature_plugged_in_gets_the_kit_and_its_fakes(self):
        kit = Kit(config={"notifications": False}, answers={("pr", "view"): {"number": 77}})
        self.addCleanup(kit.close)
        seen = []

        class Feature:
            @staticmethod
            def register(found):
                seen.append(found)
                found.on("check", lambda config, state_dir, at: found.notify(config, f"checked {at}", critical=True))
        self.assertIs(kit.plug(Feature), kit)
        self.assertEqual(seen, [kit])
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(kit.messages, [{"text": f"checked {AT}", "url": None, "card": None, "group": None,
                                         "subtitle": None, "critical": True, "at": None}])
        self.assertEqual(kit.config(), {"title": "PR watch", "state_dir": kit.state_dir, "notifications": False})
        self.assertEqual(kit.github.gh("github.com", "pr", "view", "77"), {"number": 77})
        kit.log(kit.state_dir, "web PR 77: approved")
        self.assertEqual(kit.lines, ["web PR 77: approved"])

    def test_its_state_folder_lists_what_was_written_and_goes_with_close(self):
        kit = Kit()
        os.makedirs(os.path.join(kit.state_dir, "review"))
        for name in ("review/web.json", "errors.log"):
            with open(os.path.join(kit.state_dir, name), "w") as out:
                out.write("{}")
        self.assertEqual(kit.files(), ["errors.log", "review/web.json"])
        kit.close()
        self.assertFalse(os.path.exists(kit.folder))

    def test_a_file_of_entries_by_key_reads_its_objects_and_drops_keys(self):
        kit = Kit()
        self.addCleanup(kit.close)
        path = os.path.join(kit.state_dir, "talk.json")
        self.assertEqual(files.read_tables(path), {}, "no file: nothing")
        files.write_json(path, {"api#1": {"log": []}, "api#2": {"log": []}, "odd": 3})
        self.assertEqual(set(files.read_tables(path)), {"api#1", "api#2"}, "a value that is no object is left out")
        self.assertEqual(files.drop_keys(path, ["api#1", "web#9"]), ["api#1"])
        self.assertEqual(set(files.read_tables(path)), {"api#2"})
        self.assertEqual(files.drop_keys(os.path.join(kit.state_dir, "none.json"), ["api#2"]), [])
        files.write_json(path, {"api#1": {"T1": "done", "T2": "done"}, "api#2": {"T3": "done"}})
        files.keep_only(path, {"api#1": {"T2"}})
        self.assertEqual(files.read_tables(path), {"api#1": {"T2": "done"}}, "only the ids still wanted; an empty key goes")


class TheAppsHost(unittest.TestCase):
    """prwatch.HOST: the errors feature plugged in, its config read by the settings feature (bin/settings/), core's
    GitHub given its kept answers, and the notification rule every part keeps."""

    def test_the_errors_feature_is_plugged_in(self):
        self.assertEqual(sorted(prwatch.HOST.routes()), [
            ("GET", "/api/errors"), ("GET", "/api/usage"), ("GET", "/api/whatsnew"), ("POST", "/api/errors/acknowledge"),
            ("POST", "/api/merged/branch"), ("POST", "/api/merged/branches"), ("POST", "/api/merged/clear"),
            ("POST", "/api/merged/remove"), ("POST", "/api/page-error"), ("POST", "/api/rules/check"),
            ("POST", "/api/teamcomments/mark"), ("POST", "/api/teamcomments/post"), ("POST", "/api/usage/mine"),
            ("POST", "/api/waits/after/clear"), ("POST", "/api/waits/clear"), ("POST", "/api/waits/set")],
            "each feature's addresses: the errors feature's (a page that could not start too), What's new, Merged's, "
            "the rules' check, usage's, team comments' and wait marks'")
        self.assertEqual(prwatch.HOST.settings(), {
            "errors": {"still_failing_minutes": 30}, "auto_merge": {"on": False, "method": "squash"},
            "usage": {"read": False, "week": None, "window": None, "stop_week": None, "stop_window": None,
                      "resume": False, "gap": None},
            "tickets": {"auto_plan": False, "auto_build": False, "auto_full": False, "at_once": 1,
                        "testing_statuses": "", "ask_reviewers": True, "finish_in_jira": True,
                        "remind_hours": 4,
                        "jira_moves": {"start": {"status": "In Progress", "how": "auto"},
                                       "pr": {"status": "Pending", "how": "auto"},
                                       "merge": {"status": "Closed", "how": "auto"},
                                       "story": {"status": "Ready to Test", "how": "ask"}}}},
            "each feature's block of config.json: the errors feature's, Merge's, the usage gate's and My tickets' flow")
        self.assertEqual(prwatch.report, prwatch.HOST.report, "prwatch.report goes through the errors point")
        self.assertIs(github.KEPT, prwatch.kept_answers)
        self.assertIs(prwatch.gh_run, github.gh_run, "one place starts gh")
        self.assertIs(prwatch.HOST.jira, jira, "one place reaches Jira")
        self.assertIn("tickets", [feature.__name__.split(".")[0] for feature in prwatch.FEATURES], "My tickets reads at a check")

    def test_save_on_this_host_tells_the_reviews(self):
        theirs = [[hook for hook in prwatch.HOST.hooked(point) if hook.__module__.split(".")[0] == "reviews"]
                  for point in ("save.compare", "save.done")]       # other features hook save.done too
        self.assertEqual([len(hooks) for hooks in theirs], [1, 1],
                         "the reviews compare their kinds as sessions read them, and drop what a switch off stops")
        self.assertIs(prwatch.HOST.hooked("save.compare")[0], reviews.models_as_read)

    def test_this_host_offers_rebase_done_and_plugs_each_feature_once(self):
        self.assertIn("rebase.done", prwatch.HOST.points)
        self.assertEqual(len(prwatch.FEATURES), len({prwatch.HOST.name_of(f) for f in prwatch.FEATURES}))

    def test_the_config_is_the_settings_feature_s_read_on_this_host(self):
        state = Kit()                                  # only for its folder
        self.addCleanup(state.close)
        path = os.path.join(state.folder, "config.json")
        with open(path, "w") as out:
            json.dump({"me": "octo", "repos": [{"repo": "acme/api"}], "errors": {"still_failing_minutes": None}}, out)
        with mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": path}):
            for read in (prwatch.HOST.config(), prwatch.load(), prwatch.settings_or_defaults()):
                self.assertEqual((read["me"], read["errors"], read["auto_merge"]["method"]),
                                 ("octo", {"still_failing_minutes": 30}, "squash"), "each feature's block filled in")
            self.assertIsNone(prwatch.config_broken())
        self.assertEqual(prwatch.expand({"me": "octo"})["auto_merge"], {"on": False, "method": "squash"},
                         "prwatch's names of bin/settings/ read on the app's host")

    def test_the_notification_rule(self):
        state = Kit()                                  # only for its folder
        self.addCleanup(state.close)
        config = {"state_dir": state.state_dir, "notifications": True,
                  "working_hours": {"on": True, "from": "08:00", "to": "19:00"}}
        noon, night = (datetime(2026, 10, 6, hour).astimezone() for hour in (12, 23))
        sent = []
        with mock.patch.object(prwatch, "notify", side_effect=lambda config, text, **how: sent.append(text) or "log"):
            prwatch.notify_by_rule(config, "a", at=noon)
            prwatch.notify_by_rule(config, "b", at=night)
            prwatch.notify_by_rule(config, "c", at=night, critical=True)
            prwatch.notify_by_rule(dict(config, notifications=False), "d", at=noon)
            prwatch.notify_by_rule(dict(config, notifications=False), "e", at=noon, critical=True)
            prwatch.set_off(config)
            prwatch.notify_by_rule(config, "f", at=noon, critical=True)
        self.assertEqual(sent, ["a", "c", "e"], "after hours or switched off: only a critical one; shut down: none")


if __name__ == "__main__":
    unittest.main()
