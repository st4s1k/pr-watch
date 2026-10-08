"""The pulse feature alone, on the test kit: at each check, what moved since the last one goes to pulse.log, once per
move (new, pushed, reviewed, approved, merged, closed, red, green; your PRs too), never to events.log; a merge seen
after a restart is written once; lines older than 14 days go; the page's one read (summary) gives today's lines and
the counts since a time. Seconds: no install, no dashboard, no Chrome."""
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
from core import clock  # noqa: E402
from kit import Kit  # noqa: E402
from pulse import api  # noqa: E402
from pulse import record  # noqa: E402

NOW = "2026-10-08T12:30:00Z"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
FATE = "{state: .state, by: .closed_by.login, merged: .pull_request.merged_at}"


def fate(number):
    """The words of the read of one gone PR's fate."""
    return ("api", f"repos/acme/api/issues/{number}", "--jq", FATE)


def merged(by):
    return {"state": "closed", "by": by, "merged": "2026-10-08T12:20:00Z"}


def said(commit, at="2026-10-08T10:00:00Z"):
    """A person's verdict of one kind as the cards keep it (pulse.api.verdicts): its commit and when."""
    return {"commit": commit, "at": at}


def ci(state="green", failing=None):
    return {"state": state, "running": 0, "redAt": None,
            "failing": [{"name": failing, "required": True, "url": None, "at": None}] if failing else []}


def pr(number, author="lena", head="aaaaaaa", state="green", failing=None, verdicts=None):
    """Someone's PR as the cards keep it (bin/cardread.py), with only what the pulse reads."""
    return {"number": number, "author": author, "head": head, "ci": ci(state, failing), "verdicts": verdicts or {}}


def yours(number, head="a" * 40, state="green", failing=None, verdicts=None):
    """A PR of yours as the cards keep it: no author (it is "me"), the whole head."""
    return {"number": number, "head": head, "ci": ci(state, failing), "verdicts": verdicts or {}}


