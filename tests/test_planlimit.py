"""Claude's plan limit met by a running pass (bin/planlimit.py, through bin/background.py's turn and start step;
Claude Code's answer read by bin/limitsaid.py): the pass ends at once, its lock comes off, it waits in line at its
place for the reset with no try counted, nothing starts before the reset, one Errors line per reset. In one process,
tmux and GitHub mocked: seconds."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import tmux  # noqa: E402
import background  # noqa: E402
import limitsaid  # noqa: E402
import netpasses  # noqa: E402
import passstop  # noqa: E402
import planlimit  # noqa: E402
import prwatch  # noqa: E402
import queueplace  # noqa: E402
from reviews import held, jobfiles, queue, ready, startsoon, startstep, usagehold  # noqa: E402
import stoppedlock  # noqa: E402

AT = "2026-10-06T10:00:00Z"                            # 13:00 in Chisinau (UTC+3 in October)
NINE_PM = "2026-10-06T18:00:00Z"                       # "resets 9pm (Europe/Chisinau)"
SAID = "You've hit your session limit · resets 9pm (Europe/Chisinau)"
FIRST = "2026-10-06T09:40:00Z"                         # the pass's first time in line, before its last event (AT)


def until(config, now):
    """When Claude's plan limit holds every start until, as the held record has it; None when it holds none."""
    return (held.in_force(config, "any#1", now) or {}).get("until")


def at(minutes=0):
    return prwatch.parse_stamp(AT) + timedelta(minutes=minutes)


def entry(kind, text, error=None, **more):   # more: its "timestamp", say
    """One line of a session's log, as Claude Code writes it: Claude Code's own answer has isApiErrorMessage."""
    message = {"role": kind, "content": [{"type": "text", "text": text}], **({"model": "<synthetic>"} if error else {})}
    return dict({"type": kind, "message": message}, **({"isApiErrorMessage": True, "error": error} if error else {}),
                **more)


