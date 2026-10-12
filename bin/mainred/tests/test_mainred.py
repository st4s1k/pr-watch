"""The main-red feature alone, on the test kit: one notification when a repo's main goes red ("api: main went red",
the failing check and when, a click on its page) and one when it is green again ("api: main is green again", how long
it was red), from the cards' mainCi (bin/mainci.py). None for running, no checks, never read, a read that failed, a
run again that fails again, main's first sight or a repo not read this check; never twice. Seconds: no install, no
dashboard, no Chrome."""
import json
import os
import sys
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from mainred import api, turns  # noqa: E402

NOW = "2026-10-08T14:00:00Z"
FAILED_AT = "2026-10-08T14:02:00Z"
PAGE = "https://github.com/acme/api/runs/7"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
UTC = mock.patch.dict(os.environ, {"TZ": "UTC"})


def main(state="green", failing=None, red_since=None, error=None):
    """Main's CI as the cards keep it (mainCi, bin/mainci.py)."""
    return {"state": state, "sha": "ccccccc", "running": 1 if state == "running" else 0, "redSince": red_since,
            "readAt": NOW, "error": error,
            "failing": [{"name": failing, "url": PAGE, "at": FAILED_AT}] if failing else []}


RED = main("red", "build (ubuntu-latest)", red_since=FAILED_AT)


class MainRed(unittest.TestCase):

    def setUp(self):
        self.addCleanup(time.tzset)                       # last: this Mac's zone back
        UTC.start()
        self.addCleanup(UTC.stop)
        time.tzset()

    def kit(self):
        kit = Kit(at=NOW, config={"repos": REPOS}).plug(api)
        self.addCleanup(kit.close)
        return kit

    def checked(self, kit, ci, minutes=5, **more):
        """The notifications of one more check, `minutes` later, with main's CI so (more: a repo not read well)."""
        kit.clock.move(minutes=minutes)
        repo = dict({"name": "api", "repo": "acme/api", "host": "github.com", "branch": "main", "mainCi": ci,
                     "prs": [], "mine": [], "error": None, "stale": False}, **more)
        with open(os.path.join(kit.state_dir, api.CARDS), "w") as out:
            json.dump({"fetchedAt": kit.clock.stamp(), "repos": {"api": repo}}, out)
        told = len(kit.messages)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        return [(note["subtitle"], note["text"]) for note in kit.messages[told:]]

    def seen(self, ci):
        """A kit whose first check saw main so: it tells nothing."""
        kit = self.kit()
        self.assertEqual(self.checked(kit, ci, minutes=0), [], "main's first sight tells nothing")
        return kit

    def test_main_went_red_then_green_again_once_each(self):
        kit = self.seen(main())
        self.assertEqual(self.checked(kit, RED),
                         [("api: main went red", "build (ubuntu-latest) failed on main at 14:02")])
        self.assertEqual({key: kit.messages[0][key] for key in ("url", "group")},
                         {"url": PAGE, "group": "pr-watch-main-api"}, "a click opens the failing check's page")
        self.assertEqual(self.checked(kit, RED), [], "still red: told once")
        self.assertEqual(self.checked(kit, main("running")), [], "a run again: none")
        self.assertEqual(self.checked(kit, RED), [], "a run again that fails again: none")
        self.assertEqual(self.checked(kit, main(), minutes=20), [("api: main is green again", "red for 38 min")])
        self.assertEqual({key: kit.messages[1][key] for key in ("url", "group")},
                         {"url": "https://github.com/acme/api/commits/main", "group": "pr-watch-main-api"},
                         "green again takes the place of its red")
        self.assertEqual(self.checked(kit, main()), [], "still green: none")

    def test_a_first_sight_tells_nothing_and_green_after_it_does(self):
        kit = self.seen(RED)
        self.assertEqual(kit.messages, [])
        self.assertEqual(self.checked(kit, main(), minutes=62), [("api: main is green again", "red for 1 h")])

    def test_running_no_checks_never_read_and_a_failed_read_tell_nothing(self):
        kit = self.seen(main())
        for quiet in (main("running"), main("none"), main("unknown"), main("red", "build", error="HTTP 502")):
            self.assertEqual(self.checked(kit, quiet), [], quiet["state"])
        self.assertEqual(self.checked(kit, RED), [("api: main went red", "build (ubuntu-latest) failed on main at 14:02")])

    def test_main_never_settled_then_red_tells_it_green_does_not(self):
        kit = self.seen(main("none"))
        self.assertEqual(self.checked(kit, main()), [], "green without red before: none")
        kit = self.seen(main("running"))
        self.assertEqual(len(self.checked(kit, RED)), 1, "seen before, never settled: red is a turn")

    def test_a_repo_not_read_this_check_keeps_what_was_settled(self):
        kit = self.seen(RED)
        self.assertEqual(self.checked(kit, main(), stale=True, error="HTTP 502"), [], "not read: no turn")
        self.assertEqual(self.checked(kit, None, error="HTTP 502"), [])
        self.assertEqual(self.checked(kit, main()), [("api: main is green again", "red for 13 min")],
                         "still red as last settled, since its first red")

    def test_a_restart_never_tells_a_turn_twice(self):
        kit = self.seen(main())
        self.assertEqual(len(self.checked(kit, RED)), 1)
        with open(os.path.join(kit.state_dir, api.FILE)) as kept:
            self.assertEqual(json.load(kept), {"api": {"settled": "red", "redSince": FAILED_AT}})
        again = Kit(at=kit.clock.stamp(), config={"repos": REPOS}).plug(api)   # the watcher again, the same folder
        self.addCleanup(again.close)
        again.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(again.messages, [])

    def test_a_check_with_no_failing_check_named_still_tells_red(self):
        kit = self.seen(main())
        self.assertEqual(self.checked(kit, dict(main("red"), failing=[{}])),
                         [("api: main went red", "a check failed on main")])

    def test_a_file_that_cannot_be_written_is_one_record_in_errors_and_tells_nothing(self):
        kit = self.seen(main())
        with mock.patch.object(api.files, "write_json", side_effect=OSError("No space left on device")):
            self.assertEqual(self.checked(kit, RED), [], "not kept: not told, the next check tries again")
        reports = [args for kind, args, _ in kit.reported if kind == "report"]
        self.assertEqual([args[:2] for args in reports], [(api.SOURCE, "error")])
        self.assertEqual(reports[0][2], api.FAILED + ": No space left on device")
        self.assertEqual(len(self.checked(kit, RED)), 1, "the next check tells it")

    def test_a_check_that_failed_before_midnight_says_its_day(self):
        kit = self.seen(main())
        late = main("red", "build", red_since="2026-10-07T23:50:00Z")
        late["failing"][0]["at"] = "2026-10-07T23:50:00Z"
        self.assertEqual(self.checked(kit, late), [("api: main went red", "build failed on main yesterday 23:50")])
        self.assertEqual([turns.told(said) for said in ("14:02", "yesterday 23:50", "Sat 14:41", "26 Sept 14:41")],
                         ["at 14:02", "yesterday 23:50", "on Sat 14:41", "on 26 Sept 14:41"], "after a watcher off for days")


if __name__ == "__main__":
    unittest.main()
