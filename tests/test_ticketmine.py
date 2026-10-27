"""Start in my session's launch (bin/ticketmine.py): your own session on a ticket opens in your folder of the repo, in a
window of PR Watch's tmux server that is no review's, named with the key, its first prompt the skill's line, and
nothing of PR Watch's: no guard, no permission mode, no model. No folder of yours, no Claude Code, or one of yours
still running there: refused with why, nothing started; one that ends at once says how, its window gone. A ticket's
ACTS go through it. No sandbox: a temporary folder, tmux swapped out; seconds."""
import os
import re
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
from core import home, tmux, tools  # noqa: E402
import background  # noqa: E402
import devhands  # noqa: E402
from health import sessionlist  # noqa: E402
import launches  # noqa: E402
import ticketmine  # noqa: E402
import ticketstart  # noqa: E402

PROMPT = "Use the ticket-workflow skill: let's work on ABC-8"
NAME = "ABC-8 · ticket-workflow"


class Open(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-ticketmine-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.folder = os.path.join(self.tmp, "api")
        os.makedirs(self.folder)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [],
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com", "folder": self.folder}]}
        self.home = os.path.join(self.tmp, "home")        # not this Mac's ~/.docker: a test installs Docker
        environ = mock.patch.dict(os.environ, {"HOME": self.home})
        environ.start()
        self.addCleanup(environ.stop)
        for name in ("DOCKER_CONFIG", "DOCKER_CONTEXT", "DOCKER_HOST"):
            os.environ.pop(name, None)
        self.calls, self.running, self.how, self.killed = [], set(), None, []
        stands = ((tmux, "run", self.answer), (tools, "find", lambda name: f"/bin/{name}"),
                  (tmux, "alive", lambda name: name in self.running),
                  (tmux, "server_of", lambda name: "pr-watch" if self.calls else None),   # its window, once made
                  (background, "pane_path", lambda claude, state_dir="": "/bin"), (tmux, "dead", lambda name: self.how),
                  (tmux, "kill", self.killed.append))
        for module, name, fake in stands:
            patched = mock.patch.object(module, name, fake)
            patched.start()
            self.addCleanup(patched.stop)
        patched = mock.patch.object(ticketmine, "STARTUP", 0)
        patched.start()
        self.addCleanup(patched.stop)

    def answer(self, *args, server=tmux.SERVER):
        self.calls.append(args)
        return subprocess.CompletedProcess(args, 0, "", "")

    def open(self):
        return ticketmine.open_session(self.config, "ABC-8", "api", NAME, PROMPT)

    def test_a_docker_install_gives_it_pr_watch_s_docker_config(self):
        os.makedirs(os.path.join(self.home, ".docker"))
        with open(os.path.join(self.home, ".docker", "config.json"), "w") as config:
            config.write('{"credsStore": "desktop"}')
        self.open()
        own = os.path.join(self.config["state_dir"], "docker")
        self.assertIn(f"DOCKER_CONFIG={own}", self.calls[0])
        self.assertTrue(os.path.exists(os.path.join(own, "config.json")))

    def test_it_gets_the_shared_session_setup_no_page_the_repos_host_and_this_installs_config(self):
        self.config["repos"][0]["host"] = "ghe.acme.test"
        with mock.patch.object(home, "explicit", lambda: "/test/config.json"):
            self.open()
        for pair in ("GH_BROWSER=true", "GH_HOST=ghe.acme.test", "PR_WATCH_CONFIG=/test/config.json",
                     "PR_WATCH_BACKGROUND=pr-watch+mine-ABC-8"):
            self.assertIn(pair, self.calls[0])

    def test_it_opens_in_your_folder_named_with_the_key_and_nothing_of_pr_watch_s(self):
        opened = self.open()
        window = "pr-watch+mine-ABC-8"
        self.assertEqual({key: opened[key] for key in ("name", "tmux", "where")},
                         {"name": NAME, "tmux": window, "where": self.folder})
        self.assertEqual([launches.run_as(call) for call in self.calls], [
            ["new-session", "-d", "-s", window, "-c", self.folder, "-e",
             "PR_WATCH_BACKGROUND=pr-watch+mine-ABC-8", "-e", "PATH=/bin", "-e", "PYTHONDONTWRITEBYTECODE=1", "-e",
             "GH_BROWSER=true", "/bin/claude", PROMPT,
             "--session-id", opened["session"], "--name", NAME, ";", "set-option", "-w", "-t", f"={window}:",
             "remain-on-exit", "on"],
            ["set-option", "-w", "-t", f"={window}:", "remain-on-exit", "off"]], "kept only while it starts")
        self.assertNotIn(PROMPT, self.calls[0], "its prompt through a file: tmux refuses a long command (firstprompt)")
        for flag in ("--settings", "--permission-mode", "--model", "--allowedTools"):
            self.assertNotIn(flag, self.calls[0], "your settings and your permissions, as a session you open")
        self.assertFalse(window.startswith(sessionlist.TMUX_PREFIX), "no review's window: counted as yours")
        self.assertFalse(window.startswith(devhands.PREFIX), "none Auto-fix started (ui/owner/ reads that name)")

    def test_a_long_first_prompt_reaches_it_whole_and_tmux_gets_only_its_file(self):
        """Its first prompt may carry your instructions, of any length; tmux refuses a command over about 16 KB."""
        text = PROMPT + " " + "x" * 40 * 1024
        opened = ticketmine.open_session(self.config, "ABC-8", "api", NAME, text)
        self.assertLess(launches.tmux_bytes(self.calls[0]), launches.TMUX_MAX)
        run = launches.run_as(self.calls[0])
        self.assertEqual(run[run.index("/bin/claude") + 1:run.index("/bin/claude") + 4],
                         [text, "--session-id", opened["session"]])

    def test_one_tmux_refuses_leaves_no_prompt_file(self):
        """No prune() takes a session on code's job folder: its prompt file goes at once (firstprompt.drop())."""
        refused = lambda *args, server=None: subprocess.CompletedProcess(args, 1, "", "command too long")   # noqa: E731
        with mock.patch.object(tmux, "run", refused), \
                self.assertRaisesRegex(devhands.Refused, "^tmux: command too long$"):
            self.open()
        self.assertEqual(os.listdir(os.path.join(self.config["state_dir"], "jobs")), [], "no file, no folder left")

    def test_one_that_ends_at_once_says_how_and_its_window_goes(self):
        self.how = "exited with status 1"
        with self.assertRaisesRegex(devhands.Refused, r"^it ended at once \(exited with status 1\)$"):
            self.open()
        self.assertEqual(self.killed, ["pr-watch+mine-ABC-8"])

    def test_no_folder_no_claude_or_one_still_running_opens_nothing(self):
        gone = os.path.join(self.tmp, "gone")
        self.config["repos"][0]["folder"] = gone
        with self.assertRaisesRegex(devhands.Refused, f"^your folder of api, {re.escape(gone)}, is gone: set another "):
            self.open()
        del self.config["repos"][0]["folder"]
        with mock.patch("os.path.expanduser", lambda path: self.tmp), \
                self.assertRaisesRegex(devhands.Refused, "^no folder of yours for api: none at ~/Workspace/api, "):
            self.open()                                   # a home with no ~/Workspace/api
        self.config["repos"][0]["folder"] = self.folder
        with mock.patch.object(tools, "find", lambda name: None), \
                self.assertRaisesRegex(devhands.Refused, "not installed"):
            self.open()
        self.running.add("pr-watch+mine-ABC-8")
        with self.assertRaisesRegex(devhands.Refused, "runs already"):
            self.open()
        self.assertEqual(self.calls, [])

    def test_a_ticket_s_acts_open_it_through_here(self):
        with mock.patch.object(ticketmine, "open_session", lambda *args: args):
            self.assertEqual(ticketstart.ACTS.mine(self.config, "ABC-8", "api", NAME, PROMPT),
                             (self.config, "ABC-8", "api", NAME, PROMPT))


if __name__ == "__main__":
    unittest.main()
