"""Claude's sessions in core (ARCHITECTURE.md, "Core"): where tmux and claude are, pr-watch's own tmux server, a
session's environment, a message typed into its window and one sent to its socket. Each is in bin/core/ with no old
name left, types its functions, and pyright finds no fault in it (tests/typecheck.py: on this Mac only); the tmux
calls have a stand-in (fakes.Tmux). That each imports only core: tests/test_layers.py. Seconds."""
import json
import os
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
from core import claudesettings, fakes, messenger, ownmodes, paneinput, sessionenv, tmux, tools  # noqa: E402
import typecheck  # noqa: E402

MOVED = (messenger, ownmodes, paneinput, sessionenv, tmux, tools)
OLD_NAMES = ("tool", "server_of", "dead", "alive", "kill", "attach_command", "SERVER", "OLD_SERVER", "TOOL_DIRS")


class InCore(unittest.TestCase):
    """Item "Move-out: reviews into a plugin, part 2", part 1."""

    def test_they_live_in_core_and_no_old_name_is_left(self):
        for name in ("messenger", "paneinput", "sessionenv"):
            self.assertFalse(os.path.exists(os.path.join(REPO, "bin", name + ".py")), f"bin/{name}.py is left")
        self.assertEqual([name for name in OLD_NAMES if hasattr(background, name)], [],
                         "background.py keeps none of the tmux names: its callers use core's")
        self.assertIs(background.tmux, tmux, "background's tmux is core's module, no function of its own")

    def test_each_function_has_its_types(self):
        for module in MOVED:
            own = [name for name in typecheck.untyped(module) if getattr(module, name).__module__ == module.__name__]
            self.assertEqual(own, [], module.__name__)

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_them(self):
        code, said = typecheck.check("core", [module.__name__.split(".")[-1] for module in MOVED])
        self.assertEqual(code, 0, said)


