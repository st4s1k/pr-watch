"""The window of a fix, ticket or chat session (bin/devhands.py Hands.launch) starts with the shared session setup
(core/sessionenv.py): gh opens no page, an Enterprise repo's host is GH_HOST, a test install's config is passed on.
tmux swapped out; seconds."""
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
from core import home, tmux, tools  # noqa: E402
import background  # noqa: E402
import devhands  # noqa: E402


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


if __name__ == "__main__":
    unittest.main()
