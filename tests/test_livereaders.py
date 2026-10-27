"""The readers of devstarts.json and the chat records decide "running" through the process, not the kept word
"started" (bin/health/running.py): a "started" record with no live process reads dead, so takeover, the grants and the
chat do not wait on it; with ps failing and the process found by kill -0 it reads unknown, and a reader that waits
holds. Temporary folders and a real child process. Seconds."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import alive, files  # noqa: E402
from health import sessionlist  # noqa: E402
from chat import api, spec as specs, thread as chats  # noqa: E402
from chat.tests.chatcase import ECHO  # noqa: E402
import chatstart  # noqa: E402
import devcheckouts  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import handgrants  # noqa: E402
import neededtell  # noqa: E402
import ownerclash  # noqa: E402
import reviewstop  # noqa: E402
import sessiongrants  # noqa: E402
import takeover  # noqa: E402
from chat import session as chat_session  # noqa: E402

LONG_AGO = "2026-10-01T09:00:00Z"
SESSION = "s-fix"


class Quiet:
    def ended(self, config, chat):
        return ""


class Readers(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="live-readers-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.list = os.path.join(self.tmp, "sessions")
        os.makedirs(self.list)
        kept, sessionlist.FOLDER = sessionlist.FOLDER, self.list
        self.addCleanup(setattr, sessionlist, "FOLDER", kept)
        self.state = os.path.join(self.tmp, "state")
        os.makedirs(self.state)
        self.config = {"state_dir": self.state, "repos": []}
        self.sleeper = subprocess.Popen(["sleep", "60"])
        self.addCleanup(self.sleeper.kill)
        files.write_json(devstart.path(self.config), {"ABC-1 in api": {
            "pr": "api#108", "ticket": "ABC-1", "state": "started", "session": SESSION, "name": "Fixing #108",
            "tmux": "pr-watch+dev-api", "at": LONG_AGO}})
        api.add_spec(ECHO)
        self.addCleanup(specs.SPECS.pop, "echo", None)
        self.chat = chats.open_chat(self.state, "echo", {}, datetime(2026, 10, 1, 9, tzinfo=timezone.utc))
        self.chat = chats.update(self.state, self.chat["id"], session=SESSION, tmux="pr-watch+chat-x")

    def process(self, pid):
        with open(os.path.join(self.list, f"{pid}.json"), "w") as out:
            json.dump({"pid": pid, "sessionId": SESSION}, out)

    def failing_ps(self):
        return mock.patch.object(alive.commands, "outside",
                                 return_value=subprocess.CompletedProcess(["ps"], 124, "", ""))

    def readers(self):
        """{name: does the reader count the "started" record as one that runs}."""
        record = devstart.read(self.config)["ABC-1 in api"]
        return {
            "sessiongrants.held_now": SESSION in sessiongrants.held_now(self.config),
            "ownerclash.fix_sessions": "api#108" in ownerclash.fix_sessions(self.config),
            "handgrants.grant_files": devhands.grants_path(self.config, SESSION) in handgrants.grant_files(self.config, "api#108"),
            "devcheckouts.own": devcheckouts.own(self.config, {"session": SESSION}) is not None,
            "takeover.given_back": takeover.given_back({"claimed": "card", "session": "s-you"}, record),
            "reviewstop.dev_records": any(one["session"] == SESSION for one in reviewstop.dev_records(self.config)),
            "chat.session.running": chat_session.running(self.config, self.chat, Quiet(), None),
            "chatstart.window": chatstart.window(self.config, self.chat["id"]) is not None,
        }

    def test_a_started_record_with_no_live_process_reads_dead_in_every_reader(self):
        with mock.patch.object(chatstart.tmux, "alive", return_value=True):
            counted = [name for name, runs in self.readers().items() if runs]
        self.assertEqual(counted, [], "these still take a dead session as running")

    def test_a_started_record_whose_process_runs_counts_in_every_reader(self):
        self.process(self.sleeper.pid)
        with mock.patch.object(chatstart.tmux, "alive", return_value=True):
            missed = [name for name, runs in self.readers().items() if not runs]
        self.assertEqual(missed, [])

    def test_ps_failing_with_the_process_found_reads_unknown_and_the_readers_hold(self):
        self.process(self.sleeper.pid)
        with self.failing_ps(), mock.patch.object(chatstart.tmux, "alive", return_value=True):
            missed = [name for name, runs in self.readers().items() if not runs]
        self.assertEqual(missed, [], "unknown is not dead: a reader that waits on it holds")

    def test_a_dead_started_session_of_a_merged_pr_is_marked_gone_for_the_ender_not_dropped(self):
        with mock.patch.object(devhands, "drop_worktree") as dropped:
            devstart.drop(self.config, ["api#108"])
        self.assertTrue(devstart.read(self.config)["ABC-1 in api"].get("gone"), "devend.ended() closes its window")
        dropped.assert_not_called()

    def test_a_fix_session_after_a_clear_still_counts_by_its_window(self):
        self.process(self.sleeper.pid)
        data = json.load(open(os.path.join(self.list, f"{self.sleeper.pid}.json")))
        data["sessionId"] = "s-after-clear"
        data["tmux"] = "pr-watch+dev-api:@1.%1"
        with open(os.path.join(self.list, f"{self.sleeper.pid}.json"), "w") as out:
            json.dump(data, out)
        self.assertIsNotNone(devcheckouts.own(self.config, {"session": "s-after-clear", "tmux": "pr-watch+dev-api"}))
        self.assertIn("api#108", ownerclash.fix_sessions(self.config))

    def test_the_asking_ticket_s_fix_session_is_told_only_while_it_runs(self):
        found = {"session": SESSION, "story": "ABC-9"}
        self.assertIsNone(neededtell.session_of(self.config, found))
        self.process(self.sleeper.pid)
        self.assertEqual(neededtell.session_of(self.config, found)["session"], SESSION)


if __name__ == "__main__":
    unittest.main()