class Tools(unittest.TestCase):

    def test_a_given_path_wins_and_one_that_does_not_run_is_none(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_CLAUDE": sys.executable}):
            self.assertEqual(tools.find("claude"), sys.executable)
        with mock.patch.dict(os.environ, {"PR_WATCH_TMUX": os.path.join(TESTS, "no-such-tmux")}):
            self.assertIsNone(tools.find("tmux"), "a path given that runs nothing: not installed")


class TheStandIn(unittest.TestCase):
    """fakes.Tmux answers core/tmux.py's calls as a server would: what runs, how it ended, what it shows."""

    def setUp(self):
        self.fake = fakes.Tmux({"pr-watch-api-7": {}, "pr-watch-old-3": {"server": tmux.OLD_SERVER},
                                "pr-watch-api-9": {"dead": "exited with status 1", "screen": "Error: boom\n"}})
        patch = mock.patch.object(tmux, "run", self.fake)
        patch.start()
        self.addCleanup(patch.stop)

    def test_a_session_runs_on_its_server_and_its_end_is_told(self):
        self.assertEqual(tmux.server_of("pr-watch-api-7"), tmux.SERVER)
        self.assertEqual(tmux.server_of("pr-watch-old-3"), tmux.OLD_SERVER, "one an older version started")
        self.assertIsNone(tmux.server_of("pr-watch-api-8"))
        self.assertTrue(tmux.alive("pr-watch-api-7"))
        self.assertFalse(tmux.alive("pr-watch-api-9"))
        self.assertEqual(tmux.dead("pr-watch-api-9"), "exited with status 1")
        self.assertEqual(tmux.run("capture-pane", "-p", "-t", "=pr-watch-api-9:").stdout, "Error: boom\n")

    def test_kill_closes_it_on_either_server_and_a_new_one_runs(self):
        tmux.kill("pr-watch-old-3")
        tmux.kill("pr-watch-api-7")
        self.assertEqual(self.fake.names(), ["pr-watch-api-9"])
        self.assertEqual(tmux.run("new-session", "-d", "-s", "pr-watch-api-8", "claude").returncode, 0)
        self.assertTrue(tmux.alive("pr-watch-api-8"))
        self.assertEqual(tmux.run("new-session", "-d", "-s", "pr-watch-api-8", "claude").returncode, 1,
                         "a name taken: tmux says duplicate session")
        self.assertIn((tmux.SERVER, ("kill-session", "-t", "=pr-watch-api-7")), self.fake.calls)

    def test_a_key_or_paste_into_a_gone_window_is_refused_as_tmux_refuses_it(self):
        self.assertTrue(paneinput.key("pr-watch-api-7", "Escape"))
        self.assertFalse(paneinput.key("pr-watch-api-8", "Escape"), "no such window: tmux says can't find session")
        self.assertEqual(paneinput.type_into("pr-watch-api-8", "hi"), paneinput.REFUSED)
        self.assertEqual(tmux.run("list-panes", "-a").returncode, 0, "a call that names no session")

    def test_attach_names_the_server(self):
        self.assertEqual(tmux.attach_command("pr-watch-api-7"), "tmux -L pr-watch attach -t pr-watch-api-7")


class ClaudeSettings(unittest.TestCase):

    def test_every_session_settings_file_turns_attribution_and_suggested_prompts_off(self):
        """A faint suggested prompt such as "check CI on team-repo 120" reads as a line someone typed."""
        settings = json.loads(claudesettings.dumps({"PreToolUse": []}))
        self.assertEqual(settings["hooks"], {"PreToolUse": []})
        self.assertEqual(settings["attribution"], claudesettings.ATTRIBUTION_OFF)
        self.assertIs(settings["promptSuggestionEnabled"], False)


class SessionEnv(unittest.TestCase):

    def test_the_pairs_name_the_session_its_config_and_path_and_gh_opens_no_page(self):
        pairs = sessionenv.pairs("pr-watch-api-7", "/bin:/usr/bin", "/c/config.json")
        values = pairs[1::2]
        self.assertEqual(set(pairs[0::2]), {"-e"})
        self.assertEqual(values, ["PR_WATCH_BACKGROUND=pr-watch-api-7", "PR_WATCH_CONFIG=/c/config.json",
                                  "PATH=/bin:/usr/bin", sessionenv.NO_BYTECODE, sessionenv.NO_PAGE])
        self.assertEqual(sessionenv.NO_PAGE, "GH_BROWSER=true")

    def test_no_config_pair_unless_the_install_got_an_override(self):
        """~/.pr-watch is the default of every copy: a session finds it without being told (core/home.py)."""
        values = sessionenv.pairs("pr-watch-api-7", "/bin", None)[1::2]
        self.assertEqual(values, ["PR_WATCH_BACKGROUND=pr-watch-api-7", "PATH=/bin", sessionenv.NO_BYTECODE, sessionenv.NO_PAGE])

    def test_a_repo_on_an_enterprise_host_gives_its_session_that_host_for_every_gh_call(self):
        """A pass's bare `gh api repos/…` went to github.com and a reply on an Enterprise PR failed with 404."""
        enterprise = sessionenv.pairs("pr-watch-api-7", "/bin", "/c/config.json", "github.example.com")[1::2]
        self.assertIn("GH_HOST=github.example.com", enterprise)
        for own in ("github.com", None, ""):
            self.assertFalse([value for value in sessionenv.pairs("pr-watch-api-7", "/bin", "/c/config.json", own)[1::2]
                              if value.startswith("GH_HOST")], f"host {own!r}: gh's own default is right")


class Messenger(unittest.TestCase):
    """What core's messenger reads of the top comes in as arguments: the session list, the model's flags."""

    def test_a_gone_session_is_not_sent_to_and_a_missing_claude_fails(self):
        listed = mock.Mock(newest=lambda session, found: None, sessions=lambda: [])
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(messenger.send({"session": "s-1", "name": "API-1", "cwd": "/w"}, "hi", folder, listed),
                             (messenger.UNREACHED, messenger.GONE))
            listed = mock.Mock(newest=lambda session, found: {"socket": "/s/1.sock"}, sessions=lambda: [])
            with mock.patch.object(tools, "find", return_value=None):
                self.assertEqual(messenger.send({"session": "s-1", "name": "API-1", "cwd": "/w"}, "hi", folder,
                                                listed), ("failed", "Claude Code is not installed"))


    def run_in(self, *mode):
        """The flags of the messenger's `claude -p` run, `mode` its permission mode when given, nothing started."""
        listed = mock.Mock(newest=lambda session, found: {"socket": "/s/1.sock"}, sessions=lambda: [])
        done = mock.Mock(stdout="SENT", stderr="", returncode=0)
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(tools, "find", return_value="/bin/claude"), \
                mock.patch.object(messenger.commands, "outside", return_value=done) as run:
            self.assertEqual(messenger.send({"session": "s-1", "name": "API-1", "cwd": "/w"}, "hi", folder, listed, (),
                                            None, *mode), ("sent", ""))
        args = run.call_args.args[0]
        return args[args.index("--permission-mode") + 1], args.count("--permission-mode")

    def test_it_runs_in_the_told_sessions_mode_and_dont_ask_without_one(self):
        """Item "PR Watch's messages to its own sessions are never held for approval in their window": Claude Code
        holds a message only between sessions in different modes, so the messenger runs in the told session's."""
        self.assertEqual(self.run_in("auto"), ("auto", 1), "a ticket's session: auto mode")
        self.assertEqual(self.run_in(), ("dontAsk", 1), "a session of yours: as before, so it may still be held")


class OwnModes(unittest.TestCase):
    """The mode each session PR Watch started runs in, kept at its launch (core/ownmodes.py)."""

    def test_a_kept_mode_is_read_back_by_session_and_goes_with_it(self):
        with tempfile.TemporaryDirectory() as state:
            ownmodes.keep(state, "s-1", ["--model", "opus", "--permission-mode", "auto", "--allowedTools", "x"])
            ownmodes.keep(state, "s-2", ["--permission-mode", "dontAsk"])
            self.assertEqual((ownmodes.of(state, "s-1"), ownmodes.of(state, "s-2")), ("auto", "dontAsk"))
            self.assertIsNone(ownmodes.of(state, "s-3"), "a session of yours: none kept")
            self.assertIsNone(ownmodes.of(state, None))
            ownmodes.drop(state, "s-1")
            self.assertIsNone(ownmodes.of(state, "s-1"))
            ownmodes.drop(state, "s-1")                   # twice: no fault

    def test_only_a_mode_it_knows_is_kept_or_read(self):
        """A mode file is a flag of the messenger's run: never one that skips Claude Code's checks, never a path."""
        with tempfile.TemporaryDirectory() as state:
            ownmodes.keep(state, "s-1", ["--permission-mode", "bypassPermissions"])
            ownmodes.keep(state, "s-2", ["--model", "opus"])
            ownmodes.keep(state, "../s-3", ["--permission-mode", "auto"])
            self.assertEqual([ownmodes.of(state, sid) for sid in ("s-1", "s-2", "../s-3")], [None, None, None])
            os.makedirs(os.path.join(state, ownmodes.FOLDER), exist_ok=True)
            with open(os.path.join(state, ownmodes.FOLDER, "s-4"), "w") as kept:
                kept.write("--dangerously-skip-permissions")
            self.assertIsNone(ownmodes.of(state, "s-4"))


if __name__ == "__main__":
    unittest.main()
