"""One session per review pass: the claim file (watch-prs.py claim|release) and the watch owner
(session-start.sh, watch-events.sh, watch-prs.py heartbeat|owner). A sandbox with the fake gh; PR_WATCH_NOW is
the clock (a stamp, or a file the running loops read), PR_WATCH_BEAT their short beat."""
import json
import os
import signal
import subprocess
import sys
import time
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox, alive  # noqa: E402

WATCH = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]
START = [os.path.join(REPO, "bin", "session-start.sh")]
CTL = os.path.join(REPO, "bin", "pr-watch-ctl.sh")
EVENTS = os.path.join(REPO, "bin", "watch-events.sh")
HEAD = "2150000000000000000000000000000000000215"
T0 = datetime(2026, 9, 25, 10, 0, tzinfo=timezone.utc)
# what the pr-review skill does on a watch event: claim, skip when refused (exit 3), then post the lock
ON_EVENT = f"""
"{REPO}/bin/watch-prs.py" claim api 215 {HEAD} "$1"; rc=$?
[ $rc = 3 ] && {{ echo "skipped by $1"; exit 0; }}
[ $rc = 0 ] || exit $rc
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
        self.clock = os.path.join(self.box.tmp, "now")          # the clock of the running loops
        self.set_clock()

    def set_clock(self, **when):
        with open(self.clock, "w") as out:
            out.write(at(**when)["PR_WATCH_NOW"])

    def start(self, session, clock):
        result = self.box.run(START, env=clock, stdin=json.dumps({"session_id": session, "hook_event_name": "SessionStart"}))
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def heartbeat(self, session, clock):
        return self.box.run(WATCH + ["heartbeat", session], env=clock)

    def owner(self):
        text = self.box.state_file("watch-owner.json")
        return json.loads(text) if text else {}

    def loop(self, *args):
        """watch-events.sh as a session runs it; returns (process, its output file)."""
        out = os.path.join(self.box.tmp, "-".join(args) + ".out")
        with open(out, "a") as sink:
            proc = subprocess.Popen([EVENTS, *args], cwd=REPO, stdout=sink, stderr=subprocess.STDOUT,
                                    env=dict(self.box.env, PR_WATCH_NOW=self.clock, PR_WATCH_BEAT="0.05"),
                                    start_new_session=True)
        self.box.processes.append(proc)
        return proc, out

    def printed(self, out, text):
        return self.box.wait_for(lambda: text in self.box.read("tmp", os.path.basename(out)), timeout=15, step=0.05)

    def event(self, line):
        with open(os.path.join(self.box.state, "events.log"), "a") as log:
            log.write(line + "\n")

    def tails(self):
        found = subprocess.run(["pgrep", "-f", f"tail -n 0 -F {self.box.state}/events.log"], capture_output=True, text=True)
        return found.stdout.split()

    def test_the_hook_says_arm_or_wait_and_writes_nothing(self):
        first = self.start("session-a", at())
        self.assertIn("This session: session-a", first)
        self.assertIn(f"arm a Monitor (30 min, re-arm it when it expires) on\n  {EVENTS} session-a", first)
        self.assertEqual(self.box.state_file("watch-owner.json"), "", "the hook only reads the owner file")
        self.assertEqual(self.heartbeat("session-a", at()).returncode, 0)          # session-a's Monitor runs
        second = self.start("session-b", at(minutes=1))
        self.assertIn("another session is watching (session-a) - do not arm", second)
        self.assertIn(f"{EVENTS} --wait session-b", second)
        self.assertNotIn("arm a Monitor", second)
        self.assertIn("review: auto", second, "the waiting session knows what to do once it owns the watch")
        self.assertEqual(self.heartbeat("session-a", at(minutes=2)).returncode, 0)
        self.assertIn("another session is watching (session-a)", self.start("session-b", at(minutes=4, seconds=59)))
        self.assertIn("arm a Monitor", self.start("session-b", at(minutes=5)))  # 3 min since the last heartbeat
        self.assertEqual((self.owner()["session"], self.owner()["heartbeat"]), ("session-a", "2026-09-25T10:02:00Z"))
        taken = self.heartbeat("session-b", at(minutes=5))
        self.assertEqual(taken.returncode, 0, taken.stdout + taken.stderr)
        stale = self.heartbeat("session-a", at(minutes=5, seconds=30))
        self.assertEqual(stale.returncode, 3)
        self.assertIn("another session is watching (session-b)", stale.stdout)
        self.assertEqual(sorted(self.owner()), ["heartbeat", "pid", "session"])

    def test_an_open_session_takes_over_when_the_owner_closes(self):
        a, a_out = self.loop("session-a")                                  # session-a's Monitor
        self.assertTrue(self.box.wait_for(lambda: self.owner().get("session") == "session-a", step=0.05))
        self.assertEqual(self.owner()["pid"], a.pid, "the owner file names the live loop")
        b, b_out = self.loop("--wait", "session-b")                        # session-b opened while a watches
        self.event("api PR 215 (12 lines): new PR · review: auto")
        self.assertTrue(self.printed(a_out, "api PR 215 (12 lines): new PR"))
        time.sleep(0.3)
        self.assertIsNone(b.poll(), "the wait goes on while the owner's heartbeat is fresh")
        self.assertEqual(self.box.read("tmp", os.path.basename(b_out)), "", "the wait is silent")

        a.send_signal(signal.SIGTERM)                                       # session-a closes
        a.wait(timeout=10)
        self.assertTrue(self.box.wait_for(lambda: not self.tails(), step=0.05), "the Monitor's tail stops with it")
        self.set_clock(minutes=2, seconds=59)
        time.sleep(0.3)
        self.assertIsNone(b.poll())
        self.set_clock(minutes=3)                                           # 3 min without a heartbeat
        self.assertEqual(b.wait(timeout=15), 0)
        self.assertEqual(self.box.read("tmp", os.path.basename(b_out)),
                         f"the watch is free: arm the Monitor now: {EVENTS} session-b\n")

        b2, b2_out = self.loop("session-b")                                 # session-b arms the Monitor it named
        self.assertTrue(self.box.wait_for(lambda: self.owner().get("session") == "session-b", step=0.05))
        self.assertEqual(self.owner()["pid"], b2.pid)
        self.event("api PR 216 (3 lines): new PR · review: auto")
        self.assertTrue(self.printed(b2_out, "api PR 216 (3 lines): new PR"))
        self.assertNotIn("api PR 215 (12 lines)", self.box.read("tmp", os.path.basename(b2_out)),
                         "the Monitor starts at the end of the log")

        again, again_out = self.loop("session-a")                          # a re-armed Monitor finds b watching
        self.assertEqual(again.wait(timeout=15), 0)
        self.assertIn("another session is watching (session-b) - do not arm: this Monitor stopped; wait in the "
                      f"background instead: {EVENTS} --wait session-a", self.box.read("tmp", os.path.basename(again_out)))
        self.assertEqual(self.owner()["session"], "session-b")

        self.assertEqual(self.heartbeat("session-a", at(minutes=7)).returncode, 0)   # b silent 4 min: a takes it
        self.assertEqual(b2.wait(timeout=15), 0)
        self.assertIn("another session took over the watch: this Monitor stopped; wait in the background instead: "
                      f"{EVENTS} --wait session-b", self.box.read("tmp", os.path.basename(b2_out)))
        self.assertTrue(self.box.wait_for(lambda: not self.tails(), step=0.05))

    def test_an_event_in_the_handover_gap_is_printed_at_takeover(self):
        a, a_out = self.loop("session-a")                                  # first arm: the list, then the log
        self.assertTrue(self.printed(a_out, "PRs waiting for a review pass"))
        self.assertTrue(self.printed(a_out, "api PR 215 (2 lines): new PR by lena"))
        b, b_out = self.loop("--wait", "session-b")
        a.send_signal(signal.SIGTERM)                                       # session-a closes
        a.wait(timeout=10)

        self.set_clock(minutes=1)                                           # nobody follows the log now
        self.box.repo("acme/api", lambda data: data["prs"].append({
            "number": 300, "title": "Add a health check", "author": {"login": "lena"}, "additions": 4,
            "deletions": 1, "headRefOid": "3000000000000000000000000000000000000300"}))
        self.event("2026-09-25T10:01:00Z api PR 300 (5 lines): new PR by lena: Add a health check · review: auto")
        self.assertNotIn("PR 300", self.box.read("tmp", os.path.basename(a_out)))

        self.set_clock(minutes=3, seconds=1)                                # the wait ends: session-b takes over
        self.assertEqual(b.wait(timeout=15), 0)
        self.assertIn("the watch is free", self.box.read("tmp", os.path.basename(b_out)))
        b2, b2_out = self.loop("session-b")
        self.assertTrue(self.printed(b2_out, "api PR 300 (5 lines): new PR by lena: Add a health check"),
                        self.box.read("tmp", os.path.basename(b2_out)))
        shown = self.box.read("tmp", os.path.basename(b2_out))
        self.assertTrue(shown.startswith("PRs waiting for a review pass (one at a time, smallest first, "
                                         "in that repo's folder):\n"), shown)
        self.assertNotIn("review: auto", shown, "the list, not the old log line")

        hook = self.start("session-c", at(minutes=3, seconds=2))             # the same list as the hook prints
        listed = hook[hook.index("PRs waiting for a review pass"):].splitlines()
        count = next(n for n, line in enumerate(listed[1:], 1) if not line.startswith(("api ", "web ")))
        self.assertEqual(shown.splitlines(), listed[:count])

    def test_a_rearm_prints_what_was_logged_while_the_monitor_was_down(self):
        a, a_out = self.loop("session-a")
        self.assertTrue(self.printed(a_out, "PRs waiting for a review pass"))
        a.send_signal(signal.SIGTERM)                                       # the Monitor expired
        a.wait(timeout=10)
        self.set_clock(minutes=1)
        self.event("api PR 217 (4 lines): new PR · review: auto")          # logged while nobody followed
        self.set_clock(minutes=2)                                           # re-armed within 3 min
        again, again_out = self.loop("session-a")
        self.assertTrue(self.printed(again_out, "api PR 217 (4 lines): new PR"))

    def test_a_rearm_by_the_owner_prints_no_list(self):
        a, a_out = self.loop("session-a")
        self.assertTrue(self.printed(a_out, "PRs waiting for a review pass"))
        a.send_signal(signal.SIGTERM)                                       # the Monitor expired
        a.wait(timeout=10)
        self.set_clock(minutes=2)                                           # re-armed within 3 min
        calls, before = len(self.box.calls()), len(self.box.read("tmp", os.path.basename(a_out)))
        again, again_out = self.loop("session-a")                          # appends to the same output file
        self.assertTrue(self.box.wait_for(lambda: self.owner().get("pid") == again.pid, step=0.05))
        self.event("api PR 216 (3 lines): new PR · review: auto")
        self.assertTrue(self.printed(again_out, "api PR 216 (3 lines): new PR"))
        time.sleep(1)
        self.assertEqual(self.box.read("tmp", os.path.basename(again_out))[before:],
                         "api PR 216 (3 lines): new PR · review: auto\n")
        self.assertEqual(len(self.box.calls()), calls, "no gh call: the list was not read")

    def test_a_monitor_stops_once_its_session_has_ended_not_before(self):
        # a coding agent runs its Monitor in a shell of its own, under a host process (its daemon). The host may end
        # (a restart for an update) while the agent runs on: the Monitor goes on. An agent that is killed (or whose
        # terminal closes) stops neither its shell nor the loop, and both go on under launchd: the loop stops itself.
        agent = "import subprocess, sys; subprocess.Popen(['sh', '-c', '\"$0\" \"$1\"; :', *sys.argv[1:]]).wait()"
        host = "import subprocess, sys; subprocess.Popen(sys.argv[1:]).wait()"
        out = os.path.join(self.box.tmp, "ended.out")
        with open(out, "w") as sink:
            daemon = subprocess.Popen(["/usr/bin/python3", "-c", host, "/usr/bin/python3", "-c", agent, EVENTS, "session-a"],
                                      cwd=REPO, stdout=sink, stderr=subprocess.STDOUT, start_new_session=True,
                                      env=dict(self.box.env, PR_WATCH_NOW=self.clock, PR_WATCH_BEAT="0.05"))
        self.box.processes.append(daemon)
        self.assertTrue(self.box.wait_for(lambda: self.owner().get("session") == "session-a", step=0.05))
        loop = self.owner()["pid"]
        parent = lambda pid: int(subprocess.run(["ps", "-o", "ppid=", "-p", str(pid)], capture_output=True, text=True).stdout)  # noqa: E731
        session = parent(parent(loop))                                      # the loop's shell, then the agent
        daemon.kill()                                                       # the host ends, the agent runs on
        daemon.wait(timeout=10)
        self.set_clock(seconds=30)
        self.assertTrue(self.box.wait_for(lambda: self.owner()["heartbeat"] == "2026-09-25T10:00:30Z", step=0.05),
                        "the heartbeat goes on while the agent runs, its host gone")
        self.assertNotIn("has ended", self.box.read("tmp", "ended.out"))
        os.kill(session, signal.SIGKILL)                                    # the agent ends, its Monitor does not
        self.assertTrue(self.box.wait_for(lambda: not alive(loop), timeout=15, step=0.05), "the loop stops by itself")
        self.assertIn("the session that armed this Monitor has ended: this Monitor stopped", self.box.read("tmp", "ended.out"))
        self.set_clock(minutes=1)
        time.sleep(0.3)
        self.assertEqual(self.owner()["heartbeat"], "2026-09-25T10:00:30Z", "no heartbeat for a session that is gone")
        self.assertIn("arm a Monitor", self.start("session-b", at(minutes=3, seconds=31)), "the watch is free 3 min later")

    def test_took_the_watch_only_when_it_was_not_already_held(self):
        said = lambda session, clock: self.heartbeat(session, clock).stdout.strip()   # noqa: E731
        self.assertEqual(said("session-a", at()), "took the watch: session-a")
        self.assertEqual(said("session-a", at(minutes=2)), "watch owner: session-a")
        self.assertEqual(said("session-a", at(minutes=5)), "took the watch: session-a", "its own heartbeat went silent")
        self.assertEqual(said("session-b", at(minutes=8)), "took the watch: session-b")

    def test_the_monitor_drops_tail_headers_and_blank_lines(self):
        a, a_out = self.loop("session-a")
        self.assertTrue(self.printed(a_out, "PRs waiting for a review pass"))
        self.assertTrue(self.printed(a_out, "web PR 77"))                   # the list is done (largest last)
        lines = ["one · review: auto", "two", "three · review: auto", "four"]
        for number, line in enumerate(lines):
            name = "events.log" if number % 2 == 0 else "actions.log"
            with open(os.path.join(self.box.state, name), "a") as log:
                log.write(line + "\n")
            self.assertTrue(self.printed(a_out, line))
        shown = self.box.read("tmp", os.path.basename(a_out)).splitlines()
        self.assertEqual(shown[-len(lines):], lines)
        self.assertEqual([line for line in shown if line.startswith("==> ") or not line.strip()], [], shown)

    def test_an_odd_session_id_is_made_safe(self):
        out = self.start("id with spaces/and:colons", at())
        self.assertIn("This session: id_with_spaces_and_colons", out)
        self.assertIn(f"{EVENTS} id_with_spaces_and_colons", out)
        claim = self.box.run(WATCH + ["claim", "api", "215", HEAD, "id_with_spaces_and_colons"], env=at())
        self.assertEqual(claim.returncode, 0, claim.stdout + claim.stderr)

    def test_the_owner_file_pid_is_the_loop_not_the_hook(self):
        self.start("session-a", at())
        self.assertEqual(self.owner(), {}, "the hook writes no pid that dies with it")
        a, _ = self.loop("session-a")
        self.assertTrue(self.box.wait_for(lambda: self.owner().get("session") == "session-a", step=0.05))
        self.assertTrue(alive(self.owner()["pid"]))

    def test_the_hook_says_the_working_hours_the_terminal_sets(self):
        clock = dict(at(), TZ="UTC")                      # 10:00 local time
        self.assertIn("Automatic review: on · all day · PRs up to 400 lines\n", self.start("session-a", clock),
                      "the fixture's 00:00 to 00:00")
        done = self.box.run([CTL, "auto-review-hours", "8:00", "19:00"], env=clock)
        self.assertEqual((done.returncode, done.stdout), (0, "Automatic review hours: 08:00–19:00 (active now)\n"))
        refused = self.box.run([CTL, "auto-review-hours", "8:00", "7pm"], env=clock)
        self.assertEqual((refused.returncode, refused.stderr),
                         (1, "Not saved: 7pm is not a time of day, 24 h (HH:MM, e.g. 08:00)\n"))
        self.assertIn("usage:", self.box.run([CTL, "auto-review-hours", "8:00"], env=clock).stderr, "both times, or none is written")
        day = self.start("session-a", clock)
        self.assertIn("Automatic review: on · 08:00–19:00 (active now) · PRs up to 400 lines\n", day)
        self.assertIn("\nPRs waiting for a review pass (one at a time, smallest first, in that repo's folder):\napi PR ", day)
        late = self.start("session-a", dict(at(minutes=9 * 60), TZ="UTC"))       # 19:00
        self.assertIn("Automatic review: on · 08:00–19:00 (paused until 08:00 tomorrow) · PRs up to 400 lines\n", late)
        self.assertIn("arm a Monitor", late, "it still follows the events: outside the hours they say notify only")
        self.assertIn("\nPRs waiting for a review pass, for reference only: automatic review is paused until 08:00 "
                      "tomorrow (outside 08:00–19:00), so review one only when the person asks:\napi PR ", late,
                      "the list starts no pass by itself (the Monitor prints the same list when it takes the watch)")

    def test_automatic_review_off_takes_no_watch(self):
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        out = self.start("session-a", at())
        self.assertIn("do NOT arm", out)
        self.assertNotIn("watch-events.sh", out)
        self.assertEqual(self.box.state_file("watch-owner.json"), "")


if __name__ == "__main__":
    unittest.main()
