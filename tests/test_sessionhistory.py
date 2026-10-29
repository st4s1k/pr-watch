"""Sessions: every Claude session PR Watch starts, live or ended, and any rogue one. What a pass's session does in
sessions.log's words (bin/sessionjob.py; the log itself, bin/reviews/history.py: its own tests), the rogue sessions
(bin/reviews/rogue.py: a window or a process no record holds, a record whose window is gone, a window past its time) and End
it, the Sheet's rows (dashboard/sessionsheet.py) and what a session's own log says (core/sessionfile.py). No sandbox: a
temporary state folder, what tmux and ps answer given, the clock fixed."""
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
from reviews import fullreview  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import rogue  # noqa: E402
from reviews import rogue as rogue_plugin  # noqa: E402
import selfreview  # noqa: E402
from core import commands, home, sessionfile, tmux, tools  # noqa: E402
import sessionjob  # noqa: E402
import sessionsheet  # noqa: E402

SESSION = "11111111-2222-3333-4444-555555555555"
T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)
NAME = "review-api-215"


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

    def records(self, sessions=None, reopened=None):
        for kept, records in (("sessions", sessions), ("reopened", reopened)):
            if records is not None:
                prwatch.write_json(background.home(self.config, f"{kept}.json"), records)

    def found(self, windows=(), processes=(), sessions=None, reopened=None, dev=None):
        """What rogue.scan() would answer: the windows that run (name: since), the processes, the records."""
        return {"sessions": sessions or {}, "reopened": reopened or {}, "dev": dev or [], "processes": list(processes),
                "windows": {name: {"since": since, "pid": 100 + index} for index, (name, since) in enumerate(windows)}}


class Job(Case):
    """What a pass's session does and how it finished, in sessions.log's words (bin/sessionjob.py): they read what the
    top knows (the short passes, your private review's record, Review now). The log itself:
    bin/reviews/tests/test_history.py."""

    def test_the_job_of_each_kind_of_pass(self):
        with mock.patch.object(selfreview, "read", return_value={"head": "abc"}):
            self.assertEqual(sessionjob.job_of(self.config, record(private=True)), "recheck")
            self.assertEqual(sessionjob.job_of(self.config, record(private=True, **{fullreview.KEY: True})),
                             "private review")
        with mock.patch.object(selfreview, "read", return_value=None):
            self.assertEqual(sessionjob.job_of(self.config, record(private=True)), "private review")
        self.assertEqual(sessionjob.job_of(self.config, record(conflict={"base": "main"})), "conflict pass")
        self.assertEqual(sessionjob.job_of(self.config, record(**{fullreview.KEY: True})), "full review")
        self.assertEqual(sessionjob.job_of(self.config, record()), "review")

    def test_the_kind_a_pass_starts_as_picks_its_model(self):
        ended = {"passEndedAt": at(-60)}
        with mock.patch.object(reviews, "latest", return_value=ended):
            self.assertEqual(sessionjob.pass_kind(self.config, "api", 215, record(conflict={"base": "main"}), None),
                             "conflict", "a short pass: its own row")
            self.assertEqual(sessionjob.pass_kind(self.config, "api", 215, record(), None), "recheck",
                             "someone else's PR read to its end before")
            self.assertEqual(sessionjob.pass_kind(self.config, "api", 215, record(**{fullreview.KEY: True}), None),
                             "full", "Review now after a finished pass")
            self.assertEqual(sessionjob.pass_kind(self.config, "api", 215, record(private=True), "recheck"),
                             "mine_recheck", "your own PR: its private review's kind")
        with mock.patch.object(reviews, "latest", return_value=None):
            self.assertEqual(sessionjob.pass_kind(self.config, "api", 215, record(), None), "full", "never read")

    def test_a_private_review_whose_record_cannot_be_read_still_starts_as_a_review(self):
        with mock.patch.object(selfreview, "read", side_effect=ValueError("not json")):
            self.assertEqual(sessionjob.job_of(self.config, record(private=True)), "review", "its start is kept")

    def test_a_finished_private_review_says_how_many_findings_its_own_pass_recorded(self):
        own = {"reviewedAt": at(10), "findings": [{"id": "f1"}, {"id": "f2"}]}
        with mock.patch.object(selfreview, "read", return_value=own):
            self.assertEqual(sessionjob.finished(self.config, record(private=True)), "finished: 2 findings")
            self.assertEqual(sessionjob.finished(self.config, record()), "finished", "someone else's PR")
        with mock.patch.object(selfreview, "read", return_value=dict(own, findings=[{"id": "f1"}])):
            self.assertEqual(sessionjob.finished(self.config, record(private=True)), "finished: 1 finding")
        with mock.patch.object(selfreview, "read", return_value=dict(own, findings=[])):
            self.assertEqual(sessionjob.finished(self.config, record(private=True)), "finished: no findings")
        with mock.patch.object(selfreview, "read", return_value=dict(own, reviewedAt=at(-60))):
            self.assertEqual(sessionjob.finished(self.config, record(private=True)), "finished",
                             "an older review's findings are not this pass's")


