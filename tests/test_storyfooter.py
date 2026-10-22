"""A story's session sees its PRs' state with every message (bin/storyfooter.py): a message PR Watch sends it carries
the lines of the story's file as they are at the send, and a prompt typed there gets them from the launch settings'
hook. Temporary folders; the messenger is replaced."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import files  # noqa: E402
import devhands  # noqa: E402
import storystatus  # noqa: E402
from reviews import messages, storyfooter  # noqa: E402
from tickets import starts, work  # noqa: E402


class Footer(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}
        os.makedirs(self.config["state_dir"])
        files.write_json(starts.path(self.config["state_dir"]),
                         {"ABC-1": {"key": "ABC-1", "state": "started", "session": "s-story"}})
        self.file = os.path.join(work.folder(self.config["state_dir"], "ABC-1"), storystatus.FILE)

    def test_the_file_it_reads_is_the_one_the_story_status_writes(self):
        self.assertEqual(storyfooter.FILE, storystatus.FILE)

    def lines(self, *lines):
        files.write_text(self.file, "".join(f"{line}\n" for line in lines))

    def sent(self, session):
        with mock.patch.object(messages.messenger, "send", return_value=("sent", "")) as send, \
                mock.patch.object(messages.models, "flags", return_value=[]), \
                mock.patch.object(messages.models, "of", return_value=None):
            messages.send(self.config, {"name": "n", "session": session, "cwd": self.tmp}, "Build it")
        return send.call_args[0][1]

    def test_a_message_to_the_story_s_session_carries_its_prs_now_and_a_change_shows(self):
        self.lines("#1 check red", "#2 nothing open")
        self.assertEqual(self.sent("s-story"), "Build it\n\nYour story's PRs now:\n#1 check red\n#2 nothing open")
        self.lines("#1 nothing open", "#2 merged")
        self.assertTrue(self.sent("s-story").endswith("#1 nothing open\n#2 merged"), "the next message: the new state")

    def test_a_message_to_another_session_or_a_story_with_no_file_is_left_alone(self):
        self.assertEqual(self.sent("s-story"), "Build it", "no file yet")
        self.lines("#1 check red")
        self.assertEqual(self.sent("s-other"), "Build it")
        self.assertEqual(self.sent(None), "Build it")

    def test_a_prompt_typed_there_gets_the_lines_from_the_launch_settings_hook(self):
        self.lines("#1 2 findings")
        hook = json.loads(devhands.with_status("{}", self.file))["hooks"]["UserPromptSubmit"][0]["hooks"][0]
        self.assertEqual(hook["type"], "command")
        done = subprocess.run(hook["command"], shell=True, capture_output=True, text=True)
        self.assertEqual(done.stdout, "Your story's PRs now:\n#1 2 findings\n")
        self.lines("#1 merged")
        done = subprocess.run(hook["command"], shell=True, capture_output=True, text=True)
        self.assertEqual(done.stdout, "Your story's PRs now:\n#1 merged\n", "read at the prompt, not at the launch")


if __name__ == "__main__":
    unittest.main()
