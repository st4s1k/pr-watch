"""dev/setup.sh on a new Mac, after git clone (the maintainer, 2026-10-13: "what if I clone the main repo, how do I
continue work"): the work folders made in pr-watch-work beside the clone, the runner's state from dev/defaults/ (and
STOPPED, so a new Mac's runner waits for Start), the LaunchAgent written and loaded, the dev board and the memory
notes linked into ~/.claude, the dev session's hooks, the logins checked with the one command for each missing; run
again, it changes nothing. Everything in a temp HOME: a clone of a made-up repo whose dev/ is a copy of the tools, a
fake launchctl, gh and claude first on PATH. Never the real ~/Library, ~/.claude or LaunchAgent.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_setup.py'
"""
import json
import os
import plistlib
import re
import shutil
import subprocess
import unittest

import cleanup

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
WORK = ["bugfix", "bugs", "dev", "fix", "park", "park-bugs", "park-testfix", "queue", "queue-bugs", "queue-testfix", "release",
        "ship", "test", "testfix", "testfix-fix"]

FAKE = """#!/bin/bash
echo "$(basename "$0") $*" >> "$HOME/calls"
case "$(basename "$0") $1 $2" in
  "launchctl print"*) exit 1 ;;                      # not loaded yet
  "gh auth"*) exit 1 ;;                              # not logged in
  "claude auth"*) echo '{"loggedIn": false}' ;;
esac
exit 0
"""


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, check=True).stdout.strip()