class Turn(unittest.TestCase):

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="planlimit-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.folder = folder
        self.state = os.path.join(folder, "state")
        os.makedirs(self.state)
        self.config = {"state_dir": self.state, "check_interval": 60,
                       "repos": [{"name": "api", "host": "github.com", "repo": "acme/api", "me": "me"},
                                 {"name": "web", "host": "github.com", "repo": "acme/web", "me": "me"}],
                       "auto_review": {"enabled": True, "background": True}}
        self.logs = {}                                    # a session's id: its log's path
        self.addCleanup(mock.patch.stopall)
        mock.patch.object(limitsaid.health, "transcript", side_effect=lambda session: self.logs.get(session)).start()
        mock.patch.object(tmux, "server_of", return_value=tmux.SERVER).start()   # its window is up
        mock.patch.object(tmux, "dead", return_value=None).start()                     # and Claude Code in it
        mock.patch.object(tmux, "kill").start()
        self.take_off = mock.patch.object(stoppedlock, "take_off", return_value=("", "")).start()
        mock.patch.object(background.prwatch, "fold_finished", return_value=(None, "")).start()

    def record(self, repo="api", pr=215, **more):
        return dict({"name": background.session_name(repo, pr), "repo": repo, "pr": pr, "session": f"s-{repo}-{pr}",
                     "startedAt": AT, "limit": 30, "lines": 40, "queuedAt": AT,
                     **passstop.kept({"at": AT, "since": FIRST, "placed": 0, "lines": 40})}, **more)

    def log(self, record, *entries):
        """The pass's session log: what it said, last the entries given."""
        path = os.path.join(self.folder, f"{record['session']}.jsonl")
        with open(path, "w") as out:
            for line in (entry("user", "Review PR 215"), entry("assistant", "Reading the diff"), *entries):
                out.write(json.dumps(line) + "\n")
        self.logs[record["session"]] = path

    def queued(self):
        return background.load(background.home(self.config, "queue.json"), [])

    def test_a_pass_whose_log_ends_with_the_limit_ends_at_once_its_lock_off_and_waits_for_the_reset(self):
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit"))
        sessions = {record["name"]: record}
        said = background.settle_one(self.config, sessions, record["name"], at(4))
        goes_on = prwatch.when(NINE_PM, at(4))
        self.assertEqual(sessions, {}, "the session ended at once, not at its time limit")
        tmux.kill.assert_called_with(record["name"])
        shared = planlimit.shared(prwatch.parse_stamp(NINE_PM), at(4))
        self.assertRegex(shared, r"^18:00 UTC( \(\d\d:\d\d GMT[+-][\d:]+\))?$", "the time every reader shares")
        self.take_off.assert_called_once_with(
            self.config, self.config["repos"][0], 215,
            f"stopped by the Claude plan's limit; it goes on after the reset, about {shared}")
        self.assertEqual(len(said), 1, said)
        self.assertEqual(said[0], (f"api PR 215: background review stopped: your Claude plan's limit is reached (tmux "
                                   f"{record['name']}); queued again, it goes on about {goes_on}", None))
        [waiting] = self.queued()
        self.assertEqual((waiting["repo"], waiting["pr"], waiting["why"]), ("api", 215, "auto"))
        self.assertNotIn("retried", waiting, "no try counted")
        self.assertEqual((waiting["at"], waiting["since"], waiting["placed"]), (AT, FIRST, 0),
                         "at its place: its last event, its first time in line, your order")
        self.assertEqual(until(self.config, at(4)), NINE_PM)
        self.assertIsNone(until(self.config, prwatch.parse_stamp(NINE_PM)), "over at the reset")

    def test_a_one_more_try_and_a_review_now_stay_so(self):
        record = self.record(retried=True, asked=True)
        self.log(record, entry("assistant", SAID, "rate_limit"))
        background.settle_one(self.config, {record["name"]: record}, record["name"], at(4))
        [waiting] = self.queued()
        self.assertEqual((waiting.get("retried"), waiting.get("asked")), (True, True))

    def test_a_pass_keeps_its_entrys_place_from_its_start(self):
        self.assertEqual(passstop.kept({"pr": 215, "at": AT, "since": FIRST, "placed": 2, "lines": 40, "asked": True}),
                         {passstop.IN_LINE: {"at": AT, "since": FIRST, "placed": 2}})
        self.assertEqual(passstop.kept({"pr": 215, "at": AT}), {passstop.IN_LINE: {"at": AT}})

    def test_a_reset_days_away_names_its_weekday_on_the_lock(self):
        until = prwatch.parse_stamp("2026-10-12T22:00:00Z")   # a Monday in UTC
        shared = planlimit.shared(until, at())
        self.assertTrue(shared.startswith("Mon 22:00 UTC"), shared)
        if "(" in shared:                                 # this Mac's own clock: its weekday too
            self.assertIn(f"({until.astimezone():%a} {until.astimezone():%H:%M} GMT", shared)

    def test_an_answer_read_after_its_reset_holds_nothing(self):
        """The limit met at 20:59:30 (Chisinau), "resets 9pm", read at 21:00:30: not tomorrow's 9pm."""
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit", timestamp="2026-10-06T17:59:30.120Z"))
        sessions = {record["name"]: record}
        late = prwatch.parse_stamp("2026-10-06T18:00:30Z")
        said = background.settle_one(self.config, sessions, record["name"], late)
        self.assertEqual(sessions, {}, "it ended: Claude Code does not go on by itself")
        self.assertIsNone(until(self.config, late), "no hold: the reset came")
        self.assertFalse(planlimit.holds(self.config, late))
        self.assertEqual([found for found in prwatch.read_errors(self.state) if found["message"] == planlimit.MESSAGE],
                         [], "nothing to say in Errors")
        self.assertEqual(len(self.queued()), 1, "back in line: it starts at the next start step")
        self.assertIn(f"goes on about {prwatch.when('2026-10-06T18:00:30Z', late)}", said[0][0])

    def test_the_card_reads_the_hold_from_the_queue(self):
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit"))
        background.settle_one(self.config, {record["name"]: record}, record["name"], at(4))
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(prwatch, "live_claims", return_value={}), \
                mock.patch.object(prwatch, "clock", return_value=at(5)):
            card = background.listing(self.config)["queue"]["api#215"]
        self.assertEqual(card["planUntil"], NINE_PM)
        self.assertNotIn("place", card, "none starts before the reset")

    def test_the_card_reads_a_usage_tab_hold_and_none_starts_before_its_time(self):
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit"))
        background.settle_one(self.config, {record["name"]: record}, record["name"], at(4))
        self.assertEqual(self.queued()[0]["why"], "auto")
        usage = {"limit": "week budget", "until": "2026-10-06T20:00:00Z"}
        held.end(self.config, held.EVERY, "limit")
        usagehold.keep(self.config, "api#215", usage, at(4))
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(prwatch, "live_claims", return_value={}), \
                mock.patch.object(prwatch, "clock", return_value=at(5)):
            card = background.listing(self.config)["queue"]["api#215"]
        self.assertEqual(card["usageWait"], dict(usage, prompt="Use the pr-review skill on api PR 215"))
        self.assertNotIn("place", card, "none starts while a limit of the Usage tab holds it")

    def test_with_two_holds_the_card_names_the_one_that_ends_last_and_none_starts_before_it(self):
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit"))
        background.settle_one(self.config, {record["name"]: record}, record["name"], at(4))
        usage = {"limit": "5 h window", "until": "2026-10-06T20:00:00Z"}   # the plan's limit resets at 18:00
        usagehold.keep(self.config, "api#215", usage, at(4))

        def card(minutes):
            with mock.patch.object(background, "active", return_value=(True, None)), \
                    mock.patch.object(prwatch, "live_claims", return_value={}), \
                    mock.patch.object(prwatch, "clock", return_value=at(minutes)):
                return background.listing(self.config)["queue"]["api#215"]
        self.assertEqual(card(5)["usageWait"]["limit"], "5 h window", "the usage limit ends later: it is named")
        self.assertNotIn("planUntil", card(5))
        after_reset = 8 * 60                              # 18:00 UTC, the plan limit's reset: the usage hold goes on
        self.assertIn("usageWait", card(after_reset))
        self.assertNotIn("place", card(after_reset), "the pass waits until the later")
        self.assertNotIn("usageWait", card(11 * 60), "both are over")
        self.assertIn("place", card(11 * 60), "a hold that ends starts the pass at the next turn")
        held.hold(self.config, held.EVERY, "limit", "2026-10-06T22:00:00Z", at(4), longest=True)
        self.assertIn("planUntil", card(5), "the plan's limit now ends last: it is named")
        self.assertNotIn("usageWait", card(5))

    def test_two_passes_that_meet_it_give_one_errors_line(self):
        first, second = self.record(), self.record("web", 77)
        self.log(first, entry("assistant", SAID, "rate_limit"))
        self.log(second, entry("assistant", "You've hit your session limit · resets 9:10pm (Europe/Chisinau)",
                                "rate_limit"))
        sessions = {first["name"]: first, second["name"]: second}
        background.settle_one(self.config, sessions, first["name"], at(4))
        background.settle_one(self.config, sessions, second["name"], at(5))
        records = [found for found in prwatch.read_errors(self.state) if found["message"] == planlimit.MESSAGE]
        self.assertEqual(len(records), 1, prwatch.read_errors(self.state))
        self.assertEqual((records[0]["count"], records[0]["severity"]), (1, "warning"))
        self.assertIn(SAID, records[0]["detail"])
        self.assertEqual(until(self.config, at(5)), "2026-10-06T18:10:00Z", "the later reset holds")
        self.assertEqual(sorted((waiting["repo"], waiting["pr"]) for waiting in self.queued()),
                         [("api", 215), ("web", 77)], "each back in line")

    def test_nothing_starts_until_the_reset_then_the_hold_ends_and_its_errors_line_recovers(self):
        record = self.record()
        self.log(record, entry("assistant", SAID, "rate_limit"))
        background.settle_one(self.config, {record["name"]: record}, record["name"], at(4))
        with mock.patch.object(ready, "lacking"), mock.patch.object(queue, "settle_waits", return_value=[]), \
                mock.patch.object(background, "settle_reopened", return_value=[]), \
                mock.patch.object(jobfiles, "prune"), mock.patch.object(startsoon, "stepped"), \
                mock.patch.object(background.prwatch, "reread", side_effect=lambda config, *repo: config), \
                mock.patch.object(startstep, "start_next", return_value=[("api PR 215: started", None)]) as start:
            self.assertEqual(background.tick(self.config, {}, now=at(10)), [])
            start.assert_not_called()
            reset = prwatch.parse_stamp(NINE_PM)
            self.assertEqual(background.tick(self.config, {}, now=reset + timedelta(minutes=1)),
                             [("api PR 215: started", None)])
        self.assertIsNone(held.get(self.config, held.EVERY, "limit"), "the hold ended")
        [found] = [found for found in prwatch.read_errors(self.state) if found["message"] == planlimit.MESSAGE]
        self.assertTrue(found.get("recoveredAt"), found)
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("Your Claude plan's limit reset: reviews start again", log.read())

    def test_claudes_own_words_a_later_message_or_a_paused_pass_are_no_limit(self):
        for name, lines in (("Claude's own words", [entry("assistant", SAID)]),
                            ("typed after it", [entry("assistant", SAID, "rate_limit"), entry("user", "continue")]),
                            ("another API error", [entry("assistant", "API Error: Connection error.", "server_error")])):
            with self.subTest(name):
                record = self.record()
                self.log(record, *lines)
                sessions = {record["name"]: record}
                self.assertIsNone(planlimit.turn(self.config, sessions, record["name"], record, at(4)))
                self.assertIn(record["name"], sessions)
        record = self.record(paused=AT, pausedBy="the dashboard")
        self.log(record, entry("assistant", SAID, "rate_limit"))
        self.assertIsNone(planlimit.turn(self.config, {record["name"]: record}, record["name"], record, at(4)),
                          "paused: it holds no worker and waits for Resume")
        self.assertEqual(self.queued(), [])

    def test_a_session_with_no_log_is_read_from_the_end_of_its_screen(self):
        record = self.record()
        line = "  ⎿  You've hit your session limit · resets 9pm (Europe/Chisinau)\n\n"
        footer = "╭─────╮\n│ > │\n╰─────╯\n  ? for shortcuts\n" + "  status\n" * 4
        for screen, found in (("⏺ Reading the diff\n" + line + "❯ \n", (SAID, None)),
                              ("⏺ Reading the diff\n" + line + footer, (SAID, None)),
                              ("+  You've hit your session limit · resets 9pm\n⏺ Reading the diff\n", None),
                              ("⏺ You've hit your session limit · resets 9pm (Europe/Chisinau)\n", None),
                              ("⏺ The PR says: You've hit your session limit\n", None), ("", None)):
            with self.subTest(screen=screen), mock.patch.object(netpasses, "screen", return_value=screen):
                self.assertEqual(limitsaid.met(record, record["name"]), found)

    def test_review_now_while_it_holds_says_when_it_starts(self):
        listed = {"queue": {"api#215": {"why": "auto", "asked": True, "planUntil": NINE_PM}},
                  "atOnce": {"prs": 1, "mine": 1}, "runs": {"prs": [], "mine": []}}
        with mock.patch.object(background, "listing", return_value=listed):
            message, start = queueplace.next_start(self.config, "api#215", "api #215", "the next check")
        self.assertEqual((message, start), (f"api #215 is queued: it waits for your Claude plan's limit and starts "
                                            f"about {prwatch.when(NINE_PM)}, after its reset", False))

    def test_review_now_while_a_usage_tab_limit_holds_it_says_which_and_when(self):
        listed = {"queue": {"api#215": {"why": "auto", "asked": True, "usageWait": {"limit": "week budget",
                                                                                     "until": NINE_PM}}},
                  "atOnce": {"prs": 1, "mine": 1}, "runs": {"prs": [], "mine": []}}
        with mock.patch.object(background, "listing", return_value=listed):
            message, start = queueplace.next_start(self.config, "api#215", "api #215", "the next check")
        self.assertEqual((message, start), (f"api #215 is queued: it waits for its week budget and starts about "
                                            f"{prwatch.when(NINE_PM)}", False))