class Rogue(Case):
    def test_a_session_restarted_for_a_claude_code_update_is_held_by_its_record_and_never_rogue(self):
        """2026-10-27: a fix session restarted on 2.1.311 showed "rogue: no record holds it" with End it."""
        held = [{"tmux": "pr-watch+dev-api-121", "session": SESSION}]
        process = {"pid": 4242, "since": at(-1), "server": False, "session": SESSION, "command": "claude"}
        found = self.found(windows=[("pr-watch+dev-api-121", at(-1))], processes=[process], dev=held)
        self.assertEqual(rogue.rogues(self.config, found, T0), [])
        bare = rogue.rogues(self.config, dict(found, dev=[]), T0)
        self.assertEqual(sorted(str(one.get("tmux") or one["pid"]) for one in bare), ["4242", "pr-watch+dev-api-121"],
                         "no record: rogue, as before")

    def test_a_live_ticket_fix_or_chat_window_is_held_by_its_record_and_an_ended_one_is_not(self):
        """2026-10-27: a ticket's and a side chat's windows showed "rogue: no record holds it"."""
        import reviewstop
        from chat import thread
        from tickets import starts
        state = self.config["state_dir"]
        prwatch.write_json(starts.path(state), {"API-1": {"key": "API-1", "state": "started", "session": SESSION,
                                                          "tmux": "pr-watch+dev-api-API-1"}})
        prwatch.write_json(os.path.join(state, "devstarts.json"), {"api#2": {"state": "started", "session": SESSION,
                                                                           "tmux": "pr-watch+dev-api-2"}})
        chat = thread.open_chat(state, "ask", {}, T0)
        thread.update(state, chat["id"], tmux="pr-watch+chat-" + chat["id"], session=SESSION)
        gone = thread.open_chat(state, "ask", {"x": 1}, T0)
        thread.update(state, gone["id"], tmux="pr-watch+chat-" + gone["id"], state=thread.ENDED)
        names = ["pr-watch+dev-api-API-1", "pr-watch+dev-api-2", "pr-watch+chat-" + chat["id"],
                 "pr-watch+chat-" + gone["id"]]
        found = self.found(windows=[(name, at(-1)) for name in names], dev=reviewstop.dev_records(self.config))
        self.assertEqual([one["tmux"] for one in rogue.rogues(self.config, found, T0)], names[3:],
                         "only the ended chat's window is rogue")

    def test_a_window_a_part_of_a_story_holds_is_not_rogue(self):
        """2026-10-28: plan-API-5127-platform, held by the start API-5127@platform, showed "rogue: no record holds it"."""
        import reviewstop
        from tickets import starts
        state = self.config["state_dir"]
        prwatch.write_json(starts.path(state), {
            "API-5127": {"key": "API-5127", "state": "started", "session": SESSION, "tmux": "plan-API-5127-orders"},
            "API-5127@platform": {"key": "API-5127", "state": "started", "session": SESSION,
                                  "tmux": "plan-API-5127-platform"}})
        names = ["plan-API-5127-orders", "plan-API-5127-platform", "plan-API-5127-other"]
        found = self.found(windows=[(name, at(-1)) for name in names], dev=reviewstop.dev_records(self.config))
        self.assertEqual([one["tmux"] for one in rogue.rogues(self.config, found, T0)], names[2:],
                         "a window no record names is still rogue")

    def test_a_window_of_a_part_whose_record_ended_is_rogue(self):
        import reviewstop
        from tickets import starts
        state = self.config["state_dir"]
        prwatch.write_json(starts.path(state), {
            "API-5127@platform": {"key": "API-5127", "state": "ended", "session": SESSION,
                                  "tmux": "plan-API-5127-platform"}})
        found = self.found(windows=[("plan-API-5127-platform", at(-1))], dev=reviewstop.dev_records(self.config))
        self.assertEqual([one["tmux"] for one in rogue.rogues(self.config, found, T0)], ["plan-API-5127-platform"])

    def test_a_window_with_no_record_is_rogue_and_end_it_closes_it(self):
        found = self.found(windows=[("review-api-999", at(-5)), (NAME, at())], sessions={NAME: record()})
        self.assertEqual(rogue.rogues(self.config, found, T0),
                         [{"tmux": "review-api-999", "why": rogue_plugin.NO_RECORD, "since": at(-5)}])
        with mock.patch.object(rogue_plugin, "scan", return_value=found), mock.patch.object(tmux, "kill") as kill:
            ok, said = rogue.end_it(self.config, window="review-api-999", now=T0)
        self.assertEqual((ok, kill.call_args_list), (True, [mock.call("review-api-999")]))
        self.assertEqual(said, "Rogue session tmux review-api-999 (no record holds it) ended from Sessions")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("rogue session tmux review-api-999 (no record holds it) ended from Sessions", log.read())

    def test_end_it_never_touches_a_session_a_record_holds_nor_the_timer(self):
        found = self.found(windows=[(NAME, at()), (background.TIMER, at())], sessions={NAME: record()})
        with mock.patch.object(rogue_plugin, "scan", return_value=found), mock.patch.object(tmux, "kill") as kill, \
                mock.patch.object(rogue_plugin.sessionend, "busy", return_value=False):
            for name in (NAME, background.TIMER):
                self.assertEqual(rogue.end_it(self.config, window=name, now=T0)[0], False)
        kill.assert_not_called()

    def test_a_record_without_a_window_is_rogue_and_end_it_ends_it_as_stop_does(self):
        found = self.found(sessions={NAME: record()})
        self.assertEqual([(one["tmux"], one["why"]) for one in rogue.rogues(self.config, found, T0)],
                         [(NAME, reviews.WINDOW_GONE)])
        with mock.patch.object(rogue_plugin, "scan", return_value=found), mock.patch.object(background, "end") as end:
            self.assertTrue(rogue.end_it(self.config, window=NAME, now=T0)[0])
        end.assert_called_once_with(self.config, "api", 215, by="Sessions")

    def test_a_window_past_its_time_limit_and_its_time_open_is_rogue_unless_held(self):
        late = T0 + timedelta(minutes=63)                     # 30 + 30 and the timer's turn
        found = self.found(windows=[(NAME, at())], sessions={NAME: record(passEndedAt=at(10))})
        with mock.patch.object(rogue_plugin.sessionend, "busy", return_value=False):
            self.assertEqual(rogue.rogues(self.config, found, T0 + timedelta(minutes=61)), [], "the timer's turn first")
            self.assertEqual([one["why"] for one in rogue.rogues(self.config, found, late)], [rogue_plugin.OVERDUE])
        with mock.patch.object(rogue_plugin.sessionend, "busy", return_value=True):
            self.assertEqual(rogue.rogues(self.config, found, late), [], "someone has it open")

    def test_a_reopen_being_made_is_not_rogue(self):
        found = self.found(windows=[(NAME + "-2", at())], reopened={NAME + "-2.next": record(pending=True)})
        self.assertEqual(rogue.rogues(self.config, found, T0), [])

    def test_the_timer_and_the_tmux_server_are_said_as_such_never_rogue(self):
        server = {"pid": 4321, "server": True, "session": None, "since": at(-90), "command": "tmux"}
        found = self.found(windows=[(background.TIMER, at(-60))], processes=[server])
        self.assertEqual(rogue.rogues(self.config, found, T0), [])
        self.assertEqual(rogue.own(found), [{"own": rogue_plugin.TIMER_LABEL, "tmux": background.TIMER, "since": at(-60)},
                                            {"own": rogue_plugin.SERVER_LABEL, "pid": 4321, "since": at(-90)}])

    def test_only_this_install_s_claude_processes_count_and_one_no_record_holds_is_rogue(self):
        jobs, other = rogue_plugin.jobfiles.home(self.config), "/elsewhere/state/jobs"
        settings = '{"hooks": {"PreToolUse": [{"hooks": [{"command": "\'%s/%s/PR Watch.app/bin/background.py\' why"}]}]}}'
        held, loose = "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222"
        listed = "\n".join([
            "  600 01:02:03 /opt/homebrew/bin/tmux -L pr-watch new-session -d -s review-billing-72 -c /x claude",
            f"  601 10:00 claude Review PR 215 --session-id {held} --settings {settings % (jobs, held)}",
            f"  602 05:00 claude --resume {loose} --permission-mode dontAsk --settings {settings % (jobs, loose)}",
            f"  603 00:01 /usr/bin/python3 {jobs}/{loose}/PR Watch.app/bin/background.py why",   # the hook's own run
            f"  604 09:00 claude --session-id {loose} --settings {settings % (other, loose)}",   # another install's
            "  605 1-00:00:00 /opt/homebrew/bin/tmux -L pr-watch attach -t review-api-1",       # a terminal on it
        ])
        answer = subprocess.CompletedProcess([], 0, listed + "\n", "")
        with mock.patch.object(commands, "outside", return_value=answer):
            found = rogue_plugin.processes(self.config, T0)
        self.assertEqual([(one["pid"], one["server"], one["session"]) for one in found],
                         [(600, True, None), (601, False, held), (602, False, loose)])
        self.assertEqual(found[0]["since"], (T0 - timedelta(hours=1, minutes=2, seconds=3)).strftime(prwatch.STAMP))
        scanned = self.found(windows=[(NAME, at())], processes=found, sessions={NAME: record(session=held)})
        with mock.patch.object(rogue_plugin.sessionend, "busy", return_value=False):
            self.assertEqual([(one.get("pid"), one["why"]) for one in rogue.rogues(self.config, scanned, T0)],
                             [(602, rogue_plugin.NO_RECORD)])

    def test_only_this_install_s_windows_count(self):
        """Every install on the Mac shares PR Watch's tmux server, and so can you: a window no record holds counts
        only when it was started for this config (its PR_WATCH_CONFIG, when the install passes one on). Held ones and
        the timer are not asked."""
        self.records(sessions={NAME: record()}, reopened={})
        listed = {name: {"since": at(), "pid": 1} for name in (NAME, background.TIMER, "review-api-999",
                                                               "review-web-7", "my-own")}
        asked = []

        def answer(*args, **_):
            asked.append(args[2])
            config = "/this/config.json" if args[2] == "=review-api-999" else "/elsewhere/config.json"
            return subprocess.CompletedProcess(args, 1 if args[2] == "=my-own" else 0, f"PR_WATCH_CONFIG={config}\n", "")
        with mock.patch.dict(os.environ, PR_WATCH_CONFIG="/this/config.json"), \
                mock.patch.object(tools, "find", return_value="/usr/bin/tmux"), \
                mock.patch.object(rogue_plugin, "windows", return_value=listed), mock.patch.object(tmux, "run", answer), \
                mock.patch.object(rogue_plugin, "processes", return_value=[]):
            found = rogue.scan(self.config, T0)
        self.assertEqual(sorted(found["windows"]), sorted([NAME, background.TIMER, "review-api-999"]))
        self.assertEqual(sorted(asked), ["=my-own", "=review-api-999", "=review-web-7"])

    def test_with_no_override_a_window_with_no_config_of_its_own_is_this_install_s(self):
        """The install passes no config on (it is ~/.pr-watch): a PR Watch session (PR_WATCH_BACKGROUND) that names
        no config is this one's; one that names a config is another install's."""
        self.records(sessions={}, reopened={})
        listed = {name: {"since": at(), "pid": 1} for name in ("review-api-998", "review-api-999", "my-own")}
        unset = {"=review-api-998": {"PR_WATCH_BACKGROUND": "review-api-998"}, "=review-api-999": {
            "PR_WATCH_BACKGROUND": "review-api-999", "PR_WATCH_CONFIG": "/elsewhere/config.json"}, "=my-own": {}}

        def answer(*args, **_):
            key = args[3]
            value = unset[args[2]].get(key)
            return subprocess.CompletedProcess(args, 0, f"{key}={value}\n" if value else f"-{key}\n", "")
        with mock.patch.object(home, "explicit", return_value=None), \
                mock.patch.object(tools, "find", return_value="/usr/bin/tmux"), \
                mock.patch.object(rogue_plugin, "windows", return_value=listed), mock.patch.object(tmux, "run", answer), \
                mock.patch.object(rogue_plugin, "processes", return_value=[]):
            found = rogue.scan(self.config, T0)
        self.assertEqual(sorted(found["windows"]), ["review-api-998"])

    def test_a_process_in_a_window_is_the_window_s(self):
        process = {"pid": 100, "server": False, "session": "s-9", "since": at(), "command": "claude"}
        found = self.found(windows=[("review-api-999", at())], processes=[process])
        self.assertEqual([one.get("tmux") for one in rogue.rogues(self.config, found, T0)], ["review-api-999"])

    def test_ps_s_elapsed_times(self):
        self.assertEqual([rogue_plugin.elapsed(text) for text in ("1-02:03:04", "02:03:04", "03:04", "x", "")],
                         [93784, 7384, 184, None, None])

    def test_the_warning_comes_when_a_check_finds_it_again_and_goes_when_none_is_left(self):
        one = self.found(windows=[("review-api-999", at())])
        with mock.patch.object(rogue_plugin, "scan", return_value=one):
            rogue.check(self.config, T0)
            self.assertEqual(prwatch.read_errors(self.state), [], "a window that closes as the check looks: no warning")
            self.assertEqual(rogue.count(self.config), 0)
            rogue.check(self.config, T0 + timedelta(minutes=5))
        [warning] = prwatch.read_errors(self.state)
        self.assertEqual((warning["severity"], warning["message"]),
                         ("warning", "1 rogue session: tmux review-api-999 (no record holds it)"))
        self.assertEqual(rogue.count(self.config), 1)
        with mock.patch.object(rogue_plugin, "scan", return_value=self.found()):
            rogue.check(self.config, T0 + timedelta(minutes=10))
        [warning] = prwatch.read_errors(self.state)
        self.assertTrue(warning.get("recoveredAt"), warning)
        self.assertEqual(rogue.count(self.config), 0)

    def test_without_tmux_nothing_is_looked_at(self):
        with mock.patch.object(tools, "find", return_value=None):
            self.assertIsNone(rogue.scan(self.config, T0))
            rogue.check(self.config, T0)
        self.assertEqual(prwatch.read_errors(self.state), [])