class Pulse(unittest.TestCase):

    def kit(self, answers=None):
        kit = Kit(at=NOW, config={"repos": REPOS}, answers=answers).plug(api)
        self.addCleanup(kit.close)
        return kit

    def cards(self, kit, prs=(), mine=(), **more):
        """The cards' file as the check writes it, the api repo's cards read well this check (more: a failed one)."""
        repo = dict({"name": "api", "prs": list(prs), "mine": list(mine), "error": None, "stale": False}, **more)
        with open(os.path.join(kit.state_dir, record.CARDS), "w") as out:
            json.dump({"fetchedAt": kit.clock.stamp(), "repos": {"api": repo}}, out)

    def check(self, kit, state_dir=None):
        kit.fire("check", kit.config(), state_dir or kit.state_dir, kit.clock.stamp())

    def lines(self, state_dir):
        """(kind, PR, who) of each line of pulse.log, oldest first."""
        path = os.path.join(state_dir, api.LOG)
        if not os.path.exists(path):
            return []
        with open(path) as log:
            return [(line["kind"], line["pr"], line["who"]) for line in map(json.loads, log)]

    def seen(self, kit, prs=(), mine=()):
        """A kit whose first check saw these cards (it writes no line)."""
        self.cards(kit, prs, mine)
        self.check(kit)
        return kit

    def test_the_first_check_writes_no_line_what_it_finds_was_there_before(self):
        kit = self.kit()
        self.seen(kit, [pr(1, state="red", failing="build", verdicts={"sam": {"approved": said("aaaaaaa")}})],
                  [yours(2)])
        self.assertEqual(self.lines(kit.state_dir), [])
        self.assertIn(os.path.join(api.FOLDER, "seen.json"), kit.files())

    def test_each_move_is_written_once_not_at_every_check(self):
        kit = self.seen(self.kit(), [pr(1)], [yours(2)])
        kit.clock.move(minutes=5)
        approved = {"me": {"approved": said("bbbbbbb")}, "sam": {"reviewed": said("aaaaaaa")}}
        moved = ([pr(1, head="bbbbbbb", verdicts=approved), pr(3, author="ion")],
                 [yours(2, state="red", failing="build", verdicts={"lena": {"approved": said("aaaaaaa")}})])
        self.cards(kit, *moved)
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [
            ("pushed", 1, "lena"), ("approved", 1, "me"), ("reviewed", 1, "sam"), ("new", 3, "ion"),
            ("approved", 2, "lena"), ("red", 2, None)])
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertEqual(len(self.lines(kit.state_dir)), 6, "the same cards again: no move")
        kit.clock.move(minutes=5)
        moved[1][0]["ci"] = ci("running")                 # a run again: no move, still red as last settled
        self.cards(kit, *moved)
        self.check(kit)
        moved[1][0]["ci"] = ci("green")
        self.cards(kit, *moved)
        self.check(kit)
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir)[6:], [("green", 2, None)])

    def test_a_line_says_when_who_whether_yours_and_the_red_check(self):
        kit = self.seen(self.kit(), [], [yours(2)])
        kit.clock.move(minutes=5)
        self.cards(kit, [], [yours(2, state="red", failing="build")])
        self.check(kit)
        with open(os.path.join(kit.state_dir, api.LOG)) as log:
            self.assertEqual(json.loads(log.readline()), {"at": "2026-10-08T12:35:00Z", "repo": "api", "pr": 2,
                                                          "kind": "red", "who": None, "mine": True, "check": "build"})

    def test_a_second_review_of_the_same_kind_on_the_same_commit_is_no_move(self):
        kit = self.seen(self.kit(), [pr(1, verdicts={"sam": {"reviewed": said("aaaaaaa")}})])
        self.cards(kit, [pr(1, verdicts={"sam": {"reviewed": said("aaaaaaa"), "approved": said("aaaaaaa")}})])
        self.check(kit)
        self.cards(kit, [pr(1, verdicts={"sam": {"reviewed": said("aaaaaaa"), "approved": said("aaaaaaa")}})])
        self.check(kit)
        again = {"sam": {"reviewed": said("aaaaaaa"), "approved": said("bbbbbbb", "2026-10-08T11:00:00Z")}}
        self.cards(kit, [pr(1, head="bbbbbbb", verdicts=again)])
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [("approved", 1, "sam"), ("pushed", 1, "lena"),
                                                     ("approved", 1, "sam")])

    def test_a_dismissed_review_is_no_move(self):
        earlier, later = said("aaaaaaa"), said("bbbbbbb", "2026-10-08T11:00:00Z")
        kit = self.seen(self.kit(), [pr(1, head="bbbbbbb", verdicts={"sam": {"reviewed": later}})])
        self.cards(kit, [pr(1, head="bbbbbbb", verdicts={"sam": {"reviewed": earlier}})])   # the later one dismissed
        self.check(kit)
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [])

    def test_merged_and_closed_are_read_once_and_written_once(self):
        kit = self.seen(self.kit({fate(1): merged("sam"), fate(2): {"state": "closed", "by": "lena", "merged": None}}),
                        [pr(1), pr(2)])
        self.cards(kit)
        self.check(kit)
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [("merged", 1, "sam"), ("closed", 2, "lena")])
        self.assertEqual([words for _, words, _ in kit.github.calls], [fate(1), fate(2)], "one read each")

    def test_a_merge_seen_after_a_restart_is_written_once(self):
        kit = self.seen(self.kit(), [], [yours(5)])
        again = self.kit({fate(5): RuntimeError("gh: Could not resolve host: api.github.com")})
        again.clock.move(hours=10)                        # the Mac was off; the PR merged meanwhile
        self.cards(kit)
        self.check(again, kit.state_dir)
        self.assertEqual(self.lines(kit.state_dir), [], "its fate not read yet: it waits")
        again.github.answers[fate(5)] = merged("sam")
        self.check(again, kit.state_dir)
        self.check(again, kit.state_dir)
        self.assertEqual(self.lines(kit.state_dir), [("merged", 5, "sam")])
        with open(os.path.join(kit.state_dir, api.LOG)) as log:
            self.assertTrue(json.loads(log.readline())["mine"], "yours")

    def test_a_repo_whose_read_failed_this_check_writes_no_line(self):
        kit = self.seen(self.kit(), [pr(1), pr(2)])
        self.cards(kit, [], [], error="HTTP 502", stale=True)  # the check could not read it: no cards
        self.check(kit)
        self.cards(kit, [pr(1), pr(2)])
        self.check(kit)
        self.assertEqual((self.lines(kit.state_dir), kit.github.calls), ([], []))

    def test_a_pr_the_list_missed_that_is_still_open_is_no_move_and_no_new_pr_when_back(self):
        kit = self.seen(self.kit({fate(1): {"state": "open", "by": None, "merged": None}}), [pr(1)])
        self.cards(kit)
        self.check(kit)
        self.cards(kit, [pr(1)])
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [])

    def test_a_pr_the_list_misses_at_every_check_is_read_again_once_a_day(self):
        kit = self.seen(self.kit({fate(1): {"state": "open", "by": None, "merged": None}}), [pr(1)])
        self.cards(kit)                                   # a list at its limit leaves the oldest out, check after check
        self.check(kit)
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertEqual(len(kit.github.calls), 1, "read open: not again at the next check")
        kit.clock.move(hours=25)
        self.check(kit)
        self.assertEqual((len(kit.github.calls), self.lines(kit.state_dir)), (2, []))

    def test_a_gone_pr_listed_again_before_its_fate_read_is_no_new_pr(self):
        kit = self.seen(self.kit({fate(1): RuntimeError("HTTP 502: Bad Gateway")}), [pr(1)])
        self.cards(kit)
        self.check(kit)
        self.cards(kit, [pr(1)])
        self.check(kit)
        self.assertEqual((self.lines(kit.state_dir), len(kit.github.calls)), ([], 1))

    def test_20_fates_are_read_per_check_the_others_at_the_next(self):
        kit = self.seen(self.kit({("api",): merged("sam")}), [pr(number) for number in range(1, 23)])
        self.cards(kit)
        self.check(kit)
        self.assertEqual(len(self.lines(kit.state_dir)), 20)
        self.check(kit)
        self.assertEqual([number for _, number, _ in self.lines(kit.state_dir)], list(range(1, 23)))
        self.assertEqual(len(kit.github.calls), 22, "each read once")

    def test_a_repo_added_to_the_config_writes_no_line_at_its_first_check(self):
        kit = self.seen(self.kit(), [pr(1)])
        kit.settings_now["repos"] = REPOS + [{"name": "web", "repo": "acme/web", "host": "github.com", "me": "me"}]
        with open(os.path.join(kit.state_dir, record.CARDS), "w") as out:
            json.dump({"repos": {"api": {"prs": [pr(1)], "mine": []}, "web": {"prs": [pr(7)], "mine": []}}}, out)
        self.check(kit)
        self.assertEqual(self.lines(kit.state_dir), [])

    def test_a_gone_pr_whose_fate_does_not_read_for_a_day_is_let_go(self):
        kit = self.seen(self.kit({fate(1): RuntimeError("HTTP 404: Not Found")}), [pr(1)])
        self.cards(kit)
        self.check(kit)
        kit.clock.move(hours=25)
        self.check(kit)
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertEqual(len(kit.github.calls), 2, "read at the first two checks, then let go")

    def test_lines_older_than_14_days_go(self):
        kit = self.kit()
        old, kept = "2026-09-24T12:00:00Z", "2026-09-25T12:00:00Z"
        with open(os.path.join(kit.state_dir, api.LOG), "w") as log:
            for at, number in ((old, 1), (kept, 2)):
                log.write(json.dumps({"at": at, "repo": "api", "pr": number, "kind": "merged", "who": "sam",
                                      "mine": False, "check": None}) + "\n")
        self.seen(kit, [pr(3)])
        self.assertEqual(self.lines(kit.state_dir), [("merged", 2, "sam")])

    def test_events_log_is_unchanged(self):
        kit = self.kit()
        events = os.path.join(kit.state_dir, "events.log")
        with open(events, "w") as log:
            log.write("2026-10-08T12:00:00Z api PR 1 (2 lines): new · review: auto\n")
        self.seen(kit, [pr(1)])
        self.cards(kit, [pr(1, head="bbbbbbb"), pr(2)])
        self.check(kit)
        self.assertEqual(len(self.lines(kit.state_dir)), 2)
        with open(events) as log:
            self.assertEqual(log.read(), "2026-10-08T12:00:00Z api PR 1 (2 lines): new · review: auto\n")

    def test_a_failure_to_write_is_one_record_and_the_check_goes_on(self):
        kit = self.kit()
        os.mkdir(os.path.join(kit.state_dir, api.FOLDER))
        os.mkdir(os.path.join(kit.state_dir, api.FOLDER, "seen.json"))   # a folder where the file goes: no write
        self.seen(kit, [pr(1)])
        self.assertEqual([(kind, args[:2]) for kind, args, _ in kit.reported if kind == "report"],
                         [("report", (record.SOURCE, "error"))])


