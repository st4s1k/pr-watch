"""A story's session shows its PRs' state in a status line (bin/storystatus.py): the check writes one line per PR of the
story to the ticket's folder, from the cards it just read; Claude Code's statusLine prints the file. No Claude turn.
Temporary folders; the story of a PR is given."""
import json
import os
import shlex
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import files  # noqa: E402
import devhands  # noqa: E402
import storystatus  # noqa: E402
from tickets import starts, work  # noqa: E402


def card(number, state="green", base="main", head="b%d"):
    return {"number": number, "ci": {"state": state}, "base": base, "branch": head % number}


class Status(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "repos": [{"name": "api"}]}
        os.makedirs(self.config["state_dir"])
        files.write_json(starts.path(self.config["state_dir"]),
                         {"ABC-1": {"key": "ABC-11", "state": "started"}, "ABC-2": {"key": "ABC-2", "state": "ended"}})
        self.file = os.path.join(work.folder(self.config["state_dir"], "ABC-11"), storystatus.FILE)
        patch = mock.patch.object(storystatus, "story_of", return_value="ABC-1")
        patch.start()
        self.addCleanup(patch.stop)

    def write(self, mine):
        storystatus.write(self.config, {"api": {"mine": mine}})
        with open(self.file) as source:
            return source.read().splitlines()

    def test_a_story_with_two_prs_one_merged_writes_two_lines(self):
        self.write([card(112, "red"), card(113)])
        self.assertEqual(self.write([card(112, "red")]), ["#112 check red", "#113 merged"])

    def test_a_pr_waiting_on_another_open_pr_reads_so_and_one_with_nothing_open_says_it(self):
        lines = self.write([card(109), card(110, base="b109"), card(111, "running")])
        self.assertEqual(lines, ["#109 nothing open", "#110 waits on #109", "#111 checks running"])

    def test_findings_of_the_private_review_are_counted_until_marked(self):
        record = {"findings": [{"mark": ""}, {"mark": "done"}, {"mark": ""}]}
        with mock.patch.object(storystatus.selfreview, "read", return_value=record):
            self.assertEqual(self.write([card(108)]), ["#108 2 findings"])

    def test_a_story_whose_session_does_not_run_gets_no_file(self):
        with mock.patch.object(storystatus, "story_of", return_value="ABC-2"):
            storystatus.write(self.config, {"api": {"mine": [card(1)]}})
        self.assertFalse(os.path.exists(self.file))

    def test_the_launch_settings_name_the_command_that_prints_the_file(self):
        settings = json.loads(devhands.with_status('{"hooks": {}}', self.file))
        self.assertEqual(settings["statusLine"], {"type": "command", "command": f"cat {shlex.quote(self.file)} 2>/dev/null"})
        self.assertEqual(list(settings["hooks"]), ["UserPromptSubmit"], "and the hook that adds it to each prompt")


if __name__ == "__main__":
    unittest.main()
