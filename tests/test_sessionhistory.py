"""Sessions: every Claude session PR Watch starts, live or ended, and any rogue one. sessions.log (bin/sessionhistory.py:
a line per start and end, read back as one session each), the rogue sessions (bin/rogue.py: a window or a process no
record holds, a record whose window is gone, a window past its time) and End it, the Sheet's rows
(dashboard/sessionsheet.py) and what a session's own log says (bin/sessionfile.py). No sandbox: a temporary state
folder, what tmux and ps answer given, the clock fixed."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import background  # noqa: E402
import fullreview  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import rogue  # noqa: E402
import selfreview  # noqa: E402
import sessionfile  # noqa: E402
import sessionhistory  # noqa: E402
import sessionsheet  # noqa: E402

T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)
NAME = "pr-watch-api-215"


def at(minutes=0):
    return (T0 + timedelta(minutes=minutes)).strftime(prwatch.STAMP)


def record(**more):
    return dict({"name": NAME, "repo": "api", "pr": 215, "session": "s-1", "head": "1a2b3c4d5e", "limit": 30,
                 "stay": 30, "startedAt": at()}, **more)


class Case(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [], "auto_review": {}, "notifications": False}

    def lines(self):
        with open(os.path.join(self.state, "sessions.log")) as log:
            return [json.loads(line) for line in log]

    def books(self):
        return [background.home(self.config, f"{kept}.json") for kept in ("sessions", "reopened")]

    def records(self, sessions=None, reopened=None):
        for kept, records in (("sessions", sessions), ("reopened", reopened)):
            if records is not None:
                prwatch.write_json(background.home(self.config, f"{kept}.json"), records)

    def found(self, windows=(), processes=(), sessions=None, reopened=None):
        """What rogue.scan() would answer: the windows that run (name: since), the processes, the records."""
        return {"sessions": sessions or {}, "reopened": reopened or {}, "processes": list(processes),
                "windows": {name: {"since": since, "pid": 100 + index} for index, (name, since) in enumerate(windows)}}


class Book(Case):
    def test_a_start_and_an_end_write_sessions_log(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        sessionhistory.ended(self.config, record(), "Stop from the dashboard", T0 + timedelta(minutes=4))
        self.assertEqual([(line["event"], line["tmux"], line["at"]) for line in self.lines()],
                         [("start", NAME, at()), ("end", NAME, at(4))])
        [row] = sessionhistory.book(self.config)
        self.assertEqual((row["repo"], row["pr"], row["job"], row["head"], row["session"], row["startedAt"],
                          row["endedAt"], row["why"]),
                         ("api", 215, "review", "1a2b3c4d5e", "s-1", at(), at(4), "Stop from the dashboard"))

    def test_a_session_with_no_end_is_live_and_an_end_with_no_start_is_left_out(self):
        sessionhistory.ended(self.config, record(name="pr-watch-web-7"), "time limit", T0)
        sessionhistory.started(self.config, record(), T0, job="review")
        self.assertEqual([(row["tmux"], row["endedAt"]) for row in sessionhistory.book(self.config)], [(NAME, None)])

    def test_a_newer_start_in_the_same_window_ends_the_older_one(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        sessionhistory.started(self.config, record(session="s-2"), T0 + timedelta(minutes=40), job="full review")
        older, newer = sessionhistory.book(self.config)
        self.assertEqual((older["endedAt"], older["why"]), (at(40), "replaced by a newer full review"))
        self.assertEqual((newer["session"], newer["endedAt"]), ("s-2", None))

    def test_a_reopened_record_is_known_by_its_own_window(self):
        reopened = record(tmux=NAME + "-reopened")            # its "name" stays its PR's pass's
        sessionhistory.started(self.config, reopened, T0, job="reopened session")
        sessionhistory.ended(self.config, reopened, "End session from the dashboard", T0)
        self.assertEqual([(row["tmux"], row["why"]) for row in sessionhistory.book(self.config)],
                         [(NAME + "-reopened", "End session from the dashboard")])

    def test_a_move_keeps_the_session_in_its_channel_s_window(self):
        sessionhistory.started(self.config, record(), T0, job="private review")
        sessionhistory.moved(self.config, NAME, NAME + "-channel", T0 + timedelta(minutes=5))
        sessionhistory.ended(self.config, {"tmux": NAME + "-channel"}, "channel closed", T0 + timedelta(minutes=50))
        [row] = sessionhistory.book(self.config)
        self.assertEqual((row["tmux"], row["job"], row["endedAt"], row["why"]),
                         (NAME + "-channel", "private review", at(50), "channel closed"))

    def test_a_move_into_a_name_a_gone_window_left_ends_that_one(self):
        sessionhistory.started(self.config, record(name=NAME + "-channel", session="s-0"), T0, job="channel review")
        sessionhistory.started(self.config, record(), T0 + timedelta(minutes=1), job="private review")
        sessionhistory.moved(self.config, NAME, NAME + "-channel", T0 + timedelta(minutes=5))
        older, newer = sessionhistory.book(self.config)
        self.assertEqual((older["endedAt"], older["why"]), (at(5), "replaced by a newer private review"))
        self.assertEqual((newer["tmux"], newer["endedAt"]), (NAME + "-channel", None))
        self.records(sessions={}, reopened={NAME + "-channel": record()})
        self.assertEqual(sessionhistory.tidy(self.config, T0 + timedelta(minutes=6), self.books()), 0,
                         "nothing left open to end at every check")

    def test_none_ends_nothing(self):
        sessionhistory.ended(self.config, None, "replaced", T0)
        self.assertFalse(os.path.exists(os.path.join(self.state, "sessions.log")))

    def test_a_line_that_does_not_parse_is_left_out(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        with open(os.path.join(self.state, "sessions.log"), "a") as log:
            log.write("{not json\n[1, 2]\n" + json.dumps({"event": "start"}) + "\n")
        self.assertEqual(len(sessionhistory.book(self.config)), 1)

    def test_why_a_session_died(self):
        self.assertEqual(sessionhistory.died("exited with status 1", "pr-watch"), "died: exit 1")
        self.assertEqual(sessionhistory.died("was stopped by signal kill", "pr-watch"), "died: signal kill")
        self.assertEqual(sessionhistory.died("ended", "pr-watch"), "died")
        self.assertEqual(sessionhistory.died(None, None), "its window is gone")

    def test_the_job_of_each_kind_of_pass(self):
        with mock.patch.object(selfreview, "read", return_value={"head": "abc"}):
            self.assertEqual(sessionhistory.job_of(self.config, record(private=True)), "recheck")
            self.assertEqual(sessionhistory.job_of(self.config, record(private=True, **{fullreview.KEY: True})),
                             "private review")
        with mock.patch.object(selfreview, "read", return_value=None):
            self.assertEqual(sessionhistory.job_of(self.config, record(private=True)), "private review")
        self.assertEqual(sessionhistory.job_of(self.config, record(conflict={"base": "main"})), "conflict pass")
        self.assertEqual(sessionhistory.job_of(self.config, record(**{fullreview.KEY: True})), "full review")
        self.assertEqual(sessionhistory.job_of(self.config, record()), "review")

    def test_a_finished_private_review_says_how_many_findings_its_own_pass_recorded(self):
        own = {"reviewedAt": at(10), "findings": [{"id": "f1"}, {"id": "f2"}]}
        with mock.patch.object(selfreview, "read", return_value=own):
            self.assertEqual(sessionhistory.finished(self.config, record(private=True)), "finished: 2 findings")
            self.assertEqual(sessionhistory.finished(self.config, record()), "finished", "someone else's PR")
        with mock.patch.object(selfreview, "read", return_value=dict(own, findings=[{"id": "f1"}])):
            self.assertEqual(sessionhistory.finished(self.config, record(private=True)), "finished: 1 finding")
        with mock.patch.object(selfreview, "read", return_value=dict(own, findings=[])):
            self.assertEqual(sessionhistory.finished(self.config, record(private=True)), "finished: no findings")
        with mock.patch.object(selfreview, "read", return_value=dict(own, reviewedAt=at(-60))):
            self.assertEqual(sessionhistory.finished(self.config, record(private=True)), "finished",
                             "an older review's findings are not this pass's")

    def test_each_check_drops_what_is_older_than_4_weeks_and_ends_what_no_record_holds(self):
        sessionhistory.started(self.config, record(name="pr-watch-web-7"), T0 - timedelta(days=29), job="review")
        sessionhistory.ended(self.config, record(name="pr-watch-web-7"), "time limit", T0 - timedelta(days=29))
        sessionhistory.started(self.config, record(), T0, job="review")
        sessionhistory.started(self.config, record(name="pr-watch-api-220", session="s-2"), T0, job="review")
        sessionhistory.started(self.config, record(tmux=NAME + "-reopened"), T0, job="reopened session")
        self.records(sessions={NAME: record()}, reopened={NAME + "-reopened.next": record(pending=True)})
        self.assertEqual(sessionhistory.tidy(self.config, T0 + timedelta(minutes=5), self.books()), 1)
        rows = sessionhistory.book(self.config)
        self.assertEqual([(row["tmux"], row["endedAt"], row["why"]) for row in rows],
                         [(NAME, None, ""), ("pr-watch-api-220", at(5), sessionhistory.NO_RECORD),
                          (NAME + "-reopened", None, "")])
        self.assertEqual(sessionhistory.tidy(self.config, T0 + timedelta(minutes=6), self.books()), 0, "ended once")
        self.assertEqual(sessionhistory.NO_RECORD, "PR Watch no longer held it", "the sheet says \"ended\" before it")


class Rogue(Case):
    def test_a_window_with_no_record_is_rogue_and_end_it_closes_it(self):
        found = self.found(windows=[("pr-watch-api-999", at(-5)), (NAME, at())], sessions={NAME: record()})
        self.assertEqual(rogue.rogues(self.config, found, T0),
                         [{"tmux": "pr-watch-api-999", "why": rogue.NO_RECORD, "since": at(-5)}])
        with mock.patch.object(rogue, "scan", return_value=found), mock.patch.object(background, "kill") as kill:
            ok, said = rogue.end_it(self.config, tmux="pr-watch-api-999", now=T0)
        self.assertEqual((ok, kill.call_args_list), (True, [mock.call("pr-watch-api-999")]))
        self.assertEqual(said, "Rogue session tmux pr-watch-api-999 (no record holds it) ended from Sessions")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("rogue session tmux pr-watch-api-999 (no record holds it) ended from Sessions", log.read())

    def test_end_it_never_touches_a_session_a_record_holds_nor_the_timer(self):
        found = self.found(windows=[(NAME, at()), (background.TIMER, at())], sessions={NAME: record()})
        with mock.patch.object(rogue, "scan", return_value=found), mock.patch.object(background, "kill") as kill, \
                mock.patch.object(rogue.channel, "holds", return_value=False), \
                mock.patch.object(rogue.sessionend, "busy", return_value=False):
            for name in (NAME, background.TIMER):
                self.assertEqual(rogue.end_it(self.config, tmux=name, now=T0)[0], False)
        kill.assert_not_called()

    def test_a_record_without_a_window_is_rogue_and_end_it_ends_it_as_stop_does(self):
        found = self.found(sessions={NAME: record()})
        self.assertEqual([(one["tmux"], one["why"]) for one in rogue.rogues(self.config, found, T0)],
                         [(NAME, sessionhistory.GONE)])
        with mock.patch.object(rogue, "scan", return_value=found), mock.patch.object(background, "end") as end:
            self.assertTrue(rogue.end_it(self.config, tmux=NAME, now=T0)[0])
        end.assert_called_once_with(self.config, "api", 215, by="Sessions")

    def test_a_window_past_its_time_limit_and_its_time_open_is_rogue_unless_held(self):
        late = T0 + timedelta(minutes=63)                     # 30 + 30 and the timer's turn
        found = self.found(windows=[(NAME, at())], sessions={NAME: record(passEndedAt=at(10))})
        with mock.patch.object(rogue.channel, "holds", return_value=False), \
                mock.patch.object(rogue.sessionend, "busy", return_value=False):
            self.assertEqual(rogue.rogues(self.config, found, T0 + timedelta(minutes=61)), [], "the timer's turn first")
            self.assertEqual([one["why"] for one in rogue.rogues(self.config, found, late)], [rogue.OVERDUE])
        with mock.patch.object(rogue.channel, "holds", return_value=True):
            self.assertEqual(rogue.rogues(self.config, found, late), [], "its channel holds it")
        with mock.patch.object(rogue.channel, "holds", return_value=False), \
                mock.patch.object(rogue.sessionend, "busy", return_value=True):
            self.assertEqual(rogue.rogues(self.config, found, late), [], "someone has it open")

    def test_a_reopen_being_made_is_not_rogue(self):
        found = self.found(windows=[(NAME + "-reopened", at())], reopened={NAME + "-reopened.next": record(pending=True)})
        self.assertEqual(rogue.rogues(self.config, found, T0), [])

    def test_the_timer_and_the_tmux_server_are_said_as_such_never_rogue(self):
        server = {"pid": 4321, "server": True, "session": None, "since": at(-90), "command": "tmux"}
        found = self.found(windows=[(background.TIMER, at(-60))], processes=[server])
        self.assertEqual(rogue.rogues(self.config, found, T0), [])
        self.assertEqual(rogue.own(found), [{"own": rogue.TIMER_LABEL, "tmux": background.TIMER, "since": at(-60)},
                                            {"own": rogue.SERVER_LABEL, "pid": 4321, "since": at(-90)}])

    def test_only_this_install_s_claude_processes_count_and_one_no_record_holds_is_rogue(self):
        jobs, other = jobfiles.home(self.config), "/elsewhere/state/jobs"
        settings = '{"hooks": {"PreToolUse": [{"hooks": [{"command": "\'%s/%s/PR Watch.app/bin/background.py\' why"}]}]}}'
        held, loose = "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222"
        listed = "\n".join([
            "  600 01:02:03 /opt/homebrew/bin/tmux -L pr-watch new-session -d -s pr-watch-billing-72 -c /x claude",
            f"  601 10:00 claude Review PR 215 --session-id {held} --settings {settings % (jobs, held)}",
            f"  602 05:00 claude --resume {loose} --permission-mode dontAsk --settings {settings % (jobs, loose)}",
            f"  603 00:01 /usr/bin/python3 {jobs}/{loose}/PR Watch.app/bin/background.py why",   # the hook's own run
            f"  604 09:00 claude --session-id {loose} --settings {settings % (other, loose)}",   # another install's
            "  605 1-00:00:00 /opt/homebrew/bin/tmux -L pr-watch attach -t pr-watch-api-1",       # a terminal on it
        ])
        answer = subprocess.CompletedProcess([], 0, listed + "\n", "")
        with mock.patch.object(prwatch, "outside", return_value=answer):
            found = rogue.processes(self.config, T0)
        self.assertEqual([(one["pid"], one["server"], one["session"]) for one in found],
                         [(600, True, None), (601, False, held), (602, False, loose)])
        self.assertEqual(found[0]["since"], (T0 - timedelta(hours=1, minutes=2, seconds=3)).strftime(prwatch.STAMP))
        scanned = self.found(windows=[(NAME, at())], processes=found, sessions={NAME: record(session=held)})
        with mock.patch.object(rogue.channel, "holds", return_value=False), \
                mock.patch.object(rogue.sessionend, "busy", return_value=False):
            self.assertEqual([(one.get("pid"), one["why"]) for one in rogue.rogues(self.config, scanned, T0)],
                             [(602, rogue.NO_RECORD)])

    def test_only_this_install_s_windows_count(self):
        """Every install on the Mac shares PR Watch's tmux server, and so can you: a window no record holds counts
        only when it was started for this config (its PR_WATCH_CONFIG). Held ones and the timer are not asked."""
        self.records(sessions={NAME: record()}, reopened={})
        listed = {name: {"since": at(), "pid": 1} for name in (NAME, background.TIMER, "pr-watch-api-999",
                                                               "pr-watch-web-7", "my-own")}
        asked = []

        def tmux(*args, **_):
            asked.append(args[2])
            config = prwatch.config_path() if args[2] == "=pr-watch-api-999" else "/elsewhere/config.json"
            return subprocess.CompletedProcess(args, 1 if args[2] == "=my-own" else 0, f"PR_WATCH_CONFIG={config}\n", "")
        with mock.patch.object(background, "tool", return_value="/usr/bin/tmux"), \
                mock.patch.object(rogue, "windows", return_value=listed), mock.patch.object(background, "tmux", tmux), \
                mock.patch.object(rogue, "processes", return_value=[]):
            found = rogue.scan(self.config, T0)
        self.assertEqual(sorted(found["windows"]), sorted([NAME, background.TIMER, "pr-watch-api-999"]))
        self.assertEqual(sorted(asked), ["=my-own", "=pr-watch-api-999", "=pr-watch-web-7"])

    def test_a_process_in_a_window_is_the_window_s(self):
        process = {"pid": 100, "server": False, "session": "s-9", "since": at(), "command": "claude"}
        found = self.found(windows=[("pr-watch-api-999", at())], processes=[process])
        self.assertEqual([one.get("tmux") for one in rogue.rogues(self.config, found, T0)], ["pr-watch-api-999"])

    def test_ps_s_elapsed_times(self):
        self.assertEqual([rogue.elapsed(text) for text in ("1-02:03:04", "02:03:04", "03:04", "x", "")],
                         [93784, 7384, 184, None, None])

    def test_the_warning_comes_when_a_check_finds_it_again_and_goes_when_none_is_left(self):
        one = self.found(windows=[("pr-watch-api-999", at())])
        with mock.patch.object(rogue, "scan", return_value=one):
            rogue.check(self.config, T0)
            self.assertEqual(prwatch.read_errors(self.state), [], "a window that closes as the check looks: no warning")
            self.assertEqual(rogue.count(self.config), 0)
            rogue.check(self.config, T0 + timedelta(minutes=5))
        [warning] = prwatch.read_errors(self.state)
        self.assertEqual((warning["severity"], warning["message"]),
                         ("warning", "1 rogue session: tmux pr-watch-api-999 (no record holds it)"))
        self.assertEqual(rogue.count(self.config), 1)
        with mock.patch.object(rogue, "scan", return_value=self.found()):
            rogue.check(self.config, T0 + timedelta(minutes=10))
        [warning] = prwatch.read_errors(self.state)
        self.assertTrue(warning.get("recoveredAt"), warning)
        self.assertEqual(rogue.count(self.config), 0)

    def test_without_tmux_nothing_is_looked_at(self):
        with mock.patch.object(background, "tool", return_value=None):
            self.assertIsNone(rogue.scan(self.config, T0))
            rogue.check(self.config, T0)
        self.assertEqual(prwatch.read_errors(self.state), [])


class Sheet(Case):
    def rows(self, found):
        with mock.patch.object(rogue.channel, "holds", return_value=False), \
                mock.patch.object(rogue.sessionend, "busy", return_value=False), \
                mock.patch.object(sessionsheet.channel, "holds", return_value=False):
            return sessionsheet.rows_of(self.config, T0 + timedelta(minutes=20), found)

    def test_a_record_without_a_window_shows_as_ended_with_its_window_is_gone(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        [row] = self.rows(self.found(sessions={NAME: record()}))
        self.assertEqual((row["state"], row["why"], row["rogue"], row["can"]["endIt"], row["can"]["term"]),
                         ("ended", "its window is gone", "its window is gone", True, False))

    def test_a_window_with_no_record_shows_as_a_red_row_with_its_pr(self):
        [row] = self.rows(self.found(windows=[("pr-watch-api-999", at(-5))]))
        self.assertEqual((row["tmux"], row["repo"], row["pr"], row["state"], row["rogue"], row["can"]["endIt"]),
                         ("pr-watch-api-999", "api", 999, "running", rogue.NO_RECORD, True))

    def test_live_first_then_the_ended_ones_newest_first_with_their_state_and_buttons(self):
        sessionhistory.started(self.config, record(name="pr-watch-api-209", session="s-0"), T0 - timedelta(hours=2),
                               job="review")
        sessionhistory.ended(self.config, record(name="pr-watch-api-209"), "finished", T0 - timedelta(hours=1))
        sessionhistory.started(self.config, record(name="pr-watch-web-7", session="s-7", repo="web", pr=7),
                               T0 - timedelta(hours=3), job="review")
        sessionhistory.ended(self.config, record(name="pr-watch-web-7"), "time limit", T0 - timedelta(minutes=90))
        sessionhistory.started(self.config, record(), T0, job="private review")
        sessionhistory.started(self.config, record(name="pr-watch-api-220", session="s-2", pr=220), T0, job="review")
        sessions = {NAME: record(private=True, passEndedAt=at(10)), "pr-watch-api-220": record(session="s-2", pr=220)}
        rows = self.rows(self.found(windows=[(NAME, at()), ("pr-watch-api-220", at())], sessions=sessions))
        self.assertEqual([(row["tmux"], row["state"]) for row in rows], [
            (NAME, "open"), ("pr-watch-api-220", "running"), ("pr-watch-api-209", "ended"), ("pr-watch-web-7", "ended")])
        self.assertEqual((rows[0]["until"], rows[0]["can"]["end"], rows[0]["mine"]), (at(40), "review-close", True))
        self.assertEqual((rows[1]["can"]["end"], rows[1]["can"]["term"]), ("review-stop", True))
        self.assertEqual((rows[2]["can"]["end"], rows[2]["can"]["term"]), ("", False))

    def test_a_session_no_record_holds_shows_as_ended(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        [row] = self.rows(self.found(windows=[]))
        self.assertEqual((row["state"], row["why"], row["rogue"]), ("ended", sessionhistory.NO_RECORD, ""))

    def test_a_reopened_window_gets_no_button_of_the_card_while_a_pass_of_its_pr_is_held(self):
        """The card's Open terminal and End session act on the PR's pass first: never offered for another window."""
        reopened = record(tmux=NAME + "-reopened", lastInput=at())
        sessionhistory.started(self.config, reopened, T0, job="reopened session")
        alone = self.found(windows=[(NAME + "-reopened", at())], reopened={NAME + "-reopened": reopened})
        [row] = self.rows(alone)
        self.assertEqual((row["state"], row["can"]["term"], row["can"]["end"]), ("open", True, "review-close"))
        sessionhistory.started(self.config, record(session="s-2"), T0 + timedelta(minutes=5), job="review")
        both = self.found(windows=[(NAME + "-reopened", at()), (NAME, at(5))], reopened={NAME + "-reopened": reopened},
                          sessions={NAME: record(session="s-2", startedAt=at(5))})
        rows = {row["tmux"]: row for row in self.rows(both)}
        self.assertEqual((rows[NAME + "-reopened"]["can"]["term"], rows[NAME + "-reopened"]["can"]["end"]), (False, ""))
        self.assertEqual(rows[NAME]["can"]["end"], "review-stop")

    def test_export_only_for_a_session_past_json_keeps(self):
        sessionhistory.started(self.config, record(), T0, job="review")
        sessionhistory.ended(self.config, record(), "finished", T0)
        [row] = self.rows(self.found())
        self.assertFalse(row["can"]["export"])
        prwatch.write_json(background.home(self.config, "past.json"), {"api#215": [record()]})
        [row] = self.rows(self.found())
        self.assertTrue(row["can"]["export"])

    def test_the_count_comes_from_the_records_and_the_last_check(self):
        self.records(sessions={NAME: record()}, reopened={NAME + "-reopened": record(), "x.next": {"pending": True}})
        prwatch.write_json(background.home(self.config, "rogue.json"), {"count": 2})
        self.assertEqual(sessionsheet.badge(self.config), {"live": 2, "rogue": 2})

    def test_end_it_asks_which_session(self):
        self.assertEqual(sessionsheet.end_it(self.config, {})[0], False)
        self.assertEqual(sessionsheet.end_it(self.config, {"pid": "12"})[0], False)


class SessionFile(Case):
    def log(self, *entries):
        path = os.path.join(self.state, "s.jsonl")
        with open(path, "w") as out:
            out.write("\n".join(json.dumps(entry) for entry in entries) + "\n")
        return path

    def test_its_actions_and_its_usage_each_reply_once(self):
        usage = {"input_tokens": 10, "output_tokens": 100, "cache_read_input_tokens": 1000,
                 "cache_creation_input_tokens": 400, "cache_creation": {"ephemeral_1h_input_tokens": 100}}
        reply = {"id": "m1", "model": "claude-opus-5-5", "usage": usage}
        path = self.log({"type": "assistant", "requestId": "r1", "message": dict(reply, content=[
                            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "ls"}}])},
                        {"type": "assistant", "requestId": "r1", "message": dict(reply, content=[{"type": "text", "text": "x"}])},
                        {"type": "assistant", "requestId": "r2", "message": {"id": "m2", "model": "claude-sonnet-5-5",
                                                                             "usage": {"output_tokens": 1000},
                                                                             "content": [{"type": "tool_use", "id": "t2"}]}})
        opus = 10 + 1.25 * 300 + 2 * 100 + 0.1 * 1000 + 5 * 100
        self.assertEqual(sessionfile.tally(path), {"actions": 2, "units": round(opus + 0.6 * 5000)})

    def test_no_log_no_tally(self):
        self.assertIsNone(sessionfile.tally(None))
        self.assertIsNone(sessionfile.tally(os.path.join(self.state, "gone.jsonl")))

    def test_the_steps_claude_code_refused(self):
        path = self.log({"message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "rm x"}},
                                                 {"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": "/a"}}]}},
                        {"message": {"content": [{"type": "tool_result", "tool_use_id": "t1",
                                                  "content": "Permission to use Bash has been denied because of x."},
                                                 {"type": "tool_result", "tool_use_id": "t2", "content": [
                                                     {"type": "text", "text": "Permission to use Edit has been denied."}]}]}})
        self.assertEqual(sessionfile.refused_steps(path), ["rm x", "Edit /a"])


if __name__ == "__main__":
    unittest.main()
