"""Every script a session runs is executable in git. A session runs pr-watch's scripts as commands, as its allowed
tools and prompts name them (python3 is refused in a review's mode), so one committed without its run bit fails with
exit 126: on 2026-10-06 bin/localreview.py was, and a review that agreed a finding was fixed locally could not mark it.
No sandbox: it reads the lists, git's index and a temporary git repo."""
import json
import os
import shlex
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
import background  # noqa: E402
import jobfiles  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewtools  # noqa: E402
import selftools  # noqa: E402

CONFIG = {"state_dir": "/state", "tickets_dir": "/tickets"}
SKILLS = (os.path.join(os.path.expanduser("~"), ".claude", "skills"), "~/.claude/skills")   # installed: skills/ here
EXECUTABLE = "100755"


def named_scripts():
    """The repo paths of the scripts a session runs: those its allowed tools name (a review's, and a private pass's
    with what it needs to answer your session: selftools.allowed_tools()), its PreToolUse hook
    (reviews.hook_settings()), jobfiles.scripts() and reviews.OWN_STEPS (its prompts')."""
    tools = (reviewtools.allowed_tools(CONFIG, "/own", BIN, background.spelled)
             + selftools.allowed_tools(CONFIG, "api", background.spelled, BIN, 1))
    hooks = json.loads(reviews.hook_settings(BIN))["hooks"]["PreToolUse"]
    starts = ([shlex.split(rule[len("Bash("):-1])[0] for rule in tools if rule.startswith("Bash(")]
              + [shlex.split(hook["command"])[0] for entry in hooks for hook in entry["hooks"]])
    found = {os.path.relpath(path, REPO) for path in starts + jobfiles.scripts(BIN) if path.startswith(BIN + os.sep)}
    found |= {"skills/" + path[len(top) + 1:] for path in starts for top in SKILLS
              if path.startswith(top + "/") and "*" not in path}
    found |= {f"bin/{name}" for name in reviews.OWN_STEPS if os.path.exists(os.path.join(BIN, name))}
    found.discard("bin/prw")                           # built from rust/ (install.sh, the app's build), never tracked
    return sorted(found)


def not_executable(repo, paths):
    """The `paths` git does not keep executable in `repo` (mode 100644, or not tracked)."""
    listed = subprocess.run(["git", "-C", repo, "ls-files", "-s", "--", *paths], capture_output=True, text=True,
                            check=True).stdout
    modes = {line.split("\t", 1)[1]: line.split()[0] for line in listed.splitlines()}
    return [path for path in paths if modes.get(path) != EXECUTABLE]


class RunBits(unittest.TestCase):

    def test_every_script_a_session_runs_is_executable_in_git(self):
        named = named_scripts()
        for path in ("bin/localreview.py", "bin/selfmark.py", "bin/threadreply.py", "bin/threadread.py",
                     "bin/watch-prs.py", "bin/review-status.py", "bin/refs.py", "bin/background.py",
                     "skills/pr-review/config.sh"):
            self.assertIn(path, named)
        self.assertEqual(not_executable(REPO, named), [], "git update-index --chmod=+x <path>")

    def test_the_guard_finds_a_script_committed_without_its_run_bit(self):
        with tempfile.TemporaryDirectory() as repo:
            subprocess.run(["git", "init", "-q", repo], check=True)
            for name, mode in (("runs.py", 0o755), ("plain.py", 0o644)):
                with open(os.path.join(repo, name), "w") as out:
                    out.write("#!/usr/bin/python3\n")
                os.chmod(os.path.join(repo, name), mode)
            subprocess.run(["git", "-C", repo, "add", "."], check=True)
            self.assertEqual(not_executable(repo, ["runs.py", "plain.py", "untracked.py"]),
                             ["plain.py", "untracked.py"])


if __name__ == "__main__":
    unittest.main()
