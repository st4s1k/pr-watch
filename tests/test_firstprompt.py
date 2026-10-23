"""A new session's first prompt goes through a file, never on tmux's command line (bin/reviews/firstprompt.py): tmux refuses a
command over about 16 KB ("command too long"). On 2026-10-09 your session's long message to the review, and then
a PR's long review prompt, started no session so. The shell the command runs hands Claude Code the whole text as
its first argument, as before. No sandbox: a temporary folder and a stand-in claude that writes down its arguments;
seconds."""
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
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
import firstprompt  # noqa: E402
from reviews import jobfiles, launch  # noqa: E402
import launches  # noqa: E402

LONG = ("Say $(echo run) `echo run` $HOME \"quoted\" 'single' \\ ; & | * ~ é ✓\n" * 700)[:40 * 1024] + "end"
STAND_IN = "#!/usr/bin/python3\nimport json, sys\nopen(sys.argv[0] + '.args', 'w').write(json.dumps(sys.argv[1:]))\n"


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-firstprompt-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "auto_review": {}, "reference_repos": [], "repos": []}
        self.claude = os.path.join(self.tmp, "claude")
        with open(self.claude, "w") as out:
            out.write(STAND_IN)
        os.chmod(self.claude, 0o755)

    def run_it(self, command, *flags):
        """The command as tmux runs it: what the stand-in claude got."""
        done = subprocess.run([*command, *flags], capture_output=True, text=True, timeout=30)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(self.claude + ".args") as source:
            return json.load(source)


class TheCommand(Base):

    def test_a_40_kb_prompt_reaches_claude_whole_and_tmux_gets_a_short_command(self):
        command = firstprompt.command(self.config, "s1", self.claude, LONG)
        self.assertLess(launches.tmux_bytes(command), 1024, command)
        self.assertNotIn(LONG, command)
        self.assertEqual(self.run_it(command, "--session-id", "s1", "--name", "review api #7"),
                         [LONG, "--session-id", "s1", "--name", "review api #7"], "the text as given, no shell read it")
        self.assertFalse(os.path.exists(jobfiles.home(self.config, "s1")), "read once, then its file and folder go")

    def test_a_reviews_job_folder_keeps_its_scripts_link(self):
        here = jobfiles.link(self.config, "s1")
        command = firstprompt.command(self.config, "s1", self.claude, "Review PR 7")
        self.assertEqual(self.run_it(command)[0], "Review PR 7")
        self.assertEqual(os.listdir(jobfiles.home(self.config, "s1")), [os.path.basename(jobfiles.installed()[0])],
                         "its prompt file gone, its link kept")
        self.assertTrue(os.path.isdir(here), "its scripts are still reached through it")

    def test_a_start_tmux_refused_drops_its_file_and_its_empty_folder(self):
        firstprompt.command(self.config, "s1", self.claude, LONG)
        firstprompt.drop(self.config, "s1")
        self.assertFalse(os.path.exists(jobfiles.home(self.config, "s1")))
        firstprompt.drop(self.config, "s1")               # nothing left: nothing to do

    def test_no_prompt_is_claude_alone_and_writes_nothing(self):
        for prompt in (None, ""):
            self.assertEqual(firstprompt.command(self.config, "s1", self.claude, prompt), [self.claude])
        self.assertFalse(os.path.exists(jobfiles.home(self.config)))


class AReviewStart(Base):
    """A review's start (bin/reviews/launch.py) whose prompt is 40 KB: a PR's review failed so at
    every check from 2026-10-09 22:47Z, and no review started all night."""

    def test_its_tmux_command_stays_short_and_its_first_message_is_the_whole_prompt(self):
        repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
        with mock.patch.object(launch, "prompt_of", return_value=LONG):
            args = launches.new_session(self.config, repo, {"pr": 215}, self.tmp,
                                        datetime(2026, 10, 9, 22, 47, tzinfo=timezone.utc), "s-1",
                                        os.path.join(self.tmp, "bin"), raw=True)
        self.assertLess(launches.tmux_bytes(args), launches.TMUX_MAX)
        self.assertNotIn(LONG, args)
        run = launches.run_as(args)
        claude = run.index(launches.CLAUDE)
        whole = LONG + launch.keepgoing.standing({"kind": "full", "model": "default"})   # on Opus: the paragraph last
        self.assertEqual(run[claude + 1:claude + 4], [whole, "--session-id", "s-1"])
        self.assertEqual(run[-7:], [";", "set-option", "-w", "-t", "=pr-watch-api-215:", "remain-on-exit", "on"],
                         "its window still kept for how it ended")

    def test_a_public_review_may_read_its_own_folder(self):
        repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
        with mock.patch.object(launch, "prompt_of", return_value="Review"):
            run = launches.new_session(self.config, repo, {"pr": 215}, self.tmp,
                                       datetime(2026, 10, 9, 22, 47, tzinfo=timezone.utc), "s-1",
                                       os.path.join(self.tmp, "bin"))
        own = launch.records.home(self.config, "pr-watch-api-215")
        added = [run[at + 1] for at, arg in enumerate(run) if arg == "--add-dir"]
        self.assertIn(own, added)


if __name__ == "__main__":
    unittest.main()
