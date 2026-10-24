"""PR Watch's own sessions start without the user's machine-wide servers (SonarQube's `docker run --pull=always` made
macOS ask "node would like to access data from other apps", 20 times in one evening, with nobody at the machine). Every
launch's --settings call adds --strict-mcp-config; a repo's own .mcp.json is passed through."""
import os
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import launchsettings  # noqa: E402


class LaunchServers(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)

    def test_a_session_starts_with_no_machine_wide_servers(self):
        args = launchsettings.args(self.folder.name, "{}", [])
        self.assertIn("--strict-mcp-config", args)
        self.assertNotIn("--mcp-config", args)

    def test_a_repos_own_mcp_json_is_passed_through(self):
        project = os.path.join(self.folder.name, "repo")
        os.makedirs(project)
        path = os.path.join(project, ".mcp.json")
        with open(path, "w") as out:
            out.write("{}")
        args = launchsettings.args(self.folder.name, "{}", [], project)
        self.assertIn("--strict-mcp-config", args)
        self.assertEqual(path, args[args.index("--mcp-config") + 1])

    def test_a_folder_without_one_adds_none(self):
        self.assertNotIn("--mcp-config", launchsettings.args(self.folder.name, "{}", [], self.folder.name))


if __name__ == "__main__":
    unittest.main()
