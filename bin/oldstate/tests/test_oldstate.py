"""The old-state feature alone, on the test kit: at a check, a folder that was PR Watch's state folder before
~/.pr-watch is named in the Errors panel, with what still uses it ("quit and reopen these") or, when nothing does,
with the line that removes it; gone, the line goes. Looked at most every 15 minutes. The programs that list users
(lsof, ps) are answered in the test; the folders are temporary ones. Seconds: no install, no dashboard, no Chrome."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import movehome  # noqa: E402
from kit import Kit  # noqa: E402
from oldstate import api, users  # noqa: E402

NOW = "2026-10-26T18:00:00Z"


def done(out=""):
    return subprocess.CompletedProcess([], 0, out, "")


class OldState(unittest.TestCase):

    def setUp(self):
        self.tmp = os.path.realpath(tempfile.mkdtemp(prefix="pr-watch-oldstate-"))
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.tickets = os.path.join(self.tmp, "tickets")
        self.old = os.path.join(self.tickets, ".pr-watch")
        os.makedirs(os.path.join(self.old, "docker"))
        for name, value in (("APP_SUPPORT", os.path.join(self.tmp, "Support")), ("REPO_DIR", os.path.join(self.tmp, "repo"))):
            patch = mock.patch.object(movehome, name, value)
            patch.start()
            self.addCleanup(patch.stop)
        self.kit = Kit(at=NOW, config={"tickets_dir": self.tickets}).plug(api)
        self.addCleanup(self.kit.close)
        self.asked = []
        self.lsof, self.ps = "", ""
        patch = mock.patch.object(users.commands, "outside", self.outside)
        patch.start()
        self.addCleanup(patch.stop)

    def outside(self, command, timeout=60, **options):
        self.asked.append(command[0])
        return done(self.lsof if command[0] == "lsof" else self.ps)

    def test_a_folder_a_program_still_uses_is_named_with_the_program(self):
        self.lsof = "p47110\nccom.docker.backend\n"
        self.ps = f" 47295 /Applications/Docker.app/Contents/MacOS/com.docker.build DOCKER_CONFIG={self.old}/docker HOME=/h\n"
        [(level, text)] = [(args[1], args[2]) for kind, args, _ in self.check_all() if kind == "report"]
        self.assertEqual(level, "warning")
        for wanted in (self.old, "Docker Desktop (47110, 47295)", "Quit and reopen"):
            self.assertIn(wanted, text)

    def check_all(self, minutes=0):
        self.kit.clock.move(minutes=minutes)
        self.kit.fire("check", self.kit.config(), self.kit.state_dir, self.kit.clock.stamp())
        return self.kit.reported

    def test_a_folder_nothing_uses_is_named_with_the_line_that_removes_it(self):
        [(args, fields)] = [(args, fields) for kind, args, fields in self.check_all() if kind == "report"]
        self.assertEqual(args[1], "info")
        self.assertIn("nothing uses it", args[2])
        self.assertEqual(fields["fix_hint"], f"rm -rf '{self.old}'")

    def test_the_current_state_folder_is_never_named(self):
        self.kit.settings_now["tickets_dir"] = self.tmp
        self.assertEqual(movehome.old_states(self.tickets, self.old), [])
        self.assertEqual(movehome.old_states(self.tickets, os.path.join(self.tmp, "other")), [self.old])

    def test_a_folder_that_is_gone_is_recovered(self):
        self.check_all()
        shutil.rmtree(self.old)
        self.check_all(minutes=20)
        groups = [fields["group"] for kind, _, fields in self.kit.reported if kind == "recovered" and "group" in fields]
        self.assertEqual(groups, [f"old-state-{self.old}"])

    def test_a_second_check_within_15_minutes_asks_no_program(self):
        self.check_all()
        asked = len(self.asked)
        self.assertGreater(asked, 0)
        self.check_all(minutes=10)
        self.assertEqual(len(self.asked), asked)
        self.check_all(minutes=6)
        self.assertGreater(len(self.asked), asked)

    def test_old_states_names_the_folders_the_old_configs_name(self):
        support = os.path.join(self.tmp, "Support")
        named = os.path.join(self.tmp, "named")
        os.makedirs(named)
        os.makedirs(os.path.join(support, "state"))
        with open(os.path.join(support, "config.json"), "w") as out:
            json.dump({"state_dir": named}, out)
        found = movehome.old_states(self.tickets, os.path.join(self.tmp, "home"))
        self.assertEqual(found, sorted([self.old, named, os.path.join(support, "state")]))


class Users(unittest.TestCase):

    def test_lsof_and_ps_lines_that_hold_the_folder_are_the_users(self):
        folder = "/t/.pr-watch"
        ps = (" 10 /bin/zsh A=1 DOCKER_CONFIG=/t/.pr-watch/docker\n"
              " 11 /bin/sh DOCKER_CONFIG=/t/.pr-watch B=2\n"
              " 12 /bin/sh DOCKER_CONFIG=/t/.pr-watch-other/docker\n"
              " 13 /bin/ps DOCKER_CONFIG=/t/.pr-watch/docker\n")
        with mock.patch.object(users.commands, "outside",
                               lambda command, **_: done("p5\nccom.docker.backend\n" if command[0] == "lsof" else ps)):
            self.assertEqual(users.of(folder), [(5, "Docker Desktop"), (10, "zsh"), (11, "sh")])


if __name__ == "__main__":
    unittest.main()
