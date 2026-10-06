"""The errors feature on the test kit (tests/kit.py): what it hooks, what a report writes and announces, the check
point's "works again", its routes and its settings. Seconds: no install, no dashboard, no watcher, no other feature.
Its older tests, which start the dashboard and the watcher, are tests/test_errors.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api  # noqa: E402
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
                         {"check": 1, "pr.changed": 0, "card.parts": 0, "routes": 1, "settings": 1, "errors": 2})
        self.assertEqual(sorted(kit.routes()), [("GET", "/api/errors"), ("POST", "/api/errors/acknowledge")])
        self.assertEqual(kit.settings(), {"errors": {"still_failing_minutes": 30}})

    def test_a_report_is_one_record_and_a_repeat_counts_it_up(self):
        kit = self.kit()
        first = kit.report("watcher", "error", FAILED, repo="web")
        kit.clock.move(minutes=1)
        second = kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual((first["new"], first["count"], second["new"], second["count"]), (True, 1, False, 2))
        self.assertEqual(second["message"], AGAIN, "the newest message kept")
        self.assertEqual(kit.files(), ["errors.log", "errors.log.lock"])
        [record] = api.read_errors(kit.state_dir)
        self.assertEqual((record["firstSeen"], record["lastSeen"]), ("2026-10-06T10:00:00Z", "2026-10-06T10:01:00Z"))
        self.assertEqual([kind for kind, _, _ in kit.reported], ["report", "report"], "the host saw both")

    def test_a_token_never_reaches_errors_log(self):
        kit = self.kit()
        kit.report("updates", "error", "gh failed with ghp_" + "a" * 36, detail="Authorization: token ghp_" + "b" * 36)
        with open(os.path.join(kit.state_dir, "errors.log")) as log:
            written = log.read()
        self.assertNotIn("ghp_", written)
        self.assertIn("<secret>", written)

    def test_an_error_is_announced_once_then_still_failing_after_its_minutes(self):
        kit = self.kit()
        record = kit.report("watcher", "error", FAILED, repo="web")
        kit.report("watcher", "error", AGAIN, repo="web")
        self.assertEqual(kit.messages, [{"text": FAILED, "url": None, "group": f"pr-watch-error-{record['id']}",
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