class ResetAt(unittest.TestCase):

    def test_the_reset_time_read_from_claude_codes_answer(self):
        now = at()
        epoch = datetime(2026, 10, 6, 14, 30, tzinfo=timezone.utc)
        for said, expected in (
                (SAID, NINE_PM),
                ("You've hit your session limit · resets 3:20pm (Europe/Chisinau)", "2026-10-06T12:20:00Z"),
                ("You've hit your session limit · resets 8am (Europe/Chisinau)", "2026-10-07T05:00:00Z"),
                ("You've hit your weekly limit · resets Oct 12 at 8am (Europe/Chisinau)", "2026-10-12T05:00:00Z"),
                (f"Claude AI usage limit reached|{int(epoch.timestamp())}", "2026-10-06T14:30:00Z"),
                ("You've reached your Fable limit. Run /usage-credits to continue", "2026-10-06T11:00:00Z"),
                ("You've hit your weekly limit · resets Dec 30 at 8am (Europe/Chisinau)", "2026-10-06T11:00:00Z"),
                ("You've hit your session limit · resets 13pm (Europe/Chisinau)", "2026-10-06T11:00:00Z"),
                ("Session limit reached ∙ resets 3pm (Europe/Chisinau)", "2026-10-06T12:00:00Z"),
                ("Your limit will reset at 4pm (Europe/Chisinau)", "2026-10-06T13:00:00Z")):
            with self.subTest(said=said):
                self.assertEqual(planlimit.stamp(limitsaid.reset_at(said, now)), expected)

    def test_an_unknown_zone_reads_the_time_in_this_macs(self):
        until = limitsaid.reset_at("You've hit your session limit · resets 9pm (Mars/Olympus)", at())
        self.assertTrue(at() < until <= at() + timedelta(days=1), until)
        self.assertEqual(until.astimezone().strftime("%H:%M"), "21:00")


if __name__ == "__main__":
    unittest.main()
