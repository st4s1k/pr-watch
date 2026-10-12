"""A Claude session's start lists the PRs waiting for a pass: bin/session-start.sh prints `watch-prs.py waiting`. It
read the repos one after another, and a session opened in a watched repo waited 28 s with 8 repos (the maintainer,
2026-10-12: "make sure … sessions open in repos are not blocked"). Now the repos are read side by side, and the hook
starts that read first, beside its other steps. Each repo here has a host of its own, slowed in the fake gh
(hosts.json "slow"): the first repo the slowest, so they answer in the reverse of the config's order."""
import json
import os
import subprocess
import sys
import time
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

WAITING = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py"), "waiting"]
START = [os.path.join(REPO, "bin", "session-start.sh")]
SLOW = [2.4, 2.1, 1.8, 1.5, 1.2, 0.9, 0.6, 0.3]       # seconds per repo: 10.8 one after another
SIDE_BY_SIDE = 8                                      # seconds at most: about the slowest repo's 2.4, never the 10.8
HOOK = json.dumps({"session_id": "session-a", "hook_event_name": "SessionStart"})
HEADER = "PRs waiting for a review pass (one at a time, smallest first, in that repo's folder):"


def name(n):
    return f"r{n}"


def listed(n):
    """The line of repo n's one PR, a new PR by lena."""
    return f"{name(n)} PR {100 + n} ({n} lines): new PR by lena: Change {n}"


class Waiting(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)
        self.box.hosts(lambda hosts: hosts.update({
            f"git{n}.example.com": dict(hosts["github.com"], extra_repos=[], slow=SLOW[n - 1]) for n in range(1, 9)}))
        for n in range(1, 9):
            full = f"acme/{name(n)}"
            self.box.readable_repo(full, host=f"git{n}.example.com")
            self.box.repo(full, lambda data, n=n: data["prs"].append({
                "number": 100 + n, "title": f"Change {n}", "author": {"login": "lena"}, "additions": n,
                "deletions": 0, "headRefOid": f"{100 + n}".ljust(40, "0")}))
        self.box.edit_config(lambda config: config.update(repos=[
            {"repo": f"acme/{name(n)}", "name": name(n), "host": f"git{n}.example.com"} for n in range(1, 9)]))

    def waiting(self):
        """`watch-prs.py waiting`: (its run, the seconds it took)."""
        began = time.monotonic()
        run = self.box.run(WAITING)
        return run, time.monotonic() - began

    def test_eight_repos_take_about_one_repos_time_and_keep_the_configs_order(self):
        run, took = self.waiting()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.splitlines(), [HEADER] + [listed(n) for n in range(1, 9)],
                         "each repo's line, in the config's order, though the last repo answered first")
        self.assertLess(took, SIDE_BY_SIDE, "side by side: about the slowest repo's time, not the sum of all")

    def test_a_repo_that_fails_is_left_out_and_the_others_print(self):
        self.box.repo("acme/r3", lambda data: data.update(error="HTTP 403: Resource not accessible by integration"))
        run, took = self.waiting()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.splitlines(), [HEADER] + [listed(n) for n in (1, 2, 4, 5, 6, 7, 8)])
        self.assertIn("r3: ", run.stderr, "its failure on stderr, as before")
        self.assertIn("HTTP 403", run.stderr)
        self.assertLess(took, SIDE_BY_SIDE)

    def test_the_hook_starts_a_session_in_under_8_s_with_the_list_in_its_place(self):
        began = time.monotonic()
        run = self.box.run(START, stdin=HOOK)
        took = time.monotonic() - began
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertLess(took, 8, "the list is read beside the hook's other steps, its repos side by side")
        lines = run.stdout.splitlines()
        at = lines.index(HEADER)
        self.assertEqual(lines[at + 1:at + 9], [listed(n) for n in range(1, 9)])
        self.assertTrue(lines[at + 9].startswith("Before a pass: "), "printed where it was: before the claim's words")
        self.assertTrue(lines[at - 1].startswith("'review: notify only (...)' need nothing"),
                        "after the words on automatic review")

    def test_the_hook_reads_the_list_beside_its_other_steps(self):
        """The list's read starts with the hook: held at its gh calls, the hook has not printed its words on
        automatic review yet. One after another, those words came first."""
        gate, out = os.path.join(self.box.tmp, "gate"), os.path.join(self.box.tmp, "hook.out")
        open(gate, "w").close()                                             # each gh call waits there
        with open(out, "w") as sink:
            hook = subprocess.Popen(START, cwd=REPO, stdin=subprocess.PIPE, stdout=sink, stderr=subprocess.DEVNULL,
                                    text=True, env=dict(self.box.env, FAKE_GH_GATE=gate))
        self.addCleanup(hook.kill)
        hook.stdin.write(HOOK)
        hook.stdin.close()
        self.assertTrue(self.box.wait_for(lambda: any(call["args"][:2] == ["pr", "list"] for call in self.box.calls())),
                        "the list's read reached GitHub")
        self.assertNotIn("Start a review pass only", self.box.read("tmp", "hook.out"),
                         "the list's read began before the hook's later steps")
        os.remove(gate)
        self.assertEqual(hook.wait(timeout=60), 0)
        self.assertIn(f"{HEADER}\n{listed(1)}\n", self.box.read("tmp", "hook.out"))


if __name__ == "__main__":
    unittest.main()
