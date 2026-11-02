"""The window of a fix, ticket or chat session (bin/devhands.py Hands.launch) starts with the shared session setup
(core/sessionenv.py): gh opens no page, an Enterprise repo's host is GH_HOST, a test install's config is passed on;
and the start of a check or conflict session runs as `devhands.py run <job> …` through SESSION_TOP, the Top those two
features take. tmux swapped out; seconds."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import caller, home, tmux, tools  # noqa: E402
from core.sessiontop import Top  # noqa: E402
import background  # noqa: E402
import closedpr  # noqa: E402
import devhands  # noqa: E402
import prwatch  # noqa: E402
import threadcarry  # noqa: E402
from checksession import api as checksession  # noqa: E402
from conflictsession import api as conflictsession  # noqa: E402
from thread import api as thread  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com"}


class Launch(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-devhands-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}
        os.makedirs(self.config["state_dir"])
        self.calls = []
        stands = ((tmux, "run", self.answer), (tools, "find", lambda name: f"/bin/{name}"),
                  (tmux, "server_of", lambda name: None), (background, "pane_path", lambda claude, state_dir="": "/bin"),
                  (background, "trust", lambda config, where: None), (devhands, "auth", lambda where, repo: {}),
                  (home, "explicit", lambda: "/test/config.json"))
        for module, name, fake in stands:
            patched = mock.patch.object(module, name, fake)
            patched.start()
            self.addCleanup(patched.stop)

    def answer(self, *args):
        self.calls.append(args)
        return subprocess.CompletedProcess(args, 0, "", "")

    def launch(self, repo):
        devhands.Hands().launch(self.config, repo, "pr-watch+dev-1", self.tmp, "s1", "name", "text", {})
        return self.calls[0]

    def test_a_session_gets_no_page_the_repos_enterprise_host_and_this_installs_config(self):
        call = self.launch({"name": "api", "repo": "acme/api", "host": "ghe.acme.test"})
        for pair in ("GH_BROWSER=true", "GH_HOST=ghe.acme.test", "PR_WATCH_CONFIG=/test/config.json",
                     "PR_WATCH_BACKGROUND=pr-watch+dev-1"):
            self.assertIn(pair, call)

    def test_a_chat_in_no_repo_gets_the_setup_without_a_host(self):
        call = self.launch(None)
        self.assertIn("GH_BROWSER=true", call)
        self.assertFalse([part for part in call if part.startswith("GH_HOST=")])

    def test_a_session_start_is_spawned_as_devhands_run_and_runs_its_feature(self):
        state = self.config["state_dir"]
        with mock.patch.object(devhands, "spawn") as spawn:
            devhands.SESSION_TOP.spawn("check", state, "api", 230)
        spawn.assert_called_once_with(os.path.abspath(devhands.__file__), state, "check", "api", "230")
        for job, feature in (("check", checksession), ("conflict", conflictsession)):
            with mock.patch.object(sys, "argv", ["devhands.py", "run", job, "api", "230", state]), \
                    mock.patch.object(prwatch, "load", return_value=self.config), \
                    mock.patch.object(feature, "run") as run:
                devhands.main()
            run.assert_called_once_with(devhands.SESSION_TOP, self.config, "api", 230)
        with mock.patch.object(sys, "argv", ["devhands.py", "run", "check", "api", "230", state + "-other"]), \
                mock.patch.object(prwatch, "load", return_value=self.config), \
                mock.patch.object(checksession, "run") as run:
            devhands.main()
        run.assert_not_called()

    def word(self, argv, feature, name, review=False):
        """A session's word through devhands.main(): (the feature's function, its call, what it printed, the exit
        code); the PR is open, the session `s1`, the feature's function answers (0, "said")."""
        with mock.patch.object(sys, "argv", ["devhands.py", *argv]), \
                mock.patch.object(prwatch, "load", return_value=self.config), \
                mock.patch.object(prwatch, "find_repo", return_value=API), \
                mock.patch.object(closedpr, "refuse"), mock.patch.object(devhands.health, "is_review", return_value=review), \
                mock.patch.object(caller, "who", return_value={"session": "s1"}), \
                mock.patch.object(thread, "claim", return_value=True), mock.patch.object(threadcarry, "spawn") as spawn, \
                mock.patch.object(feature, name, return_value=(0, "said")) as called, \
                mock.patch("builtins.print") as printed, self.assertRaises(SystemExit) as out:
            devhands.main()
        self.spawned = spawn.call_args_list
        return called.call_args_list, printed.call_args_list, out.exception.code

    def test_the_check_sessions_words_run_through_devhands(self):
        note = os.path.join(self.tmp, "note.md")
        with open(note, "w") as out:
            out.write("the note")
        calls, printed, code = self.word(["check", "staged", "api", "230", "--note", note], checksession, "staged")
        self.assertEqual((calls, printed, code), ([mock.call(devhands.SESSION_TOP, self.config, API, 230, "s1", "the note")],
                                                  [mock.call("said")], 0))
        self.assertEqual(self.spawned, [mock.call("api", 230)], "given to the review now")
        calls, printed, code = self.word(["check", "staged", "api", "230"], checksession, "staged")
        self.assertEqual(calls, [mock.call(devhands.SESSION_TOP, self.config, API, 230, "s1", "")], "no note")
        calls, printed, code = self.word(["check", "call", "api", "230", "it needs a secret"], checksession, "give_up")
        self.assertEqual((calls, code), ([mock.call(self.config, API, 230, "s1", "it needs a secret")], 0))
        self.assertEqual(self.spawned, [], "a call is not given to the review")

    def test_the_conflict_sessions_words_run_through_devhands(self):
        calls, printed, code = self.word(["conflict", "solved", "api", "230"], conflictsession, "solved")
        self.assertEqual((calls, printed, code), ([mock.call(devhands.SESSION_TOP, self.config, API, 230, "s1")],
                                                  [mock.call("said")], 0))
        calls, printed, code = self.word(["conflict", "call", "api", "230", "which side wins?"], conflictsession, "give_up")
        self.assertEqual((calls, code), ([mock.call(self.config, API, 230, "s1", "which side wins?")], 0))

    def test_a_word_said_wrong_prints_its_usage_and_a_reviews_is_refused(self):
        for argv, feature in ((["check", "staged", "api"], checksession), (["check", "call", "api", "230"], checksession),
                              (["check", "staged", "api", "x"], checksession), (["conflict", "solved", "api"], conflictsession),
                              (["conflict", "call", "api", "230"], conflictsession), (["check"], checksession)):
            with mock.patch.object(sys, "argv", ["devhands.py", *argv]), self.assertRaises(SystemExit) as out:
                devhands.main()
            self.assertEqual(out.exception.code, feature.USAGE, argv)
        for argv, feature, name in ((["check", "call", "api", "230", "why"], checksession, "give_up"),
                                    (["conflict", "solved", "api", "230"], conflictsession, "solved")):
            calls, printed, code = self.word(argv, feature, name, review=True)
            self.assertEqual((calls, code), ([], f"pr-watch: the {argv[0]} words are the {argv[0]} session's, not the review's"))

    def test_the_control_script_runs_the_four_words_through_devhands(self):
        """pr-watch-ctl.sh is the sessions' only way in: said wrong, each word prints its feature's usage."""
        config = os.path.join(self.tmp, "config.json")
        with open(config, "w") as f:
            f.write("{}")
        for word, usage in (("check-staged", checksession.USAGE), ("check-call", checksession.USAGE),
                            ("conflicts-solved", conflictsession.USAGE), ("conflicts-call", conflictsession.USAGE)):
            done = subprocess.run([os.path.join(REPO, "bin", "pr-watch-ctl.sh"), word], capture_output=True, text=True,
                                  env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false", PR_WATCH_CONFIG=config))
            self.assertEqual((done.returncode, done.stderr.strip()), (1, usage.strip()), word)

    def test_the_rules_are_the_sessions_one_fixed_list_in_dont_ask_mode(self):
        flags = devhands.SESSION_TOP.rules("pr-check", ("check-staged",), ("git add *",), "/work/api-230", ["pytest"])
        allowed = flags[flags.index("--allowedTools") + 1:flags.index("--disallowedTools")]
        self.assertEqual(flags[:4], ["--permission-mode", "dontAsk", "--add-dir", "/work/api-230"])
        for rule in ("Read", "Skill(pr-check)", "Bash(pytest *)", "Bash(git add *)", "Write(//work/api-230/**)"):
            self.assertIn(rule, allowed)
        self.assertEqual(len([rule for rule in allowed if rule.endswith(" check-staged *)")]), 2, "as typed, and quoted")
        self.assertFalse([rule for rule in allowed if "check-call" in rule or "git push" in rule], "only its word")
        self.assertIn("Bash(pytest deploy*)", flags[flags.index("--disallowedTools"):])

    def test_the_session_top_has_every_name_the_two_sessions_ask(self):
        """Cannot fail first: it checks the Top the same build adds. A name dropped from SessionTop would fail at the
        first live start (core/sessiontop.py: the shape both features take)."""
        asked = set(Top.__annotations__) | {name for name, one in vars(Top).items()
                                            if callable(one) and not name.startswith("_")}
        self.assertEqual(len(asked), 13, "host, push, Refused and the ten functions")
        self.assertEqual([name for name in sorted(asked) if not hasattr(devhands.SESSION_TOP, name)], [])


if __name__ == "__main__":
    unittest.main()