class Setup(unittest.TestCase):
    def setUp(self):
        self.top = os.path.realpath(cleanup.temp_folder(self))
        self.home = os.path.join(self.top, "home")
        self.clone = os.path.join(self.top, "src", "pr-watch")
        self.t = os.path.join(self.clone, "dev")
        origin = os.path.join(self.top, "origin.git")
        made = os.path.join(self.top, "made")
        os.makedirs(made)
        listed = git(TOOLS, "ls-files", "-z").split("\0")
        for name in filter(None, listed):                          # the tools as git has them, in dev/
            if os.path.isfile(os.path.join(TOOLS, name)):
                os.makedirs(os.path.dirname(os.path.join(made, "dev", name)), exist_ok=True)
                shutil.copy2(os.path.join(TOOLS, name), os.path.join(made, "dev", name))
        os.makedirs(os.path.join(made, "dev", "memory"), exist_ok=True)
        with open(os.path.join(made, "WORK.md"), "w") as f:
            f.write("# pr-watch\n")
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
        for args in (["init", "-q", "-b", "main", made], ["-C", made, "add", "-A"], ["-C", made, "commit", "-q", "-m", "start"],
                     ["clone", "-q", "--bare", made, origin], ["clone", "-q", origin, self.clone]):
            subprocess.run(["git", *args], check=True, capture_output=True, env=env)
        git(self.clone, "remote", "set-url", "origin", "https://github.example.com/acme/pr-watch.git")   # its host
        bin_ = os.path.join(self.top, "bin")
        os.makedirs(bin_)
        for name in ("launchctl", "gh", "claude"):
            with open(os.path.join(bin_, name), "w") as f:
                f.write(FAKE)
            os.chmod(os.path.join(bin_, name), 0o755)
        node = subprocess.run(["/bin/bash", "-c", f'T="{TOOLS}"; . "$T/runner/ts.sh"; find_node'], capture_output=True,
                              text=True).stdout.strip()
        path = ":".join([bin_, os.path.dirname(node)] if node else [bin_]) + ":/usr/bin:/bin"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("PR_WATCH_")}
        self.env.update(HOME=self.home, PATH=path, GIT_TERMINAL_PROMPT="0")

    def setup(self, *parts):
        return subprocess.run(["/bin/bash", os.path.join(self.t, "setup.sh"), *parts], capture_output=True, text=True,
                              env=self.env, timeout=120)

    def calls(self):
        with open(os.path.join(self.home, "calls")) as f:
            return f.read().splitlines()

    def test_a_fresh_clone_is_made_ready_and_what_is_missing_is_named_one_command_each(self):
        ran = self.setup()
        self.assertEqual(ran.returncode, 1, ran.stdout + ran.stderr)                          # the logins are missing
        work = os.path.join(self.top, "src", "pr-watch-work")
        self.assertEqual(os.readlink(work), work + ".noindex")                             # kept where Spotlight skips
        self.assertEqual(sorted(os.listdir(work)), WORK)
        for name in WORK:                                                                    # each a worktree of the clone
            self.assertTrue(os.path.isfile(os.path.join(work, name, ".git")), name)
        state = os.path.join(self.t, "state")
        with open(os.path.join(state, "gate.json")) as f:
            self.assertEqual(json.load(f), {"points": 0, "on": True, "start": 5, "under": 5, "pause_start": 2, "corner": 1,
                                             "free_day": 5, "free_hour": 17})
        self.assertTrue(os.path.exists(os.path.join(state, ".test-later")))
        self.assertTrue(os.path.exists(os.path.join(state, "STOPPED")))                   # a new Mac waits for Start
        plist = os.path.join(self.home, "Library", "LaunchAgents", "local.pr-watch-runner.plist")
        with open(plist, "rb") as f:
            agent = plistlib.load(f)
        self.assertEqual(agent["ProgramArguments"], ["/bin/bash", self.t + "/run-queue.sh", "boot"])
        self.assertEqual(agent["EnvironmentVariables"]["PATH"], self.env["PATH"])
        self.assertIn(f"launchctl bootstrap gui/{os.getuid()} {plist}", self.calls())
        self.assertEqual(os.readlink(os.path.join(self.clone, ".claude", "skills", "devboard")), self.t + "/devboard")
        key = re.sub(r"[^A-Za-z0-9]", "-", self.clone)
        self.assertEqual(os.readlink(os.path.join(self.home, ".claude", "projects", key, "memory")), self.t + "/memory")
        with open(os.path.join(self.clone, ".claude", "settings.local.json")) as f:
            settings = json.load(f)
        commands = [h["command"] for e in sum(settings["hooks"].values(), []) for h in e["hooks"]]
        self.assertEqual(commands, [f"/usr/bin/python3 {self.t}/usage/usage.py --gate",
                                    f"/usr/bin/python3 {self.t}/hooks/session-size-reminder.py",
                                    f"/usr/bin/python3 {self.t}/hooks/resume-after-clear.py"])
        self.assertIn(f"Bash({self.t}/run-queue.sh:*)", settings["permissions"]["allow"])
        self.assertIn("Still needed on this Mac, one command each:\n  gh auth login --hostname github.example.com\n"
                      "  claude auth login\n", ran.stdout)

    def test_the_work_folders_are_in_a_noindex_folder_with_a_link_and_a_real_folder_is_moved_once(self):
        src = os.path.join(self.top, "src")
        work = os.path.join(src, "pr-watch-work")
        os.makedirs(os.path.join(self.t, "state"))
        with open(os.path.join(self.t, "state", "queue.log"), "w") as f:
            f.write("2026-10-19 08:00 started\n")                                     # this Mac's runners ran
        os.makedirs(work)
        git(self.clone, "worktree", "add", "-q", "--detach", os.path.join(work, "dev"), "origin/main")
        ran = self.setup("work")
        self.assertIn("moves at the next setup.sh with the runners stopped", ran.stdout)
        self.assertFalse(os.path.islink(work))                                          # nothing changed
        with open(os.path.join(self.t, "state", "STOPPED"), "w") as f:
            f.write("stopped\n")
        ran = self.setup("work")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(os.readlink(work), work + ".noindex")
        self.assertTrue(os.path.isfile(os.path.join(work + ".noindex", "dev", ".git")))
        self.assertIn("moved to " + work + ".noindex", ran.stdout)
        listed = git(self.clone, "worktree", "list", "--porcelain")
        self.assertIn("worktree " + os.path.join(work + ".noindex", "dev"), listed)
        self.assertNotIn("prunable", listed)
        self.assertEqual(sorted(os.listdir(work)), WORK)                                # the rest made through the link
        again = self.setup("work")
        self.assertNotIn("moved", again.stdout)
        self.assertEqual(os.readlink(work), work + ".noindex")

    def test_run_again_it_changes_nothing_and_says_so(self):
        self.setup()
        before = os.path.getmtime(os.path.join(self.t, "state", "gate.json"))
        with open(os.path.join(self.t, "state", "gate.json"), "w") as f:
            f.write('{"points": 27, "on": false}')                                          # yours: kept
        ran = self.setup("work", "state", "board", "hooks", "memory")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        for line in ("  dev: there", "  gate.json: there", f"  plugin: {self.clone}/.claude/skills/devboard -> {self.t}/devboard",
                     "  there"):
            self.assertIn(line, ran.stdout)
        with open(os.path.join(self.t, "state", "gate.json")) as f:
            self.assertEqual(json.load(f), {"points": 27, "on": False})
        self.assertGreaterEqual(os.path.getmtime(os.path.join(self.t, "state", "gate.json")), before)

    def test_a_mac_whose_runner_ran_gets_no_stopped_and_a_link_elsewhere_is_pointed_here(self):
        os.makedirs(os.path.join(self.t, "state"))
        with open(os.path.join(self.t, "state", "queue.log"), "w") as f:
            f.write("2026-10-13 20:00 started\n")
        link = os.path.join(self.clone, ".claude", "skills", "devboard")
        os.makedirs(os.path.dirname(link))
        os.symlink("/somewhere/old/devboard", link)
        ran = self.setup("state", "board")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", "STOPPED")))
        self.assertEqual(os.readlink(link), self.t + "/devboard")
        self.assertIn("plugin: " + link + " pointed at /somewhere/old/devboard", ran.stdout)

    def test_the_board_links_in_the_clone_only_and_the_old_link_in_home_goes(self):
        old = os.path.join(self.home, ".claude", "skills", "devboard")
        os.makedirs(os.path.dirname(old))
        os.symlink(self.t + "/devboard", old)                                # the old place: loads in every session
        ran = self.setup("board")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertFalse(os.path.lexists(old))
        self.assertEqual(os.readlink(os.path.join(self.clone, ".claude", "skills", "devboard")), self.t + "/devboard")
        self.assertEqual(git(self.clone, "status", "--porcelain", "--", ".claude/skills"), "")   # git ignores the link

    def test_a_wrong_part_says_how_and_a_work_folder_is_no_place_to_run_it(self):
        ran = self.setup("nothing")
        self.assertEqual(ran.returncode, 2)
        self.assertIn("dev/setup.sh <part>...", ran.stdout)
        self.setup("work")
        worktree = os.path.join(self.top, "src", "pr-watch-work", "dev", "dev", "setup.sh")
        ran = subprocess.run(["/bin/bash", worktree, "state"], capture_output=True, text=True, env=self.env, timeout=60)
        self.assertEqual(ran.returncode, 2)
        self.assertIn("run it in the clone, not a worktree", ran.stdout)

    def test_a_second_push_address_on_github_sets_the_step_after_each_release_and_runs_it_once(self):
        os.makedirs(self.home)                                           # the fake gh logs its calls there
        ran = self.setup("mirror")
        self.assertIn("nothing to set", ran.stdout)                      # origin pushes to one host only
        git(self.clone, "remote", "set-url", "--add", "--push", "origin", "https://github.example.com/acme/pr-watch.git")
        git(self.clone, "remote", "set-url", "--add", "--push", "origin", "https://github.com/me/pr-watch.git")
        ran = self.setup("mirror")
        self.assertEqual(git(self.clone, "config", "prwatch.afterRelease"), "dev/release-mirror.sh")
        self.assertIn("(set); catching up:", ran.stdout)
        self.assertIn("gh release list", "\n".join(self.calls()))        # the catch-up ran
        before = len(self.calls())
        ran = self.setup("mirror")
        self.assertNotIn("catching up", ran.stdout)                      # set already: runs nothing
        self.assertEqual(len(self.calls()), before)


if __name__ == "__main__":
    unittest.main()
