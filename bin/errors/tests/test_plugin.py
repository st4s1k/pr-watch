"""The errors feature on the test kit (tests/kit.py): what it hooks, what a report writes and announces, the check
point's "works again", its routes and its settings. Seconds: no install, no dashboard, no watcher, no other feature.
Its older tests, which start the dashboard and the watcher, are tests/test_errors.py."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api, history  # noqa: E402
from kit import Kit  # noqa: E402

FAILED = "web watch failed: gh pr list: timed out after 30 s"
AGAIN = "web watch failed: gh pr list: timed out after 45 s"       # the same error: its numbers left out of its key


class Plugin(unittest.TestCase):

    def kit(self, **config):
        kit = Kit(config=config).plug(api)
        self.addCleanup(kit.close)
        return kit

    def test_it_hooks_errors_check_routes_and_settings(self):
        kit = self.kit()
        self.assertEqual({point: len(hooks) for point, hooks in kit.hooks.items()},
                         {"check": 1, "pr.changed": 0, "card.parts": 0, "routes": 1, "settings": 1,
                          "save.compare": 0, "save.done": 0, "errors": 2, "errors.held": 0,
                          "report.filed": 0, "pass.start": 0, "check.start": 0})
        self.assertEqual(sorted(kit.routes()), [("GET", "/api/errors"), ("POST", "/api/errors/acknowledge"),
                                                ("POST", "/api/page-error")])
        self.assertEqual(kit.settings(), {"errors": {"still_failing_minutes": 30}})

    def test_a_report_is_one_record_and_a_repeat_counts_it_up(self):
        kit = self.kit()
        first = kit.report("watcher", "error", FAILED, repo="web")
        kit.clock.move(minutes=1)
        second = kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual((first["new"], first["count"], second["new"], second["count"]), (True, 1, False, 2))
        self.assertEqual(second["message"], AGAIN, "the newest message kept")
        self.assertEqual(kit.files(), ["errors-history.log", "errors.log", "errors.log.lock"])
        [record] = api.read_errors(kit.state_dir)
        self.assertEqual((record["firstSeen"], record["lastSeen"]), ("2026-10-06T10:00:00Z", "2026-10-06T10:01:00Z"))
        self.assertEqual([kind for kind, _, _ in kit.reported], ["report", "report"], "the host saw both")

    def test_a_token_never_reaches_errors_log(self):
        kit = self.kit()
        kit.report("updates", "error", "gh failed with ghp_" + "a" * 36, detail="Authorization: token ghp_" + "b" * 36)
        for name in ("errors.log", "errors-history.log"):
            with self.subTest(file=name), open(os.path.join(kit.state_dir, name)) as log:
                written = log.read()
                self.assertNotIn("ghp_", written)
                self.assertIn("<secret>", written)

    def history(self, kit, older=False):
        with open(api.history_path(kit.state_dir, older=older)) as log:
            return [json.loads(line) for line in log]

    def test_each_occurrence_is_one_line_of_the_error_history(self):
        """The maintainer: "add an error log to the logs then as well". errors.log keeps one record per error;
        errors-history.log every time it happened, in time order, with its own message and repo."""
        kit = self.kit()
        first = kit.report("watcher", "error", FAILED, repo="web", detail="Traceback: one")
        kit.clock.move(minutes=1)
        kit.report("watcher", "error", AGAIN, repo="web")
        kit.clock.move(minutes=1)
        third = kit.report("updates", "warning", "The update check failed")
        self.assertEqual(len(api.read_errors(kit.state_dir)), 2, "the tracker: one record per error")
        self.assertEqual(self.history(kit), [
            {"at": "2026-10-06T10:00:00Z", "id": first["id"], "source": "watcher", "severity": "error", "repo": "web",
             "message": FAILED, "detail": "Traceback: one"},
            {"at": "2026-10-06T10:01:00Z", "id": first["id"], "source": "watcher", "severity": "error", "repo": "web",
             "message": AGAIN, "detail": None},
            {"at": "2026-10-06T10:02:00Z", "id": third["id"], "source": "updates",
             "severity": "warning", "repo": None, "message": "The update check failed", "detail": None}])
        self.assertEqual(oct(os.stat(api.history_path(kit.state_dir)).st_mode & 0o777), "0o600", "as errors.log")

    def test_the_error_history_moves_aside_past_its_size_keeping_one_older_file(self):
        kit = self.kit()
        self.addCleanup(setattr, history, "HISTORY_MAX", history.HISTORY_MAX)
        kit.report("watcher", "error", "first")
        history.HISTORY_MAX = os.path.getsize(api.history_path(kit.state_dir)) + 50   # the next one goes over
        kit.report("watcher", "error", "second")
        self.assertEqual(([e["message"] for e in self.history(kit, older=True)], [e["message"] for e in self.history(kit)]),
                         (["first"], ["second"]))
        kit.report("watcher", "error", "third " + "x" * 60)
        self.assertEqual(([e["message"] for e in self.history(kit, older=True)], [e["message"][:5] for e in self.history(kit)]),
                         (["second"], ["third"]), "one older file: it is replaced")
        self.assertNotIn("errors-history.log.2", kit.files())

    def test_an_error_is_announced_once_then_still_failing_after_its_minutes(self):
        kit = self.kit()
        record = kit.report("watcher", "error", FAILED, repo="web")
        kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual(kit.messages, [{"text": FAILED, "url": None, "card": None, "group": f"pr-watch-error-{record['id']}",
                                         "subtitle": "Error · watcher", "critical": False,
                                         "at": kit.clock()}], "one notification for the stretch")
        kit.clock.move(minutes=31)
        kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual(len(kit.messages), 2)
        self.assertTrue(kit.messages[1]["text"].startswith("Still failing since "), kit.messages[1])
        self.assertTrue(kit.messages[1]["text"].endswith(": " + AGAIN), kit.messages[1])

    def test_its_minutes_come_from_the_config(self):
        kit = self.kit(errors={"still_failing_minutes": 0})
        kit.report("watcher", "error", FAILED, repo="web")
        kit.clock.move(minutes=45)                     # past 30, within the hour a stretch lasts
        kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual(len(kit.messages), 1, "0: never again while it goes on")

    def test_a_warning_is_recorded_and_not_announced_a_critical_one_asks_for_a_critical_notification(self):
        kit = self.kit()
        kit.report("state", "warning", "health.json was broken and was started again")
        self.assertEqual(kit.messages, [])
        kit.report("health", "critical", "The state folder cannot be written")
        self.assertEqual([(message["text"], message["critical"]) for message in kit.messages],
                         [("The state folder cannot be written", True)])

    def test_after_a_check_an_error_that_stayed_fixed_10_min_works_again(self):
        kit = self.kit()
        kit.report("watcher", "error", FAILED, repo="web")
        kit.clock.move(minutes=1)
        kit.recovered("watcher", FAILED, repo="web")
        kit.clock.move(minutes=5)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(kit.messages), 1, "not yet: it may come back in the same stretch")
        kit.clock.move(minutes=6)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual([(message["text"], message["subtitle"]) for message in kit.messages[1:]],
                         [("web watch works again", "Recovered · watcher")])
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(kit.messages), 2, "said once")

    def test_the_errors_panel_lists_newest_first_and_acknowledges(self):
        kit = self.kit()
        older = kit.report("watcher", "error", FAILED, repo="web")
        kit.clock.move(minutes=1)
        newer = kit.report("updates", "warning", "The update check failed")
        routes = kit.routes()
        status, listed = routes["GET", "/api/errors"]({}, kit.state_dir)
        self.assertEqual((status, [record["id"] for record in listed["errors"]]), (200, [newer["id"], older["id"]]))
        self.assertEqual(listed["summary"], {"open": 2, "worst": "error"})
        self.assertIn("first seen 2026-10-06T10:00:00Z", listed["errors"][1]["text"], "its text for Copy details")
        acknowledge = routes["POST", "/api/errors/acknowledge"]
        self.assertEqual(acknowledge({"ids": "x"}, kit.state_dir)[0], 400)
        status, answer = acknowledge({"ids": [older["id"]]}, kit.state_dir)
        self.assertEqual((status, answer["message"], answer["summary"]), (200, "Acknowledged 1 error",
                                                                          {"open": 1, "worst": "warning"}))
        self.assertEqual(acknowledge({"all": True}, kit.state_dir)[1]["message"], "Acknowledged 1 error")
        self.assertEqual(acknowledge({"all": True}, kit.state_dir)[1]["message"], "Nothing to acknowledge")
        self.assertEqual(answer["path"], os.path.join(kit.state_dir, "errors.log"))

    def test_not_registered_nothing_is_written(self):
        kit = Kit()
        self.addCleanup(kit.close)
        self.assertIsNone(kit.report("watcher", "error", FAILED))
        self.assertEqual((kit.files(), kit.messages, len(kit.reported)), ([], [], 1), "a feature off: not registered")


if __name__ == "__main__":
    unittest.main()
