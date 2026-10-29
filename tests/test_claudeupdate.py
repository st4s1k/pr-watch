"""An idle session PR Watch started, on an older Claude Code than the installed one, goes on in a new window on the
installed one (bin/claudeupdate.py): same session id, once per version; never one that works, waits on a prompt, or
already runs the installed one. The maintainer, 2026-10-19: a fix session on 2.1.301 refused every message while 2.1.303
sessions took theirs. No sandbox: a temporary state folder, the session list and the starter's hands given."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import claudeupdate  # noqa: E402
import devstart  # noqa: E402
from core import files  # noqa: E402
from tickets import starts  # noqa: E402

NOW = datetime(2026, 10, 19, 9, 0, tzinfo=timezone.utc)
FIX = {"state": "started", "pr": "api#107", "session": "s1", "name": "API-1 fix", "where": "/w/api-107",
       "tmux": "pr-watch+dev-api-107", "fix": True, "story": "API-1"}


class Hands:
    def __init__(self):
        self.launched = []

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), rules=None, system="",
               resume=False, status=""):
        self.launched.append({"window": window, "session": session, "name": name, "resume": resume, "text": text})


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "repos": [{"name": "api"}]}
        os.makedirs(self.config["state_dir"])
        files.write_json(devstart.path(self.config), {"API-1 in api": FIX})
        for target, value in (("claudeupdate.selfreview.read", {"branch": "feat"}),
                              ("claudeupdate.devhands.pr_rules", [])):
            patched = mock.patch(target, return_value=value)
            patched.start()
            self.addCleanup(patched.stop)
        self.hands = Hands()


class Restart(Base):

    def turn(self, version="2.1.301", busy=False, waiting="", installed="2.1.303"):
        row = {"session": "s1", "pid": 1, "busy": busy, "waiting": waiting, "version": version, "tmux": FIX["tmux"]}
        return claudeupdate.turn(self.config, NOW, [row], installed, self.hands)

    def test_an_idle_fix_session_on_an_older_version_is_resumed_once_with_its_session_id(self):
        self.assertEqual(self.turn(), ["API-1 in api"])
        self.assertEqual(self.hands.launched[0]["session"], "s1")
        self.assertEqual(self.hands.launched[0]["window"], FIX["tmux"])
        self.assertTrue(self.hands.launched[0]["resume"])
        self.assertEqual(devstart.read(self.config)["API-1 in api"]["restarted"], "2.1.303")
        self.assertEqual(self.turn(), [])                  # the row still says old until Claude Code lists the new one
        self.assertEqual(len(self.hands.launched), 1)

    def test_the_tickets_record_waits_for_the_new_process_when_the_window_is_restarted(self):
        with mock.patch("claudeupdate.ticketsession.restarting") as waiting:
            self.turn()
        waiting.assert_called_once_with(self.config, "s1", NOW)

    def test_a_busy_session_is_left(self):
        self.assertEqual(self.turn(busy=True), [])
        self.assertEqual(self.hands.launched, [])

    def test_a_session_on_a_prompt_is_left(self):
        self.assertEqual(self.turn(waiting="permission prompt"), [])

    def test_a_session_on_the_installed_version_is_left(self):
        self.assertEqual(self.turn(version="2.1.303"), [])

    def test_no_installed_version_leaves_everything(self):
        self.assertEqual(self.turn(installed=None), [])


class CheckPoint(Base):

    def test_the_check_point_gives_its_time_as_text(self):
        hooks = {}
        claudeupdate.register(mock.Mock(on=lambda point, hook: hooks.update({point: hook})))
        row = {"session": "s1", "pid": 1, "busy": False, "waiting": "", "version": "2.1.301", "tmux": FIX["tmux"]}
        claudeupdate.ticketsession.change(self.config, "API-1", {"session": "s1", "pid": 1})
        with mock.patch.object(claudeupdate.health, "sessions", return_value=[row]), \
                mock.patch.object(claudeupdate, "installed", return_value="2.1.303"), \
                mock.patch.object(claudeupdate.ticketstart, "Hands", return_value=self.hands), \
                mock.patch.object(claudeupdate.prwatch, "report") as report:
            hooks["check"](self.config, self.config["state_dir"], NOW.strftime(claudeupdate.prwatch.STAMP))
        self.assertEqual(len(self.hands.launched), 1)
        report.assert_not_called()
        self.assertEqual(devstart.read(self.config)["API-1 in api"]["restarted"], "2.1.303")
        self.assertIn("restarting", claudeupdate.ticketsession.read(self.config)["API-1"])


class RestartTicket(Base):
    """The session on a ticket (My tickets' start) is restarted the same way."""

    def setUp(self):
        super().setUp()
        files.write_json(devstart.path(self.config), {})
        self.record = {"key": "ABC-11", "repo": "api", "state": "started", "session": "s1", "tmux": "pr-watch+dev-api-ABC-1",
                       "where": "/w/api-ABC-11", "name": "ABC-11 build"}
        files.write_json(starts.path(self.config["state_dir"]), {"ABC-1": self.record})
        for target, value in (("claudeupdate.ticketstart.limits_of", {}), ("claudeupdate.ticketstart.system_of", ""),
                              ("claudeupdate.ticketstart.status_of", ""), ("claudeupdate.devhands.watched", {}),
                              ("claudeupdate.reviews.model_chosen", ([], {}))):
            patched = mock.patch(target, return_value=value)
            patched.start()
            self.addCleanup(patched.stop)

    def test_an_idle_ticket_session_on_an_older_version_is_resumed_once(self):
        row = {"session": "s1", "pid": 1, "busy": False, "waiting": "", "version": "2.1.301"}
        self.assertEqual(claudeupdate.turn(self.config, NOW, [row], "2.1.303", self.hands), ["ABC-1"])
        self.assertEqual(claudeupdate.turn(self.config, NOW, [row], "2.1.303", self.hands), [])
        self.assertEqual([one["session"] for one in self.hands.launched], ["s1"])

    def test_a_busy_ticket_session_is_left(self):
        row = {"session": "s1", "pid": 1, "busy": True, "waiting": "", "version": "2.1.301"}
        self.assertEqual(claudeupdate.turn(self.config, NOW, [row], "2.1.303", self.hands), [])


class RestartTicketGuard(Base):
    """A restart with no hands given reads the story's subtasks from Jira, for the session's guard."""

    def test_a_restart_with_no_hands_keeps_the_storys_subtasks_in_the_guard(self):
        files.write_json(devstart.path(self.config), {})
        record = {"key": "ABC-11", "repo": "api", "state": "started", "session": "s1", "tmux": "pr-watch+dev-api-ABC-1",
                  "where": "/w/api-ABC-11", "name": "ABC-11 build"}
        files.write_json(starts.path(self.config["state_dir"]), {"ABC-1": record})
        launched = []
        row = {"session": "s1", "pid": 1, "busy": False, "waiting": "", "version": "2.1.301"}
        with mock.patch("claudeupdate.tickets.subtasks_of", return_value=["ABC-12"]), \
                mock.patch("claudeupdate.ticketstart.system_of", return_value=""), \
                mock.patch("claudeupdate.ticketstart.status_of", return_value=""), \
                mock.patch("claudeupdate.devhands.watched", return_value={}), \
                mock.patch("claudeupdate.reviews.model_chosen", return_value=([], {})), \
                mock.patch("claudeupdate.devhands.Hands.launch",
                           lambda *args, **kwargs: launched.append(args[8])):
            claudeupdate.turn(self.config, NOW, [row], "2.1.303")
        log = open(os.path.join(self.config["state_dir"], "actions.log")).read()
        self.assertNotIn("did not list its subtasks", log)
        self.assertIn("ABC-12", str(launched))