class Summary(unittest.TestCase):
    """The one read the page will use: today's lines, newest first, and the counts since a time."""

    def setUp(self):
        self.kit = Kit(at=NOW)
        self.addCleanup(self.kit.close)

    def write(self, *lines):
        with open(os.path.join(self.kit.state_dir, api.LOG), "w") as log:
            for at, kind, number in lines:
                log.write(json.dumps({"at": at, "repo": "api", "pr": number, "kind": kind, "who": "sam",
                                      "mine": False, "check": None}) + "\n")
            log.write('{"at": "2026-10-08T12:29:')   # half a line, as a page may meet while a check writes

    def test_today_newest_first_and_the_counts_since_a_time(self):
        self.write(("2026-10-06T12:00:00Z", "merged", 1), ("2026-10-08T12:00:00Z", "pushed", 2),
                   ("2026-10-08T12:10:00Z", "merged", 3), ("2026-10-08T12:20:00Z", "pushed", 4))
        found = api.summary(self.kit.state_dir, "2026-10-08T12:05:00Z", clock.parse_stamp(NOW))
        self.assertEqual(found["counts"], {"merged": 1, "pushed": 1})
        self.assertEqual([line["pr"] for line in found["today"]], [4, 3, 2])

    def test_no_time_counts_since_the_day_began(self):
        self.write(("2026-10-06T12:00:00Z", "merged", 1), ("2026-10-08T12:00:00Z", "merged", 2))
        self.assertEqual(api.summary(self.kit.state_dir, None, clock.parse_stamp(NOW))["counts"], {"merged": 1})

    def test_today_is_the_local_day_also_when_the_clocks_change(self):
        zone = mock.patch.dict(os.environ, {"TZ": "Europe/Chisinau"})
        zone.start()
        self.addCleanup(time.tzset)
        self.addCleanup(zone.stop)
        time.tzset()                                      # 2026-10-25: summer time ends; midnight was at +3, noon is +2
        self.write(("2026-10-24T20:30:00Z", "merged", 1), ("2026-10-24T21:30:00Z", "merged", 2))
        today = api.summary(self.kit.state_dir, None, clock.parse_stamp("2026-10-25T12:00:00Z"))["today"]
        self.assertEqual([line["pr"] for line in today], [2], "23:30 the day before, 00:30 today")

    def test_no_log_yet_is_nothing(self):
        self.assertEqual(api.summary(self.kit.state_dir, None, clock.parse_stamp(NOW)), {"counts": {}, "today": []})


