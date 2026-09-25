"""One session per review pass: the claim file (watch-prs.py claim|release) and the watch owner
(session-start.sh, watch-prs.py heartbeat). A sandbox with the fake gh; PR_WATCH_NOW is the clock."""
import json
import os
import subprocess
import sys
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

WATCH = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]
START = [os.path.join(REPO, "bin", "session-start.sh")]
HEAD = "2150000000000000000000000000000000000215"
T0 = datetime(2026, 9, 25, 10, 0, tzinfo=timezone.utc)
# what the pr-review skill does on a watch event: claim, skip when refused, then post the lock
ON_EVENT = f"""
"{REPO}/bin/watch-prs.py" claim api 215 {HEAD} "$1" || {{ echo "skipped by $1"; exit 0; }}
gh api repos/acme/api/pulls/215/reviews --input - <<'EOF'
{{"event": "REQUEST_CHANGES", "body": "reviewing: starting."}}
EOF
"""


def at(minutes=0, seconds=0):
    return {"PR_WATCH_NOW": (T0 + timedelta(minutes=minutes, seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%SZ")}


class Claims(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)

    def watch(self, *args, clock=None):
        return self.box.run(WATCH + list(args), env=clock or at())

    def claim_files(self):
        folder = os.path.join(self.box.state, "claims")
        return sorted(os.listdir(folder)) if os.path.isdir(folder) else []

    def test_two_sessions_on_the_same_event_one_claims_and_locks(self):
        sessions = ["session-a", "session-b"]
        runs = [subprocess.Popen(["bash", "-c", ON_EVENT, "on-event", name], cwd=REPO, env=dict(self.box.env, **at()),
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for name in sessions]
        outputs = [run.communicate(timeout=60)[0] for run in runs]
        locks = [m for m in self.box.mutations()
                 if m["method"] == "POST" and m["path"] == "repos/acme/api/pulls/215/reviews"]
        self.assertEqual(len(locks), 1, outputs)
        self.assertEqual(locks[0]["input"]["body"], "reviewing: starting.")
        winner = [name for name, out in zip(sessions, outputs) if f"claimed api PR 215 at 2150000 for {name}" in out]
        loser = [name for name, out in zip(sessions, outputs) if f"skipped by {name}" in out]
        self.assertEqual(len(winner), 1, outputs)
        self.assertEqual(loser, [name for name in sessions if name not in winner], outputs)
        refused = outputs[sessions.index(loser[0])]
        self.assertIn(f"refused: api PR 215 at 2150000 is claimed by {winner[0]}", refused)
        self.assertEqual(self.claim_files(), ["api.215.2150000.json"])

    def test_refused_with_exit_3_and_the_holder(self):
        self.assertEqual(self.watch("claim", "api", "215", HEAD, "session-a").returncode, 0)
        again = self.watch("claim", "acme/api", "215", HEAD[:7], "session-b", clock=at(minutes=119))
        self.assertEqual(again.returncode, 3, again.stdout + again.stderr)
        self.assertIn("claimed by session-a since 2026-09-25T10:00:00Z", again.stdout)
        self.assertEqual(self.watch("claim", "api", "215", HEAD, "session-a", clock=at(minutes=1)).returncode, 0,
                         "the holder may claim again")

    def test_an_expired_claim_is_taken_over(self):
        self.watch("claim", "api", "215", HEAD, "session-a")
        taken = self.watch("claim", "api", "215", HEAD, "session-b", clock=at(minutes=120))
        self.assertEqual(taken.returncode, 0, taken.stdout + taken.stderr)
        self.assertIn("took over the expired claim of session-a", taken.stdout)
        with open(os.path.join(self.box.state, "claims", "api.215.2150000.json")) as source:
            self.assertEqual(json.load(source)["session"], "session-b")
        late = self.watch("release", "api", "215", "session-a", clock=at(minutes=121))
        self.assertEqual(late.returncode, 3, "the old holder no longer holds it")

    def test_release_by_a_non_holder_is_refused(self):
        self.watch("claim", "api", "215", HEAD, "session-a")
        other = self.watch("release", "api", "215", "session-b", clock=at(minutes=5))
        self.assertEqual(other.returncode, 3, other.stdout + other.stderr)
        self.assertIn("claimed by session-a, not session-b", other.stdout)
        self.assertEqual(self.claim_files(), ["api.215.2150000.json"])
        own = self.watch("release", "api", "215", "session-a", clock=at(minutes=6))
        self.assertEqual((own.returncode, own.stdout.strip()), (0, "released api PR 215"))
        self.assertEqual(self.claim_files(), [])
        self.assertEqual(self.watch("claim", "api", "215", HEAD, "session-b", clock=at(minutes=7)).returncode, 0)

    def test_bad_arguments_write_nothing(self):
        for args in (["claim", "api", "215", "../../x", "s"], ["claim", "api", "x", HEAD, "s"],
                     ["claim", "api", "215", HEAD, "a/b"], ["release", "api", "215"]):
            result = self.watch(*args)
            self.assertNotIn(result.returncode, (0, 3), args)
        self.assertEqual(self.claim_files(), [])


class WatchOwner(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)

    def start(self, session, clock):
        result = self.box.run(START, env=clock, stdin=json.dumps({"session_id": session, "hook_event_name": "SessionStart"}))
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def heartbeat(self, session, clock):
        return self.box.run(WATCH + ["heartbeat", session], env=clock)

    def test_only_the_first_live_session_arms_and_the_watch_passes_after_3_minutes(self):
        first = self.start("session-a", at())
        self.assertIn("This session: session-a", first)
        self.assertIn("arm the Monitor", first)
        self.assertIn("heartbeat session-a", first, "the Monitor loop keeps the heartbeat")
        second = self.start("session-b", at(minutes=1))
        self.assertIn("another session is watching (session-a) - do not arm", second)
        self.assertNotIn("arm the Monitor", second)
        self.assertEqual(self.heartbeat("session-a", at(minutes=2)).returncode, 0)
        self.assertIn("another session is watching (session-a)", self.start("session-b", at(minutes=4, seconds=59)))
        third = self.start("session-b", at(minutes=5))              # 3 min since session-a's last heartbeat
        self.assertIn("arm the Monitor", third)
        stale = self.heartbeat("session-a", at(minutes=5, seconds=30))
        self.assertEqual(stale.returncode, 3)
        self.assertIn("another session is watching (session-b)", stale.stdout)
        owner = json.loads(self.box.state_file("watch-owner.json"))
        self.assertEqual((owner["session"], owner["heartbeat"]), ("session-b", "2026-09-25T10:05:00Z"))
        self.assertEqual(sorted(owner), ["heartbeat", "pid", "session"])

    def test_automatic_review_off_takes_no_watch(self):
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        out = self.start("session-a", at())
        self.assertIn("do NOT arm", out)
        self.assertEqual(self.box.state_file("watch-owner.json"), "")


if __name__ == "__main__":
    unittest.main()
