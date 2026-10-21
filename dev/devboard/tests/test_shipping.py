"""The shipping from run-queue.sh (ship, park, push) and the parts replay and fix-tree, run by node
(runner/ts/ship.ts and the parts it calls, the real world in shipworld.mjs) on real git: a built item that parses is
pushed, released and marked shipped, a 700 KB script too; one that does not gets one fix session in ../pr-watch-work/fix;
still failing, it is parked with its base's queue changes; a main that moved is replayed over, a clash settled by one
rebase session, which starts even when Stop now came after the push took the ship lock; park by hand with no build, a
park's base queue change there already or clashing, the bug runner's folders, a renamed item found by the title its
build started with, a build whose item nothing matches parked under its title; the next item moved onto a fixed one;
the fix folder made clean; node dying in a session ships nothing. The parts themselves, on made-up worlds:
runner/ts/tests/ship.test.mjs and its neighbours. Everything in a temp HOME (test_toolsrunner.Home): a bare origin, a
clone at ~/Workspace/pr-watch, a fake bin/release.sh, a fake claude; never the live state/ or a real GitHub.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import datetime
import os
import subprocess
import unittest

from test_toolsrunner import Home, after_charter, git, write

QUEUED = f"   Queued: {datetime.datetime.now():%Y-%m-%d %H:%M}"   # stamped, so the sort asks git for none
WORK = f"""# Work

## Queue (in order)

1. **First item.** *(S · feature)* Build it.
{QUEUED}
2. **Second item.** *(S · feature)* Then this.
{QUEUED}

## Waiting for the maintainer

Nothing.

## Done

- Old.
"""
CHANGELOG = "# Changelog\n\n## Unreleased\n\n**Added**\n\n- A thing.\n\n## v1.2.3\n\n- Old.\n"
# Its tests: that its head is the one cut; what the ship lock says while it runs, in $RELEASED.for
RELEASE = ('#!/bin/bash\necho "$1" >> "$RELEASED"\ncat "$TOOLS/state/.ship.lock/for" >> "$RELEASED.for" 2>/dev/null\n'
           'eval "$RELEASE_TESTS"\n')

# The fake claude: one step of $PLAN a call, done in ../pr-watch-work/fix ("fixparse": bad.py fixed and amended; "fixdocs":
# README.md cut to one line and amended; "noop": the commit as it is; "settle": each conflict keeps both sides, the
# rebase goes on; "fail <why>"; "die": the node that runs it killed); its call in $CALLS
CLAUDE = r"""#!/usr/bin/python3
import json, os, signal, subprocess, sys
plan = os.environ["PLAN"]
lines = open(plan).read().splitlines() if os.path.exists(plan) else []
open(plan, "w").write("".join(l + "\n" for l in lines[1:]))
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
fix = os.path.join(os.environ["HOME"], "Workspace", "pr-watch-work", "fix")
def git(*a, **env):
    return subprocess.run(["git", "-C", fix, *a], capture_output=True, text=True, check=True,
                          env=dict(os.environ, **env)).stdout.strip()
step = lines[0] if lines else "nothing"
result = None
if step == "fixparse":
    open(os.path.join(fix, "bad.py"), "w").write("x = 1\n")
    git("commit", "-q", "-a", "--amend", "--no-edit")
    result = "READY " + git("rev-parse", "HEAD") + " fix"
elif step == "fixdocs":
    open(os.path.join(fix, "README.md"), "w").write("# PR Watch, short\n")
    git("commit", "-q", "-a", "--amend", "--no-edit")
    result = "READY " + git("rev-parse", "HEAD") + " fix"
elif step == "noop":
    result = "READY " + git("rev-parse", "HEAD") + " fix"
elif step == "settle":
    for path in git("diff", "--name-only", "--diff-filter=U").splitlines():
        full = os.path.join(fix, path)
        kept = [l for l in open(full).read().splitlines(True) if not l.startswith(("<<<<<<<", "=======", ">>>>>>>"))]
        open(full, "w").write("".join(kept))
        git("add", path)
    git("rebase", "--continue", GIT_EDITOR="true")
    result = "READY " + git("rev-parse", "HEAD") + " rebase"
elif step.startswith("fail"):
    result = "FAILED " + step
elif step == "die":
    os.kill(os.getppid(), signal.SIGKILL)
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1"}))
if result:
    print(json.dumps({"type": "result", "result": result, "session_id": "s1"}))