class Verdicts(unittest.TestCase):
    """Who reviewed a PR, as the cards keep it: each person's latest review of each kind, by its commit."""

    def review(self, login, state, commit="aaaaaaa1", body="", at="2026-10-08T10:00:00Z"):
        return {"user": {"login": login}, "state": state, "commit_id": commit, "body": body, "submitted_at": at}

    def test_an_approval_with_no_text_counts_and_the_latest_of_each_kind_wins(self):
        found = api.verdicts([self.review("sam", "COMMENTED"), self.review("sam", "APPROVED"),
                              self.review("sam", "CHANGES_REQUESTED", "bbbbbbb2", "Fix it", "2026-10-08T11:00:00Z")],
                             "lena")
        later = said("bbbbbbb", "2026-10-08T11:00:00Z")
        self.assertEqual(found, {"sam": {"reviewed": later, "approved": said("aaaaaaa")}})

    def test_the_authors_replies_a_lock_a_hold_and_a_dismissed_review_are_no_review(self):
        hold = "Checks have not run on abcdef1 against main@1234567 yet. Rebase."
        lock = self.review("me", "CHANGES_REQUESTED", body="reviewing: starting.")
        found = api.verdicts([self.review("lena", "COMMENTED"), lock, self.review("me", "CHANGES_REQUESTED", body=hold),
                              self.review("ion", "DISMISSED")], "lena")
        self.assertEqual(found, {})


if __name__ == "__main__":
    unittest.main()