class Sheet(Case):
    def rows(self, found):
        with mock.patch.object(rogue_plugin.sessionend, "busy", return_value=False):
            return sessionsheet.rows_of(self.config, T0 + timedelta(minutes=20), found)

    def test_a_record_without_a_window_shows_as_ended_with_its_window_is_gone(self):
        reviews.session_started(self.config, record(), T0, job="review")
        [row] = self.rows(self.found(sessions={NAME: record()}))
        self.assertEqual((row["state"], row["why"], row["rogue"], row["can"]["endIt"], row["can"]["term"]),
                         ("ended", "its window is gone", "its window is gone", True, False))

    def test_a_fix_session_auto_fix_started_is_a_live_row_with_open_terminal(self):
        """2026-10-20, #108: its fix session ran and Settings' Sessions list showed review sessions only."""
        kept = {"pr": "api#199", "state": "started", "session": "s-fix", "name": "ABC-120 · Fixing #199",
                "tmux": "pr-watch+dev-api-199", "at": at(-5)}
        with mock.patch.object(sessionsheet.devstart, "read", return_value={"ABC-120": kept}), \
                mock.patch.object(sessionsheet.tmux, "alive", side_effect=lambda name: name == kept["tmux"]):
            [row] = self.rows(self.found())
            self.assertEqual((row["repo"], row["pr"], row["state"], row["can"]["term"], row["dev"], row["job"]),
                             ("api", 199, "running", True, True, "fix session"))
            self.assertIn("ABC-120 · Fixing #199", row["detail"])
        with mock.patch.object(sessionsheet.devstart, "read", return_value={"ABC-120": kept}), \
                mock.patch.object(sessionsheet.tmux, "alive", return_value=False):
            self.assertEqual(self.rows(self.found()), [], "its window is gone: no live row")

    def test_a_window_with_no_record_shows_as_a_red_row_with_its_pr(self):
        self.config["repos"] = [{"name": "api"}]               # the name table needs the repos to read the PR
        [row] = self.rows(self.found(windows=[("review-api-999", at(-5))]))
        self.assertEqual((row["tmux"], row["repo"], row["pr"], row["state"], row["rogue"], row["can"]["endIt"]),
                         ("review-api-999", "api", 999, "running", rogue_plugin.NO_RECORD, True))

    def test_live_first_then_the_ended_ones_newest_first_with_their_state_and_buttons(self):
        reviews.session_started(self.config, record(name="review-api-209", session="s-0"), T0 - timedelta(hours=2),
                                job="review")
        reviews.session_ended(self.config, record(name="review-api-209"), "finished", T0 - timedelta(hours=1))
        reviews.session_started(self.config, record(name="review-web-7", session="s-7", repo="web", pr=7),
                                T0 - timedelta(hours=3), job="review")
        reviews.session_ended(self.config, record(name="review-web-7"), "time limit", T0 - timedelta(minutes=90))
        reviews.session_started(self.config, record(), T0, job="private review")
        reviews.session_started(self.config, record(name="review-api-220", session="s-2", pr=220), T0, job="review")
        sessions = {NAME: record(private=True, passEndedAt=at(10)), "review-api-220": record(session="s-2", pr=220)}
        rows = self.rows(self.found(windows=[(NAME, at()), ("review-api-220", at())], sessions=sessions))
        self.assertEqual([(row["tmux"], row["state"]) for row in rows], [
            (NAME, "open"), ("review-api-220", "running"), ("review-api-209", "ended"), ("review-web-7", "ended")])
        self.assertEqual((rows[0]["until"], rows[0]["can"]["end"], rows[0]["mine"]), (at(40), "review-close", True))
        self.assertEqual((rows[1]["can"]["end"], rows[1]["can"]["term"]), ("review-stop", True))
        self.assertEqual((rows[2]["can"]["end"], rows[2]["can"]["term"]), ("", False))

    def test_a_session_no_record_holds_shows_as_ended(self):
        reviews.session_started(self.config, record(), T0, job="review")
        [row] = self.rows(self.found(windows=[]))
        self.assertEqual((row["state"], row["why"], row["rogue"]), ("ended", reviews.NO_LONGER_HELD, ""))

    def test_a_reopened_window_gets_no_button_of_the_card_while_a_pass_of_its_pr_is_held(self):
        """The card's Open terminal and End session act on the PR's pass first: never offered for another window."""
        reopened = record(tmux=NAME + "-2", lastInput=at())
        reviews.session_started(self.config, reopened, T0, job="reopened session")
        alone = self.found(windows=[(NAME + "-2", at())], reopened={NAME + "-2": reopened})
        [row] = self.rows(alone)
        self.assertEqual((row["state"], row["can"]["term"], row["can"]["end"]), ("open", True, "review-close"))
        reviews.session_started(self.config, record(session="s-2"), T0 + timedelta(minutes=5), job="review")
        both = self.found(windows=[(NAME + "-2", at()), (NAME, at(5))], reopened={NAME + "-2": reopened},
                          sessions={NAME: record(session="s-2", startedAt=at(5))})
        rows = {row["tmux"]: row for row in self.rows(both)}
        self.assertEqual((rows[NAME + "-2"]["can"]["term"], rows[NAME + "-2"]["can"]["end"]), (False, ""))
        self.assertEqual(rows[NAME]["can"]["end"], "review-stop")

    def test_export_only_for_a_session_past_json_keeps(self):
        reviews.session_started(self.config, record(), T0, job="review")
        reviews.session_ended(self.config, record(), "finished", T0)
        [row] = self.rows(self.found())
        self.assertFalse(row["can"]["export"])
        prwatch.write_json(background.home(self.config, "past.json"), {"api#215": [record()]})
        [row] = self.rows(self.found())
        self.assertTrue(row["can"]["export"])

    def test_the_count_comes_from_the_records_and_the_last_check(self):
        self.records(sessions={NAME: record()}, reopened={NAME + "-2": record(), "x.next": {"pending": True}})
        prwatch.write_json(background.home(self.config, "rogue.json"), {"count": 2})
        self.assertEqual(sessionsheet.badge(self.config), {"live": 2, "rogue": 2})

    def test_end_it_asks_which_session(self):
        self.assertEqual(sessionsheet.end_it(self.config, {})[0], False)
        self.assertEqual(sessionsheet.end_it(self.config, {"pid": "12"})[0], False)

    def test_end_it_hands_the_rows_window_or_process_to_the_rogue_look(self):
        with mock.patch.object(rogue, "end_it", return_value=(True, "ended")) as ended:
            self.assertEqual(sessionsheet.end_it(self.config, {"tmux": "review-api-999"}), (True, "ended"))
            sessionsheet.end_it(self.config, {"pid": 4100})
        self.assertEqual(ended.call_args_list, [mock.call(self.config, window="review-api-999", pid=None),
                                                mock.call(self.config, window=None, pid=4100)])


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

    def test_replies_are_each_reply_once_with_its_time(self):
        reply = {"id": "m1", "model": "claude-opus-5-5", "usage": {"output_tokens": 100}}
        path = self.log({"type": "assistant", "requestId": "r1", "timestamp": "2026-10-06T10:00:00.000Z",
                         "message": dict(reply, content=[{"type": "tool_use", "id": "t1"}])},
                        {"type": "assistant", "requestId": "r1", "timestamp": "2026-10-06T10:00:01.000Z",
                         "message": dict(reply, content=[{"type": "text", "text": "x"}])},
                        {"type": "assistant", "requestId": "r2", "timestamp": "2026-10-06T11:00:00.000Z",
                         "message": {"id": "m2", "model": "claude-sonnet-5-5", "usage": {"output_tokens": 1000},
                                     "content": []}})
        self.assertEqual(sessionfile.replies(path), [("2026-10-06T10:00:00.000Z", 500.0),
                                                     ("2026-10-06T11:00:00.000Z", 3000.0)])
        self.assertEqual(sessionfile.units_since([path, os.path.join(self.state, "gone.jsonl")],
                                                 "2026-10-06T10:30:00Z"), 3000.0)
        self.assertEqual(sessionfile.tally(path)["units"], 3500)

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