"""
SAID = r"(?m)^\d{4}-\d\d-\d\d \d\d:\d\d "              # say's stamp, at a line's start


class ShipHome(Home):
    """A temp HOME with ../pr-watch, its bare origin, ../pr-watch-work/dev and ../pr-watch-work/release, and a fake release.sh."""

    def setUp(self):
        super().setUp()
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.t, "state", "queue.log"), "")
        ws = os.path.join(self.home, "Workspace")
        self.repo, self.dev, self.fix = (os.path.join(ws, n) for n in ("pr-watch", "pr-watch-work/dev", "pr-watch-work/fix"))
        origin = os.path.join(self.home, "origin.git")
        git(self.home, "init", "-q", "--bare", "-b", "main", origin)
        git(self.repo, "init", "-q", "-b", "main")
        for path, text in (("WORK.md", WORK), ("CHANGELOG.md", CHANGELOG), ("app.py", "x = 1\n")):
            write(os.path.join(self.repo, path), text)
        write(os.path.join(self.repo, "bin", "release.sh"), RELEASE, 0o755)
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "start")
        git(self.repo, "remote", "add", "origin", origin)
        git(self.repo, "push", "-q", "-u", "origin", "main")
        git(self.repo, "tag", "v1.2.3")
        git(self.repo, "push", "-q", "origin", "v1.2.3")
        git(self.repo, "worktree", "add", "-q", "--detach", os.path.join(ws, "pr-watch-work", "release"), "origin/main")
        git(self.repo, "worktree", "add", "-q", "--detach", self.dev, "origin/main")
        self.base = self.main()
        self.env.update(RELEASED=os.path.join(self.home, "released"))

    def main(self):
        git(self.repo, "fetch", "-q", "origin")
        return git(self.repo, "rev-parse", "origin/main")

    def commit(self, files, subject="First item. Built.", on=None):
        """A commit in ../pr-watch-work/dev on <on> (the base by default): its sha."""
        git(self.dev, "checkout", "-q", "--detach", on or self.base)
        for path, text in files.items():
            write(os.path.join(self.dev, path), text)
        git(self.dev, "add", "-A")
        git(self.dev, "commit", "-q", "-m", subject)
        return git(self.dev, "rev-parse", "HEAD")

    def main_moves(self, files):
        git(self.dev, "push", "-q", "origin", self.commit(files, "Another item. On main.") + ":main")

    def queue(self, *args, part=False):
        """run-queue.sh <args> (part: one of the runner's parts alone): what it said, then rc=<its exit status>."""
        r = (self.part if part else self.run_queue)(*args)
        return f"{r.stdout}{r.stderr}rc={r.returncode}"

    def shipped(self):
        with open(os.path.join(self.t, "state", ".shipped")) as f:
            return f.read().strip()

    def released(self):
        try:
            with open(self.env["RELEASED"]) as f:
                return f.read().split()
        except OSError:
            return []

    def sessions(self):
        try:
            return self.calls()
        except OSError:
            return []


class Shipping(ShipHome):
    def test_a_build_that_parses_is_pushed_released_and_marked_shipped(self):
        sha = self.commit({"tool.py": "print(1)\n", "run.sh": "echo hi\n"})
        self.assertIn("rc=0", self.queue("ship", sha))
        self.assertEqual(self.main(), sha)
        self.assertEqual(self.shipped(), sha)
        self.assertEqual(self.released(), ["v1.3.0"])
        log = self.log()
        self.assertRegex(log, SAID + rf"  {sha[:7]} parses \(the tests job tests its release\)\n")
        self.assertRegex(log, SAID + rf"  pushed {sha[:7]} to main\n")
        self.assertRegex(log, SAID + r"  released v1\.3\.0\n")
        self.assertEqual(self.sessions(), [])
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".ship.lock")))
        with open(self.env["RELEASED"] + ".for") as f:                  # who holds the lock and what for, as it cuts
            self.assertEqual(f.read(), "the runner: release v1.3.0\n")

    def test_a_build_with_a_700_kb_script_parses_and_ships(self):
        sha = self.commit({"big.py": 'x = "some words here"\n' * 32000, "big.sh": 'echo "some words here"\n' * 32000})
        self.assertIn("rc=0", self.queue("ship", sha))
        self.assertEqual(self.main(), sha)
        self.assertRegex(self.log(), SAID + rf"  {sha[:7]} parses \(the tests job tests its release\)\n")

    def test_a_build_that_does_not_parse_gets_one_fix_session_then_ships(self):
        sha = self.commit({"bad.py": "def (\n"})
        self.plan("fixparse")
        self.assertIn("rc=0", self.queue("ship", sha))
        fixed = self.main()
        self.assertNotEqual(fixed, sha)
        self.assertEqual(git(self.repo, "show", f"{fixed}:bad.py"), "x = 1")
        self.assertRegex(self.log(), SAID + rf"  {sha[:7]} does not parse: bad\.py\n")
        with open(os.path.join(self.t, "sessions", f"syntax-{sha[:7]}.log")) as f:
            self.assertIn("SyntaxError", f.read())
        [call] = self.sessions()
        self.assertEqual(call["cwd"], self.repo)
        self.assertTrue(after_charter(call["argv"][1]).startswith(f"Scripts of commit {sha} do not parse"))

    def test_still_failing_after_the_fix_session_parks_it_with_its_base_queue_changes(self):
        queued = self.commit({"WORK.md": WORK.replace("\n## Waiting", "3. **Third item.** *(S · feature)* New.\n\n## Waiting")},
                             "WORK.md: queued Third item.")
        sha = self.commit({"bad.py": "def (\n"}, on=queued)
        self.plan("noop")
        self.assertIn("rc=2", self.queue("ship", sha))
        work = git(self.repo, "show", "origin/main:WORK.md")
        queue, waiting = work.split("## Waiting for the maintainer")
        self.assertNotIn("First item.", queue)
        self.assertIn("**Third item.**", queue)                          # the base's queue change went with it
        self.assertIn("it still does not parse after a fix session (bad.py; log ", waiting)
        self.assertEqual(git(self.repo, "rev-parse", "refs/parked/first-item"), sha)
        self.assertEqual(self.shipped(), self.main())
        self.assertTrue(os.path.exists(os.path.join(self.t, "parked", "first-item.item")))
        self.assertRegex(self.log(), SAID + r'  parked "First item\.": it still does not parse')
        self.assertEqual(self.released(), [])

    def test_a_main_that_moved_is_replayed_over(self):
        self.main_moves({"other.txt": "theirs\n"})
        sha = self.commit({"tool.py": "print(1)\n"})
        self.assertIn("rc=0", self.queue("ship", sha))
        head = self.main()
        self.assertEqual(git(self.repo, "log", "--format=%s", "-2", head).splitlines(), ["First item. Built.", "Another item. On main."])
        self.assertRegex(self.log(), SAID + rf"  {sha[:7]} replayed over main: {head[:7]}\n")
        self.assertEqual(self.shipped(), head)

    def test_a_clash_is_settled_by_one_session_even_when_stop_now_came_after_the_lock(self):
        self.main_moves({"app.py": "x = 2\n"})
        sha = self.commit({"app.py": "x = 3\n"})
        stopped = os.path.join(self.t, "state", "STOPPED")              # Stop now pressed at the first checkout: after
        write(os.path.join(self.repo, ".git", "hooks", "post-checkout"),   # the push took the ship lock
              f'#!/bin/bash\n[ -f "{stopped}" ] || echo "2026-10-07T18:02:00 now" > "{stopped}"\n', 0o755)
        self.plan("settle")
        self.assertIn("rc=0", self.queue("ship", sha))
        self.assertTrue(os.path.exists(stopped))
        self.assertEqual(git(self.repo, "show", "origin/main:app.py"), "x = 2\nx = 3")
        [call] = self.sessions()
        self.assertTrue(after_charter(call["argv"][1]).startswith("A rebase stopped with conflicts in ../pr-watch-work/fix: the queue "
                                                                  "item " + sha))
        self.assertRegex(self.log(), SAID + rf"  {sha[:7]} clashes with main \(app\.py\): a short session settles it\n")

    def test_the_next_item_moves_onto_the_fixed_one(self):
        first = self.commit({"a.py": "a = 1\n"})
        second = self.commit({"b.py": "b = 1\n"}, "Second item. Built.", on=first)
        fixed = self.commit({"a.py": "a = 2\n"}, "First item. Fixed.")
        moved = self.queue("replay", self.dev, second, fixed, first, part=True).split()[0]   # the loop's own
        self.assertEqual(git(self.repo, "rev-parse", f"{moved}^"), fixed)
        self.assertEqual(git(self.dev, "rev-parse", "HEAD"), moved)

    def test_park_by_hand_with_no_build_and_push_by_hand(self):
        self.ok(self.run_queue("park", "-", "the look is not settled", "Second item"))
        waiting = git(self.repo, "show", "origin/main:WORK.md").split("## Waiting for the maintainer")[1]
        self.assertIn("**Second item.** Parked by the queue runner", waiting)
        self.assertIn("the look is not settled; nothing was built", waiting)
        sha = self.commit({"tool.py": "print(1)\n"}, on=self.main())
        self.ok(self.run_queue("push", sha))
        self.assertEqual(self.main(), sha)
        self.assertEqual(self.released(), ["v1.3.0"])

    def test_a_park_keeps_what_it_can_of_its_base(self):
        queued = WORK.replace("\n## Waiting", "3. **Third item.** *(S · feature)* New.\n\n## Waiting")
        self.main_moves({"WORK.md": queued, "skills/x.md": "theirs\n"})
        there = self.commit({"WORK.md": queued}, "WORK.md: queued Third item.")         # on main already
        skills = self.commit({"skills/x.md": "mine\n"}, "Skills: edits from other sessions", on=there)   # clashes
        sha = self.commit({"tool.py": "print(1)\n"}, on=skills)
        self.assertIn("rc=0", self.queue("park", sha, "the look is not settled"))
        self.assertRegex(self.log(), SAID + rf"  park: could not keep {skills[:7]} Skills: edits from other sessions\n")
        self.assertEqual(git(self.repo, "show", "origin/main:skills/x.md"), "theirs")
        work = git(self.repo, "show", "origin/main:WORK.md")
        self.assertEqual(work.count("**Third item.**"), 1)
        self.assertIn("**First item.** Parked by the queue runner", work)

    def test_the_bug_runner_parks_in_its_own_folder(self):
        self.env["LANE"] = "bugs"
        self.assertIn("rc=0", self.queue("park", "-", "why", "Second item"))
        self.assertTrue(os.path.isdir(os.path.join(self.home, "Workspace", "pr-watch-work", "park-bugs")))
        with open(os.path.join(self.t, "state", ".shipped-bugs")) as f:
            self.assertEqual(f.read().strip(), self.main())
        self.assertRegex(self.log(), SAID + r'\[bugs\]   parked "Second item\."')

    def test_the_fix_folder_is_made_clean_at_the_commit(self):
        sha = self.commit({"tool.py": "print(1)\n"})
        self.assertIn("rc=0", self.queue("fix-tree", sha, part=True))
        self.assertEqual(git(self.fix, "rev-parse", "HEAD"), sha)
        write(os.path.join(self.fix, "tool.py"), "left over\n")
        self.assertIn("rc=0", self.queue("fix-tree", self.base, part=True))
        self.assertEqual(git(self.fix, "rev-parse", "HEAD"), self.base)
        self.assertEqual(git(self.fix, "status", "--porcelain"), "")

    def test_node_dying_in_its_session_ships_nothing(self):
        sha = self.commit({"bad.py": "def (\n"})
        self.plan("die", "fixparse")
        self.assertIn("rc=137", self.queue("ship", sha))                    # the runner stops: the doctor settles it
        self.assertEqual(len(self.sessions()), 1)
        self.assertEqual(self.main(), self.base)

    def test_a_park_with_no_build_that_no_item_matches_fails(self):
        self.assertIn("rc=1", self.queue("park", "-", "why", "Gone item"))
        self.assertRegex(self.log(), SAID + r'  park: no queue item matches "Gone item"\n')

    def test_a_renamed_item_parks_under_the_title_its_build_started_with(self):
        sha = self.commit({"bad.py": "def (\n"}, "Renamed item. Built.")
        self.plan("noop")
        self.assertIn("rc=2", self.queue("ship", sha, "", "First item."))
        queue, waiting = git(self.repo, "show", "origin/main:WORK.md").split("## Waiting for the maintainer")
        self.assertNotIn("First item.", queue)
        self.assertIn("**First item.** Parked by the queue runner", waiting)
        self.assertEqual(git(self.repo, "rev-parse", "refs/parked/first-item"), sha)

    def test_a_build_whose_item_nothing_matches_parks_under_its_title_and_the_queue_goes_on(self):
        sha = self.commit({"tool.py": "print(1)\n"}, "Renamed item. Built.")
        self.assertIn("rc=0", self.queue("park", sha, "why", "Gone item"))
        queue, waiting = git(self.repo, "show", "origin/main:WORK.md").split("## Waiting for the maintainer")
        self.assertIn("**First item.**", queue)
        self.assertIn("**Second item.**", queue)
        self.assertIn("**Gone item** Parked by the queue runner", waiting)
        self.assertIn("No queue item had this title any more: nothing left the queue.", waiting)
        self.assertEqual(git(self.repo, "rev-parse", "refs/parked/gone-item"), sha)
        self.assertFalse(os.path.exists(os.path.join(self.t, "parked", "gone-item.item")))
        self.assertEqual(self.shipped(), self.main())
        self.assertRegex(self.log(), SAID + r'  park: no queue item matches "Gone item": parked under that title')


if __name__ == "__main__":
    unittest.main()
