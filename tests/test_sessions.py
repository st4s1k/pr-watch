"""One session per review pass: the claim file (watch-prs.py claim|release) and the watch owner
(session-start.sh, watch-events.sh, watch-prs.py heartbeat|owner), and the review sessions the watcher starts
itself (bin/background.py, with the fake tmux and claude). A sandbox with the fake gh; PR_WATCH_NOW is the clock (a
stamp, or a file the running loops read), PR_WATCH_BEAT their short beat."""
import fcntl
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.request
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
from core import checkround  # noqa: E402
import launches  # noqa: E402
import permrules  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewtools  # noqa: E402
import sandbox  # noqa: E402
from sandbox import Sandbox, alive  # noqa: E402

WATCH = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]
START = [os.path.join(REPO, "bin", "session-start.sh")]
CTL = os.path.join(REPO, "bin", "pr-watch-ctl.sh")
EVENTS = os.path.join(REPO, "bin", "watch-events.sh")
CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
HEAD = "2150000000000000000000000000000000000215"
TIMER = "pr-watch-timer"                                # bin/background.py's time keeper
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

# the time keeper, the first call of argv[2] raising: tmux as a hung one does after its 30 s, or prwatch.load
FLAKY_KEEPER = """
import subprocess, sys
sys.path.insert(0, sys.argv[1])
import background, prwatch
from core import tmux
owner, name = (tmux, "run") if sys.argv[2] == "tmux" else (prwatch, sys.argv[2])
real, calls = getattr(owner, name), []
def flaky(*args, **kw):
    calls.append(args)
    if len(calls) == 1:
        raise subprocess.TimeoutExpired(["tmux", *args], 30) if owner is tmux else RuntimeError("disk busy")
    return real(*args, **kw)
setattr(owner, name, flaky)
background.keep_time()
"""


def at(minutes=0, seconds=0):
    return {"PR_WATCH_NOW": (T0 + timedelta(minutes=minutes, seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%SZ")}


def move_clock(path, **when):
    """The clock file a running process reads (PR_WATCH_NOW=<file>) set to T0 + when, whole (sandbox.set_clock)."""
    sandbox.set_clock(path, at(**when)["PR_WATCH_NOW"])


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

    def test_a_claim_is_one_review_running_in_the_state_log_and_a_refused_one_is_none(self):
        self.watch("claim", "api", "215", HEAD, "session-a")
        self.watch("claim", "api", "215", HEAD, "session-b", clock=at(minutes=1))
        lines = [line.split(" ", 1)[1] for line in self.box.state_file("state-machine.log").splitlines()]
        self.assertEqual(lines, [f"review api#215@{HEAD[:7]}: none → running by session v1"])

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

    def test_the_end_of_a_pass_asks_the_watcher_for_a_check_at_once(self):
        """Its GitHub facts (the finished lock, the verdict) follow the pass at the next tick, not an interval later.
        Manual: only Check now checks, so no check by itself; outside the working hours the slow check (or none) is theirs."""
        flag = os.path.join(self.box.state, prwatch.CHECK_NOW_FILE)
        self.box.edit_config(lambda config: config.update(working_hours={"from": "00:00", "to": "00:00"}))   # all day
        self.assertEqual(self.watch("release", "api", "215", "session-a").stdout.strip(), "nothing to release on api PR 215")
        self.assertFalse(os.path.exists(flag), "no pass ended")
        self.watch("claim", "api", "215", HEAD, "session-a")
        self.assertEqual(self.watch("release", "api", "215", "session-b").returncode, 3)
        self.assertFalse(os.path.exists(flag), "refused: the pass goes on")
        self.assertEqual(self.watch("release", "api", "215", "session-a").returncode, 0)
        self.assertTrue(os.path.exists(flag), "the watcher checks at its next tick")
        os.remove(flag)
        self.box.edit_config(lambda config: config.update(check_interval=0))
        self.watch("claim", "api", "215", HEAD, "session-a")
        self.assertEqual(self.watch("release", "api", "215", "session-a").returncode, 0)
        self.assertFalse(os.path.exists(flag), "Manual: no check by itself")
        hour = T0.astimezone().hour                                # T0 in this Mac's time zone, 2 h before the hours
        self.box.edit_config(lambda config: config.update(check_interval=60, working_hours={
            "from": f"{(hour + 2) % 24:02d}:00", "to": f"{(hour + 3) % 24:02d}:00"}))
        self.watch("claim", "api", "215", HEAD, "session-a")
        self.assertEqual(self.watch("release", "api", "215", "session-a").returncode, 0)
        self.assertFalse(os.path.exists(flag), "outside the working hours: no check by itself")
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)   # a Review now waits behind the pass
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 209, "lines": 291, "why": "auto", "at": "2026-09-30T20:51:28Z",
                        "asked": True}], out)
        self.watch("claim", "api", "215", HEAD, "session-a")
        self.assertEqual(self.watch("release", "api", "215", "session-a").returncode, 0)
        self.assertTrue(os.path.exists(flag), "what you press runs now: the hours do not hold the PR asked for")

    def test_bad_arguments_write_nothing(self):
        for args in (["claim", "api", "215", "../../x", "s"], ["claim", "api", "x", HEAD, "s"],
                     ["claim", "api", "215", HEAD, "a/b"], ["release", "api", "215"]):
            result = self.watch(*args)
            self.assertNotIn(result.returncode, (0, 3), args)
        self.assertEqual(self.claim_files(), [])


class PassCommands(unittest.TestCase):
    """A pass's bookkeeping in two calls (the maintainer: "bookkeeping takes a lot of actions, I wonder why"; each is a
    model turn): start-pass claims, locks and starts the status loop; end-pass takes it all off. api #215 is lena's."""

    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)
        self.box.edit_config(lambda c: c.update(auto_approve=True))   # these passes approve by themselves
        self.status = os.path.join(self.box.state, "background", "review-api-215", "status")
        log = os.path.join(self.box.home, ".claude", "projects", "-work-api", "session-a.jsonl")
        os.makedirs(os.path.dirname(log))
        with open(log, "w") as out:                       # the session's own log: the lock counts its actions
            out.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": "t1", "name": "Skill",
                                                           "input": {"skill": "pr-review"}}]}}) + "\n")

    def watch(self, *args):
        return self.box.run(WATCH + list(args), env=at())

    def posted(self):
        return [m for m in self.box.mutations() if m["method"] != "AUTH"]

    def claim_files(self):
        folder = os.path.join(self.box.state, "claims")
        return sorted(os.listdir(folder)) if os.path.isdir(folder) else []

    def start(self):
        started = self.watch("start-pass", "api", "215", "session-a")
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        with open(self.status + ".pass.json") as source:
            kept = json.load(source)
        return started.stdout, kept

    def test_start_pass_logs_the_start_of_the_review(self):
        self.start()
        lines = self.box.state_file("state-machine.log").splitlines()
        self.assertTrue(any("review api#215@" in line and "none → running by session" in line for line in lines), lines)

    def test_start_pass_says_when_its_folder_does_not_hold_the_prs_files(self):
        """Errors record 5ab320190780: a pass's folder sat at an old main, and nothing told the session."""
        folder = self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})   # main, not the PR's head
        at = self.box.git(folder, "rev-parse", "HEAD")
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:
            json.dump({"review-api-215": {"name": "review-api-215", "repo": "api", "pr": 215,
                                            "session": "session-a", "where": folder}}, out)
        out, _ = self.start()
        self.assertIn(f"folder: {folder}, at {at[:7]}, not the PR's head {HEAD[:7]}, so Read and grep there show other "
                      "files than the PR's. Read the PR's changes with gh pr diff 215\n", out)

    def test_start_pass_claims_locks_and_starts_the_loop_end_pass_takes_it_all_off(self):
        out, kept = self.start()
        [lock] = [m for m in self.posted() if m["path"] == "repos/acme/api/pulls/215/reviews"]
        self.assertEqual((lock["fields"]["event"], lock["fields"]["body"], lock["fields"]["commit_id"]),
                         ("REQUEST_CHANGES", "reviewing: starting.", HEAD))
        for said in ("claimed api PR 215 at 2150000 for session-a", f"lock: {kept['marker']}",
                     f"status file: {self.status} ", f"head: {HEAD} (", "me: octo-reviewer",
                     f"tickets_dir: {self.box.home}/tickets", f"repo_dir: {REPO}", "reference_repos: ", "threads: "):
            self.assertIn(said, out)
        self.assertEqual(self.claim_files(), ["api.215.2150000.json"])
        with open(self.status) as source:
            self.assertEqual(source.read(), "3 reading the code\n", "no ticket named: its step is skipped")
        loop = subprocess.run(["ps", "-o", "command=", "-p", str(kept["pid"])], capture_output=True, text=True).stdout
        self.assertIn(f"review-status.py github.com/acme/api 215 {kept['marker']} {self.status} "
                      f"{self.box.home}/.claude/projects/-work-api/session-a", loop, "detached, with the session's log")

        self.box.repo("acme/api", lambda data: data["issue_comments"].update({"215": [
            {"id": 801, "user": {"login": "octo-reviewer"}, "created_at": "2026-09-25T09:00:00Z",
             "body": "**Triage — head `1234567`.** Rename the flag."},
            {"id": 802, "user": {"login": "lena"}, "created_at": "2026-09-25T09:01:00Z", "body": "**Triage** me too"}]}))
        note = self.note()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", note)
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertFalse(alive(kept["pid"]), "the loop is stopped")
        self.assertFalse(os.path.exists(self.status))
        lock_path = f"repos/acme/api/pulls/215/reviews/{kept['marker']}"
        running = lambda m: m["path"] == lock_path and "**Reviewed**" not in m["fields"].get("body", "")   # the loop's
        self.assertEqual([(m["method"], m["path"]) for m in self.posted() if not running(m)],
                         [("POST", "repos/acme/api/pulls/215/reviews"), ("PUT", lock_path),
                          ("PUT", lock_path + "/dismissals"), ("POST", "repos/acme/api/pulls/215/reviews"),
                          ("POST", "repos/acme/api/issues/215/comments"), ("DELETE", "repos/acme/api/issues/comments/801")],
                         "final status, lock off, approval, the note last, only our older note deleted")
        [final] = [m for m in self.posted() if m["path"] == lock_path and not running(m)]
        [dismissal] = [m for m in self.posted() if m["path"] == lock_path + "/dismissals"]
        [approval] = [m for m in self.posted() if m["fields"].get("event") == "APPROVE"]
        self.assertTrue(final["fields"]["body"].startswith("**Reviewed** 2150000 · nothing to fix · "), final)
        self.assertEqual(dismissal["fields"]["message"], "Lock off: this review no longer holds the merge.")
        self.assertEqual((approval["fields"].get("body"), approval["fields"]["commit_id"]), (None, HEAD))
        self.assertFalse([m for m in self.posted() if m["path"] == "graphql"], "the finished lock stays shown")
        self.assertEqual(self.claim_files(), [])
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"]["head"], HEAD)
        for said in ("status loop stopped", "final status pushed", f"lock {kept['marker']} dismissed and kept shown",
                     "approved api PR 215 at 2150000", "; 1 older note deleted", "marked api PR 215 at 2150000",
                     "released api PR 215"):
            self.assertIn(said, ended.stdout)
        finished = json.loads(self.box.state_file("background/review-api-215/status.steps.json"))["finished"]
        self.assertEqual([step["name"] for step in finished["steps"]],   # the card's, folded
                         ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"])
        gone = sum(step["state"] == "skipped" for step in finished["steps"])
        said = {0: "", 1: " · 1 step skipped"}.get(gone, f" · {gone} steps skipped")
        self.assertIn(f"nothing to fix{said} · finished ", final["fields"]["body"].split("\n", 1)[0],
                      "the card says what the lock says")

    def pass_with(self, during):
        """A pass from 10:00 to 10:02 on #215; `during(data)` changes the fake GitHub at 10:01. Returns the mark and
        what the next check says (at 10:03)."""
        self.assertEqual(self.watch("start-pass", "api", "215", "session-a").returncode, 0)
        self.box.repo("acme/api", during)
        ended = self.box.run(WATCH + ["end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve"], env=at(2))
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        return mark, self.box.run(WATCH + ["check", "api", "215"], env=at(3)).stdout

    def test_a_comment_written_while_a_pass_runs_is_news_after_it(self):
        """Seen 2026-10-22: a recheck ran 11:35-11:37, a comment at 11:36 was never rechecked. The mark took the pass's
        end, so what landed during the pass was older than it."""
        mark, check = self.pass_with(lambda data: data["issue_comments"].update({"215": [
            {"id": 811, "user": {"login": "mia"}, "created_at": "2026-09-25T10:01:00Z", "body": "One more case."}]}))
        self.assertEqual(mark["at"], "2026-09-25T10:00:00Z", "the pass's start")
        self.assertEqual(check, "PR 215 (2 lines): new replies or reviews from mia\n")

    def test_a_change_request_written_while_a_pass_runs_is_news_after_it(self):
        mark, check = self.pass_with(lambda data: data["reviews"].update({"215": [
            {"id": 812, "user": {"login": "mia"}, "state": "CHANGES_REQUESTED", "body": "Not yet.",
             "submitted_at": "2026-09-25T10:01:00Z"}]}))
        self.assertEqual(mark["at"], "2026-09-25T10:00:00Z")
        self.assertEqual(check, "PR 215 (2 lines): new replies or reviews from mia\n")

    def test_a_thread_resolved_while_a_pass_runs_is_news_after_it(self):
        self.box.repo("acme/api", lambda data: data.setdefault("review_threads", {}).update({"215": [
            {"id": "T1", "isResolved": False, "resolvedBy": None, "path": "src/app.py",
             "comments": {"nodes": [{"author": {"login": "octo-reviewer"}, "body": "Rename it."}]}}]}))

        def resolve(data):
            data["review_threads"]["215"][0].update(isResolved=True, resolvedBy={"login": "lena"})
        mark, check = self.pass_with(resolve)
        self.assertEqual(mark["at"], "2026-09-25T10:00:00Z")
        self.assertEqual(check, "PR 215 (2 lines): lena resolved your comment on src/app.py\n")

    def test_a_pass_with_nothing_written_during_it_marks_its_end(self):
        mark, check = self.pass_with(lambda data: data["issue_comments"].update({"215": [
            {"id": 813, "user": {"login": "octo-reviewer"}, "created_at": "2026-09-25T10:01:00Z",
             "body": "**Triage — head `2150000`.** Nothing to fix."}]}))      # ours: never news
        self.assertEqual(mark["at"], "2026-09-25T10:02:00Z", "the pass's end")
        self.assertEqual(check, "")

    def lock_bodies(self, marker):
        return [m["fields"]["body"] for m in self.posted()
                if m["method"] == "PUT" and m["path"] == f"repos/acme/api/pulls/215/reviews/{marker}"]

    def test_a_pr_that_names_no_ticket_never_shows_reading_the_ticket(self):
        """The maintainer, on a PR with no ticket key anywhere: the lock said "step 2 of 6, Ticket · reading the
        ticket", and the finished one "4 steps done, 2 skipped". Its Ticket step is skipped, with why, from the first
        status on, grey in the stepper, and the finished line counts the skipped steps."""
        none = "no ticket named in the branch, title or description"
        self.box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 215).update(
            headRefName="readme-typo", body="Fixes a typo. UTF-8 only, SHA-256 sums unchanged."))
        out, kept = self.start()
        self.assertIn(f"ticket: none, {none}: there is no ticket to read; review the PR against its description", out)
        with open(self.status) as source:
            self.assertEqual(source.read(), "3 reading the code\n")
        with open(self.status + ".skipped.json") as source:
            self.assertEqual(json.load(source), {"2": {"short": "no ticket", "why": none}})
        first = self.box.wait_for(lambda: self.lock_bodies(kept["marker"]))
        self.assertTrue(first, "the loop pushed the lock")
        line = first[0].split("\n", 1)[0]
        self.assertTrue(line.startswith("**Reviewing** · step 3 of 6 · reading the code · "), line)
        self.assertTrue(line.endswith(" · Ticket skipped: no ticket"), "the line says why")
        self.assertIn("\\color{#8c959f}{\\textsf{Ticket}}", first[0], "a skipped step is grey, as one to come")
        self.assertNotIn("reading the ticket", first[0])
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [final] = [body for body in self.lock_bodies(kept["marker"]) if "**Reviewed**" in body]
        self.assertIn(" skipped · finished ", final.split("\n", 1)[0])
        self.assertIn("\\color{#8c959f}{\\textsf{Ticket}}", final)
        self.assertNotIn("{skipped}", final, "never a bare skipped")

    def test_a_ticket_key_only_in_the_branch_counts(self):
        self.box.edit_config(lambda c: c.update(jira_team="ABC-Owls"))
        self.box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 215).update(
            headRefName="feature/abc-12-readme", body="No key here."))
        out, _ = self.start()
        self.assertIn("ticket: ABC-12 (named in the branch)", out)
        with open(self.status) as source:
            self.assertEqual(source.read(), "2 reading the ticket\n")
        self.assertFalse(os.path.exists(self.status + ".skipped.json"))

    def test_the_running_step_s_count_moves_on_the_card_at_once_and_on_the_lock_at_most_every_20_s(self):
        """The maintainer: "it is usually 0 actions so far or done N actions, doesn't show intermediary in process
        states". The card reads steps.json: it follows every look of the loop; the lock follows a count alone at most
        every 20 s, a new step at once."""
        self.box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 215).update(
            headRefName="ABC-12-readme"))                   # a ticket named: the pass starts at step 2
        now = os.path.join(self.box.tmp, "now")
        move_clock(now)
        started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"],
                               env={"PR_WATCH_NOW": now, "PR_WATCH_STATUS_POLL": "0.1"})
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        with open(self.status + ".pass.json") as source:
            kept = json.load(source)
        self.addCleanup(lambda: os.path.exists(self.status) and os.remove(self.status))
        lock_path = f"repos/acme/api/pulls/215/reviews/{kept['marker']}"
        pushes = lambda: [m["fields"]["body"] for m in self.posted() if m["method"] == "PUT" and m["path"] == lock_path]

        def saved():
            try:
                with open(self.status + ".steps.json") as source:
                    found = json.load(source).get("shown")
                return found if isinstance(found, dict) else None
            except (OSError, ValueError):
                return None

        def shown():                                # the running step and its count, as the card reads them
            found = saved()
            return {key: found.get(key) for key in ("step", "actions")} if found else None

        def act(count):
            with open(os.path.join(self.box.home, ".claude", "projects", "-work-api", "session-a.jsonl"), "a") as out:
                for n in range(count):
                    out.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": f"r{time.time()}{n}",
                                                                   "name": "Read", "input": {"file_path": f"F{n}.java"}}]}}) + "\n")

        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 1, timeout=10), "the lock at the loop's start")
        self.assertEqual(shown(), {"step": 2, "actions": 0})
        self.assertTrue(pushes()[0].startswith("**Reviewing** · step 2 of 6 · reading the ticket · "), pushes()[0])
        self.assertIn("\\color{#0969da}{\\textsf{Ticket}}", pushes()[0], "the step it is on, blue")
        act(3)
        self.assertTrue(self.box.wait_for(lambda: shown() == {"step": 2, "actions": 3}, timeout=3, step=0.05),
                        f"the card's count within one look: {shown()}")
        self.assertEqual(saved()["counts"], {"2": 3}, "the card's six steps count the same")
        time.sleep(0.5)                                     # a few more looks: the clock has not moved
        self.assertEqual(len(pushes()), 1, "a count alone never pushes twice within 20 s")

        move_clock(now, seconds=21)
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 2, timeout=5), "20 s on: the new count is pushed")
        self.assertTrue(pushes()[1].startswith("**Reviewing** · step 2 of 6 · reading the ticket · "), pushes()[1])
        self.assertNotIn("actions so far", pushes()[1], "the count stays on the card; the lock's stepper has no table")
        act(1)
        self.assertTrue(self.box.wait_for(lambda: shown() == {"step": 2, "actions": 4}, timeout=3, step=0.05))
        time.sleep(0.5)
        self.assertEqual(len(pushes()), 2, "and again not within 20 s of the last push")

        def say(line):                                      # whole, as the loop reads it every 0.1 s
            with open(self.status + ".new", "w") as out:
                out.write(line + "\n")
            os.replace(self.status + ".new", self.status)
        say("3 reading the code, 2 of 9 files")
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 3, timeout=5), "a new step pushes at once")
        self.assertIn("**Reviewing** · step 3 of 6", pushes()[2])
        self.assertEqual(shown(), {"step": 3, "actions": 0})
        say("3 reading the code, 5 of 9 files")
        time.sleep(0.5)
        self.assertEqual(len(pushes()), 3, "a new detail alone: at most one push every 15 s")
        move_clock(now, seconds=36)
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 4, timeout=5))
        self.assertIn("5 of 9 files", pushes()[3])
        os.remove(self.status)
        self.assertTrue(self.box.wait_for(lambda: not alive(kept["pid"]), timeout=5), "the loop stops with its status")

    def loop_on_a_clock(self):
        """start-pass with the clock in a file the loop reads (self.move(seconds) sets it) and a 0.1 s look; returns
        (what start-pass kept, the lock's pushes so far)."""
        self.now = os.path.join(self.box.tmp, "now")
        self.move(0)
        started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"],
                               env={"PR_WATCH_NOW": self.now, "PR_WATCH_STATUS_POLL": "0.1"})
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        with open(self.status + ".pass.json") as source:
            kept = json.load(source)
        self.addCleanup(lambda: os.path.exists(self.status) and os.remove(self.status))
        lock_path = f"repos/acme/api/pulls/215/reviews/{kept['marker']}"
        pushes = lambda: [m for m in self.posted() if m["method"] == "PUT" and m["path"] == lock_path]
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 1, timeout=10), "the lock at the loop's start")
        return kept, pushes

    def move(self, seconds):
        move_clock(self.now, seconds=seconds)

    def test_a_read_github_does_not_answer_never_ends_the_loop_three_in_a_row_are_reported(self):
        """Seen: one Wi-Fi blip ended the loop; the lock stayed at its last "Updated" and the finished table said
        "skipped" for the steps after it."""
        kept, pushes = self.loop_on_a_clock()
        unanswered = lambda: len([c for c in self.box.calls() if c.get("flaky") and "view" in c["args"]])
        unread = "api PR 215: the review's lock is not refreshed: GitHub did not answer"
        self.flaky("pr view 215", 4, "dial tcp: lookup api.github.com: i/o timeout")
        for tries in range(1, 5):
            self.move(120 * tries)                          # past the 60 s heartbeat each time
            self.assertTrue(self.box.wait_for(lambda: unanswered() == tries, timeout=5, step=0.05), tries)
            time.sleep(0.3)
            self.assertTrue(alive(kept["pid"]), f"{tries} unanswered: the loop goes on")
            self.assertEqual(len(pushes()), 1, "nothing pushed while GitHub does not answer")
            if tries >= 3:                                  # reported after the gh call has ended: wait for it
                self.box.wait_for(self.records, step=0.05)
            self.assertEqual([r["message"] for r in self.records()], [unread] if tries >= 3 else [], tries)
        self.assertEqual(unanswered(), 4, "one try per heartbeat, not one per look")
        self.move(600)
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 2, timeout=5), "it answers: the lock moves again")
        self.assertTrue(self.box.wait_for(lambda: self.records()[0].get("recoveredAt"), timeout=5), self.records())
        self.assertFalse([m for m in self.posted() if m["path"].endswith("/dismissals")])
        self.box.repo("acme/api", lambda data: [pr.update(state="CLOSED") for pr in data["prs"] if pr["number"] == 215])
        self.move(720)
        self.assertTrue(self.box.wait_for(lambda: not alive(kept["pid"]), timeout=5), "a closed PR ends it")

    def test_a_loop_whose_session_went_quiet_takes_its_lock_off_as_stop_does(self):
        """Seen: a pass run by hand whose session closed kept refreshing its lock until the author pushed."""
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=2))
        kept, pushes = self.loop_on_a_clock()
        log = os.path.join(self.box.home, ".claude", "projects", "-work-api", "session-a.jsonl")
        self.move(50)
        with open(log, "a") as out:                         # the session works: its log grows
            out.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": "r1", "name": "Read",
                                                           "input": {"file_path": "A.java"}}]}}) + "\n")
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 2, timeout=5), "the new count, seen at 50 s")
        self.move(650)                                      # the Mac slept 10 min
        self.assertTrue(self.box.wait_for(lambda: len(pushes()) == 3, timeout=5), "the heartbeat after the sleep")
        self.move(705)
        time.sleep(0.5)
        self.assertTrue(alive(kept["pid"]), "the sleep counts as 1 min, then 55 s: under its 2 min")
        self.assertEqual(self.claim_files(), ["api.215.2150000.json"])
        self.move(725)
        self.assertTrue(self.box.wait_for(lambda: not alive(kept["pid"]), timeout=10), "2 min quiet: it ends")
        [dismissal] = [m for m in self.posted() if m["path"].endswith(f"/{kept['marker']}/dismissals")]
        self.assertEqual(dismissal["fields"]["message"], "Lock off: the review pass ended (its session did nothing "
                                                         "for 2 min); it no longer holds the merge.")
        self.assertFalse(os.path.exists(self.status), "no card, no \"a review is running\"")
        self.assertEqual(self.claim_files(), [], "the claim released")
        self.assertEqual([r["message"] for r in self.records()],
                         ["api PR 215: the review session did nothing for 2 min: its pass ended, lock taken off"])
        with open(self.status + ".log") as source:
            self.assertIn("released api PR 215", source.read())

    def test_a_quiet_session_s_lock_that_cannot_be_taken_off_is_an_error_with_its_link(self):
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=1))
        kept, _ = self.loop_on_a_clock()
        self.flaky("/dismissals", 1)
        for seconds in (40, 80):
            self.move(seconds)
            time.sleep(0.3)
        self.assertTrue(self.box.wait_for(lambda: not alive(kept["pid"]), timeout=10))
        records = {r["message"]: r for r in self.records()}
        self.assertEqual(sorted(records), [
            "api PR 215: reviewing lock not dismissed: gh: Internal Server Error (HTTP 500)",
            "api PR 215: the review session did nothing for 1 min: its pass ended, lock not taken off"])
        self.assertEqual(records["api PR 215: reviewing lock not dismissed: gh: Internal Server Error (HTTP 500)"][
            "severity"], "error")
        self.assertEqual((self.claim_files(), os.path.exists(self.status)), ([], False), "the pass ends all the same")

    def test_start_pass_refuses_and_posts_nothing(self):
        other = self.box.run(WATCH + ["claim", "api", "215", HEAD, "session-b"], env=at())
        self.assertEqual(other.returncode, 0)
        for number, said in (("215", "is claimed by session-b"), ("199", "is your own (octo-reviewer)"),
                             ("214", "your reviewing lock 71401 is on api PR 214")):
            with self.subTest(pr=number):
                refused = self.watch("start-pass", "api", number, "session-a")
                self.assertEqual(refused.returncode, 3, refused.stdout + refused.stderr)
                self.assertIn(said, refused.stdout)
        self.box.repo("acme/api", lambda data: [pr.update(state="MERGED") for pr in data["prs"] if pr["number"] == 209])
        merged = self.watch("start-pass", "api", "209", "session-a")
        self.assertEqual((merged.returncode, merged.stdout.strip()), (3, "refused: api PR 209 is MERGED: no pass on it"))
        self.assertEqual(self.posted(), [])
        self.assertEqual(self.claim_files(), ["api.215.2150000.json"], "the claim it took on 214 is released")
        self.assertFalse(os.path.exists(self.status))

    def test_end_pass_after_a_push_does_not_approve_but_still_ends_the_pass(self):
        _, kept = self.start()
        refused = self.watch("end-pass", "api", "215", "session-b", HEAD)
        self.assertEqual(refused.returncode, 3, refused.stdout)
        self.assertIn("claimed by session-a, not session-b: nothing done", refused.stdout)
        self.assertTrue(alive(kept["pid"]), "nothing done: the loop runs on")
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="f" * 40) for pr in data["prs"]
                                                if pr["number"] == 215])
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD[:7], "--verdict", "approve")
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertIn("not approved: its head moved to fffffff since the pass read 2150000", ended.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"])
        self.assertTrue([m for m in self.posted() if m["path"].endswith(f"/{kept['marker']}/dismissals")])
        self.assertEqual((self.claim_files(), json.loads(self.box.state_file("review/api.json"))["215"]["head"]),
                         ([], HEAD), "released, and the head it read marked whole: the push shows as new")
        again = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertIn("verdict: the findings stand, no approval", again.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"])

    def test_a_comment_verdict_goes_to_the_new_head_a_pass_read_after_a_push(self):
        """Error 8ac98c15ed47: a push during the pass; the pass read it and names that head, not start-pass's."""
        self.start()
        pushed = "f" * 40
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=pushed) for pr in data["prs"]
                                                if pr["number"] == 215])
        ended = self.watch("end-pass", "api", "215", "session-a", pushed, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [verdict] = [m for m in self.posted() if m["fields"].get("event") == "COMMENT"]
        self.assertEqual(verdict["fields"]["commit_id"], pushed)
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"]["head"], pushed)

    def test_the_head_a_pass_read_is_marked_whole_and_approved_once(self):
        """A short head marked would read as a push at the next check: another pass on the same commit."""
        self.start()
        runs = [self.watch("end-pass", "api", "215", "session-a", HEAD[:7], "--verdict", "approve") for _ in range(2)]
        self.assertEqual([run.returncode for run in runs], [0, 0], "run again, it has nothing left to do")
        self.assertIn("already approved at this head", runs[1].stdout)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1)
        self.assertEqual(len([m for m in self.posted() if m["path"].endswith("/dismissals")]), 1)
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"]["head"], HEAD)
        self.assertNotIn("PR 215", self.box.run(WATCH + ["check", "api"], env=at()).stdout, "nothing new: no pass")

    def test_an_approval_the_lock_dropped_goes_up_again_and_the_note_stays_last(self):
        """Seen: end-pass said "already approved at this head" while GitHub asked for a review: an earlier pass's
        approval at this head, then this pass's lock, dismissed after it, which GitHub counts as our latest."""
        self.approved_earlier()
        _, kept = self.start()
        note = self.note()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", note)
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertNotIn("already approved", ended.stdout)
        self.assertIn("approved api PR 215 at 2150000", ended.stdout)
        dismissal = f"repos/acme/api/pulls/215/reviews/{kept['marker']}/dismissals"
        notes = "repos/acme/api/issues/215/comments"
        # the approval by its event, the rest by its path: the dismissal carries an event too (DISMISS)
        sent = ["APPROVE" if m["fields"].get("event") == "APPROVE" else m["path"] for m in self.posted()]
        self.assertEqual([what for what in sent if what in (dismissal, "APPROVE", notes)],
                         [dismissal, "APPROVE", notes], "the lock off, the approval again, the note last")

    def test_a_comment_after_our_approval_leaves_it_counted_and_nothing_is_posted_again(self):
        """GitHub counts a reviewer's latest approval, change request or dismissal; a comment is none of them."""
        self.start()
        first = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        self.box.repo("acme/api", lambda data: data["reviews"]["215"].append(
            {"id": 21599, "user": {"login": "octo-reviewer"}, "state": "COMMENTED", "body": "One more thought.",
             "commit_id": HEAD, "submitted_at": "2999-01-01T00:00:00Z"}))
        again = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertIn("already approved at this head: nothing more posted", again.stdout)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1)

    def test_a_change_request_puts_back_no_approval_the_lock_dropped(self):
        """Its findings stand: the approval from before the pass is not posted again (a Comments-only pass's is:
        ReviewLevels)."""
        self.approved_earlier()
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("verdict: the findings stand, no approval", ended.stdout)
        self.assertNotIn("put back", ended.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"])
        self.assertIn("your approval at 2150000 stays dropped: the findings stand; the card offers Approve again",
                      ended.stdout)
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        self.assertEqual((mark["head"], mark.get("dropped"), mark.get("ready")), (HEAD, HEAD, None),
                         "the mark says so: the card offers Approve again at that head")

    def test_a_change_request_after_an_approval_of_an_older_commit_offers_none_again(self):
        """That approval did not cover this code: nothing to offer again."""
        self.approved_earlier("1" * 40)
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertNotIn("stays dropped", ended.stdout)
        self.assertNotIn("dropped", json.loads(self.box.state_file("review/api.json"))["215"])

    def test_a_merged_pr_gets_no_note_and_a_failure_still_releases(self):
        _, kept = self.start()
        self.box.repo("acme/api", lambda data: [pr.update(state="MERGED") for pr in data["prs"] if pr["number"] == 215])
        note = self.note()
        merged = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", note)
        self.assertEqual(merged.returncode, 1, merged.stdout + merged.stderr)
        self.assertIn("no verdict and no note: the PR is MERGED", merged.stdout)
        self.assertFalse([m for m in self.posted() if "issues" in m["path"] or m["fields"].get("event") == "APPROVE"])
        self.assertEqual(self.claim_files(), [])
        self.start_again_on_a_broken_repo()

    def start_again_on_a_broken_repo(self):
        self.box.repo("acme/api", lambda data: [pr.update(state="OPEN") for pr in data["prs"] if pr["number"] == 215])
        _, kept = self.start()
        self.box.repo("acme/api", lambda data: data.update(error="gh: Bad credentials (HTTP 401)"))
        broken = self.watch("end-pass", "api", "215", "session-a", HEAD)
        self.assertEqual(broken.returncode, 1, broken.stdout + broken.stderr)
        self.assertNotIn("Traceback", broken.stderr)
        self.assertIn("lock not dismissed", broken.stdout)
        self.assertFalse(alive(kept["pid"]))
        self.assertEqual(self.claim_files(), [], "every failure still ends with the release")

    def test_an_early_stop_marks_nothing(self):
        self.start()
        stopped = self.watch("end-pass", "api", "215", "session-a", HEAD, "--no-mark")
        self.assertEqual(stopped.returncode, 0, stopped.stdout + stopped.stderr)
        self.assertEqual((self.claim_files(), self.box.state_file("review/api.json")), ([], ""))
        self.assertIn("released api PR 215", stopped.stdout)

    def test_start_pass_full_is_review_now_s_full_review_at_a_head_reviewed(self):
        """Item: Review now runs a full review, also at a head reviewed with nothing new since (bin/reviews/fullreview.py):
        start-pass --full says so in place of since:, and keeps the rules for the earlier comments."""
        os.makedirs(os.path.join(self.box.state, "review"), exist_ok=True)
        with open(os.path.join(self.box.state, "review", "api.json"), "w") as out:
            json.dump({"215": {"head": HEAD, "at": "2026-09-25T09:00:00Z", "ready": True, "clean": True}}, out)
        wrong = self.watch("start-pass", "api", "215", "session-a", "--fast")
        self.assertEqual((wrong.returncode, wrong.stderr),
                         (1, "usage: watch-prs.py start-pass <repo> <pr> <session> [--full]\n"))
        self.assertEqual(self.posted(), [], "nothing posted")
        started = self.watch("start-pass", "api", "215", "session-a", "--full")
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        self.assertIn("pass: a full review (Review now): review the whole PR and its ticket as a first review, also at "
                      "a head reviewed before; the earlier threads keep their rules: a resolved one is never raised "
                      "again, and each old comment is kept honest", started.stdout)
        self.assertNotIn("this pass is for what came since", started.stdout, "no since: line")

    def test_a_pass_that_finds_nothing_new_still_marks_and_the_pr_leaves_your_turn(self):
        """Item: a second pass at the head the first had marked found nothing new and ended with --no-mark; the mark
        stayed before the reply it read, and the card sat in Your turn with Review now, waiting on nothing. A pass
        that ran to its end marks and keeps what the earlier pass found; --no-mark is refused after its steps."""
        os.makedirs(os.path.join(self.box.state, "review"), exist_ok=True)
        with open(os.path.join(self.box.state, "review", "api.json"), "w") as out:
            json.dump({"215": {"head": HEAD, "at": "2026-09-25T09:00:00Z", "ready": True, "clean": True}}, out)
        self.box.repo("acme/api", lambda data: data["issue_comments"].update({"215": [
            {"id": 803, "user": {"login": "james"}, "created_at": "2026-09-25T09:05:00Z", "body": "Looks fine to me."}]}))
        check = lambda: self.watch("check", "api", "215").stdout
        self.assertEqual(check(), "PR 215 (2 lines): new replies or reviews from james\n", "Your turn")
        out, kept = self.start()
        self.assertIn("since: 2150000 was reviewed at 2026-09-25T09:00:00Z; this pass is for what came since (a reply, "
                      "a review, a resolved thread), not a duplicate", out, "the record of the head is no reason to stop")
        lock = f"repos/acme/api/pulls/215/reviews/{kept['marker']}"
        posted = lambda: [m for m in self.posted() if m["path"] != lock]    # the loop's own updates of the lock aside
        note = self.note()
        with open(self.status, "w") as out:
            out.write("6 posting the verdict\n")
        for extra, why in ((["--verdict", "approve"], "--verdict approve ends a pass that ran to its end"),
                           (["--note", note], "a triage note ends a pass that ran to its end"),
                           ([], "its status is at step 6, Verdict: its steps are done")):
            with self.subTest(why=why):
                before = posted()
                refused = self.watch("end-pass", "api", "215", "session-a", HEAD, *extra, "--no-mark")
                self.assertEqual(refused.returncode, 4, refused.stdout + refused.stderr)
                self.assertIn(f"refused: --no-mark on api PR 215: {why}. A pass that ran to its end records its mark, "
                              "also when it found nothing new; --no-mark is for an early stop only. Nothing done: run "
                              "it again without --no-mark",
                              refused.stdout)
                self.assertEqual((self.claim_files(), posted()), (["api.215.2150000.json"], before), "nothing done")
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD)
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        self.assertGreater(mark["at"], "2026-09-25T09:05:00Z", "the mark's time moves past the reply it read")
        self.assertEqual((mark["head"], mark.get("ready"), mark.get("clean")), (HEAD, True, True),
                         "nothing new: what the earlier pass found stands (still ready for your approval)")
        self.assertEqual(check(), "", "the card leaves Your turn")

    def flaky(self, match, times, error="gh: Internal Server Error (HTTP 500)"):
        self.box.flaky({"match": match, "times": times, "error": error})

    def approved_earlier(self, commit=HEAD):
        """Our approval at `commit` from before this pass's lock (an earlier pass's, or the person's own)."""
        self.box.repo("acme/api", lambda data: data["reviews"].update({"215": [
            {"id": 21501, "user": {"login": "octo-reviewer"}, "state": "APPROVED", "body": "", "commit_id": commit,
             "submitted_at": "2026-09-25T09:00:00Z"}]}))

    def note(self, text="**Triage — head `2150000`.** Nothing outstanding.\n"):
        """A triage note for end-pass --note: by default nothing outstanding at HEAD."""
        path = os.path.join(self.box.tmp, "note.md")
        with open(path, "w") as out:
            out.write(text)
        return path

    def records(self):
        return [record for record in prwatch.read_errors(self.box.state) if record["source"] == "review passes"]

    def dismissals(self):
        return [m for m in self.posted() if m["path"].endswith("/dismissals")]

    def locks_left(self):
        return json.loads(self.box.state_file("locks-left.json") or "{}")

    def test_a_clean_end_reports_nothing(self):
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertEqual((self.records(), self.locks_left()), ([], {}))

    def check(self, minutes=3):
        """A check of the repo, its round started at T0 + minutes (as the watcher marks it, core/checkround.py)."""
        checkround.begin(self.box.state, at(minutes=minutes)["PR_WATCH_NOW"])
        checked = self.box.run(WATCH + ["check", "api"], env=at(minutes=minutes))
        self.assertEqual(checked.returncode, 0, checked.stderr)
        self.assertNotIn("lock", checked.stdout, "the check's output stays its events")
        return checked

    def test_a_lock_end_pass_could_not_take_off_is_critical_and_tried_once_more_at_the_next_check(self):
        """From the error audit: a failed dismissal only printed in the session's window, and its lock held the
        merge with nothing in Errors."""
        _, kept = self.start()
        self.flaky("/dismissals", 1)
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertIn("lock not dismissed", ended.stdout)
        self.assertEqual(self.claim_files(), [], "released all the same")
        [record] = self.records()
        self.assertEqual((record["severity"], record["link"]), ("critical", "https://github.com/acme/api/pull/215"))
        self.assertTrue(record["message"].startswith("api PR 215: lock not dismissed:"), record)
        self.assertIn("tries once more", record["fixHint"])
        self.assertEqual(list(self.locks_left()), ["api#215"])
        self.assertEqual(self.dismissals(), [], "the one that failed posted nothing")

        self.check(minutes=0)
        self.assertEqual((self.dismissals(), list(self.locks_left())), ([], ["api#215"]), "this check: not yet")
        self.check(minutes=1)
        self.assertEqual([(m["path"], m["fields"]["message"]) for m in self.dismissals()],
                         [(f"repos/acme/api/pulls/215/reviews/{kept['marker']}/dismissals",
                           "Lock off: this review no longer holds the merge.")])
        [record] = self.records()
        self.assertTrue(record.get("recoveredAt"), "the record closes once the lock is off")
        self.assertIn("api PR 215: the lock end-pass left was taken off at a later check",
                      self.box.state_file("actions.log"))
        self.assertEqual(self.locks_left(), {})
        self.check(minutes=10)
        self.assertEqual(len(self.dismissals()), 1, "tried once, not at every check")

    def test_a_lock_still_on_after_its_one_more_try_says_so_and_is_not_tried_again(self):
        self.start()
        self.flaky("/dismissals", 2)
        self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.check()
        [record] = self.records()
        self.assertEqual(record["severity"], "critical")
        self.assertIn("still on after one more try", record["message"])
        self.assertIn("dismiss that review on the PR", record["fixHint"])
        self.check(minutes=10)
        tried = [c for c in self.box.calls() if "/dismissals" in " ".join(c["args"]) and c.get("flaky")]
        self.assertEqual((len(tried), self.dismissals()), (2, []), "the end, one more try, then nothing")

    def test_a_lock_end_pass_run_again_takes_off_needs_no_more_try(self):
        self.start()
        self.flaky("/dismissals", 1)
        self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        again = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertEqual((self.locks_left(), len(self.dismissals())), ({}, 1))
        [record] = self.records()
        self.assertTrue(record.get("recoveredAt"), record)

    def test_a_later_pass_s_clean_end_keeps_the_older_lock_for_its_try(self):
        """In Manual no check runs: a later pass on the PR ends clean, and the older lock must still be tried."""
        self.start()
        self.flaky("/dismissals", 1)
        self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        pushed = "f" * 40
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=pushed) for pr in data["prs"]
                                                if pr["number"] == 215])
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", pushed, "--verdict", "request")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertEqual(list(self.locks_left()), ["api#215"])
        [record] = self.records()
        self.assertFalse(record.get("recoveredAt"), "the older lock is still on")

    def test_a_lock_whose_id_was_never_read_waits_for_the_pass_on_the_pr_then_is_tried(self):
        _, kept = self.start()
        os.remove(self.status + ".pass.json")                # end-pass looks for the lock on GitHub
        self.flaky("pulls/215/reviews?per_page", 1)
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertIn("lock not found", ended.stdout)
        self.assertEqual(self.locks_left(), {"api#215": {"review": None, "at": at()["PR_WATCH_NOW"], "back": False}})
        other = self.box.run(WATCH + ["claim", "api", "215", HEAD, "session-b"], env=at())
        self.assertEqual(other.returncode, 0)
        self.check()
        self.assertEqual((self.dismissals(), list(self.locks_left())), ([], ["api#215"]), "a pass holds the PR")
        self.box.run(WATCH + ["release", "api", "215", "session-b"], env=at())
        self.check()
        self.assertEqual([m["path"] for m in self.dismissals()],
                         [f"repos/acme/api/pulls/215/reviews/{kept['marker']}/dismissals"])
        self.assertEqual(self.locks_left(), {})

    def test_a_try_that_cannot_reach_github_is_not_the_one_more_try(self):
        self.start()
        self.flaky("/dismissals", 1)
        self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.flaky("pr view 215", 9, "dial tcp: lookup api.github.com: i/o timeout")
        self.check()
        self.assertEqual((self.dismissals(), list(self.locks_left())), ([], ["api#215"]))
        self.flaky("pr view 215", 0)
        self.check(minutes=10)
        self.assertEqual(len(self.dismissals()), 1)

    def test_a_lock_on_a_merged_pr_blocks_nothing(self):
        self.start()
        self.flaky("/dismissals", 1)
        self.box.repo("acme/api", lambda data: [pr.update(state="MERGED") for pr in data["prs"] if pr["number"] == 215])
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request")
        self.assertIn("the PR is closed: its lock blocks nothing", ended.stdout)
        self.assertEqual((self.records(), self.locks_left()), ([], {}))

    def lock_left_on(self, verdict, landed=False):
        """A pass whose end-pass (`verdict`) could not take its lock off, or did with its answer lost (landed);
        returns the lock's dismissal path."""
        _, kept = self.start()
        self.box.flaky({"match": "/dismissals", "times": 1, "error": "gh: Internal Server Error (HTTP 500)",
                        "landed": landed})
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", verdict)
        self.assertIn("lock not dismissed", ended.stdout)
        self.assertNotIn("put back", ended.stdout, "the lock is still on: it dropped nothing yet")
        return f"repos/acme/api/pulls/215/reviews/{kept['marker']}/dismissals"

    def approvals(self):
        return [m for m in self.posted() if m["fields"].get("event") == "APPROVE"]

    def test_the_one_more_try_puts_back_the_approval_its_lock_dropped(self):
        """The review of the build that made end-pass put it back (2026-10-12): the one more try took the lock off,
        put nothing back, and the PR asked for a review again."""
        self.approved_earlier()
        dismissal = self.lock_left_on("none")
        self.check()
        sent = ["APPROVE" if m["fields"].get("event") == "APPROVE" else m["path"] for m in self.posted()]
        self.assertEqual([what for what in sent if what in (dismissal, "APPROVE")], [dismissal, "APPROVE"],
                         "the lock off, then the approval back")
        self.assertEqual([(m["path"], m["fields"]["commit_id"]) for m in self.approvals()],
                         [("repos/acme/api/pulls/215/reviews", HEAD)])
        self.assertIn("api PR 215: the lock end-pass left was taken off at a later check; your approval at 2150000 "
                      "put back: dismissing the lock had dropped it", self.box.state_file("actions.log"))

    def test_the_one_more_try_puts_back_the_approval_also_when_the_dismissal_had_landed(self):
        """end-pass's dismissal landed but its answer was lost: the one more try finds the lock off, and puts the
        approval back all the same, as end-pass does with a lock it finds off."""
        self.approved_earlier()
        self.lock_left_on("none", landed=True)
        self.check()
        self.assertEqual((len(self.dismissals()), [m["fields"]["commit_id"] for m in self.approvals()]), (1, [HEAD]))
        self.assertIn("api PR 215: the lock end-pass left holds nothing any more; your approval at 2150000 put back",
                      self.box.state_file("actions.log"))

    def test_a_lock_an_older_version_left_puts_back_nothing(self):
        """Its entry does not say whether the pass's findings stood: nothing goes up, as before."""
        self.approved_earlier()
        self.lock_left_on("none")
        left = self.locks_left()
        del left["api#215"]["back"]
        with open(os.path.join(self.box.state, "locks-left.json"), "w") as out:
            json.dump(left, out)
        self.check()
        self.assertEqual((len(self.dismissals()), self.approvals()), (1, []))

    def test_the_one_more_try_puts_back_no_approval_when_the_findings_stood(self):
        """--verdict request: the findings stand, so the approval stays gone, as at end-pass, and the card offers
        Approve again: the mark end-pass wrote says so once the lock is off."""
        self.approved_earlier()
        self.lock_left_on("request")
        self.assertFalse(self.locks_left()["api#215"]["back"])
        self.assertNotIn("dropped", json.loads(self.box.state_file("review/api.json"))["215"], "the lock still counts")
        self.check()
        self.assertEqual((len(self.dismissals()), self.approvals()), (1, []))
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"].get("dropped"), HEAD)
        self.assertIn("api PR 215: the lock end-pass left was taken off at a later check; your approval at 2150000 "
                      "stays dropped: the findings stand; the card offers Approve again",
                      self.box.state_file("actions.log"))

    def test_the_one_more_try_puts_back_nothing_with_no_approval_before(self):
        self.lock_left_on("none")
        self.check()
        self.assertEqual((len(self.dismissals()), self.approvals()), (1, []))
        self.assertNotIn("put back", self.box.state_file("actions.log"))

    def landed_lock(self):
        """start-pass whose lock landed but whose answer was lost: it fails, the lock that landed comes off."""
        self.box.flaky({"match": "event=REQUEST_CHANGES", "times": 1, "error": "gh: Internal Server Error (HTTP 500)",
                        "landed": True})
        started = self.watch("start-pass", "api", "215", "session-a")
        self.assertEqual(started.returncode, 1, started.stdout + started.stderr)
        self.assertIn("claim released; the lock that landed was taken off", started.stdout)
        self.assertEqual((self.claim_files(), len(self.dismissals())), ([], 1))
        return started.stdout

    def test_a_lock_that_landed_after_a_lost_answer_puts_back_the_approval_it_dropped(self):
        self.approved_earlier()
        out = self.landed_lock()
        self.assertIn("the lock that landed was taken off; your approval at 2150000 put back: dismissing the lock had "
                      "dropped it\n", out)
        sent = [m["fields"].get("event") if m["fields"].get("event") in ("APPROVE", "REQUEST_CHANGES") else m["path"]
                for m in self.posted()]
        self.assertEqual([what for what in sent if what in ("APPROVE", "REQUEST_CHANGES") or what.endswith("/dismissals")],
                         ["REQUEST_CHANGES", self.dismissals()[0]["path"], "APPROVE"])
        self.assertEqual([m["fields"]["commit_id"] for m in self.approvals()], [HEAD])

    def test_a_lock_that_landed_after_a_lost_answer_puts_back_nothing_with_no_approval_before(self):
        self.assertIn("the lock that landed was taken off\n", self.landed_lock())
        self.assertEqual(self.approvals(), [])

    def test_a_broken_list_of_locks_left_never_breaks_the_check(self):
        os.makedirs(self.box.state, exist_ok=True)
        with open(os.path.join(self.box.state, "locks-left.json"), "w") as out:
            json.dump({"api#x": 1, "api#215": "?"}, out)
        self.check()
        self.assertEqual(self.locks_left(), {})

    def test_a_triage_note_not_posted_reports(self):
        self.start()
        self.flaky("issues/215/comments", 1)
        note = self.note()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request", "--note", note)
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        [record] = self.records()
        self.assertEqual(record["severity"], "error")
        self.assertTrue(record["message"].startswith("api PR 215: triage note not posted:"), record)

    def test_a_failed_approval_reports_and_leaves_the_card_ready_for_your_approval(self):
        self.start()
        self.flaky("event=APPROVE", 1)
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        [record] = self.records()
        self.assertEqual(record["severity"], "error")
        self.assertTrue(record["message"].startswith("api PR 215: not approved:"), record)
        self.assertIn("Ready for your approval", record["fixHint"])
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        self.assertEqual((mark["head"], mark.get("ready")), (HEAD, True), "the card offers Approve")
        self.assertEqual(self.locks_left(), {}, "its lock came off")

    def test_a_failed_approval_is_not_taken_for_one_that_landed_when_the_lock_dropped_the_earlier_one(self):
        """The earlier approval at this head counts no more: the approval that failed reads as failed, not as one
        whose answer was lost."""
        self.approved_earlier()
        self.start()
        self.flaky("event=APPROVE", 1)
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertNotIn("its answer was lost", ended.stdout)
        [record] = self.records()
        self.assertTrue(record["message"].startswith("api PR 215: not approved:"), record)

    def test_an_end_the_next_pass_takes_care_of_is_not_an_error(self):
        self.start()
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="f" * 40) for pr in data["prs"]
                                                if pr["number"] == 215])
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 1)
        self.assertEqual(self.records(), [], "a push since: the next pass reviews it")


class ReviewLevels(unittest.TestCase):
    """Settings per repo and author (the maintainer: "I can't approve their PRs cause it's another team's repo, pr watch can
    still review them ... configure what actions are possible per person, or list of people", then "this should be
    a situation of configs per repo & author, to generalize", and "I want automatic approval to be togglable, off by
    default"). api #215 is lena's, #209 james's."""

    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)
        self.status = os.path.join(self.box.state, "background", "review-api-215", "status")
        self.addCleanup(lambda: os.path.exists(self.status) and os.remove(self.status))   # a loop left: it stops

    def watch(self, *args):
        return self.box.run(WATCH + list(args), env=at())

    def posted(self):
        return [m for m in self.box.mutations() if m["method"] != "AUTH"]

    def changed(self):
        """What the pass changed on GitHub, without the status loop's refreshes of its lock (they come when they
        come: on a busy Mac the first may land at any moment)."""
        return [m for m in self.posted() if not (m["method"] == "PUT" and re.fullmatch(r".*/reviews/\d+", m["path"])
                                                 and "**Reviewed**" not in m["fields"].get("body", ""))]

    note, approved_earlier, records = PassCommands.note, PassCommands.approved_earlier, PassCommands.records

    def rules(self, **top):
        self.box.edit_config(lambda c: c.update(groups={"dotnet": ["Lena", "mia"]}, **top, rules=[
            {"repo": "acme/api", "group": "dotnet", "review_level": "comments"}]))

    def test_settings_resolve_global_repo_author_repo_and_author_the_most_specific_wins(self):
        config = {"review_level": "full", "auto_approve": False, "groups": {"dotnet": ["lena", "mia"]}, "rules": [
            {"author": "lena", "review_level": "none"},                               # author
            {"repo": "api", "review_level": "comments", "auto_approve": True},        # repo, below it in the list
            {"repo": "acme/api", "group": "dotnet", "review_level": "full"},          # repo + group
            {"group": "dotnet", "review_level": "comments"},                          # a group, later: a login still wins
            {"group": "nobody", "review_level": "none"}]}                             # a group that is not there
        api, web = ({"repo": f"acme/{name}", "name": name, "host": "github.com"} for name in ("api", "web"))
        settings = prwatch.pr_settings
        self.assertEqual(settings(config, api, "LENA")["review_level"], "full", "repo + author beats every other")
        self.assertEqual(settings(config, api, "LENA")["why"], {"review_level": "api · dotnet", "auto_approve": "api",
                                                                "suggest_conflicts": "global",
                                                                "investigate_checks": "global", "auto_review": "api · dotnet",
                                                                "pass_level": "api · dotnet"})
        self.assertEqual(settings(config, web, "lena")["review_level"], "none", "a login's rule beats a group's, also a later one")
        self.assertEqual(settings(config, web, "lena")["why"]["review_level"], "lena")
        self.assertEqual(settings(config, web, "mia")["why"]["review_level"], "dotnet")
        self.assertEqual(settings(config, api, "james")["review_level"], "comments", "a repo rule beats the global one")
        self.assertTrue(settings(config, api, "james")["auto_approve"])
        self.assertEqual(settings(config, web, "james"), {"review_level": "full", "auto_approve": False,
                                                          "suggest_conflicts": True, "investigate_checks": True, "auto_review": True,
                                                          "pass_level": "full",
                                                          "why": {"review_level": "global", "auto_approve": "global",
                                                                  "suggest_conflicts": "global",
                                                                  "investigate_checks": "global", "auto_review": "global",
                                                                  "pass_level": "global"}})
        self.assertEqual(settings(dict(config, rules=[]), dict(web, review_level="none"), "james")["why"],
                         {"review_level": "web", "auto_approve": "global", "suggest_conflicts": "global",
                          "investigate_checks": "global", "auto_review": "web", "pass_level": "web"},
                         "a repo's own key is its repo layer")
        self.assertEqual(settings({}, web, "james")["review_level"], "comments",
                         "a config without the keys: Comments only, the default")

    def comments_only_pass(self):
        """A Comments-only pass started; returns its lock's path on GitHub, once the loop has pushed it."""
        self.rules(auto_approve=True)
        started = self.watch("start-pass", "api", "215", "session-a")
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        with open(self.status + ".pass.json") as source:
            marker = json.load(source)["marker"]
        for said in (f"lock: {marker}", "review level: Comments only (set by api · dotnet)", "verdict: Comments only",
                     "comment footer: none"):
            self.assertIn(said, started.stdout)
        lock_path = f"repos/acme/api/pulls/215/reviews/{marker}"
        self.assertTrue(self.box.wait_for(lambda: [m for m in self.posted() if m["method"] == "PUT"
                                                   and m["path"] == lock_path], timeout=10),
                        "its status loop refreshes the lock with the progress")
        return lock_path

    def test_comments_only_locks_while_it_reviews_and_never_approves_or_requests_changes(self):
        """The maintainer: "it still should lock because it is in the process of review, I don't want it merged
        until I finish"."""
        lock_path = self.comments_only_pass()
        [lock] = [m for m in self.posted() if m["method"] == "POST"]
        self.assertEqual((lock["path"], lock["fields"]["event"], lock["fields"]["body"], lock["fields"]["commit_id"]),
                         ("repos/acme/api/pulls/215/reviews", "REQUEST_CHANGES", "reviewing: starting.", HEAD))
        [refresh] = [m for m in self.posted() if m["method"] == "PUT" and m["path"] == lock_path][:1]
        self.assertIn("**Reviewing** · step 3 of 6", refresh["fields"]["body"])
        before = len(self.posted())
        for verdict in ("approve", "request"):
            refused = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", verdict)
            self.assertEqual(refused.returncode, 4, refused.stdout + refused.stderr)
            self.assertIn(f"refused: --verdict {verdict} on api PR 215: it is Comments only (set by api · dotnet)",
                          refused.stdout)
        self.assertEqual(len(self.posted()), before, "a refused verdict posts nothing")
        self.assertTrue(os.path.exists(self.status), "and ends nothing: the pass goes on, its lock on")
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [dismissal] = [m for m in self.posted() if m["path"] == lock_path + "/dismissals"]
        self.assertTrue(dismissal["fields"]["message"].startswith("Lock off: this review no longer holds the merge."))
        [verdict] = [m for m in self.posted() if m["method"] == "POST" and m["fields"].get("event") == "COMMENT"]
        self.assertEqual((verdict["path"], verdict["fields"]["body"], verdict["fields"]["commit_id"]),
                         ("repos/acme/api/pulls/215/reviews", "Reviewed: nothing to add.", HEAD))
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"], "never an approval")
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "REQUEST_CHANGES"]), 1,
                         "no change request but the lock")
        self.assertNotIn("ready", json.loads(self.box.state_file("review/api.json"))["215"])

    def comment_verdict_of(self, replied_at=None, note=None):
        """The body of the verdict a Comments-only pass posts; replied_at: when the pass's reply in a thread the
        author resolved was written (None: no such thread); note: the triage note's text."""
        if replied_at:
            self.box.repo("acme/api", lambda data: data.setdefault("review_threads", {}).update({"215": [
                {"id": "T1", "isResolved": True, "resolvedBy": {"login": "lena"}, "path": "a.py",
                 "comments": {"totalCount": 2, "nodes": [{"author": {"login": "octo-reviewer"}}]},
                 "latest": {"nodes": [{"author": {"login": "octo-reviewer"}, "createdAt": replied_at}]}}]}))
        self.comments_only_pass()
        args = ["--note", self.note(note)] if note else []
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment", *args)
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [verdict] = [m for m in self.posted() if m["method"] == "POST" and m["fields"].get("event") == "COMMENT"]
        return verdict["fields"]["body"]

    def test_a_reply_in_a_resolved_thread_during_the_pass_is_a_comment_of_the_verdict(self):
        """Error 799e9006019e: "nothing to add" though the pass replied in a thread the author had resolved."""
        self.assertEqual(self.comment_verdict_of(replied_at="2999-01-01T00:00:00Z"),
                         "Reviewed: 1 comment, nothing blocking from me.")

    def test_a_reply_in_a_resolved_thread_before_the_pass_is_not(self):
        self.assertEqual(self.comment_verdict_of(replied_at="2000-01-01T00:00:00Z"), "Reviewed: nothing to add.")

    def test_an_open_item_in_the_triage_note_is_a_comment_of_the_verdict(self):
        self.assertEqual(self.comment_verdict_of(note="**Triage — head `2150000`.** Rename the table.\n"),
                         "Reviewed: 1 comment, nothing blocking from me.")

    def test_a_comments_only_pass_puts_back_the_approval_its_lock_dropped_and_the_note_stays_last(self):
        """Errors record 974fdf82e2be: an approval at the head stood before the pass; its lock came after it, so
        dismissing the lock left no approval that counted, and the PR asked for a review again. Only what stood is
        put back (bin/passapproval.py): with no approval before the pass, none goes up (the test above)."""
        self.approved_earlier()
        lock_path = self.comments_only_pass()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment", "--note", self.note())
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("your approval at 2150000 put back: dismissing the lock had dropped it", ended.stdout)
        dismissal, notes = lock_path + "/dismissals", "repos/acme/api/issues/215/comments"
        # the reviews by their event, the rest by its path: the dismissal carries an event too (DISMISS)
        sent = [m["fields"].get("event") if m["fields"].get("event") in ("APPROVE", "COMMENT") else m["path"]
                for m in self.posted()]
        self.assertEqual([what for what in sent if what in (dismissal, "APPROVE", "COMMENT", notes)],
                         [dismissal, "APPROVE", "COMMENT", notes], "the lock off, the approval back, the note last")
        [approval] = [m for m in self.posted() if m["fields"].get("event") == "APPROVE"]
        self.assertEqual((approval["path"], approval["fields"]["commit_id"]),
                         ("repos/acme/api/pulls/215/reviews", HEAD), "at the head the pass read")
        self.assertNotIn("dropped", json.loads(self.box.state_file("review/api.json"))["215"],
                         "nothing outstanding: put back, so the card offers no Approve again")
        again = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1,
                         "run again: the approval counts, nothing more posted")

    def test_a_pass_that_ends_with_no_verdict_puts_back_the_approval_too(self):
        self.approved_earlier()
        self.comments_only_pass()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "none")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("your approval at 2150000 put back", ended.stdout)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1)

    def not_put_back(self, match, verdict="comment"):
        """The Errors record about the approval from before the pass, the gh call matching `match` failing."""
        self.approved_earlier()
        self.comments_only_pass()
        self.box.flaky({"match": match, "times": 99, "error": "gh: Internal Server Error (HTTP 500)"})   # every try
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", verdict)
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertIn("released api PR 215", ended.stdout, "the end goes on")
        [record] = [r for r in self.records() if r["message"].startswith("api PR 215: approval ")]
        return record

    def test_an_approval_not_put_back_asks_the_person_to_approve_again(self):
        record = self.not_put_back("event=APPROVE")
        self.assertTrue(record["message"].startswith("api PR 215: approval not put back: "), record)
        self.assertIn("approve the PR again", record["fixHint"])

    def test_reviews_not_read_ask_no_approval_there_may_have_been_none(self):
        record = self.not_put_back("pulls/215/reviews?per_page")
        self.assertTrue(record["message"].startswith("api PR 215: approval from before the pass not checked: the "
                                                     "reviews were not read"), record)
        self.assertNotIn("approve", record["fixHint"])

    def test_a_pr_not_read_says_the_approval_was_not_checked(self):
        record = self.not_put_back("state,headRefOid,author", verdict="none")
        self.assertEqual(record["message"],
                         "api PR 215: approval from before the pass not checked: the PR was not read")
        self.assertNotIn("approve", record["fixHint"])

    def test_a_comments_only_pass_puts_back_no_approval_from_an_older_head(self):
        """Only an approval of the head the pass read goes back: one of an older commit did not cover this code."""
        self.approved_earlier("1" * 40)
        self.comments_only_pass()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertNotIn("put back", ended.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"], "never an approval")

    def test_comments_only_takes_its_lock_off_also_when_a_step_fails(self):
        lock_path = self.comments_only_pass()
        self.box.flaky({"match": "event=COMMENT", "times": 9, "error": "gh: Internal Server Error (HTTP 500)"})
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertTrue([m for m in self.posted() if m["path"] == lock_path + "/dismissals"], ended.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "COMMENT"])
        self.assertIn("released api PR 215", ended.stdout)

    def test_a_pass_an_older_version_started_without_a_lock_still_ends(self):
        """Before Comments only locked, its pass kept "-" for its lock: end-pass then has nothing to take off."""
        self.rules()
        self.watch("start-pass", "api", "215", "session-a")
        with open(self.status + ".pass.json") as source:
            kept = dict(json.load(source), marker="-")
        with open(self.status + ".pass.json", "w") as out:
            json.dump(kept, out)
        before = len(self.posted())
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("no lock to take off (a pass an older version started)", ended.stdout)
        self.assertEqual([(m["fields"].get("event"), m["fields"].get("body")) for m in self.posted()[before:]
                          if m["method"] == "POST"], [("COMMENT", "Reviewed: nothing to add.")])
        self.assertFalse([m for m in self.posted() if m["path"].endswith("/dismissals")])
        self.assertIn("released api PR 215", ended.stdout)
        self.assertIn("no lock to update", ended.stdout, "no lock to push: the card's finished steps all the same")
        steps = json.loads(self.box.state_file("background/review-api-215/status.steps.json"))["finished"]["steps"]
        self.assertEqual(len(steps), 6)

    def test_approve_by_itself_is_off_by_default_the_pass_leaves_the_approval_to_you(self):
        started = self.watch("start-pass", "api", "215", "session-a")
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        self.assertIn("verdict: Approve by itself is off (set by global)", started.stdout)
        self.assertIn("comment footer: none", started.stdout)
        before = len(self.changed())
        refused = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(refused.returncode, 4, refused.stdout + refused.stderr)
        self.assertIn("Approve by itself is off (set by global)", refused.stdout)
        self.assertEqual(len(self.changed()), before, "nothing posted, the lock still on")
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"], "never an approval")
        [verdict] = [m for m in self.posted() if m["fields"].get("event") == "COMMENT"]
        self.assertEqual(verdict["fields"]["body"], "Reviewed: nothing outstanding, ready for approval.")
        self.assertIn("dismissed and kept shown", ended.stdout)
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        self.assertEqual((mark["head"], mark.get("ready")), (HEAD, True))

    def test_a_repo_rule_turns_approve_by_itself_on_while_the_global_one_is_off(self):
        self.box.edit_config(lambda c: c.update(rules=[{"repo": "api", "auto_approve": True}]))
        self.watch("start-pass", "api", "215", "session-a")
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("approved api PR 215 at 2150000", ended.stdout)

    def test_not_reviewed_no_event_and_no_pass(self):
        self.box.edit_config(lambda c: c.update(rules=[{"author": "lena", "review_level": "none"}]))
        lines = self.watch("check", "api").stdout
        self.assertNotIn("PR 215", lines)
        self.assertIn("PR 209", lines, "other authors as before")
        refused = self.watch("start-pass", "api", "215", "session-a")
        self.assertEqual(refused.returncode, 3, refused.stdout + refused.stderr)
        self.assertIn("whose PRs are not reviewed here (lena: Not reviewed)", refused.stdout)
        self.assertEqual(self.posted(), [], "no lock")

    def test_not_reviewed_review_now_runs_comments_only(self):
        self.box.edit_config(lambda c: c.update(rules=[{"author": "lena", "review_level": "none"}]))
        started = self.watch("start-pass", "api", "215", "session-a", "--full")
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        self.assertIn("review level: Comments only (Review now on a Not reviewed PR: lena", started.stdout)
        self.assertIn("verdict: Comments only", started.stdout)
        self.assertIn("comment footer: none", started.stdout)
        before = len(self.changed())
        refused = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve")
        self.assertEqual(refused.returncode, 4, refused.stdout + refused.stderr)
        self.assertIn("it is Not reviewed", refused.stdout)
        self.assertEqual(len(self.changed()), before, "nothing posted, the lock still on")
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment")
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"], "never an approval")


class ApprovalAfterUpdate(unittest.TestCase):
    """No approval on a branch that must be updated first (it conflicts with main, or its Stale main check is red):
    the push that updates it would dismiss the approval. api #215 is lena's; these passes approve by themselves."""
    setUp, watch, posted, start = PassCommands.setUp, PassCommands.watch, PassCommands.posted, PassCommands.start

    STALE_RED = {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE",
                 "description": "main moved: update the branch"}

    note, approved_earlier = PassCommands.note, PassCommands.approved_earlier

    def pr215(self, **fields):
        self.box.repo("acme/api", lambda data: [pr.update(fields) for pr in data["prs"] if pr["number"] == 215])

    def held_end(self, *extra, verdict="approve"):
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", verdict, "--note", self.note(),
                           *extra)
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") in ("APPROVE", "COMMENT")],
                         "no approval, no ready for approval")
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "REQUEST_CHANGES"]), 1,
                         "the lock only: never a change request for the update")
        self.assertTrue([m for m in self.posted() if m["path"].endswith("/dismissals")], "the lock comes off")
        [note] = [m for m in self.posted() if m["path"] == "repos/acme/api/issues/215/comments"]
        mark = json.loads(self.box.state_file("review/api.json"))["215"]
        self.assertFalse(mark.get("ready"))
        return ended.stdout, note["input"]["body"], mark

    def test_no_approval_while_the_branch_conflicts_with_main(self):
        """The maintainer: "the bot approved changes even with conflicts which is stupid, cause after rebase the
        approval will be dismissed"."""
        self.pr215(mergeable="CONFLICTING")
        out, note, mark = self.held_end()
        self.assertIn("not approved: the branch must be updated first (conflicts with main)", out)
        self.assertEqual(note, "**Triage — head `2150000`.** Nothing outstanding in the code. Approval after the "
                               "branch is updated (conflicts with main).")
        self.assertEqual((mark["head"], mark["held"]), (HEAD, "conflicts with main"))

    def test_the_approval_the_lock_dropped_goes_back_also_while_the_branch_must_be_updated(self):
        """Only a new approval waits for the update: the one that stood before the pass is the person's."""
        self.approved_earlier()
        self.pr215(mergeable="CONFLICTING")
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", self.note())
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("your approval at 2150000 put back", ended.stdout)
        self.assertNotIn("not approved", ended.stdout)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1)
        self.assertFalse(json.loads(self.box.state_file("review/api.json"))["215"].get("held"), "nothing waits")

    def test_an_approval_not_put_back_still_waits_for_the_update(self):
        self.approved_earlier()
        self.pr215(mergeable="CONFLICTING")
        self.start()
        self.box.flaky({"match": "event=APPROVE", "times": 99, "error": "gh: Internal Server Error (HTTP 500)"})
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", self.note())
        self.assertEqual(ended.returncode, 1, ended.stdout + ended.stderr)
        self.assertIn("approval not put back", ended.stdout)
        self.assertIn("not approved: the branch must be updated first (conflicts with main)", ended.stdout)
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"]["held"], "conflicts with main")

    def test_no_approval_while_stale_main_is_red_or_the_pass_found_conflicts(self):
        self.pr215(statusCheckRollup=[self.STALE_RED], mergeable="UNKNOWN")   # GitHub not done: the pass's files
        out, note, mark = self.held_end("--conflicts", "src/A.java,src/B.java")
        self.assertIn("Approval after the branch is updated (conflicts with main in src/A.java, src/B.java; Stale "
                      "main red).", note)
        self.assertEqual(mark["held"], "conflicts with main in src/A.java, src/B.java; Stale main red")

    def test_approve_by_itself_off_no_ready_for_approval_while_the_branch_conflicts(self):
        self.box.edit_config(lambda c: c.update(auto_approve=False))
        self.pr215(mergeable="CONFLICTING")
        out, note, _ = self.held_end(verdict="comment")
        self.assertIn("no verdict review: the branch must be updated first (conflicts with main)", out)
        self.assertIn("Approval after the branch is updated", note)

    def test_findings_or_a_clean_branch_end_as_before(self):
        self.pr215(statusCheckRollup=[dict(self.STALE_RED, state="SUCCESS")])
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note", self.note())
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "APPROVE"]), 1)
        [note] = [m for m in self.posted() if m["path"] == "repos/acme/api/issues/215/comments"]
        self.assertEqual(note["input"]["body"], "**Triage — head `2150000`.** Nothing outstanding.")
        self.assertNotIn("held", json.loads(self.box.state_file("review/api.json"))["215"])
        self.assertTrue(json.loads(self.box.state_file("review/api.json"))["215"]["clean"],
                        "nothing outstanding: a rebase after it gets the short pass")

    def git_repo(self):
        """main A; the PR's commit P on A; main moves to B; P rebased on B (patches unchanged) and P changed on B."""
        where = os.path.join(self.box.tmp, "clone")
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@x", GIT_COMMITTER_NAME="t",
                   GIT_COMMITTER_EMAIL="t@x", GIT_CONFIG_GLOBAL="/dev/null")

        def git(*args):
            return subprocess.run(["git", "-C", where, *args], env=env, capture_output=True, text=True,
                                  check=True).stdout.strip()

        def commit(name, text):
            with open(os.path.join(where, name), "w") as out:
                out.write(text)
            git("add", name)
            git("commit", "-qm", name)
            return git("rev-parse", "HEAD")
        os.makedirs(where)
        git("init", "-q", "-b", "main")
        commit("f.txt", "a\n")
        git("checkout", "-qb", "pr")
        old = commit("g.txt", "the PR\n")
        git("checkout", "-q", "main")
        commit("f.txt", "b\n")
        git("update-ref", "refs/remotes/origin/main", "main")
        git("checkout", "-q", "pr")
        git("rebase", "-q", "main")
        same = git("rev-parse", "HEAD")
        commit("g.txt", "the PR, changed\n")
        git("reset", "-q", "--soft", "HEAD~2")
        git("commit", "-qm", "g.txt")
        changed = git("rev-parse", "HEAD")
        return where, old, same, changed

    def merge_update(self, where, old):
        """GitHub's Update branch: main merged into the PR's branch."""
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@x", GIT_COMMITTER_NAME="t",
                   GIT_COMMITTER_EMAIL="t@x", GIT_CONFIG_GLOBAL="/dev/null")
        for args in (["checkout", "-q", old], ["merge", "-q", "--no-edit", "main"]):
            subprocess.run(["git", "-C", where, *args], env=env, capture_output=True, check=True)
        return subprocess.run(["git", "-C", where, "rev-parse", "HEAD"], capture_output=True, text=True,
                              check=True).stdout.strip()

    def test_findings_left_open_or_github_saying_mergeable_hold_nothing(self):
        """Open comments end as before (no approval to hold); GitHub's MERGEABLE wins over the pass's own trial
        merge, which may have run on an old main: a hold there would wait for a push nobody makes."""
        self.box.edit_config(lambda c: c.update(auto_approve=False))
        self.box.repo("acme/api", lambda data: data.setdefault("review_threads", {}).update({"215": [
            {"id": "PRRT_1", "isResolved": False, "resolvedBy": None, "path": "a.py",
             "comments": {"nodes": [{"author": {"login": "octo-reviewer"}}]}}]}))
        self.pr215(mergeable="CONFLICTING")
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment", "--note", self.note(
            "**Triage — head `2150000`.** Rename the flag.\n"))
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [verdict] = [m for m in self.posted() if m["fields"].get("event") == "COMMENT"]
        # the open thread; the note's ask restates it: not counted twice
        self.assertEqual(verdict["fields"]["body"], "Reviewed: 1 comment, nothing blocking from me.")
        finished = [m["fields"]["body"] for m in self.posted()
                    if m["method"] == "PUT" and m["fields"].get("body", "").startswith("**Reviewed**")]
        self.assertRegex(finished[0] if finished else "", r"^\*\*Reviewed\*\* 2150000 · 1 comment · (\d steps? "
                         r"skipped · )?finished ", "the finished lock counts the open comments")
        [note] = [m for m in self.posted() if m["path"] == "repos/acme/api/issues/215/comments"]
        self.assertNotIn("Approval after", note["input"]["body"])
        self.box.edit_config(lambda c: c.update(auto_approve=True))
        self.pr215(mergeable="MERGEABLE")
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--conflicts", "a.py")
        self.assertIn("approved api PR 215 at 2150000", ended.stdout)

    def test_the_pass_after_the_update_checks_only_the_rebase_when_the_patches_are_unchanged(self):
        where, old, same, changed = self.git_repo()
        os.makedirs(os.path.join(self.box.state, "review"), exist_ok=True)
        with open(os.path.join(self.box.state, "review", "api.json"), "w") as out:
            json.dump({"215": {"head": old, "at": "2026-09-25T09:00:00Z", "held": "conflicts with main"}}, out)
        for head, said in ((same, "git range-diff finds the PR's own patches unchanged since "
                                  f"{old[:7]}, where the last pass found nothing outstanding and held the approval "
                                  "(conflicts with main). Check only the rebase onto origin/main and how the conflict "
                                  "was resolved, not the whole PR again"),
                           (changed, f"the PR's own patches changed since {old[:7]}")):
            with self.subTest(head=head):
                self.pr215(headRefOid=head)
                started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"], env=at(), cwd=where)
                self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
                self.assertIn("after the update: " + said, started.stdout)
                self.watch("end-pass", "api", "215", "session-a", head, "--no-mark")
        merged = self.merge_update(where, old)
        self.pr215(headRefOid=merged)
        started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"], env=at(), cwd=where)
        self.assertIn("after the update: the branch was updated with a merge commit since", started.stdout,
                      "range-diff skips a merge commit, which can hold any edit")
        self.watch("end-pass", "api", "215", "session-a", merged, "--no-mark")
        self.pr215(headRefOid=old)
        started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"], env=at(), cwd=where)
        self.assertNotIn("after the update", started.stdout, "the same head: nothing to compare")

    def test_a_rebase_by_the_author_after_a_clean_pass_gets_the_short_pass(self):
        """A rebase that changes no patch keeps its review: after a pass that found nothing outstanding, the author's
        own rebase is checked as a rebase only; a push of new commits on the same base is a full review, no line."""
        where, old, same, changed = self.git_repo()
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@x", GIT_COMMITTER_NAME="t",
                   GIT_COMMITTER_EMAIL="t@x", GIT_CONFIG_GLOBAL="/dev/null")
        for args in (["checkout", "-q", old], ["commit", "-q", "--allow-empty", "-m", "more"]):
            subprocess.run(["git", "-C", where, *args], env=env, capture_output=True, check=True)
        pushed = subprocess.run(["git", "-C", where, "rev-parse", "HEAD"], capture_output=True, text=True,
                                check=True).stdout.strip()
        os.makedirs(os.path.join(self.box.state, "review"), exist_ok=True)
        with open(os.path.join(self.box.state, "review", "api.json"), "w") as out:
            json.dump({"215": {"head": old, "at": "2026-09-25T09:00:00Z", "clean": True}}, out)
        for head, said in ((same, "after the rebase: git range-diff finds the PR's own patches unchanged since "
                                  f"{old[:7]}, where the last pass found nothing outstanding. Check only the rebase "
                                  "onto origin/main, not the whole PR again"),
                           (changed, f"after the rebase: the PR's own patches changed since {old[:7]}"),
                           (pushed, None)):
            with self.subTest(head=head):
                self.pr215(headRefOid=head)
                started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"], env=at(), cwd=where)
                self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
                if said:
                    self.assertIn(said, started.stdout)
                else:
                    self.assertNotIn("after the", started.stdout, "new commits on the same base: a full review")
                self.watch("end-pass", "api", "215", "session-a", head, "--no-mark")
        with open(os.path.join(self.box.state, "review", "api.json"), "w") as out:
            json.dump({"215": {"head": old, "at": "2026-09-25T09:00:00Z"}}, out)
        self.pr215(headRefOid=same)
        started = self.box.run(WATCH + ["start-pass", "api", "215", "session-a"], env=at(), cwd=where)
        self.assertNotIn("after the", started.stdout, "the last pass left something open: a full review")


class AsksOnTheTitle(unittest.TestCase):
    """A finding about the PR's title alone never holds the approval (the maintainer: "the reviewer session didn't
    approve cause of the PR description, it's not that critical should be a blocker"): the triage note says it, and
    end-pass refuses a change request while nothing else is open. The description of someone else's PR is not
    reviewed at all (2026-10-13). api #215 is lena's."""
    setUp, watch, posted, start = PassCommands.setUp, PassCommands.watch, PassCommands.posted, PassCommands.start
    changed, note, pr215 = ReviewLevels.changed, ApprovalAfterUpdate.note, ApprovalAfterUpdate.pr215
    ASK = "**Triage — head `2150000`.** One ask on the title.\nIt names ABC-122; the commits are ABC-123.\n"

    def code_thread(self):
        self.box.repo("acme/api", lambda data: data.setdefault("review_threads", {}).update({"215": [
            {"id": "PRRT_1", "isResolved": False, "resolvedBy": None, "path": "a.py",
             "comments": {"nodes": [{"author": {"login": "octo-reviewer"}}]}}]}))

    def refused(self):
        out, _ = self.start()
        self.assertIn("asks on the title alone hold nothing: as nothing outstanding", out,
                      "start-pass's verdict line says it")
        self.assertIn("the description is not reviewed: never an ask about it", out)
        before = len(self.changed())
        refused = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request", "--note",
                             self.note(self.ASK))
        self.assertEqual(refused.returncode, 4, refused.stdout + refused.stderr)
        self.assertIn("refused: --verdict request on api PR 215: every open finding is on the description or the "
                      "title", refused.stdout)
        self.assertEqual(len(self.changed()), before, "nothing done: the lock still on, no note")

    def kept_note(self):
        [note] = [m for m in self.posted() if m["path"] == "repos/acme/api/issues/215/comments"]
        self.assertEqual(note["input"]["body"], self.ASK.strip(), "the note keeps the ask")

    def test_only_an_ask_on_the_title_refuses_request_and_approves_with_approve_by_itself_on(self):
        self.refused()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "approve", "--note",
                           self.note(self.ASK))
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("approved api PR 215 at 2150000", ended.stdout)
        self.assertEqual(len([m for m in self.posted() if m["fields"].get("event") == "REQUEST_CHANGES"]), 1,
                         "the lock only: never a change request for the title")
        self.kept_note()

    def test_with_approve_by_itself_off_it_ends_ready_for_approval(self):
        self.box.edit_config(lambda c: c.update(auto_approve=False))
        self.refused()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "comment", "--note",
                           self.note(self.ASK))
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        [verdict] = [m for m in self.posted() if m["fields"].get("event") == "COMMENT"]
        self.assertEqual(verdict["fields"]["body"], "Reviewed: nothing outstanding, ready for approval.")
        self.assertTrue(json.loads(self.box.state_file("review/api.json"))["215"].get("ready"))
        self.kept_note()

    def test_a_code_finding_next_to_it_still_allows_request(self):
        self.code_thread()
        self.request_stands()

    def test_a_stacked_pr_keeps_its_change_request(self):
        """A PR not into the repo's default branch is never approved: its change request stays."""
        self.pr215(baseRefName="ABC-123")
        self.request_stands()

    def request_stands(self):
        self.start()
        ended = self.watch("end-pass", "api", "215", "session-a", HEAD, "--verdict", "request", "--note",
                           self.note(self.ASK))
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIn("verdict: the findings stand, no approval", ended.stdout)
        self.assertFalse([m for m in self.posted() if m["fields"].get("event") == "APPROVE"])
        self.kept_note()


class WatchOwner(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)
        self.clock = os.path.join(self.box.tmp, "now")          # the clock of the running loops
        self.set_clock()

    def set_clock(self, **when):
        move_clock(self.clock, **when)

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

    def test_a_settings_change_wakes_no_session(self):
        """Finding: each save of config.json wrote "config changed: ..." to actions.log, and each of its lines wakes
        the session: a Settings save cost a turn. It goes to settings.log (the Activity panel) instead."""
        a, a_out = self.loop("session-a")
        self.assertTrue(self.printed(a_out, "web PR 77"))
        result = self.box.run(["/usr/bin/python3", "bin/prwatch.py", "set-auto-review-hours", "09:00", "18:00"])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertRegex(self.box.state_file("settings.log"),
                         r"config changed: working_hours.from: \S+ → 09:00, working_hours.to: \S+ → 18:00 \(prwatch.py\)")
        self.event("web PR 81 (12 lines): pushed · review: auto")
        self.assertTrue(self.printed(a_out, "web PR 81"))
        self.assertNotIn("config changed", self.box.read("tmp", os.path.basename(a_out)))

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
        self.assertEqual((done.returncode, done.stdout), (0, "Working hours: 08:00–19:00 (active now)\n"))
        refused = self.box.run([CTL, "auto-review-hours", "8:00", "7pm"], env=clock)
        self.assertEqual((refused.returncode, refused.stderr),
                         (1, "Not saved: 7pm is not a time of day, 24 h (HH:MM, e.g. 08:00)\n"))
        self.assertIn("usage:", self.box.run([CTL, "auto-review-hours", "8:00"], env=clock).stderr, "both times, or none is written")
        day = self.start("session-a", clock)
        self.assertIn("Automatic review: on · 08:00–19:00 (active now) · PRs up to 400 lines\n", day)
        self.assertIn("\nPRs waiting for a review pass (one at a time, smallest first, in that repo's folder):\napi PR ", day)
        late = self.start("session-a", dict(at(minutes=9 * 60), TZ="UTC"))       # 19:00
        self.assertIn("Automatic review: on · 08:00–19:00 (waits until tomorrow 08:00) · PRs up to 400 lines\n", late)
        self.assertIn("arm a Monitor", late, "it still follows the events: outside the hours they say notify only")
        self.assertIn("\nPRs waiting for a review pass, for reference only: automatic review waits until tomorrow "
                      "08:00 (outside 08:00–19:00), so review one only when the person asks:\napi PR ", late,
                      "the list starts no pass by itself (the Monitor prints the same list when it takes the watch)")
        done = self.box.run([CTL, "auto-review-hours", "off"], env=clock)
        self.assertEqual((done.returncode, done.stdout), (0, "Working hours: off, always working\n"))
        self.assertIn("Automatic review: on · always · PRs up to 400 lines\n", self.start("session-a", dict(at(minutes=9 * 60), TZ="UTC")),
                      "off: always working, also at 19:00")
        done = self.box.run([CTL, "auto-review-hours", "on"], env=clock)
        self.assertEqual((done.returncode, done.stdout), (0, "Working hours: 08:00–19:00 (active now)\n"), "the times came back")

    def test_automatic_review_off_takes_no_watch(self):
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        out = self.start("session-a", at())
        self.assertIn("do NOT arm", out)
        self.assertNotIn("watch-events.sh", out)
        self.assertEqual(self.box.state_file("watch-owner.json"), "")


class Background(unittest.TestCase):
    """The watcher starts the review sessions itself, in tmux: FAKE_CLAUDE says how the fake session's pass goes
    (pass, hang, fail). In the fixture, api #215 (2 lines) is new since the last check: its event is "review: auto"."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        self.clock = os.path.join(self.box.tmp, "now")          # the watcher's clock, and its sessions'
        self.set_clock()

    def set_clock(self, **when):
        move_clock(self.clock, **when)

    def cycle(self, **env):
        # the time keeper a cycle starts sleeps an hour between turns, unless a test says otherwise
        result = self.box.run(CYCLE, env=dict({"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"}, **env))
        self.assertEqual(result.returncode, 0, result.stderr)
        return result

    def new_pr(self, number, lines):
        self.box.repo("acme/api", lambda data: data["prs"].append({
            "number": number, "title": f"Change {number}", "author": {"login": "mia"}, "additions": lines,
            "deletions": 0, "headRefOid": f"{number:0>40}"}))

    def push(self, number, head, lines=None):
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=head, **({"additions": lines} if lines else {}))
                                                for pr in data["prs"] if pr["number"] == number])

    def sessions(self):
        return json.loads(self.box.state_file("background/sessions.json") or "{}")

    def queued(self):
        return sorted(entry["pr"] for entry in json.loads(self.box.state_file("background/queue.json") or "[]"))

    def started(self):
        names = [args[args.index("-s") + 1] for args in self.box.tmux() if args[0] == "new-session"]
        return [name for name in names if name != TIMER]

    def closed(self):
        return [args[-1].lstrip("=") for args in self.box.tmux() if args[0] == "kill-session" and args[-1] != "=" + TIMER]

    def stop(self, number):
        stopped = self.box.run([CTL, "review-stop", "api", str(number)], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(stopped.returncode, 0, stopped.stderr)

    def mark(self, number, head):
        marked = self.box.run(WATCH + ["mark", "api", str(number), head], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(marked.returncode, 0, marked.stderr)

    def claim_by_hand(self, number, head):
        claimed = self.box.run(WATCH + ["claim", "api", str(number), head, "session-x"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(claimed.returncode, 0, claimed.stdout + claimed.stderr)

    def dismissals(self, number=215):
        return [m for m in self.box.mutations() if m["path"].startswith(f"repos/acme/api/pulls/{number}/reviews/")
                and m["path"].endswith("/dismissals")]

    def said(self):
        return [line.split(" ", 1)[1] for line in self.box.state_file("actions.log").splitlines() if "background review" in line]

    def pass_over(self, name):
        return self.box.wait_for(lambda: (self.sessions().get(name) or {}).get("passEndedAt"), timeout=20, step=0.1)

    def claims(self, number=215):
        folder = os.path.join(self.box.state, "claims")
        return sorted(name for name in os.listdir(folder) if name.startswith(f"api.{number}.")) if os.path.isdir(folder) else []

    def locks(self, number=215):
        return [m for m in self.box.mutations() if m["path"] == f"repos/acme/api/pulls/{number}/reviews"]

    def folded(self):
        """The node ids of the reviews folded away (minimizeComment)."""
        return [m["fields"]["id"] for m in self.box.mutations()
                if m["path"] == "graphql" and "minimizeComment" in m["fields"]["query"]]

    def notes(self, text):
        """The notifications whose message holds `text`."""
        messages = [args[args.index("-message") + 1] for args in self.box.notifications()]
        return [message for message in messages if text in message]

    def trusted(self):
        """The folders ~/.claude.json marks trusted for Claude Code."""
        try:
            with open(os.path.join(self.box.home, ".claude.json")) as found:
                projects = json.load(found).get("projects", {})
        except FileNotFoundError:
            return []
        return sorted(folder for folder, entry in projects.items() if entry.get("hasTrustDialogAccepted") is True)

    def test_a_new_pass_starts_without_the_last_pass_status(self):
        """The pass folder is per PR: a new pass must not read the last pass's status or its step counts."""
        own = os.path.join(self.box.state, "background", "review-api-215")
        os.makedirs(own)
        for name in ("status", "status.steps.json", "status.interval"):
            with open(os.path.join(own, name), "w") as out:
                out.write("{}")
        with open(os.path.join(own, "notes.md"), "w") as out:
            out.write("the session's own file")
        os.makedirs(os.path.join(own, "logs"))
        with open(os.path.join(own, "logs", "run-1.log"), "w") as out:
            out.write("a check's whole log")
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertEqual(sorted(os.listdir(own)), ["notes.md"])

    def test_its_card_says_get_code_while_the_start_step_clones_and_the_session_keeps_its_wait(self):
        """Item: "Each PR card shows its review's stages on one line" (bin/preparing.py): while the start step makes
        the repo's first clone, the PR's queue entry is marked "clone" (its card's Get code says so); the mark is gone
        once the session runs, and the session keeps when its PR went in line (its card's "waited 3 min")."""
        mark = os.path.join(self.box.state, "background", "preparing.json")
        self.cycle(FAKE_CLAUDE="hang", FAKE_GH_PEEK=mark)
        cloned = [call.get("peek") or {} for call in self.box.calls()   # the conflict check clones too, unmarked
                  if call["args"][:3] == ["repo", "clone", "acme/api"]]
        self.assertEqual([(peek.get("key"), peek.get("what")) for peek in cloned[:1]], [("api#215", "clone")],
                         "the review's first clone of api, under its PR's mark")
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertFalse(os.path.exists(mark), "gone once its session runs: the card reads the pass")
        record = json.loads(self.box.state_file("background/sessions.json"))["review-api-215"]
        self.assertRegex(record.get("queuedAt") or "", r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")
        self.assertLessEqual(record["queuedAt"], record["startedAt"])

    def test_its_own_copy_is_trusted_and_the_rest_of_claude_json_stays(self):
        path = os.path.join(self.box.home, ".claude.json")
        mine = {"numStartups": 7, "projects": {"/somewhere/else": {"allowedTools": [], "hasTrustDialogAccepted": False}}}
        with open(path, "w") as out:
            json.dump(mine, out)
        os.chmod(path, 0o600)
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"])
        copy = os.path.realpath(os.path.join(self.box.state, "checkouts", "api"))
        with open(path) as found:
            now = json.load(found)
        self.assertEqual(now, {"numStartups": 7, "projects": {"/somewhere/else": mine["projects"]["/somewhere/else"],
                                                              copy: {"hasTrustDialogAccepted": True}}})
        self.assertEqual(os.stat(path).st_mode & 0o777, 0o600)
        [backup] = os.listdir(os.path.join(self.box.state, "backups"))
        with open(os.path.join(self.box.state, "backups", backup)) as saved:
            self.assertEqual(json.load(saved), mine)

    def test_a_claude_json_that_does_not_read_is_left_alone(self):
        path = os.path.join(self.box.home, ".claude.json")
        with open(path, "w") as out:
            out.write("{not json")
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"], "the review still starts; it asks, as before")
        with open(path) as found:
            self.assertEqual(found.read(), "{not json")
        self.assertTrue([m for m in self.errors() if "not marked trusted for Claude Code" in m], self.errors())

    def errors(self):
        """errors.log (the dashboard's Errors panel): {message: record}."""
        return {record["message"]: record for record in prwatch.read_errors(self.box.state)}

    DENIED = "Permission to use Bash has been denied because Claude Code is running in don't ask mode."

    def transcript(self, name, *steps):
        """Steps (tool, input, answer) in the log Claude Code keeps of session `name`: <session id>.jsonl."""
        session = self.sessions()[name]["session"]
        log = os.path.join(self.box.home, ".claude", "projects", "-Users-me-code-api", f"{session}.jsonl")
        os.makedirs(os.path.dirname(log), exist_ok=True)
        with open(log, "a") as out:
            for tool, given, answer in steps:
                key = f"toolu_{time.time_ns()}"
                out.write(json.dumps({"type": "assistant", "message": {"content": [
                    {"type": "tool_use", "id": key, "name": tool, "input": given}]}}) + "\n")
                out.write(json.dumps({"type": "user", "message": {"content": [
                    {"type": "tool_result", "tool_use_id": key, "content": answer, "is_error": True}]}}) + "\n")

    def refused(self):
        """The refused steps in the Errors panel."""
        return sorted(message.rsplit(": ", 1)[1] for message in self.errors() if "a step was refused" in message)

    def held_cycle(self, path, ready, **env):
        """A check with web's reads held at the gate (FAKE_GH_GATE_ON) until `ready(what the JSON file at `path` holds
        then, None if it is not there or half written)` is true; returns what it held. Repos are read side by side, so
        web's reads wait until api's look started or queued its pass (30 s at most, the gate's cap): a start only at
        the check's end never makes `ready` true while web waits, and the test fails."""
        gate = os.path.join(self.box.home, "gate")
        open(gate, "w").close()
        step = subprocess.Popen(CYCLE, cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                env=dict(self.box.env, PR_WATCH_NOW=self.clock, PR_WATCH_BEAT="3600",
                                         FAKE_GH_GATE=gate, FAKE_GH_GATE_ON="acme/web", **env))
        self.addCleanup(step.kill)

        def held():
            try:
                with open(path) as source:
                    found = json.load(source)
            except (OSError, ValueError):
                return None
            return {"found": found} if ready(found) else None

        found = self.box.wait_for(held, step=0.05)
        os.remove(gate)
        _, err = step.communicate(timeout=120)
        self.assertEqual(step.returncode, 0, err)
        self.assertIsNotNone(found, "not there while web was being read")
        return found["found"]

    def test_a_queued_pass_starts_right_after_its_repo_s_look_while_a_worker_is_free(self):
        """The maintainer: "my prs new review shows Go first, while a new worker hasn't picked up the job yet, even
        though there were free workers". A pass the check queues starts right after its repo's look, through the start
        step (bin/startsoon.py), not at the end of the whole check: it runs already while web's reads are held."""
        self.held_cycle(os.path.join(self.box.state, "background", "sessions.json"),
                        lambda found: "review-api-215" in found, FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "once")

    def test_with_every_worker_busy_a_queued_pass_waits_for_one(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.new_pr(220, 5)
        self.set_clock(minutes=1)
        held = self.held_cycle(os.path.join(self.box.state, "background", "queue.json"),
                               lambda found: 220 in [entry["pr"] for entry in found], FAKE_CLAUDE="hang")
        self.assertEqual([entry["pr"] for entry in held], [220], "queued at api's look")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]), "its one worker busy")
        self.assertEqual(AtOnce.line(self)["api#220"]["place"], 1, "first in its queue: the card's Go first")

    def test_one_pass_at_a_time_smallest_first_then_open_for_questions_then_closed(self):
        self.new_pr(221, 50)
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="pass-later")
        self.assertEqual(self.started(), ["review-api-215"], "the smallest first, one at a time")
        [start] = [args for args in self.box.tmux() if args[0] == "new-session" and TIMER not in args]
        [timer] = [args for args in self.box.tmux() if args[0] == "new-session" and TIMER in args]
        for started in (start, timer):                    # the scripts they run write no __pycache__ into the app
            self.assertIn("PYTHONDONTWRITEBYTECODE=1", [started[at + 1] for at, arg in enumerate(started) if arg == "-e"])
        calls = self.box.lines("tmux.log")                # pr-watch's own tmux server, started from your home folder
        self.assertEqual({entry["server"] for entry in calls if entry["args"][0] != "has-session"}, {"pr-watch"})
        self.assertNotIn("", {entry["server"] for entry in calls}, "always -L: in a pane, a bare call goes to its $TMUX")
        self.assertEqual({os.path.realpath(entry["cwd"]) for entry in calls}, {os.path.realpath(self.box.home)})
        [run] = self.box.wait_for(lambda: [entry for entry in self.box.lines("claude.log") if "args" in entry], step=0.1)
        self.assertEqual(start[start.index("-c") + 1], os.path.join(self.box.state, "checkouts", "api"),
                         "no folder in the config: a clone pr-watch keeps")
        self.assertTrue(os.path.isdir(os.path.join(self.box.state, "checkouts", "api", ".git")))
        self.assertEqual(run["cwd"], os.path.join(self.box.state, "checkouts", "api"))
        with open(os.path.join(self.box.state, "checkouts", "api", ".git", "info", "exclude")) as source:
            self.assertIn(".claude/\n", source.read(), "what a session leaves in .claude/ can never be staged")
        self.assertEqual(self.trusted(), [os.path.realpath(os.path.join(self.box.state, "checkouts", "api"))],
                         "its own copy: no \"Is this a project you trust?\" waiting for an answer")
        self.assertEqual((run["env"]["PR_WATCH_BACKGROUND"], run["env"]["PR_WATCH_CONFIG"]), ("review-api-215", self.box.config))
        prompt, session = run["args"][0], run["args"][run["args"].index("--session-id") + 1]
        self.assertTrue(prompt.startswith("Review PR 215 of acme/api (https://github.com/acme/api/pull/215) with the "
                                          "pr-review skill: one pass, then stop."), prompt)
        here = os.path.join(self.box.state, "jobs", session, os.path.basename(REPO), "bin")   # its link (jobfiles)
        self.assertEqual(os.path.realpath(here), os.path.realpath(os.path.join(REPO, "bin")))
        self.assertIn(f"Start the pass in one call: {here}/watch-prs.py start-pass api 215 {session} (", prompt)
        self.assertIn(f"End it in one call: {here}/watch-prs.py end-pass api 215 {session} <the head start-pass "
                      "printed, or the newer head your pass read after a push>", prompt)
        self.assertIn(f"{here}/watch-prs.py release api 215 {session}. That tells pr-watch", prompt)
        self.assertIn(f"pr-watch's scripts, written exactly so in each call: {here}/watch-prs.py, "
                      f"{here}/review-status.py, "
                      f"{here}/review-plan.py (the lock's questions), {here}/refs.py (the reference repos: only it) and "
                      f"{here}/prw libfile <path> [<entry>] (a file of a library the repo pins", prompt)
        self.assertIn(f"Write files only in {self.box.home}/tickets (the review record) and "
                      f"{self.box.state}/background/review-api-215 (the status file", prompt)
        self.assertEqual(run["args"][run["args"].index("--permission-mode") + 1], "dontAsk", "off the list: refused")
        tools = permrules.launched(run["args"])["allow"]
        SEARCH = [f"Bash({c}{rest})" for c in ("grep", "rg", "find") for rest in ("", " *")]   # Claude Code's search
        self.assertEqual(tools[:7], ["Skill", "Read", "Grep", "Glob", "TaskStop", "Bash(gh *)", "Bash(git *)"])
        self.assertEqual([tool for tool in tools if tool.startswith(("Edit", "Write"))],
                         [f"Edit(/{self.box.home}/tickets/**)", f"Edit(/{self.box.state}/background/review-api-215/**)"],
                         "writing only in the review record and the session's own folder")
        self.assertEqual([tool for tool in tools if tool.startswith("Bash(rm ")],
                         [f"Bash(rm {self.box.state}/background/review-api-215/*)"], "and deleting only there")
        self.assertEqual([tool for tool in tools if tool.startswith("Bash(mkdir ")],
                         [f"Bash(mkdir {flag}{self.box.home}/tickets/*)" for flag in ("", "-p ")],
                         "and making folders only in the review record")
        self.assertFalse([tool for tool in tools if tool.startswith("Bash(") and not tool.startswith(
            ("Bash(gh ", "Bash(git ", f"Bash({here}/", f"Bash({self.box.home}/.claude/skills/",
             "Bash(~/.claude/skills/", "Bash(rm ", "Bash(mkdir ")) and tool not in SEARCH], tools)
        self.assertIn(f"the status file, {self.box.state}/background/review-api-215/status,", prompt)
        self.assertIn("each call is one command with its values written in", prompt)
        self.assertIn('Every Bash description is "<what it does> — to <why>", the why being what you want to know, '
                      "never what you found", prompt, "said where the session reads it first, not deep in the skill")
        hook = {"type": "command", "command": f"{here}/background.py why"}
        self.assertEqual(permrules.settings(run["args"])["hooks"],
                         {"PreToolUse": [{"matcher": "Bash|Edit|Write|MultiEdit|NotebookEdit", "hooks": [hook]}]})
        mine = os.path.join(self.box.home, ".claude", "settings.json")
        if os.path.exists(mine):
            with open(mine) as source:
                self.assertNotIn("background.py", source.read(), "the hook is the session's, never in your settings")

        self.pass_now()                                     # claim, lock, mark, release, between two checks: 220 waits
        self.assertEqual(self.claims(), [])
        self.assertEqual([m["method"] for m in self.box.mutations() if "/pulls/215/" in m["path"]], ["POST", "PUT"])
        main = self.box.push_to("acme/api", {"other.txt": "someone else's change on main"})
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="pass-later")
        self.assertEqual(self.started(), ["review-api-215", "review-api-220"], "the next one once the pass is over")
        self.assertEqual(self.box.git(os.path.join(self.box.state, "checkouts", "api"), "rev-parse", "origin/main"), main,
                         "fetched before the start: the pass compares with today's main")
        self.assertEqual(self.closed(), [], "a finished session stays open for questions")
        self.assertEqual(self.said(), ["api PR 215: background review started (tmux review-api-215)",
                                       "api PR 215: background review finished; tmux review-api-215 stays open 30 min for questions",
                                       "api PR 220: background review started (tmux review-api-220)"])
        self.pass_now("review-api-220")                                   # it ends between two checks: 221 waits
        self.set_clock(minutes=30)                                          # 30 min after 215's release
        self.cycle()
        self.assertEqual(self.closed(), ["review-api-215"])
        self.assertEqual(self.started()[-1], "review-api-221")
        self.assertEqual(sorted(self.sessions()), ["review-api-220", "review-api-221"])
        listed = self.box.run([CTL, "status"], env={"PR_WATCH_NOW": self.clock, "TZ": "UTC"}).stdout
        self.assertIn("Background review sessions: on (tmux)\n  api#220: done, open for questions until 10:31 "
                      "(tmux -L pr-watch attach -t review-api-220)\n  api#221: ", listed)
        self.assertEqual(self.box.unhandled(), [])

    def test_a_pass_does_its_bookkeeping_in_two_calls(self):
        """The fake session runs the pass as the skill says: start-pass, then end-pass (about 20 calls before)."""
        self.box.edit_config(lambda c: c.update(auto_approve=True))       # the fake session approves
        self.cycle(FAKE_CLAUDE="two")
        self.assertTrue(self.pass_over("review-api-215"), self.box.lines("claude.log"))
        logged = lambda: [(entry["step"], entry["rc"]) for entry in self.box.lines("claude.log") if "step" in entry]
        self.box.wait_for(lambda: len(logged()) >= 2, timeout=20, step=0.1)   # the release comes before its exit
        self.assertEqual(logged(), [("start-pass", 0), ("end-pass", 0)], self.box.lines("claude.log"))
        [lock] = [m for m in self.locks() if m["fields"].get("event") == "REQUEST_CHANGES"]
        self.assertEqual(len(self.dismissals()), 1)
        self.assertEqual([m["fields"].get("event") for m in self.locks()], ["REQUEST_CHANGES", "APPROVE"])
        self.assertEqual(self.claims(), [])
        self.assertEqual(json.loads(self.box.state_file("review/api.json"))["215"]["head"], HEAD)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "background", "review-api-215", "status")))

    def test_shut_down_during_a_check_starts_no_pass_and_posts_nothing(self):
        """Shut down's marker is read again before the sweep and before a pass starts. Here Shut down comes at the
        check's first gh call. What waits stays in line and starts once you power it on."""
        off = os.path.join(self.box.state, ".pr-watchd.off")
        stopping = os.path.join(self.box.tmp, "stopping")
        os.makedirs(stopping)
        with open(os.path.join(stopping, "gh"), "w") as out:
            out.write(f"#!/bin/sh\n[ -e '{off}' ] || echo '{{\"since\": \"2030-01-01T10:00:00Z\", \"by\": \"shut down\"}}'"
                      f" > '{off}'\nexec '{os.path.join(TESTS, 'fake-gh', 'gh')}' \"$@\"\n")
        os.chmod(os.path.join(stopping, "gh"), 0o755)
        self.cycle(PATH=stopping + ":" + self.box.env["PATH"])
        self.assertTrue(os.path.exists(off))
        self.assertEqual((self.started(), self.queued(), self.box.mutations()), ([], [215], []))
        self.assertNotEqual(self.box.state_file("health.json"), "", "the check itself finishes")
        os.remove(off)                                                           # Power on
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertTrue(self.pass_over("review-api-215"))

    def test_a_pass_over_its_time_limit_is_stopped_and_tried_once_more(self):
        """Seen live: a pass stopped at its time limit left its PR with no way back but a new event."""
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1), "the pass took its claim and lock")
        self.set_clock(minutes=9, seconds=59)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.closed(), [])
        self.set_clock(minutes=10)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.closed(), ["review-api-215"])
        self.assertEqual((list(self.sessions()), self.claims()), (["review-api-220"], []), "220 waited: it goes first")
        [lock] = [json.loads(entry["out"])["id"] for entry in self.box.lines("claude.log")
                  if entry.get("step") == "lock" and "/pull/215#" in entry["out"]]
        dismissed = [m for m in self.box.mutations() if m["path"] == f"repos/acme/api/pulls/215/reviews/{lock}/dismissals"]
        self.assertEqual(len(dismissed), 1, self.box.mutations())
        self.assertEqual(dismissed[0]["fields"]["message"],
                         "Lock off: the review pass was stopped; it no longer holds the merge.", dismissed)
        self.assertEqual(self.folded(), [f"PRR_{lock}"], "the stopped pass's lock is folded away too")
        self.assertEqual(self.said()[-2:], ["api PR 215: background review stopped: over its 10 min limit (tmux "
                                            "review-api-215); queued again, once",
                                            "api PR 220: background review started (tmux review-api-220)"])
        self.assertTrue(self.notes("api #215: review stopped after 10 min; it gets one more try"), self.box.notifications())
        self.assertEqual(json.loads(self.box.state_file("background/queue.json"))[0]["retried"], True)
        self.box.run([CTL, "review-stop", "api", "220"], env={"PR_WATCH_NOW": self.clock})
        self.set_clock(minutes=11)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215", "review-api-220", "review-api-215"], "its one more try")
        self.assertEqual(self.queued(), [], "a Stop you press is not tried again")
        self.assertTrue(self.box.wait_for(lambda: len(self.claims()) == 1, step=0.1))
        self.set_clock(minutes=21)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.sessions(), self.queued()), ({}, []), "stopped there twice: not in line again")
        self.assertEqual(self.said()[-1], "api PR 215: background review stopped: over its 10 min limit (tmux "
                                          "review-api-215); stopped there twice, not tried again")
        self.assertTrue(self.notes("api #215: review stopped after 10 min again, not tried again"))
        self.assertIn("Review now on its card", self.errors()["api PR 215: background review stopped: over its 10 min "
                                                              "limit"]["fixHint"])
        self.set_clock(minutes=22)
        self.cycle()
        self.assertEqual(len(self.started()), 3, "it waits for its next event, or Review now")

    def test_a_session_that_fails_is_cleaned_up_and_the_next_pr_starts(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="fail-later")
        self.fail_now()                                                     # it dies between the two checks
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual(self.said()[1:], ["api PR 215: background review failed: the session ended before its pass did "
                                           "(tmux review-api-215)", "api PR 220: background review started (tmux review-api-220)"])
        self.assertEqual(self.notes("background review failed"),
                         ["api PR 215: background review failed: the session ended before its pass did"],
                         "one notification: the error's (prwatch.report), not a second one of its own")
        self.assertEqual([prwatch.activity(line)["short"] for line in self.said()], [
            "api #215 review started in the background", "api #215 review failed: the session ended before its pass did",
            "api #220 review started in the background"], "the Activity panel's rows")
        self.assertEqual(list(self.sessions()), ["review-api-220"])

    def test_a_pr_that_came_outside_the_hours_gets_its_pass_when_they_start(self):
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        self.set_clock(minutes=11 * 60)                                     # 21:00 UTC
        self.cycle(TZ="UTC")
        self.assertIn("api PR 215 (2 lines): new PR by lena: Fix a typo in the README · review: notify only (outside "
                      "08:00–19:00)", self.box.state_file("events.log"))
        self.assertEqual(self.started(), [])
        self.assertEqual([entry["why"] for entry in json.loads(self.box.state_file("background/queue.json"))], ["hours"])
        self.set_clock(minutes=21 * 60 + 59)                                # 07:59 the next morning
        self.cycle(TZ="UTC")
        self.assertEqual(self.started(), [])
        self.set_clock(minutes=22 * 60)                                     # 08:00
        self.cycle(TZ="UTC")
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertIn(": 1", self.box.state_file("review-count.json"), "counted when it starts")

    def test_automatic_review_off_drops_what_waits(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.box.run([CTL, "auto-review-off"])
        self.box.run([CTL, "review-stop", "api", "215"])
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertEqual(self.box.state_file("background/queue.json").strip(), "[]")

    def stopped_after_approval(self, *flaky):
        """Your approval at the head, then a pass, then Stop (the gh calls `flaky` failing meanwhile)."""
        PassCommands.approved_earlier(self)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.box.flaky(*flaky)
        return self.box.run([CTL, "review-stop", "api", "215"], env={"PR_WATCH_NOW": self.clock})

    def test_a_stop_whose_approval_does_not_go_back_asks_you_to_approve_again(self):
        stopped = self.stopped_after_approval({"match": "event=APPROVE", "times": 99,
                                               "error": "gh: Internal Server Error (HTTP 500)"})
        self.assertIn("api #215: review stopped (approval not put back: ", stopped.stdout)
        [record] = [record for message, record in self.errors().items()
                    if message.startswith("api PR 215: approval not put back: ")]
        self.assertEqual((record["source"], record["severity"]), ("background reviews", "error"))
        self.assertIn("approve the PR again", record["fixHint"])

    def test_a_stop_puts_back_the_approval_its_lock_dropped(self):
        """The review of the build that made end-pass put it back (2026-10-12): you approved at the head, a pass
        started, you pressed Stop, and the lock came off with the PR asking for a review again."""
        stopped = self.stopped_after_approval()
        self.assertEqual(stopped.stdout, "api #215: review stopped (your approval at 2150000 put back: dismissing the "
                                         "lock had dropped it)\n", stopped.stderr)
        sent = self.box.mutations()
        kinds = ["dismissal" if m["path"].endswith("/dismissals") else (m.get("fields") or {}).get("event") for m in sent]
        self.assertEqual([kind for kind in kinds if kind in ("dismissal", "APPROVE")], ["dismissal", "APPROVE"],
                         "the lock off, then the approval back")
        [approval] = [m for m, kind in zip(sent, kinds) if kind == "APPROVE"]
        self.assertEqual((approval["path"], approval["fields"]["commit_id"]), ("repos/acme/api/pulls/215/reviews", HEAD))
        self.assertIn("api PR 215: background review stopped from the terminal (your approval at 2150000 put back",
                      self.box.state_file("actions.log"))

    def test_a_stopped_pass_stops_its_status_loop(self):
        """start-pass's loop runs detached: the end of the tmux session does not end it, the Stop does."""
        self.cycle(FAKE_CLAUDE="start")
        kept = os.path.join(self.box.state, "background", "review-api-215", "status.pass.json")
        self.assertTrue(self.box.wait_for(lambda: os.path.exists(kept) and self.claims(), step=0.1))
        with open(kept) as source:
            pid = json.load(source)["pid"]
        self.assertTrue(alive(pid))
        self.stop(215)
        self.assertFalse(alive(pid), "no loop left to write on the dismissed lock")
        self.assertEqual((self.claims(), len(self.dismissals())), ([], 1))

    def test_stop_ends_a_running_pass_and_close_a_finished_one(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        stopped = self.box.run([CTL, "review-stop", "api", "215"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((stopped.returncode, stopped.stdout), (0, "api #215: review stopped\n"))
        self.assertEqual((self.closed(), self.sessions(), self.claims()), (["review-api-215"], {}, []))
        self.assertTrue([m for m in self.box.mutations() if m["path"].endswith("/dismissals")
                         and m["fields"]["message"] == "Lock off: the review pass was stopped; it no longer holds the merge."])
        self.assertIn("api PR 215: background review stopped from the terminal", self.said())
        self.assertFalse([m for m in self.box.mutations() if (m.get("fields") or {}).get("event") == "APPROVE"],
                         "no approval before the pass: none goes up")
        self.assertEqual(self.queued(), [220], "a Stop you press is not tried again")
        self.cycle()                                                        # the next one
        self.assertTrue(self.pass_over("review-api-220"))
        closed = self.box.run([CTL, "review-stop", "api", "220"])
        self.assertEqual((closed.returncode, closed.stdout), (0, "api #220: session closed\n"))
        self.assertEqual(self.closed(), ["review-api-215", "review-api-220"])
        self.assertEqual(self.box.run([CTL, "review-stop", "api", "220"]).stderr, "api #220: no background session\n")

    def test_end_session_closes_a_review_still_under_its_old_name(self):
        folder = os.path.join(self.box.state, "background")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-12": {"session": "s-9", "name": "pr-watch-api-12", "repo": "api", "pr": 12,
                                           "where": self.box.home, "head": HEAD, "startedAt": "2026-09-25T09:00:00Z",
                                           "passEndedAt": "2026-09-25T09:10:00Z"}}, out)
        closed = self.box.run([CTL, "review-stop", "api", "12"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((closed.returncode, closed.stdout), (0, "api #12: session closed\n"), closed.stderr)
        self.assertEqual((self.closed(), self.sessions()), (["pr-watch-api-12"], {}))

    def test_uninstall_stops_the_sessions_nothing_would_close_later(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        out = self.box.run([os.path.join(REPO, "uninstall.sh")], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("  api #215: review stopped\n", out.stdout)
        self.assertEqual((self.closed(), self.claims(), self.sessions()), (["review-api-215"], [], {}))
        self.assertIn("api PR 215: background review stopped from the uninstall", self.said())

    def test_the_repo_folder_is_used_when_given_and_only_fetched(self):
        folder = os.path.join(self.box.home, "code", "api")
        os.makedirs(os.path.join(self.box.home, "remotes", "acme"))
        self.box.git(self.box.home, "init", "-q", "--bare", "-b", "main", "remotes/acme/api.git")
        first = self.box.push_to("acme/api", {"README.md": "api"}, "first")
        self.box.git(self.box.home, "clone", "-q", "remotes/acme/api.git", folder)
        with open(os.path.join(folder, "mine.txt"), "w") as out:
            out.write("work in progress")
        newer = self.box.push_to("acme/api", {"other.txt": "someone else's change"})
        self.box.edit_config(lambda c: c["repos"][0].update(folder="~/code/api"))
        self.cycle()
        [start] = [args for args in self.box.tmux() if args[0] == "new-session" and TIMER not in args]
        self.assertEqual(start[start.index("-c") + 1], folder)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "checkouts", ".passes")), "no pass in a clone of "
                         "its own (the conflict check keeps one: bin/rebase/)")
        self.assertEqual(self.trusted(), [], "your folder: the question stays yours")
        self.assertEqual((self.box.git(folder, "rev-parse", "origin/main"), self.box.git(folder, "rev-parse", "HEAD")),
                         (newer, first), "fetched; your branch stays where it was")
        self.assertEqual(self.box.git(folder, "status", "--porcelain"), "?? mine.txt")

    def test_the_user_level_hook_speaks_only_in_a_clone_of_a_watched_repo(self):
        clone, other, plain = (os.path.join(self.box.home, "code", name) for name in ("api", "other", "notes"))
        for folder, remote in ((clone, "git@github.com:acme/api.git"), (other, "https://github.com/acme/other.git")):
            self.box.git(self.box.home, "init", "-q", folder)
            self.box.git(folder, "remote", "add", "origin", remote)
        os.makedirs(os.path.join(clone, "src"))
        os.makedirs(plain)

        def hook(folder):
            return self.box.run(START, stdin=json.dumps({"session_id": "session-a", "cwd": folder}))
        self.assertEqual(hook(clone).stdout, "", "the switch is off by default")
        self.box.edit_config(lambda c: c.update(session_list=True))
        for folder in (clone, os.path.join(clone, "src")):
            self.assertIn("This session: session-a", hook(folder).stdout, folder)
        for folder in (other, plain):
            result = hook(folder)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, "", ""), folder)
        # as the user-level hook (--watched-only): no cwd in its input means this folder; never a list by default
        for folder, speaks in ((plain, False), (os.path.join(clone, "src"), True)):
            result = self.box.run(START + ["--watched-only"], stdin=json.dumps({"session_id": "session-a"}), cwd=folder)
            self.assertEqual(("This session: session-a" in result.stdout, result.returncode), (speaks, 0), folder)

    def test_a_prompt_on_the_prs_branch_hears_its_findings_once_and_nothing_else(self):
        clone = os.path.join(self.box.home, "code", "api")
        self.box.git(self.box.home, "init", "-q", clone)
        self.box.git(clone, "remote", "add", "origin", "git@github.com:acme/api.git")
        self.box.git(clone, "checkout", "-q", "-b", "feature/retry")
        self.box.git(clone, "commit", "-q", "--allow-empty", "-m", "work")
        self.box.edit_config(lambda c: c.update(session_list=True, auto_fix={"on": True}))   # off: no line at all
        with open(os.path.join(self.box.state, "autofix.json"), "w") as out:   # nor with the PR's own Auto-fix off
            json.dump({"api#199": True}, out)
        review = {"repo": "api", "pr": 199, "head": "a" * 40, "branch": "feature/retry", "findings": [
            {"id": "f1", "file": "a.py", "line": 1, "problem": "p", "mark": ""}]}
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(review, out)

        def hook(session, event, **env):
            return self.box.run(START + ["--watched-only"], env=env, cwd=self.box.home, stdin=json.dumps(
                {"session_id": session, "cwd": clone, "hook_event_name": event})).stdout
        import devintro
        import devtell
        import threadhint
        import ticketsession
        picked = devintro.NO_TICKET.format(pr=199, how=devintro.HOW[None])   # on the PR's branch: no worktree line
        line = devtell.first("api", 199, review, "feature/retry", True, push=True, intro=picked) \
            + threadhint.FROM + "\n"
        self.assertIn("1 open finding of the private review at aaaaaaa", line)
        self.assertIn("PR Watch pushes them", line, "the PR's Auto-push is on unless turned off")
        self.assertEqual(hook("s1", "UserPromptSubmit"), line, "a prompt hears only the PR's findings, and how to answer")
        self.assertEqual(hook("s1", "UserPromptSubmit"), "", "once per review per session")
        self.assertEqual(hook("s2", "UserPromptSubmit"), "", "s1 is the ticket's session now: another one hears nothing")
        ticketsession.change({"state_dir": self.box.state}, "api#199", {"session": "s2", "name": "s2"})   # picked
        started = hook("s2", "SessionStart")
        self.assertIn("This session: s2", started)
        self.assertTrue(started.endswith(line), "a session's start says it after the list")
        self.assertEqual(hook("s2", "UserPromptSubmit"), "")
        self.assertEqual(hook("s3", "UserPromptSubmit", PR_WATCH_BACKGROUND="review-api-199"), "", "never pr-watch's own")

    def test_the_hook_asks_no_session_to_watch(self):
        hook = self.box.run(START, stdin=json.dumps({"session_id": "session-a"}))
        self.assertIn("Automatic review runs in background sessions: the watcher starts one per PR, in tmux", hook.stdout)
        self.assertIn("Do NOT arm the monitor.", hook.stdout)
        self.assertNotIn("watch-events.sh", hook.stdout)
        inside = self.box.run(START, stdin=json.dumps({"session_id": "5e55"}), env={"PR_WATCH_BACKGROUND": "review-api-215"})
        self.assertIn("This is a background review session that Test PR watch started (tmux session review-api-215)",
                      inside.stdout)
        self.assertIn("each Bash call is one plain command with its values written in (no ;, &&, $(...)", inside.stdout)
        self.assertNotIn("PRs waiting", inside.stdout)

    def test_without_tmux_nothing_starts_and_a_session_follows_the_events(self):
        os.remove(os.path.join(self.box.state, "watch-owner.json"))        # nobody watches yet
        missing = {"PR_WATCH_TMUX": os.path.join(self.box.home, "no-tmux")}
        self.cycle(**missing)
        self.assertEqual((self.box.tmux(), self.box.state_file("background/queue.json")), ([], ""))
        hook = self.box.run(START, stdin=json.dumps({"session_id": "session-a"}), env=missing).stdout
        self.assertIn("No background review sessions (tmux is not installed), so this session follows the events.", hook)
        self.assertIn(f"arm a Monitor (30 min, re-arm it when it expires) on\n  {EVENTS} session-a", hook)
        record = self.errors()["Background reviews cannot start: tmux is not installed"]   # the Errors panel says it
        self.assertEqual((record["source"], record["severity"], record["recoveredAt"]), ("background reviews", "warning", None))
        self.assertIn("Fix next to tmux (brew install tmux)", record["fixHint"])
        self.set_clock(minutes=1)
        self.cycle(**missing)
        self.assertEqual(self.errors()["Background reviews cannot start: tmux is not installed"]["count"], 2)
        self.set_clock(minutes=2)
        self.cycle()                                                        # installed now
        self.assertEqual(self.errors()["Background reviews cannot start: tmux is not installed"]["recoveredAt"],
                         "2026-09-25T10:02:00Z")

    def test_one_pass_at_a_time_and_each_waiting_pr_checked_again_when_its_turn_comes(self):
        for number, lines in ((220, 5), (221, 6), (222, 7), (223, 8)):
            self.new_pr(number, lines)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.push(222, f"{2221:0>40}", lines=900)                       # grew over max_lines (400): notify only
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220, 221, 223]),
                         "one pass at a time; a newer event that gets no pass takes the PR off the queue")
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 220]))
        self.claim_by_hand(221, f"{221:0>40}")                          # merged; reviewed in a session you opened
        self.stop(215)
        self.set_clock(minutes=2)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-223"], [221]))

    def test_a_repo_switched_off_drops_its_waiting_prs(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.box.edit_config(lambda c: c["repos"][0].update(auto_review=False))
        self.stop(215)
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []))

    def race(self, *switch):
        """A check that read config.json before `switch` (a pr-watch-ctl command) and queued api #220 after it, as
        the watcher's cycle does, then its start step. Returns what that step said."""
        code = ("import sys, subprocess; sys.path.insert(0, 'bin'); import prwatch, background; "
                "config = prwatch.load(); "                                       # the check's read
                f"subprocess.run({[CTL, *switch]!r}, check=True, capture_output=True); "
                "[repo] = [r for r in config['repos'] if r['name'] == 'api']; "
                "background.queue(config, repo, 220, 5, 'auto'); "                # its event: review: auto
                "said = background.tick(config, {}); background.tell(config, said); print(said)")
        result = self.box.run(["/usr/bin/python3", "-c", code], env={"PR_WATCH_NOW": self.clock, "TZ": "UTC"})
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def test_a_repo_switched_off_during_a_check_starts_no_pass(self):
        """Seen live: a repo's Auto review was switched off while a check ran; the check had read the settings
        before, queued a pass, and the pass started a minute later."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.stop(215)
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]))
        self.race("auto-review-off", "api")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "read again at the start")
        self.assertRegex(self.said()[-1], r"^api PR 220: background review not started: Auto review is off for api "
                                          r"since \d\d:\d\d$", "when, from settings.log")

    def test_a_repo_switched_off_just_before_the_start_starts_no_pass(self):
        """The start step reads the switches once more after the clone, the fetch and the PR's check (they take a
        while): turned off meanwhile, no pass."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.stop(215)
        gate, calls = os.path.join(self.box.home, "gate"), len(self.box.calls())
        open(gate, "w").close()                                             # the PR's check waits at its gh call
        code = ("import sys; sys.path.insert(0, 'bin'); import prwatch, background; config = prwatch.load(); "
                "background.tell(config, background.tick(config, {}))")
        step = subprocess.Popen(["/usr/bin/python3", "-c", code], cwd=REPO, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, text=True,
                                env=dict(self.box.env, PR_WATCH_NOW=self.clock, FAKE_GH_GATE=gate))
        self.addCleanup(step.kill)
        self.assertTrue(self.box.wait_for(lambda: len(self.box.calls()) > calls), "its check runs")
        self.box.edit_config(lambda c: c["repos"][0].update(auto_review=False))
        os.remove(gate)
        _, err = step.communicate(timeout=60)
        self.assertEqual(step.returncode, 0, err)
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []))
        self.assertEqual(self.said()[-1], "api PR 220: background review not started: Auto review is off for api")

    def test_automatic_review_switched_off_during_a_check_starts_no_pass(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.stop(215)
        self.race("auto-review-off")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []))
        self.assertRegex(self.said()[-1], r"^api PR 220: background review not started: automatic review is off "
                                          r"since \d\d:\d\d$")

    def test_switching_auto_review_off_empties_its_line_at_once(self):
        self.new_pr(220, 5)
        self.new_pr(221, 6)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.queued(), [220, 221])
        entries = json.loads(self.box.state_file("background/queue.json"))
        [asked] = [entry for entry in entries if entry["pr"] == 221]
        asked["asked"] = True                                               # Review now pressed on it
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump(entries, out)
        self.box.run([CTL, "auto-review-off", "api"])
        self.assertEqual(self.queued(), [221], "no cycle needed; the one you asked for stays")
        self.assertIn("api PR 220: background review dropped from the queue: Auto review is off for api", self.said())
        self.assertEqual(list(self.sessions()), ["review-api-215"], "the running pass goes on: its card keeps Stop")
        self.assertIn("config changed: repos.api.auto_review: true → false (pr-watch-ctl)",
                      self.box.state_file("settings.log"), "who changed it, and how")
        self.mark(221, f"{221:0>40}")
        self.push(221, "2212".ljust(40, "0"))
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("api PR 221 (6 lines): pushed", self.box.state_file("events.log"))
        self.assertEqual(self.queued(), [221], "its next event, notify only (repo off), keeps the one you asked for")
        self.box.run([CTL, "auto-review-off"])
        self.assertEqual(self.queued(), [221], "automatic review off is Only when you ask: the one you asked for stays")

    def test_a_review_now_stays_in_line_through_a_push_where_a_rule_says_only_when_you_ask(self):
        """Item: each rule answers one question. A rule's Only when you ask starts nothing by itself (its events only
        notify) and keeps the one you asked for in line through a push, as a switch's does."""
        self.box.edit_config(lambda c: c.update(rules=[{"repo": "api", "author": "mia", "review_level": "ask"}]))
        self.new_pr(221, 6)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "mia's PR waits to be asked for")
        self.assertIn("review: notify only (rule)", self.box.state_file("events.log"))
        asked = self.box.run([CTL, "review-now", "api", "221"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(asked.returncode, 0, asked.stdout + asked.stderr)
        self.assertEqual(self.queued(), [221], "behind the pass that runs")
        self.mark(221, f"{221:0>40}")                                       # reviewed before: its push is news
        self.push(221, "2212".ljust(40, "0"))
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("api PR 221 (6 lines): pushed", self.box.state_file("events.log"))
        self.assertEqual(self.queued(), [221], "its push only notifies: the one you asked for stays")

    def test_review_now_starts_with_the_repo_switched_off(self):
        """You asked for it: the repo's Auto review switch is for the passes that start by themselves."""
        self.box.edit_config(lambda c: c["repos"][0].update(auto_review=False))
        self.cycle()
        self.assertEqual(self.started(), [])
        self.assertIn("review: notify only (repo off)", self.box.state_file("events.log"))
        asked = self.box.run([CTL, "review-now", "api", "215"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(asked.returncode, 0, asked.stdout + asked.stderr)
        self.assertEqual(self.started(), ["review-api-215"])

    def test_the_event_line_reads_the_switch_when_it_is_written(self):
        """The repo switched off while the check reads it: its event says so, and nothing is queued."""
        gate = os.path.join(self.box.home, "gate")
        open(gate, "w").close()                                             # the check waits at its first gh call
        check = subprocess.Popen(CYCLE, cwd=REPO, env=dict(self.box.env, PR_WATCH_NOW=self.clock, PR_WATCH_BEAT="3600",
                                                           FAKE_GH_GATE=gate),
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(check.kill)
        self.assertTrue(self.box.wait_for(self.box.calls), "the check runs, its settings read")
        self.box.edit_config(lambda c: c["repos"][0].update(auto_review=False))
        os.remove(gate)
        _, err = check.communicate(timeout=60)
        self.assertEqual(check.returncode, 0, err)
        [line] = [line for line in self.box.state_file("events.log").splitlines() if "api PR 215 " in line]
        self.assertTrue(line.endswith("· review: notify only (repo off)"), line)
        self.assertEqual((self.started(), self.queued()), ([], []))

    def test_what_waits_starts_only_in_the_hours_and_is_counted_once(self):
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        for number, lines in ((220, 5), (221, 500)):                        # reviewed, then pushed: an event per push
            self.new_pr(number, lines)
            self.mark(number, f"{number:0>40}")
            self.push(number, f"{number}1".ljust(40, "0"))
        self.set_clock(minutes=8 * 60 + 50)                                 # 18:50: 215 starts, 220 waits
        self.cycle(FAKE_CLAUDE="hang", TZ="UTC")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]), "221: over 400 lines")
        counted = sum(json.loads(self.box.state_file("review-count.json")).values())
        self.push(220, "2202".ljust(40, "0"))
        self.push(221, "2212".ljust(40, "0"))
        self.set_clock(minutes=9 * 60 + 5)                                  # 19:05: pushes outside the hours
        self.cycle(TZ="UTC")
        self.assertEqual(self.queued(), [220, 221])
        self.stop(215)
        self.set_clock(minutes=9 * 60 + 6)
        self.cycle(TZ="UTC")
        self.assertEqual(self.started(), ["review-api-215"], "no start outside the hours, also for a PR decided in them")
        self.set_clock(minutes=22 * 60)                                     # 08:00
        self.cycle(TZ="UTC")
        self.assertEqual(self.started(), ["review-api-215", "review-api-220"])
        self.assertEqual(sum(json.loads(self.box.state_file("review-count.json")).values()), counted,
                         "220 was counted at 18:50, not again")
        self.assertTrue(self.pass_over("review-api-220"))
        self.set_clock(minutes=22 * 60 + 1)
        self.cycle(TZ="UTC")
        self.assertEqual((self.started()[-1], self.queued()), ("review-api-220", []), "221: over 400 lines now")

    def test_a_release_that_is_refused_still_ends_the_pass(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        mine = self.sessions()["review-api-215"]["session"]
        for name in self.claims():
            os.remove(os.path.join(self.box.state, "claims", name))
        self.claim_by_hand(215, HEAD)
        refused = self.box.run(WATCH + ["release", "api", "215", mine], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(refused.returncode, 3, refused.stdout + refused.stderr)
        self.assertTrue(self.sessions()["review-api-215"].get("passEndedAt"))

    def test_a_session_that_dies_frees_no_worker_for_the_tick(self):
        """A Claude Code that fails at its start must not take the queue one PR a tick (bin/startsoon.py): a death
        leaves no mark of a free worker, as a pass that ended or a Stop does; the next check starts the next."""
        self.cycle(FAKE_CLAUDE="hang")
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-215"])
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual(self.sessions(), {}, "its death was seen")
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "background", "freed")))

    def test_a_session_that_dies_mid_pass_leaves_no_claim_or_lock(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-215"])
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.claims(), len(self.dismissals()), self.sessions()), ([], 1, {}))
        self.assertIn("api PR 215: background review failed: the session ended before its pass did (tmux review-api-215)",
                      self.said())
        record = self.errors()["api PR 215: background review failed: the session ended before its pass did"]
        self.assertEqual((record["source"], record["severity"], record["link"]),
                         ("background reviews", "error", "https://github.com/acme/api/pull/215"))
        self.assertEqual(record["detail"], "tmux review-api-215\nThe session was gone: no tmux server had "
                         "review-api-215 (it was closed, or its server ended). tmux -L pr-watch list-sessions: "
                         f"{TIMER}; tmux -L default list-sessions: none.", "what each server listed when it was gone")
        self.assertIn("run claude in the repo's folder", record["fixHint"])
        self.assertIn("Its claim and lock came off.", record["fixHint"])

    def test_a_session_whose_claude_code_ends_says_why_with_its_last_screen_and_exit_status(self):
        """Item: a pass ended 28 s after its start and nothing said why (tmux kept nothing). Its window stays after
        Claude Code ends (remain-on-exit, set in the call that starts it); the next turn reads its exit status and
        last lines into the error's details and last-screen.txt, then closes it."""
        self.cycle(FAKE_CLAUDE="fail-later")
        [start] = [args for args in self.box.tmux() if args[0] == "new-session" and TIMER not in args]
        self.assertEqual(start[-7:], [";", "set-option", "-w", "-t", "=review-api-215:", "remain-on-exit", "on"])
        self.fail_now()
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.sessions(), self.closed()), ({}, ["review-api-215"]), "its window closed then")
        record = self.errors()["api PR 215: background review failed: the session ended before its pass did"]
        self.assertTrue(record["detail"].startswith("tmux review-api-215\nClaude Code exited with status 1 (tmux -L "
                                                    "pr-watch). The last lines of its screen:\n"), record["detail"])
        self.assertIn("error: Claude Code could not start\n\nPane is dead (status 1, ", record["detail"],
                      "the empty lines above tmux's last line as one")
        self.assertIn("Why it ended: in the details", record["fixHint"])
        kept = self.box.state_file("background/review-api-215/last-screen.txt")
        self.assertIn("Claude Code exited with status 1 (tmux -L pr-watch).", kept)
        self.assertIn("error: Claude Code could not start", kept)

    def dead(self, name):
        """True once the session's Claude Code ended (its window kept, a dead pane)."""
        shown = self.box.run(["tmux", "-L", "pr-watch", "display-message", "-p", "-t", f"={name}:", "#{pane_dead}"])
        return shown.stdout.strip() == "1"

    def go_on(self, mode):
        """The fake Claude Code of a cycle run with FAKE_CLAUDE="<mode>-later" does <mode> now."""
        with open(os.path.join(self.box.fake, f"claude.{mode}"), "w"):
            pass

    def fail_now(self):
        """The fake Claude Code of a cycle run with FAKE_CLAUDE="fail-later" exits now, as "fail" does, and its pane is
        dead: a session that died between two checks. With "fail" it would die during the check that started it
        (right after its repo's look: bin/startsoon.py), and that check's end would clean it up."""
        self.go_on("fail")
        self.assertTrue(self.box.wait_for(lambda: self.dead("review-api-215"), step=0.1), "Claude Code exited")

    def pass_now(self, name="review-api-215"):
        """The fake Claude Code of a cycle run with FAKE_CLAUDE="pass-later" does its pass now, and the pass of session
        `name` is over: a pass that ended between two checks. With "pass" it would end during the check that started it
        (right after its repo's look: bin/startsoon.py), and that check's end may read the session's log before the test
        wrote it, or start the next PR in line on the worker it freed. The cue is taken back then, so the session a
        later cycle starts with "pass-later" waits for its own."""
        self.go_on("pass")
        self.assertTrue(self.pass_over(name), self.box.lines("claude.log"))   # its pass ended
        os.remove(os.path.join(self.box.fake, "claude.pass"))

    def test_a_failed_session_leaves_the_lock_of_a_session_that_claimed_since(self):
        self.cycle(FAKE_CLAUDE="fail-later")
        self.fail_now()                                                     # it dies before its claim
        hand = self.box.run(["bash", "-c", ON_EVENT, "on-event", "hand-session"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((hand.returncode, len(self.locks())), (0, 1), hand.stderr)
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.claims(), self.dismissals()), (["api.215.2150000.json"], []))
        self.assertEqual(self.said()[-1], "api PR 215: background review failed: the session ended before its pass did "
                                          "(tmux review-api-215) (lock kept: session hand-ses reviews it)")

    def test_a_new_push_closes_the_window_still_open_and_starts_a_new_pass(self):
        self.cycle()
        self.assertTrue(self.pass_over("review-api-215"))
        first = self.sessions()["review-api-215"]["session"]
        self.push(215, f"{2151:0>40}")
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.closed(), self.started()), (["review-api-215"], ["review-api-215"] * 2), self.said())
        self.assertNotEqual(self.sessions()["review-api-215"]["session"], first, "a new pass")

    def test_the_time_keeper_stops_a_pass_over_its_limit_between_checks(self):
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.cycle(FAKE_CLAUDE="hang", PR_WATCH_BEAT="0.2")                 # Manual or after hours: no cycle after this one
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.assertEqual(self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + TIMER]).returncode, 0)
        self.set_clock(minutes=10)
        self.assertTrue(self.box.wait_for(lambda: not self.sessions(), step=0.1))
        self.assertEqual((self.closed(), self.claims(), len(self.dismissals())), (["review-api-215"], [], 1))
        self.assertEqual(self.said()[-1], "api PR 215: background review stopped: over its 10 min limit (tmux "
                                          "review-api-215); queued again, once")
        self.assertEqual(self.queued(), [215], "the next check starts its one more try")
        self.assertTrue(self.box.wait_for(lambda: self.notes("api #215: review stopped after 10 min; it gets one more try"),
                                          step=0.1))
        self.assertTrue(self.box.wait_for(lambda: self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + TIMER])
                                          .returncode, step=0.1), "no session left: it ends")

    def timer_runs(self):
        return self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + TIMER]).returncode == 0

    def keep_time_failing_once(self, what):
        """A pass over its time limit, between two checks; the time keeper's first call of `what` raises."""
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.set_clock(minutes=10)
        keeper = self.box.run([sys.executable, "-c", FLAKY_KEEPER, os.path.join(REPO, "bin"), what], timeout=60,
                              env={"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "0.05"})
        self.assertEqual(keeper.returncode, 0, keeper.stderr)
        self.assertEqual(self.sessions(), {}, "the next turn stopped the pass over its limit")
        self.assertEqual(self.said()[-1], "api PR 215: background review stopped: over its 10 min limit (tmux "
                                          "review-api-215); queued again, once")
        self.assertFalse(self.timer_runs(), "no session left: it ends")

    def test_a_session_whose_turn_fails_is_reported_and_its_next_turn_runs(self):
        """Error audit: one hung tmux call (it raises after 30 s) killed the keeper, and in Manual or after hours
        nothing started it again: a hung pass ran past its limit. Here its first tmux call raises."""
        self.keep_time_failing_once("tmux")
        record = self.errors()["A turn failed for background session review-api-215; it is tried again at the next "
                               "turn"]
        self.assertEqual(record["severity"], "warning")
        self.assertIn("TimeoutExpired", record["detail"])

    def test_a_turn_of_the_time_keeper_that_fails_is_reported_and_the_next_one_runs(self):
        self.keep_time_failing_once("load")
        record = self.errors()["The review timer's turn failed while reading the settings; it goes on"]
        self.assertEqual(record["severity"], "warning")
        self.assertIn("disk busy", record["detail"])
        self.assertTrue(record["recoveredAt"], "the next turn worked: closed")

    def test_the_health_check_starts_a_time_keeper_that_died_while_a_session_is_open(self):
        revive = "import background, prwatch; print(background.revive_timer(prwatch.load()))"
        none = self.box.run([sys.executable, "-c", revive], env={"PYTHONPATH": os.path.join(REPO, "bin")})
        self.assertEqual((none.stdout.strip(), self.started(), self.timer_runs()), ("None", [], False),
                         "no session (after Quit or end-all): none started")
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.claims(), step=0.1))
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=" + TIMER])
        self.assertFalse(self.timer_runs())
        self.box.start_server(env={"PR_WATCH_HEALTH_EVERY": "0.3", "PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"})
        self.assertTrue(self.box.wait_for(self.timer_runs, timeout=30, step=0.1), "the health check started it")
        self.assertIn("background review timer was not running while sessions were open: the health check started it "
                      "again", self.said())
        self.assertIn("The review timer had stopped while review sessions were open; the health check started it again",
                      self.errors())
        self.assertEqual(list(self.sessions()), ["review-api-215"], "the pass goes on")

    def test_sessions_an_older_version_left_on_the_default_tmux_server(self):
        """Item: macOS said "PR Watch was prevented from modifying apps" while the maintainer's own tmux sessions ran
        on the server a review had started: pr-watch now runs its own (tmux -L pr-watch). A pass a version before
        started on the default server is still seen and stopped there; its time keeper is replaced by one on
        pr-watch's server (the old one would not see the sessions there)."""
        old = self.box.run(["tmux", "new-session", "-d", "-s", TIMER, "sleep", "60"])
        self.assertEqual(old.returncode, 0, old.stderr)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.claims(), step=0.1))
        self.assertNotEqual(self.box.run(["tmux", "has-session", "-t", "=" + TIMER]).returncode, 0, "the old keeper went")
        self.assertEqual(self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + TIMER]).returncode, 0)
        fake = os.path.join(self.box.home, ".fake-gh", "tmux")
        os.replace(os.path.join(fake, "sessions-pr-watch.json"), os.path.join(fake, "sessions.json"))   # as an older
        self.assertEqual(self.box.run(["tmux", "has-session", "-t", "=review-api-215"]).returncode, 0)  # one started it
        self.set_clock(minutes=1)                         # an update while it runs: still alive, left to finish
        self.cycle(FAKE_CLAUDE="hang")
        self.assertFalse([line for line in self.said() if "failed" in line], self.said())
        self.assertIn("review-api-215", self.sessions())
        self.stop(215)
        self.assertNotEqual(self.box.run(["tmux", "has-session", "-t", "=review-api-215"]).returncode, 0, "stopped there")
        self.assertIn({"args": ["kill-session", "-t", "=review-api-215"], "server": "default"},
                      [{key: entry[key] for key in ("args", "server")} for entry in self.box.lines("tmux.log")])
        self.assertEqual(self.sessions(), {})

    def test_a_pass_whose_window_shows_work_after_3_min_is_not_waiting_for_an_answer(self):
        """Item: a card said "May be waiting for your answer" while the review was busy with a search. A window that
        shows Claude Code working (esc to interrupt) is not asking, at 3 min or later."""
        self.cycle(FAKE_CLAUDE="work")
        for minutes in (3, 4):
            self.set_clock(minutes=minutes)
            self.cycle()
        self.assertFalse([line for line in self.said() if "waiting for your answer" in line], self.said())
        self.assertNotIn("asking", self.sessions()["review-api-215"])
        self.assertFalse([n for n in self.box.notifications() if "waiting for your answer" in n])

    def test_a_pass_with_no_claim_after_3_min_may_be_waiting_for_an_answer(self):
        self.cycle(FAKE_CLAUDE="ask")                                       # a question on its screen: trust this folder?
        self.set_clock(minutes=2, seconds=59)
        self.cycle()
        self.assertEqual(len(self.said()), 1)
        self.set_clock(minutes=3)
        self.cycle()
        self.assertEqual(self.said()[-1], "api PR 215: background review may be waiting for your answer; no claim 3 min "
                                          "after its start (tmux review-api-215)")
        self.assertTrue([n for n in self.box.notifications() if "api #215: the review may be waiting for your answer" in n])
        self.assertEqual(self.sessions()["review-api-215"]["asking"], "2026-09-25T10:03:00Z")
        self.set_clock(minutes=4)
        self.cycle()
        self.assertEqual(len(self.said()), 2, "said once")
        answered = self.box.run(WATCH + ["claim", "api", "215", HEAD, self.sessions()["review-api-215"]["session"]],
                                env={"PR_WATCH_NOW": self.clock})           # answered: the pass claims
        self.assertEqual(answered.returncode, 0, answered.stdout + answered.stderr)
        self.set_clock(minutes=5)
        self.cycle()
        self.assertNotIn("asking", self.sessions()["review-api-215"], "the card no longer says it may be waiting")

    def test_a_start_that_fails_for_every_pr_keeps_the_line_and_says_why_once(self):
        self.new_pr(220, 5)
        for minute in (0, 1):
            self.set_clock(minutes=minute)
            self.cycle(FAKE_CLAUDE="logged-out")
        self.assertEqual((self.started(), self.queued()), ([], [215, 220]), "the line stays")
        self.assertEqual(self.said(), ["api PR 215: background review not started: Claude Code is not logged in (claude "
                                       "auth login); it waits, tried again at each check"], "said once; 220 not tried")
        self.assertEqual(self.notes("not started"),
                         ["Background reviews not started: Claude Code is not logged in (claude auth login)"],
                         "one notification: the error's (prwatch.report), not a second one of its own")
        self.assertEqual(json.loads(self.box.state_file("background/failing.json"))[""]["why"],
                         "Claude Code is not logged in (claude auth login)")
        self.set_clock(minutes=2)
        self.cycle(FAKE_TMUX_FAILS="1")                                     # logged in now; tmux cannot start one
        self.assertEqual((self.sessions(), self.queued()), ({}, [215, 220]))
        self.assertEqual(self.said()[-1], "api PR 215: background review not started: tmux: server exited unexpectedly; "
                                          "it waits, tried again at each check")
        self.set_clock(minutes=3)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((list(self.sessions()), self.queued()), (["review-api-215"], [220]), "tried again: it starts")
        self.assertEqual(json.loads(self.box.state_file("background/failing.json")), {})

    def test_a_second_pr_whose_start_fails_the_same_way_ends_the_round(self):
        """A first start that fails may be its PR's own (tmux: command too long), so the next PR is tried; a second
        that fails the same way (tmux cannot start a session) fails for every PR and ends the round: the third is not
        tried, after api's look nor at the check's end."""
        for number, lines in ((220, 5), (221, 9)):
            self.new_pr(number, lines)
        self.cycle(FAKE_TMUX_FAILS="1")
        self.assertEqual(sorted(set(self.started())), ["review-api-215", "review-api-220"], "221 not tried")
        self.assertEqual((self.sessions(), self.queued()), ({}, [215, 220, 221]), "the line stays")
        self.assertEqual(list(json.loads(self.box.state_file("background/failing.json"))), [""], "no PR's own hold")
        self.assertEqual([message for message in self.errors() if "not started" in message],
                         ["Background reviews not started: tmux: server exited unexpectedly"])
        self.assertEqual([line for line in self.said() if "not started" in line],
                         ["api PR 215: background review not started: tmux: server exited unexpectedly; it waits, "
                          "tried again at each check"], "said once, with the head of the line")

    def test_a_login_check_that_fails_is_every_pr_s_also_with_one_pr_in_line(self):
        """Logged out with one PR in line (at night): never that PR's own fault, nor "the others start"."""
        self.cycle(FAKE_CLAUDE="logged-out")
        self.assertEqual(list(json.loads(self.box.state_file("background/failing.json"))), [""])
        self.assertEqual([message for message in self.errors() if "not started" in message],
                         ["Background reviews not started: Claude Code is not logged in (claude auth login)"])

    def test_a_slow_login_check_is_not_logged_out_and_a_good_one_is_kept_10_min(self):
        """`claude auth status` takes about 24 s on a busy Mac even when logged in: one that does not answer in time
        starts nothing and says so, never "not logged in"; a good answer is not asked again for 10 min."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="slow-login", PR_WATCH_LOGIN_SECONDS="0.5")
        slow = "Claude Code did not answer its login check in 0.5 s"
        self.assertEqual((self.started(), self.queued()), ([], [215, 220]), "nothing starts, the line stays")
        self.assertEqual(self.said(), [f"api PR 215: background review not started: {slow}; it waits, tried again at "
                                       "each check"])
        self.assertEqual(json.loads(self.box.state_file("background/failing.json"))[""]["why"], slow)
        self.assertEqual(list(self.errors()), [f"Background reviews not started: {slow}"], "no login error")
        self.assertNotIn("claude auth login", self.errors()[f"Background reviews not started: {slow}"]["fixHint"])
        asked = len(self.box.lines("claude-auth.log"))
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")                                      # it answers in time now: 215 starts
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertEqual(json.loads(self.box.state_file("background/failing.json")), {})
        self.stop(215)
        self.set_clock(minutes=5)
        self.cycle(FAKE_CLAUDE="hang")                                      # 220 starts on the answer kept at 10:01
        self.assertEqual(self.started(), ["review-api-215", "review-api-220"])
        self.assertEqual(len(self.box.lines("claude-auth.log")), asked + 1, "asked once for both starts")

    def test_a_repo_whose_fetch_fails_waits_and_another_repo_goes_first(self):
        folder = os.path.join(self.box.home, "code", "api")                 # its origin is not there
        self.box.git(self.box.home, "init", "-q", "-b", "main", folder)
        self.box.git(folder, "remote", "add", "origin", os.path.join(self.box.home, "remotes", "acme", "api.git"))
        self.box.edit_config(lambda c: c["repos"][0].update(folder="~/code/api"))
        self.box.edit_config(lambda c: c.update(suggest_conflicts=False))   # no conflict check: its clone of api would
        self.box.repo("acme/web", lambda data: data["prs"].append({          # make the fake origin
            "number": 90, "title": "Change 90", "author": {"login": "mia"}, "additions": 9, "deletions": 0,
            "headRefOid": f"{90:0>40}"}))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-web-90"], "api #215 (2 lines) could not start: web #90 went on")
        self.assertTrue(self.said()[0].startswith("api PR 215: background review not started: fetch failed: "), self.said())
        self.assertEqual(self.queued(), [215])
        [(message, record)] = self.errors().items()
        self.assertTrue(message.startswith("api: background reviews not started: fetch failed: "), message)
        self.assertEqual((record["source"], record["severity"], record["recoveredAt"]), ("background reviews", "warning", None))
        self.assertIn(f"git fetch origin works in {folder}", record["fixHint"])
        self.box.git(self.box.home, "init", "-q", "--bare", "-b", "main", "remotes/acme/api.git")
        self.box.push_to("acme/api", {"README.md": "api"})
        stopped = self.box.run([CTL, "review-stop", "web", "90"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(stopped.returncode, 0, stopped.stderr)
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual(self.started(), ["review-web-90", "review-api-215"], "tried again: it starts")
        self.assertEqual(self.errors()[message]["recoveredAt"], "2026-09-25T10:01:00Z")

    def test_what_fails_is_in_the_errors_panel_until_it_works_again(self):
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="logged-out")
        login = "Background reviews not started: Claude Code is not logged in (claude auth login)"
        record = self.errors()[login]
        self.assertEqual((record["source"], record["severity"], record["link"], record["recoveredAt"]),
                         ("background reviews", "error", "https://github.com/acme/api/pull/215", None))
        self.assertIn("claude auth login in a terminal", record["fixHint"])
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")                                      # logged in now: it starts
        self.assertEqual(self.errors()[login]["recoveredAt"], "2026-09-25T10:01:00Z")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.set_clock(minutes=11)
        self.cycle()                                                        # stopped at its limit; 220 starts
        over = "api PR 215: background review stopped: over its 10 min limit"
        record = self.errors()[over]
        self.assertEqual((record["severity"], record["link"], record["recoveredAt"]),
                         ("warning", "https://github.com/acme/api/pull/215", None))
        self.assertIn("Time limit per pass", record["fixHint"])
        self.assertTrue(self.pass_over("review-api-220"))
        self.set_clock(minutes=12)
        self.cycle()                                                        # a pass of api finished: they work again
        self.assertEqual(self.errors()[over]["recoveredAt"], "2026-09-25T10:12:00Z")
        self.assertEqual(sorted(self.errors()), [login, over], "nothing else")

    def test_stop_while_gh_posts_as_someone_else_dismisses_nothing(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.box.hosts(lambda h: h["github.com"].update(login="someone-else"))
        self.stop(215)
        self.assertEqual((self.claims(), self.dismissals()), ([], []), "its claim released, nothing dismissed")
        self.assertEqual(self.said()[-1], "api PR 215: background review stopped from the terminal (lock not dismissed: "
                                          "gh is logged in as someone-else, not octo-reviewer: nothing dismissed on "
                                          "github.com)")
        [record] = self.errors().values()                                   # it blocks the merge: in the Errors panel
        self.assertEqual((record["source"], record["severity"], record["message"], record["link"]),
                         ("background reviews", "error", "api PR 215: reviewing lock not dismissed: gh is logged in as "
                          "someone-else, not octo-reviewer: nothing dismissed on github.com",
                          "https://github.com/acme/api/pull/215"))
        self.assertIn("dismiss that review on the PR", record["fixHint"])

    def test_a_recheck_in_the_open_window_is_ended_when_the_window_closes(self):
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="pass-later")
        self.pass_now()                                                     # it ends between two checks: 220 waits
        recheck = self.box.run(["bash", "-c", ON_EVENT, "on-event", self.sessions()["review-api-215"]["session"]],
                               env={"PR_WATCH_NOW": self.clock})            # "recheck", asked in the open window
        self.assertEqual((recheck.returncode, len(self.locks()), len(self.dismissals())), (0, 2, 1), recheck.stderr)
        self.set_clock(minutes=30)
        self.cycle()
        self.assertIn("review-api-215", self.closed())
        self.assertEqual((self.claims(), len(self.dismissals())), ([], 2), "the recheck's claim and lock are gone too")
        self.assertIn("api PR 215: background review closed while a recheck ran (tmux review-api-215)", self.said())
        self.assertTrue(self.pass_over("review-api-220"))                # Close does the same
        recheck = self.box.run(["bash", "-c", ON_EVENT.replace("215", "220"), "on-event",
                                self.sessions()["review-api-220"]["session"]], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((recheck.returncode, self.claims(220) != []), (0, True), recheck.stderr)
        closed = self.box.run([CTL, "review-stop", "api", "220"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((closed.returncode, closed.stdout), (0, "api #220: session closed, its recheck stopped\n"))
        self.assertEqual((self.claims(220), len(self.dismissals(220))), ([], 2))

    def test_a_window_closed_by_hand_is_dropped(self):
        self.cycle()
        self.assertTrue(self.pass_over("review-api-215"))
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-215"])
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual(self.sessions(), {}, "not left on the card as open for questions")

    def test_a_start_and_a_stop_are_in_sessions_log(self):
        """Sessions: every session PR Watch starts, live or ended (bin/reviews/history.py)."""
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        session = self.sessions()["review-api-215"]["session"]
        self.stop(215)
        lines = [json.loads(line) for line in self.box.state_file("sessions.log").splitlines()]
        self.assertEqual([(line["event"], line["tmux"]) for line in lines],
                         [("start", "review-api-215"), ("end", "review-api-215")])
        self.assertEqual((lines[0]["job"], lines[0]["repo"], lines[0]["pr"], lines[0]["session"], lines[1]["why"]),
                         ("review", "api", 215, session, "Stop from the terminal"))

    def test_a_window_no_record_holds_is_a_rogue_session_in_errors_from_the_second_check(self):
        """Only this install's (its PR_WATCH_CONFIG): another's on the same server, or yours, is left alone."""
        for name, config in (("review-api-999", self.box.config), ("review-web-7", "/elsewhere/config.json")):
            made = self.box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", name, "-e",
                                 f"PR_WATCH_CONFIG={config}", "sleep", "600"])
            self.assertEqual(made.returncode, 0, made.stderr)
        # api #215's pass waits: one that ends asks for a check at once (prwatch.ask_check()), and the watcher
        # checks again in the same cycle, a second check
        self.cycle(FAKE_CLAUDE="hang")
        self.assertFalse([message for message in self.errors() if "rogue session" in message], "seen once: no warning")
        self.set_clock(minutes=5)
        self.cycle(FAKE_CLAUDE="hang")
        warning = "1 rogue session: tmux review-api-999 (no record holds it)"
        self.assertIn(warning, self.errors())
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-999"])
        self.set_clock(minutes=10)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.errors()[warning].get("recoveredAt"), "none left: recovered")

    def test_notifications_off_silences_a_stopped_pass(self):
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.box.run([CTL, "notify-off"])
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.set_clock(minutes=10)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.said()[-2:], ["api PR 215: background review stopped: over its 10 min limit (tmux "
                                            "review-api-215); queued again, once",
                                            "api PR 215: background review started (tmux review-api-215)"])
        self.assertEqual(self.notes("review stopped"), [])

    def test_a_record_that_cannot_be_read_is_dropped(self):
        os.makedirs(os.path.join(self.box.state, "background"))
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:
            json.dump({"review-api-1": {"repo": "api", "pr": 1}}, out)
        self.cycle()
        self.assertIn("background session review-api-1: record dropped, it cannot be read",
                      self.box.state_file("actions.log"))
        self.assertEqual((list(self.sessions()), self.started()), (["review-api-215"], ["review-api-215"]))

    def review_now(self, number, **env):
        return self.box.run([CTL, "review-now", "api", str(number)],
                            env=dict({"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"}, **env))

    def counted(self):
        return sum(json.loads(self.box.state_file("review-count.json") or "{}").values())

    def count_for(self, days_ago, done):
        """review-count.json: `done` automatic reviews, `days_ago` days back (0: today)."""
        with open(os.path.join(self.box.state, "review-count.json"), "w") as out:
            json.dump({(datetime.now().date() - timedelta(days=days_ago)).isoformat(): done}, out)

    def log(self, name, number=215):
        return [line for line in self.box.state_file(name).splitlines() if f"api PR {number}" in line]

    def counted_today(self):
        return json.loads(self.box.state_file("review-count.json") or "{}").get(datetime.now().date().isoformat(), 0)

    def test_a_pr_held_by_the_daily_limit_is_queued_when_the_day_changes(self):
        self.box.edit_config(lambda c: c["auto_review"].update(max_per_day=1))
        self.count_for(0, 1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("review: notify only (daily limit 1 reached)", self.log("events.log")[0])
        self.assertEqual((self.queued(), self.started()), ([], []))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.queued(), self.started()), ([], []), "the same day: still held")
        self.count_for(1, 1)                                                # the next day
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertTrue(self.log("events.log")[-1].endswith("api PR 215 (2 lines): Auto review on again · review: auto"),
                        self.log("events.log"))
        self.assertIn("api PR 215: queued: Auto review is on again (daily limit)", self.log("actions.log")[0])
        self.assertEqual(self.counted_today(), 1, "counted toward the new day")
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), len(self.log("events.log"))), (["review-api-215"], 2), "once")

    def test_a_pr_held_by_its_repo_switch_is_queued_when_it_goes_on(self):
        self.box.run([CTL, "auto-review-off", "api"])
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.queued(), self.started()), ([], []))
        self.box.run([CTL, "auto-review-on", "api"])
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215"])
        self.assertIn("queued: Auto review is on again (switch)", self.log("actions.log")[0])

    def test_a_stopped_pass_is_not_queued_again(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215"])
        self.stop(215)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), len(self.log("events.log"))), (["review-api-215"], 1))

    def test_with_one_left_only_the_smaller_held_pr_is_queued(self):
        self.new_pr(220, 50)
        self.box.edit_config(lambda c: c["auto_review"].update(max_per_day=1))
        self.count_for(0, 1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), [])
        self.count_for(1, 1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215"], "the smaller one")
        self.assertEqual(len(self.log("events.log", 220)), 1, "the other stays held, with no new line")
        self.assertEqual(self.counted_today(), 1)

    def test_a_first_look_is_not_queued(self):
        os.remove(os.path.join(self.box.state, ".reported.json"))
        self.cycle(FAKE_CLAUDE="hang")
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.queued(), self.started()), ([], []))
        self.assertIn("review: notify only (first look)", self.log("events.log")[0])

    def test_review_now_puts_a_pr_in_line_and_it_starts(self):
        """Seen live: a PR whose pass was stopped had no way back but a new event. Review now (the card's button, and
        pr-watch-ctl.sh review-now) puts it in line: the next check starts it, or Review now itself when none runs."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.stop(215)                                                      # stopped by you: not tried again
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-220"], []))
        before = self.counted()
        waits = self.review_now(215)
        self.assertEqual((waits.returncode, waits.stdout), (0, "api #215 is first in the queue: it starts at the first check "
                                                               "after the review that runs now\n"), waits.stderr)
        self.assertEqual((self.queued(), self.counted()), ([215], before + 1), "decided and counted as an event is")
        self.assertIn("api PR 215: background review asked for from the terminal", self.said())
        self.assertEqual(self.review_now(215).stdout, "api #215 is queued already\n")
        self.stop(220)
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started()[-1], "review-api-215", "the next check starts it")
        self.assertTrue(self.box.wait_for(lambda: self.claims(), step=0.1))
        self.assertEqual(self.review_now(215).stderr, "api #215: its review runs already\n")
        self.stop(215)
        now = self.review_now(215, FAKE_CLAUDE="hang")                      # nothing runs: it starts at once
        self.assertEqual((now.returncode, now.stdout), (0, "api #215: review starting in the background\n"), now.stderr)
        self.assertEqual((self.started()[-1], len(self.started()), self.queued()), ("review-api-215", 4, []))

    def test_review_now_outside_the_hours_starts_at_once(self):
        """The maintainer: "so I'm a hostage of working hours" (Review now queued a pass "at 08:00"). You pressed it:
        it starts now, at any hour, counted then; an event outside the hours still waits for the morning."""
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        self.set_clock(minutes=11 * 60)                                     # 21:00 UTC
        self.new_pr(220, 5)
        self.cycle(TZ="UTC")                                                # their events: for the morning
        self.assertEqual([(e["pr"], e["why"]) for e in json.loads(self.box.state_file("background/queue.json"))],
                         [(215, "hours"), (220, "hours")])
        now = self.review_now(215, TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #215: review starting in the background\n"), now.stderr)
        self.assertEqual((self.started(), self.queued(), self.counted()), (["review-api-215"], [220], 1),
                         "its event's entry taken into the ask, counted now; 220's event waits for the hours")
        self.stop(215)
        self.cycle(TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]), "an event still waits")

    def test_review_now_on_an_event_in_line_when_the_hours_ended_starts_it(self):
        """Its event came in the hours and waited behind another pass until they ended: the press starts it now,
        counted once, as its event was."""
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "lines": 2, "why": "auto", "at": "2026-09-30T18:50:00Z"}], out)
        self.set_clock(minutes=11 * 60)                                     # 21:00 UTC
        now = self.review_now(215, TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #215: review starting in the background\n"), now.stderr)
        self.assertEqual((self.started(), self.queued(), self.counted()), (["review-api-215"], [], 0))

    def test_review_now_in_line_starts_outside_the_hours(self):
        """Asked for in the hours, still in line when they end (another pass ran): it starts at the next turn, also
        after the hours; so does one asked for by an older version, which waited for the hours."""
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        entry = {"repo": "api", "pr": 215, "lines": 2, "why": "hours", "at": "2026-09-30T20:51:28Z", "asked": True}
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump([entry], out)
        self.set_clock(minutes=11 * 60)                                     # 21:00 UTC
        self.cycle(TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued(), self.counted()), (["review-api-215"], [], 1))

    def test_review_now_says_why_it_waits_or_does_not_start(self):
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}, max_lines=100))
        self.set_clock()                                                    # 10:00 UTC, in the hours
        refused = {number: self.review_now(number, TZ="UTC") for number in (209, 199, 212)}
        self.assertEqual([(found.returncode, found.stderr) for found in refused.values()],
                         [(1, "api #209: no review: it has 291 lines, over automatic review's limit of 100 "
                              "(⚙ Settings)\n"),
                          (1, "api #199 is your own PR: no review\n"), (1, "api #212 is a draft: no review\n")])
        self.box.edit_config(lambda c: c["auto_review"].update(max_lines=None, max_per_day=1))
        with open(os.path.join(self.box.state, "review-count.json"), "w") as out:   # today, here and in UTC
            json.dump({datetime.now().date().isoformat(): 1, datetime.now(timezone.utc).date().isoformat(): 1}, out)
        counted = self.counted()
        self.assertEqual(self.review_now(209, TZ="UTC").stderr,
                         "api #209: no review: today's automatic reviews are done: the daily limit is 1 (⚙ Settings)\n")
        self.box.run([CTL, "auto-review-off", "api"])
        self.assertEqual(self.review_now(209, TZ="UTC").stderr,
                         "api #209: no review: today's automatic reviews are done: the daily limit is 1 (⚙ Settings)\n",
                         "its repo's switch does not count (you asked), the daily limit does")
        claimed = self.box.run(WATCH + ["claim", "api", "209", f"{209:0>40}", "c1c2c3c4-0000-4000-8000-000000000209"],
                               env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(claimed.returncode, 0, claimed.stdout + claimed.stderr)
        self.assertEqual(self.review_now(209, TZ="UTC").stderr, "api #209: session c1c2c3c4 reviews it now\n",
                         "a session you opened reviews it")
        self.assertEqual((self.queued(), self.box.tmux(), self.counted()), ([], [], counted), "none counted")

    def prompt_for(self, number):
        """The prompt of the last background pass started on api #<number>: what its Claude Code got, once each
        start of its window got one."""
        starts = [args for args in self.box.tmux() if args[0] == "new-session" and f"review-api-{number}" in args]
        return (self.box.prompts(f"Review PR {number} ", len(starts)) or [""])[-1]

    def test_review_now_on_a_pr_reviewed_at_its_head_runs_a_full_review(self):
        """Item: "I want a review button everywhere, so that I could manually trigger a full review, for others' and
        mine PRs, on the PR card". api #203 is reviewed at its head with nothing new since (main moved after its
        approval): Review now runs a pass at once, at any hour, counted, and its start-pass says it is a full one."""
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        self.set_clock(minutes=11 * 60)                                     # 21:00 UTC, outside the hours
        self.box.repo("acme/api", lambda data: data.update(main_sha="7" * 40))
        check = self.box.run(WATCH + ["check", "api", "203"], env={"PR_WATCH_NOW": self.clock})
        self.assertNotIn("PR 203 ", check.stdout, "nothing new since its last pass")
        now = self.review_now(203, TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #203: review starting in the background\n"), now.stderr)
        self.assertEqual((self.started(), self.counted()), (["review-api-203"], 1))
        record = self.sessions()["review-api-203"]
        self.assertTrue(record.get("asked"))
        self.assertIn(f"start-pass api 203 {record['session']} --full (it claims", self.prompt_for(203))
        self.assertIn("api PR 203: background review asked for from the terminal", self.box.state_file("actions.log"))

    def test_review_now_in_the_queue_outlasts_a_check_with_nothing_new_and_starts(self):
        """Pressed while the worker was busy: the check that runs before its turn finds nothing new on api #203, and
        it stays in the queue (a Review now needs nothing new); its turn starts it as a full review. The entry is as
        a press leaves it (background.review_now()): asked and marked full, which Go first alone is not."""
        self.box.repo("acme/api", lambda data: data.update(main_sha="7" * 40))
        self.box.put_state("background/queue.json", [{"repo": "api", "pr": 203, "lines": 8, "why": "auto",
                                                      "at": "2026-09-25T09:59:00Z", "asked": True, "full": True}])
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("review-api-203", self.started())
        self.assertEqual([line for line in self.said() if line.startswith("api PR 203") and "not started" in line], [])
        self.assertIn(" --full (it claims", self.prompt_for(203), "a full review")

    def test_a_review_now_stopped_at_its_time_limit_is_tried_once_more_as_a_full_review(self):
        """Its one more try waits in the queue through checks that find nothing new on api #203, and is full too."""
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.box.repo("acme/api", lambda data: data.update(main_sha="7" * 40))
        now = self.review_now(203, FAKE_CLAUDE="hang")
        self.assertEqual(now.returncode, 0, now.stderr)
        self.set_clock(minutes=10)
        self.cycle(FAKE_CLAUDE="hang")                                      # stopped; 215, new, starts meanwhile
        retry = [entry for entry in json.loads(self.box.state_file("background/queue.json")) if entry["pr"] == 203]
        self.assertEqual([(entry.get("retried"), entry.get("full")) for entry in retry], [(True, True)])
        self.stop(215)
        self.set_clock(minutes=11)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started().count("review-api-203"), 2, self.started())
        self.assertIn(" --full (it claims", self.prompt_for(203), "its one more try: a full review")

    def test_go_first_alone_on_a_pr_reviewed_at_its_head_does_not_start_it(self):
        """Go first only moves a pass ahead: in the queue at a head reviewed since, with nothing new, it leaves the
        queue as before."""
        self.box.repo("acme/api", lambda data: data.update(main_sha="7" * 40))
        self.box.put_state("background/queue.json", [{"repo": "api", "pr": 203, "lines": 8, "why": "auto",
                                                      "at": "2026-09-25T09:59:00Z", "asked": True, "front": True}])
        self.cycle(FAKE_CLAUDE="hang")
        self.assertNotIn("review-api-203", self.started())
        self.assertNotIn(203, self.queued())

    def test_a_step_the_session_was_refused_is_in_the_errors_panel_once(self):
        """Seen live: a background session was refused six steps (don't-ask mode), and nothing told the person."""
        self.cycle(FAKE_CLAUDE="pass-later")
        self.pass_now()                                                     # it ends between two checks
        denied = self.DENIED
        long = "gh api graphql -f query='mutation($id:ID!){minimizeComment(input:{subjectId:$id})}' -F id=" + "x" * 90
        self.transcript("review-api-215", ("Bash", {"command": "rm /state/status"}, denied),
                        ("Bash", {"command": "gh pr view 215"}, "OPEN"), ("Bash", {"command": "rm /state/status"}, denied),
                        ("Bash", {"command": long}, [{"type": "text", "text": denied}]),
                        ("Read", {"file_path": "/code/notes.md"}, f"     1\tWhat Claude Code says: {denied}"))   # a file's text
        self.set_clock(minutes=1)
        self.cycle()                                                        # the pass is over: its log is read
        refused = {message: record for message, record in self.errors().items() if "a step was refused" in message}
        first = ["Background review of api #215: a step was refused: rm /state/status",
                 f"Background review of api #215: a step was refused: {long[:120]}"]
        self.assertEqual(sorted(refused), sorted(first))
        record = refused[first[1]]
        self.assertEqual((record["severity"], record["count"], record["detail"], record["link"]),
                         ("warning", 1, long, "https://github.com/acme/api/pull/215"))
        self.assertIn("Copy details", record["fixHint"])
        self.transcript("review-api-215", ("Bash", {"command": "rm /state/status"}, denied),
                        ("Write", {"file_path": "/etc/hosts", "content": "x"}, "Permission to use Write has been denied."))
        self.set_clock(minutes=31)
        self.cycle()                                                        # its window closes: read once more
        self.assertIn("review-api-215", self.closed())
        refused = {message: record for message, record in self.errors().items() if "a step was refused" in message}
        self.assertEqual(sorted(refused), sorted(first + ["Background review of api #215: a step was refused: "
                                                          "Write /etc/hosts"]))
        self.assertEqual([record["count"] for record in refused.values()], [1, 1, 1], "each said once")

    def test_a_step_refused_before_the_time_limit_a_stop_or_the_session_s_end_is_in_the_errors_panel(self):
        """A session stuck on refused steps is the one most likely to hit its time limit, or to be stopped."""
        self.box.edit_config(lambda c: c["auto_review"].update(session_minutes=10))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.locks() and self.claims(), step=0.1))
        self.transcript("review-api-215", ("Bash", {"command": "rm /state/limit"}, self.DENIED))
        self.set_clock(minutes=10)
        self.cycle(FAKE_CLAUDE="hang")                                      # 215 over its limit; 220 starts
        self.assertEqual((self.closed(), self.refused()), (["review-api-215"], ["rm /state/limit"]))
        self.transcript("review-api-220", ("Bash", {"command": "rm /state/stop"}, self.DENIED))
        self.stop(220)
        self.assertEqual(self.refused(), ["rm /state/limit", "rm /state/stop"])
        self.set_clock(minutes=11)
        self.cycle(FAKE_CLAUDE="hang")                                      # 215's one more try
        self.assertTrue(self.box.wait_for(lambda: self.claims(), step=0.1))
        self.transcript("review-api-215", ("Bash", {"command": "rm /state/died"}, self.DENIED))
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-215"])
        self.set_clock(minutes=12)
        self.cycle()
        self.assertIn("api PR 215: background review failed: the session ended before its pass did (tmux "
                      "review-api-215)", self.said())
        self.assertEqual(self.refused(), ["rm /state/died", "rm /state/limit", "rm /state/stop"])

    def test_review_now_in_manual_while_another_start_runs(self):
        """In Manual only Check now starts what waits; a start under way (its clone or fetch) goes first."""
        self.box.edit_config(lambda c: c.update(check_interval=0))           # Manual
        self.new_pr(220, 5)
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "start.lock"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)                                # another PR's start: its fetch runs
            first = self.review_now(215)
            self.assertEqual((first.returncode, first.stdout), (0, "api #215 is first in the queue: it starts at the "
                                                                   "first Check now after the review starting now\n"),
                             first.stderr)
            self.review_now(209)
            self.assertEqual((self.box.tmux(), self.box.mutations(), self.queued()), ([], [], [209, 215]))
            starting = self.review_now(220)
        self.assertEqual(starting.stdout, "api #220 is 3rd in the queue: it starts at the first Check now after api "
                                          "#209\n", starting.stderr)   # in press order, behind 215 and 209
        self.assertEqual((self.box.tmux(), self.queued()), ([], [209, 215, 220]))

    def quiet(self, minutes=5, **more):
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=minutes, **more))

    def args(self):
        """The arguments of each claude the fake tmux started, in order."""
        return [entry["args"] for entry in self.box.wait_for(
            lambda: [entry for entry in self.box.lines("claude.log") if "args" in entry], step=0.1)]

    def threads(self, number, *threads):
        """The PR's review threads: each the logins of its comments in order ("octo-reviewer" is you), resolved when
        its last word is "resolved"."""
        def change(data):
            data.setdefault("review_threads", {})[str(number)] = [
                {"id": f"PRRT_{i}", "isResolved": who[-1] == "resolved", "resolvedBy": None, "path": "src/app.py",
                 "comments": {"nodes": [{"author": {"login": login}} for login in who if login != "resolved"]}}
                for i, who in enumerate(threads, 1)]
        self.box.repo("acme/api", change)

    def working(self, number=215, head="3" * 40):
        """The author works through your comments: reviewed before, 2 of your 3 comments on it unanswered, a push."""
        self.threads(number, ["octo-reviewer"], ["octo-reviewer", "mia", "octo-reviewer"], ["octo-reviewer", "mia"],
                     ["octo-reviewer", "resolved"], ["mia"])
        self.mark(number, HEAD if number == 215 else f"{number:0>40}")
        self.push(number, head)

    def waits(self):
        return [line for line in self.said() if " wait" in line]

    def test_a_new_pr_or_a_push_with_none_of_your_comments_open_starts_at_once(self):
        """The maintainer: "need a smarter debounce, I set it to 0 now cause it kept PRs waiting, debounce only when
        there are unaddressed comments". A new PR starts at once; so does a push whose comments are all answered or
        resolved."""
        self.quiet(5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "a new PR: at once")
        self.new_pr(220, 5)
        self.box.run([CTL, "review-stop", "api", "215"], env={"PR_WATCH_NOW": self.clock})
        self.mark(220, f"{220:0>40}")
        self.threads(220, ["octo-reviewer", "mia"], ["octo-reviewer", "resolved"], ["mia", "octo-reviewer"])
        self.push(220, "4" * 40)
        self.set_clock(minutes=1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("review-api-220", self.started(), "every comment answered or resolved: at once")
        self.assertEqual(self.waits(), [])

    def test_the_author_working_through_your_comments_waits_until_they_are_all_answered(self):
        self.quiet(5)
        self.working()
        self.cycle()
        self.assertEqual((self.started(), self.queued()), ([], [215]))
        self.assertEqual(self.waits(), ["api PR 215: background review waits for the author: 2 of 3 comments unanswered"])
        listed = self.box.run([CTL, "status"], env={"PR_WATCH_NOW": self.clock, "TZ": "UTC"}).stdout
        self.assertIn("api#215: waiting for the author (2 of 3 comments unanswered), until 10:05 at the latest", listed)
        self.set_clock(minutes=2)
        self.threads(215, ["octo-reviewer", "mia"], ["octo-reviewer", "mia", "octo-reviewer", "mia"],
                     ["octo-reviewer", "mia"])                              # both answered: no event, read at the check
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "all answered: it starts")
        self.assertEqual(self.waits()[1:], ["api PR 215: background review waits no more: all answered"])

    def test_a_pass_held_by_the_author_s_wait_stays_queued_through_its_repo_s_start(self):
        """The start right after a repo's look (bin/startsoon.py) keeps the wait for the author: a worker is free,
        and still nothing starts; the queue keeps it, waiting."""
        self.quiet(5)
        self.working()
        read = self.held_cycle(os.path.join(self.box.state, "background", "queue.json"),
                               lambda found: 215 in [entry["pr"] for entry in found])
        self.assertEqual([(entry["pr"], bool(entry.get("wait"))) for entry in read], [(215, True)],
                         "queued at api's look, waiting for its author")
        self.assertEqual((self.started(), self.queued()), ([], [215]))

    def test_a_wait_reads_the_threads_once_per_check_and_not_between(self):
        self.quiet(5)
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.working()
        self.cycle()
        reads = lambda: len([call for call in self.box.calls() if "isResolved comments(first: 100)" in " ".join(call["args"])])
        self.assertEqual(reads(), 1, "one read for the event")
        self.set_clock(minutes=1)
        self.cycle(PR_WATCH_TICK="1")
        self.assertEqual(reads(), 1, "the tick between two checks reads nothing")
        self.box.edit_config(lambda c: c.update(check_interval=60))
        self.set_clock(minutes=2)
        self.cycle()
        self.assertEqual((reads(), self.queued()), (2, [215]), "a check reads it once more; still unanswered")

    def test_a_steady_trickle_of_pushes_starts_at_3_times_the_wait(self):
        self.quiet(5)
        self.working()
        self.cycle()
        for minute in (4, 8, 12):                                           # a push every 4 min, comments still open
            self.set_clock(minutes=minute)
            self.push(215, str(minute % 10) * 40)
            self.cycle()
            self.assertEqual((self.started(), self.queued()), ([], [215]), minute)
        self.set_clock(minutes=15)
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"], "never more than 15 min")
        self.assertEqual(self.waits()[-1], "api PR 215: background review waits no more: waited 15 min")

    def test_no_new_event_for_the_wait_starts_it(self):
        self.quiet(5)
        self.working()
        self.cycle()
        self.set_clock(minutes=3)
        self.push(215, "5" * 40)
        self.cycle()
        self.set_clock(minutes=6)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), ([], [215]), "3 min after the push: still waiting")
        self.set_clock(minutes=8)
        self.cycle()
        self.assertEqual(self.started(), ["review-api-215"], "5 min after the last event: one pass over all of it")
        self.assertEqual(self.waits(), ["api PR 215: background review waits for the author: 2 of 3 comments unanswered",
                                        "api PR 215: background review waits no more: quiet 5 min"], "said once each")

    def test_quiet_minutes_0_never_waits(self):
        self.quiet(0)
        self.working()
        self.cycle()
        self.assertEqual((self.started(), self.waits()), (["review-api-215"], []))

    def test_quiet_minutes_set_to_0_during_a_wait_ends_it(self):
        self.quiet(5)
        self.working()
        self.cycle()
        self.quiet(0)
        self.set_clock(minutes=1)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []))

    def test_only_the_authors_events_wait_and_a_mark_with_none_open_reads_nothing(self):
        self.assertTrue(all(background.by_author(f"PR 215 (2 lines): {reason}") for reason in (
            "pushed 2150000 -> 3333333", "new replies or reviews from mia", "mia resolved your comment on src/app.py",
            "mia, lena resolved 3 of your comments")))
        self.assertFalse(any(background.by_author(f"PR 215 (2 lines): {reason}") for reason in (
            "new PR by mia: Change 215",)))
        self.quiet(5)
        self.threads(215, ["octo-reviewer", "resolved"])
        self.mark(215, HEAD)                                                # its last pass: none open
        self.threads(215, ["octo-reviewer", "resolved"], ["octo-reviewer"])  # a comment by hand since: not seen
        self.push(215, "3" * 40)
        before = len(self.box.calls())
        self.cycle()
        self.assertFalse([call for call in self.box.calls()[before:] if "isResolved comments(first: 100)" in " ".join(call["args"])])
        self.assertEqual((self.started(), self.waits()), (["review-api-215"], []))

    def test_threads_not_read_at_the_event_start_at_once_and_at_a_check_keep_the_wait(self):
        self.quiet(5)
        self.working()
        self.box.repo("acme/api", lambda data: data.update(graphql_error="gh: API rate limit exceeded (HTTP 403)"))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "not read: no wait")
        self.assertIn("api PR 215: review threads not read, no wait for the author", self.box.state_file("actions.log"))
        self.stop(215)
        self.box.repo("acme/api", lambda data: data.pop("graphql_error"))
        self.set_clock(minutes=1)
        self.push(215, "5" * 40)
        self.cycle()
        self.assertEqual(self.queued(), [215])
        self.box.repo("acme/api", lambda data: data.update(graphql_error="gh: API rate limit exceeded (HTTP 403)"))
        self.set_clock(minutes=2)
        self.cycle()
        self.assertEqual(self.queued(), [215], "a read that fails at a check: it waits on")

    def test_review_now_in_line_stays_first_and_does_not_wait_after_a_push(self):
        self.quiet(5)
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")                                      # 215 runs (new), 220 in line
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]))
        self.working(209, "7" * 40)                                         # 209: your comments unanswered
        self.assertEqual(self.review_now(209).returncode, 0)
        self.set_clock(minutes=1)
        self.push(209, "8" * 40)                                            # the author pushes again
        self.cycle(FAKE_CLAUDE="hang")
        entry = next(e for e in json.loads(self.box.state_file("background/queue.json")) if e["pr"] == 209)
        self.assertEqual((entry.get("asked"), entry.get("wait")), (True, None), "still asked for, no wait")
        self.assertEqual([e["pr"] for e in background.in_order(json.loads(self.box.state_file("background/queue.json")))][0], 209)

    def test_a_wait_that_ends_between_checks_starts_at_the_next_tick_not_the_next_check(self):
        """With an hour between checks the pass must not wait an hour: the tick (every 10 s) starts it alone when
        its wait ends, once. In Manual only Check now starts what waits."""
        self.quiet(5)
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.working()
        self.cycle()
        self.assertEqual(self.box.state_file(".pr-watchd.done").strip(), at()["PR_WATCH_NOW"])
        tick = {"PR_WATCH_TICK": "1"}
        self.set_clock(minutes=4)
        self.cycle(**tick)
        self.assertEqual((self.started(), self.queued()), ([], [215]), "still in its wait: the tick does nothing")
        self.set_clock(minutes=5, seconds=10)
        self.cycle(**tick)
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "its wait is over: it starts")
        self.assertEqual(self.box.state_file(".pr-watchd.done").strip(), at()["PR_WATCH_NOW"],
                         "no check ran: the start step alone")
        self.assertEqual(self.box.state_file(".pr-watchd.quiet-step").strip(), at(minutes=5, seconds=10)["PR_WATCH_NOW"])

    def test_a_pass_that_ends_between_checks_frees_its_worker_for_the_next_at_the_next_tick(self):
        """With an hour between checks the next PR must not wait an hour for a worker a pass freed: it starts at the
        next tick (every 10 s). The pass's end asks the watcher for a check there (watch-prs.py release:
        prwatch.ask_check, so its card leaves Reviewing now), and that check starts it; a Stop asks for none: the
        tick starts it alone (the next test)."""
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]))
        tick = {"PR_WATCH_TICK": "1", "FAKE_CLAUDE": "hang"}
        self.set_clock(minutes=1)
        self.cycle(**tick)
        self.assertEqual(self.started(), ["review-api-215"], "its worker busy: the tick starts nothing")
        self.assertTrue(self.box.wait_for(lambda: self.claims(), step=0.1))
        self.set_clock(minutes=2)
        ended = self.box.run(WATCH + ["release", "api", "215", self.sessions()["review-api-215"]["session"]],
                             env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertEqual(self.box.state_file("background/freed").strip(), at(minutes=2)["PR_WATCH_NOW"],
                         "its worker came free")
        self.assertTrue(os.path.exists(os.path.join(self.box.state, prwatch.CHECK_NOW_FILE)),
                        "its end asks for a check")
        self.set_clock(minutes=2, seconds=10)
        self.cycle(**tick)
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-220"], []),
                         "the pass ended: its worker takes the next")
        self.assertEqual(self.box.state_file(".pr-watchd.done").strip(), at(minutes=2, seconds=10)["PR_WATCH_NOW"],
                         "the tick ran the check the pass's end asked for")

    def test_a_stop_between_checks_frees_its_worker_for_the_next_at_the_next_tick(self):
        """A Stop (as a time limit) frees its worker too: the next tick starts the next queued PR alone, once
        (bin/startsoon.py), with no check (a Stop asks for none), and the page shows it as starting (no Go first)."""
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.set_clock(minutes=1)
        self.stop(215)
        self.assertEqual(self.queued(), [220], "nothing started it at the Stop")
        self.set_clock(minutes=1, seconds=10)
        self.cycle(PR_WATCH_TICK="1", FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-220"], []))
        self.assertEqual(self.box.state_file(".pr-watchd.done").strip(), at()["PR_WATCH_NOW"], "no check ran")
        self.assertEqual(self.box.state_file(".pr-watchd.quiet-step").strip(), at(minutes=1, seconds=10)["PR_WATCH_NOW"])

    def test_a_pr_its_repo_s_failing_start_holds_back_has_no_place(self):
        """The page says "starting" where a free worker takes a place (ui/queuestart/): a PR the start step holds
        back has none, here one whose repo's start fails (failing.json), until a PR of that repo starts."""
        self.box.put_state("background/queue.json", [{"repo": "api", "pr": 220, "lines": 5, "why": "auto",
                                                      "at": at()["PR_WATCH_NOW"]}])
        self.assertEqual(AtOnce.line(self)["api#220"].get("place"), 1)
        self.box.put_state("background/failing.json", {"api": {"why": "git fetch failed", "since": at()["PR_WATCH_NOW"]}})
        self.assertNotIn("place", AtOnce.line(self)["api#220"])
        self.box.put_state("background/failing.json", {"api#220": {"why": "tmux: command too long",   # its own start
                                                                   "since": at()["PR_WATCH_NOW"]}})
        self.assertNotIn("place", AtOnce.line(self)["api#220"])
        self.box.put_state("background/failing.json", {"api#221": {"why": "tmux: command too long",   # another's
                                                                   "since": at()["PR_WATCH_NOW"]}})
        self.assertEqual(AtOnce.line(self)["api#220"].get("place"), 1)

    def test_in_manual_the_end_of_the_wait_starts_nothing_by_itself(self):
        self.quiet(5)
        self.working()
        self.cycle()
        self.box.edit_config(lambda c: c.update(check_interval=0))           # Manual
        self.set_clock(minutes=6)
        self.cycle(PR_WATCH_TICK="1")
        self.assertEqual((self.started(), self.queued()), ([], [215]), "Manual: it waits for Check now")

    def test_a_check_that_read_the_marks_before_a_pass_marked_its_pr_reports_no_event(self):
        """Seen live: a check read the marks, a pass marked its PR, and the check still reported the push it had
        reviewed; a second pass followed on the same head. The mark is read again before an event is reported."""
        gate = os.path.join(self.box.home, "gate")
        open(gate, "w").close()                                             # the check waits at its first gh call,
        before = len(self.box.calls())                                      # the marks read already
        check = subprocess.Popen(WATCH + ["check", "api"], cwd=REPO, env=dict(self.box.env, FAKE_GH_GATE=gate),
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(check.kill)
        self.assertTrue(self.box.wait_for(lambda: len(self.box.calls()) > before), "the check runs")
        self.mark(215, HEAD)                                                # the pass ends meanwhile
        os.remove(gate)
        out, err = check.communicate(timeout=60)
        self.assertEqual(check.returncode, 0, err)
        self.assertNotIn("PR 215 ", out)
        self.assertIn("PR 209 ", out, "the other PRs are reported as before")

    def test_a_pr_in_line_marked_meanwhile_does_not_start_and_a_new_push_does(self):
        """A pass never starts for a head already reviewed with nothing new since: it leaves the line, said once."""
        self.quiet(5)
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.working()
        self.cycle()
        self.assertEqual(self.queued(), [215])
        self.mark(215, "3" * 40)                                            # reviewed meanwhile (a pass by hand)
        tick = {"PR_WATCH_TICK": "1"}
        self.set_clock(minutes=5, seconds=10)
        self.cycle(**tick)
        self.assertEqual((self.started(), self.queued()), ([], []))
        self.set_clock(minutes=5, seconds=20)
        self.cycle(**tick)
        self.assertEqual([line for line in self.said() if "not started" in line],
                         ["api PR 215: background review not started: already reviewed at 3333333, nothing new since"],
                         "once")
        self.push(215, "6" * 40)                                            # a real push after the mark
        self.set_clock(minutes=6)
        self.cycle()
        self.set_clock(minutes=11, seconds=10)
        self.cycle(**tick)
        self.assertEqual(self.started(), ["review-api-215"], "reviewed as before")

    def test_a_pr_in_line_waits_when_its_check_before_the_start_fails(self):
        """gh fails on the check before the start: the PR stays in line, said once, and starts once gh answers."""
        self.quiet(5)
        self.box.edit_config(lambda c: c.update(check_interval=3600))
        self.working()
        self.cycle()
        self.box.flaky({"match": "pr view 215", "times": 9, "error": "HTTP 403: Forbidden"})
        self.set_clock(minutes=5, seconds=10)
        self.cycle(PR_WATCH_TICK="1")                                       # its wait is over: the start step
        self.set_clock(minutes=6)
        self.cycle()                                                        # and the next check tries again
        self.assertEqual((self.started(), self.queued()), ([], [215]))
        self.assertEqual(len([line for line in self.said() if "not started: gh pr view: HTTP 403" in line]), 1, self.said())
        self.box.flaky()                                                   # nothing fails next
        self.set_clock(minutes=7)
        self.cycle()
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []))

    def test_review_now_does_not_wait_for_the_author(self):
        self.quiet(5)
        self.working()
        self.cycle()
        self.assertEqual(self.queued(), [215])
        before = self.counted()
        now = self.review_now(215, FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #215: review starting in the background\n"), now.stderr)
        self.assertEqual((self.started(), self.queued(), self.counted()), (["review-api-215"], [], before),
                         "it starts now, counted once as its event was")

    def test_review_now_in_the_quiet_wait_after_the_hours_ended_starts_it(self):
        self.quiet(15)
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "10:05"}))
        self.working()
        self.cycle(TZ="UTC")                                                # 10:00: in the hours, in line
        self.set_clock(minutes=6)                                           # 10:06: the hours ended, still quiet-waiting
        late = self.review_now(215, TZ="UTC", FAKE_CLAUDE="hang")
        self.assertEqual((late.returncode, late.stdout), (0, "api #215: review starting in the background\n"),
                         late.stderr)
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], []), "the hours never hold it")

    def test_the_old_single_model_and_effort_reach_claude_as_every_kind_s_default(self):
        self.quiet(0, model="sonnet", effort="low")
        self.cycle()
        [run] = self.args()
        self.assertEqual(run[run.index("--model"):run.index("--model") + 4], ["--model", "sonnet", "--effort", "low"])
        self.assertNotIn("--allowedTools", run, "its lists are in its settings file, off tmux's command")

    def test_an_older_config_without_the_new_keys_runs_claude_code_s_own_model_and_effort_and_waits_5_min(self):
        self.box.edit_config(lambda c: [c["auto_review"].pop(key, None) for key in ("quiet_minutes", "model", "effort",
                                                                                     "models")])
        self.working()
        self.cycle()
        self.assertEqual(self.started(), [], "the default wait: 5 min")
        self.set_clock(minutes=5)
        self.cycle()
        [run] = self.args()
        self.assertNotIn("--model", run, "a full review of someone else's PR: Claude Code's own model by default")
        self.assertNotIn("--effort", run, "Claude Code's own effort")

    def test_each_kind_of_review_takes_its_own_model_over_the_old_single_keys(self):
        self.quiet(0, model="sonnet", effort="low", models={"full": {"model": "opus", "effort": "max"}})
        self.cycle()
        [run] = self.args()
        self.assertEqual(run[run.index("--model"):run.index("--model") + 4], ["--model", "opus", "--effort", "max"])
        [record] = self.sessions().values()
        self.assertEqual({key: record[key] for key in ("kind", "model", "effort")},
                         {"kind": "full", "model": "opus", "effort": "max"}, "kept for its card and Sessions")

    def test_without_the_review_skill_nothing_starts_and_a_session_follows_the_events(self):
        os.remove(os.path.join(self.box.home, ".claude", "skills", "pr-review", "SKILL.md"))
        os.remove(os.path.join(self.box.state, "watch-owner.json"))        # nobody watches yet
        self.cycle()
        self.assertEqual(self.box.tmux(), [])
        hook = self.box.run(START, stdin=json.dumps({"session_id": "session-a"})).stdout
        self.assertIn("No background review sessions (the pr-review skill is not installed), so this session follows "
                      "the events.", hook)
        self.assertIn(f"arm a Monitor (30 min, re-arm it when it expires) on\n  {EVENTS} session-a", hook)


MINE = "1990000000000000000000000000000000000199"         # api #199 is octo-reviewer's own PR


class PrivateReview(unittest.TestCase):
    """My PRs: a private review of your own PR (bin/selfreview.py). It runs as a background pass does, in the same
    line, but nothing goes to GitHub: its findings land in <state_dir>/self-review/. api #215 is taken out of the
    fixture, so no public pass runs beside it."""
    cycle, set_clock, sessions, started, said, closed, stop = (
        Background.cycle, Background.set_clock, Background.sessions, Background.started, Background.said,
        Background.closed, Background.stop)

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 215]))
        self.clock = os.path.join(self.box.tmp, "now")
        self.set_clock()

    def review_mine(self, number=199, **env):
        return self.box.run([CTL, "review-mine", "api", str(number)],
                            env=dict({"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"}, **env))

    def record(self, number=199):
        return json.loads(self.box.state_file(f"self-review/api/{number}.json") or "null")

    def reviewed(self, head, number=199):
        return self.box.wait_for(lambda: (self.record(number) or {}).get("head") == head, timeout=20, step=0.1)

    def claude_args(self):
        return [entry["args"] for entry in self.box.lines("claude.log") if "args" in entry]

    def logged(self, *lines):
        """actions.log once it holds every line: self-end writes the record first and its line last, so a test that
        saw the record can still read the log before the line is there (a busy Mac: 1 run in 3)."""
        text = lambda: self.box.state_file("actions.log")
        self.box.wait_for(lambda: all(line in text() for line in lines), step=0.1)
        return text()

    def test_review_mine_runs_a_private_pass_that_posts_nothing(self):
        """The maintainer: "won't display comments or status in the GitHub PR, all will happen in that separate
        view". The pass's findings land in the record the page reads; GitHub gets no write at all."""
        now = self.review_mine()
        self.assertEqual((now.returncode, now.stdout), (0, "api #199: review starting in the background\n"), now.stderr)
        self.assertTrue(self.reviewed(MINE), self.box.lines("claude.log"))
        [finding] = self.record()["findings"]
        self.assertEqual(finding, {"id": "f1", "file": "src/app.py", "line": 3, "problem": "The retry never stops.",
                                   "fix": "for _ in range(3):", "since": "new", "mark": "",
                                   "link": f"https://github.com/acme/api/blob/{MINE}/src/app.py#L3"})
        self.assertEqual(self.box.mutations(), [], "nothing goes to GitHub")
        self.assertEqual(self.claims_left(), [])
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        self.assertTrue(self.sessions()["review-api-199"]["private"])
        self.assertNotIn("copy", self.sessions()["review-api-199"], "a clone with no commit: no folder of its own")
        args = self.claude_args()[-1]
        self.assertIn("private review api #199", args)
        tools = permrules.launched(args)["allow"]
        for rule in ("Bash(gh *)", "Bash(git *)", f"Edit(/{self.box.state}/tickets/**)"):
            self.assertNotIn(rule, tools)
        self.assertIn("Bash(gh pr diff *)", tools)
        self.assertIn(f"Edit(/{self.box.state}/self-review/api/**)", tools)
        self.assertIn("background.py why", json.dumps(permrules.settings(args)["hooks"]), "a private review gets the hook too")
        self.assertIn('Every Bash description is "<what it does> — to <why>"', args[0])
        lines = ("api PR 199: private review asked for from the terminal",
                 "api PR 199: private review started (tmux review-api-199)",
                 "api PR 199: private review at 1990000: 1 finding")
        said = self.logged(*lines)
        for line in lines:
            self.assertIn(line, said)
        self.cycle()
        self.assertIn("api PR 199: private review finished; tmux review-api-199 stays open", self.box.state_file("actions.log"))

    def claims_left(self):
        folder = os.path.join(self.box.state, "claims")
        return [name for name in os.listdir(folder) if name.startswith("api.199.")] if os.path.isdir(folder) else []

    def test_a_private_review_shows_its_steps_on_its_card_and_keeps_them_when_it_ends(self):
        """Item: "A reviewing card shows the review's steps and what it did, live, as the GitHub status does", your
        private reviews too, which have no status on GitHub: self-start begins its steps here (Lock, Comments and
        Verdict skipped, each saying why) and the session may write its own status file; the card shows the step it
        wrote (the fake: 4); self-end keeps the finished steps, which the card folds to one line."""
        status = os.path.join(self.box.state, "background", "review-api-199", "status")

        def said():
            try:
                with open(status) as source:
                    return source.read()
            except OSError:
                return None
        self.review_mine(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: said() == "4 looking for problems\n", timeout=20, step=0.1), said())
        args = self.claude_args()[-1]
        self.assertIn(f"Edit(/{status})", permrules.launched(args)["allow"], "it may write its own steps")
        code = ("import json, sys; sys.path.insert(0, 'bin'); from reviews import api;"
                f" print(json.dumps(api.pass_progress({status!r})['steps']))")
        out = self.box.run(["/usr/bin/python3", "-c", code])
        self.assertEqual(out.returncode, 0, out.stderr)
        steps = {step["name"]: (step["state"], step["why"]) for step in json.loads(out.stdout)}
        self.assertEqual((steps["Lock"], steps["Code"], steps["Find"], steps["Comments"], steps["Verdict"]), (
            ("skipped", "a private review: no lock on GitHub"), ("done", None), ("working", None),
            ("skipped", "a private review: its findings show on My PRs"),
            ("skipped", "a private review: no verdict on GitHub")))
        session = self.sessions()["review-api-199"]["session"]
        ended = self.box.run(WATCH + ["self-end", "api", "199", session, "--none"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertIsNone(said(), "its status file goes with its end")
        self.assertEqual(self.box.mutations(), [], "nothing goes to GitHub")
        code = ("import json, sys; sys.path.insert(0, 'bin'); import background, prwatch;"
                " print(json.dumps(background.listing(prwatch.load())['sessions']['api#199']['reviewed']))")
        out = self.box.run(["/usr/bin/python3", "-c", code], env={"PR_WATCH_NOW": self.clock})   # what its card reads
        self.assertEqual(out.returncode, 0, out.stderr)
        done = json.loads(out.stdout)
        self.assertRegex(done["title"], r"^\d steps done, \d skipped$")
        self.assertEqual([step["state"] for step in done["steps"]][3:], ["done", "skipped", "skipped"],
                         "Find done, Comments and Verdict skipped")

    def test_review_mine_refuses_another_s_pr_and_runs_a_full_review_at_a_head_already_reviewed(self):
        """Item: Review now on every card, a full review also of a head reviewed with nothing new since."""
        theirs = self.review_mine(209)
        self.assertEqual((theirs.returncode, theirs.stderr), (1, "api #209 is not yours: no private review\n"))
        self.review_mine()
        self.assertTrue(self.reviewed(MINE))
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        first = self.sessions()["review-api-199"]["session"]
        again = self.review_mine()
        self.assertEqual((again.returncode, again.stdout), (0, "api #199: review starting in the background\n"),
                         again.stderr)
        self.assertTrue(self.box.wait_for(lambda: len(self.claude_args()) == 2, step=0.1), self.claude_args())
        prompt = self.claude_args()[-1][0]
        self.assertTrue(prompt.startswith("Review your own PR 199 "), "a full review, not a recheck: " + prompt[:60])
        self.assertNotIn("--recheck", prompt)
        second = lambda: self.sessions()["review-api-199"]
        self.assertTrue(self.box.wait_for(lambda: second()["session"] != first and second().get("passEndedAt"),
                                          step=0.1), "the full pass ends (until then: its review runs already)")
        public = self.box.run([CTL, "review-now", "api", "199"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(public.stderr, "api #199 is your own PR: no review\n", "the public pass stays refused")

    def test_a_push_on_a_pr_reviewed_in_private_is_reviewed_again_and_says_what_is_fixed(self):
        """With automatic review on, a new push is reviewed again: the earlier finding the push fixed is said, a new
        one is new, and a finding still there keeps its id and your mark."""
        findings = [{"file": "src/app.py", "line": 3, "problem": "The retry never stops.", "fix": "x"},
                    {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "with conn:"}]
        self.box.edit_config(lambda c: c["auto_review"].update(models={"mine_first": {"model": "opus"},
                                                                       "mine_recheck": {"model": "sonnet"}}))
        self.review_mine(FAKE_FINDINGS=json.dumps(findings))
        self.assertTrue(self.reviewed(MINE))
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        marked = self.box.run(["/usr/bin/python3", "-c", "import sys; sys.path.insert(0, 'bin'); import prwatch, "
                               "selfmark; print(selfmark.mark(prwatch.load(), 'api', 199, 'f2', 'not relevant'))"])
        self.assertIn("True", marked.stdout, marked.stderr)
        self.cycle()                                                        # no push: nothing in line
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [])
        pushed = "1991000000000000000000000000000000000199"
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=pushed) for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=40)                                          # its window closed
        later = [{"file": "src/db.py", "line": 10, "problem": "The connection leaks.", "fix": "with conn:",
                  "earlier": "f2"}, {"file": "src/api.py", "line": 1, "problem": "No timeout.", "fix": "timeout=5"}]
        self.cycle(FAKE_FINDINGS=json.dumps(later), FAKE_FIXED='["f1"]')    # queued, then started
        self.assertTrue(self.reviewed(pushed), self.box.state_file("actions.log"))
        record = self.record()
        self.assertEqual([(item["id"], item["since"], item["mark"]) for item in record["findings"]],
                         [("f2", "earlier", "not relevant"), ("f3", "new", "")])
        self.assertEqual([item["id"] for item in record["fixed"]], ["f1"])
        self.assertEqual(record["previousHead"], MINE)
        first, second = [args[0] for args in self.claude_args()[-2:]]
        self.assertEqual([args[args.index("--model") + 1] for args in self.claude_args()[-2:]], ["opus", "sonnet"],
                         "Model per review: each private pass runs with its own kind's model")
        self.assertTrue(first.startswith("Review your own PR 199 ") and "--recheck" not in first, first)
        self.assertTrue(second.startswith("Recheck your own PR 199 "), "after the first review a push is a recheck")
        self.assertIn(f"/watch-prs.py self-start api 199 {self.sessions()['review-api-199']['session']} --recheck "
                      "(it prints", second)
        self.assertEqual((record.get("recheck"), record.get("fullHead")), (True, MINE),
                         "the card says recheck since 1990000; the full review stays the one at MINE")
        said = self.logged("api PR 199: pushed 1991000: private review queued",
                           "api PR 199: private review at 1991000: 2 findings (1 new, 1 fixed)")
        self.assertIn("api PR 199: pushed 1991000: private review queued", said)
        self.assertIn("api PR 199: private review at 1991000: 2 findings (1 new, 1 fixed)", said)
        self.assertEqual(self.box.mutations(), [])
        self.set_clock(minutes=80)
        self.cycle()                                                        # the same head: not in line again
        self.assertEqual(self.started().count("review-api-199"), 2)

    def test_a_private_pass_stopped_or_over_its_limit_touches_nothing_on_github(self):
        """A private pass that runs past its time limit is stopped and tried once more, still private; Stop ends it.
        Neither dismisses a lock or folds anything: there is none, and nothing may reach GitHub."""
        self.review_mine(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("begun"), step=0.1),
                        "self-start said the pass has begun: no 'may be waiting for your answer'")
        self.set_clock(minutes=31)
        self.cycle(FAKE_CLAUDE="hang")                                      # stopped, in line again, and started
        self.assertIn("api PR 199: private review stopped: over its 30 min limit", self.box.state_file("actions.log"))
        [over] = [record for record in prwatch.read_errors(self.box.state) if "PR 199" in record["message"]]
        self.assertTrue(over["fixHint"].startswith("Nothing was posted on GitHub. It is tried once more by itself."),
                        over["fixHint"])
        self.assertTrue(self.sessions()["review-api-199"]["private"], "its one more try is private too")
        args = self.claude_args()[-1]
        self.assertTrue(args[0].startswith("Review your own PR 199 "))
        self.assertTrue(permrules.launched(args)["deny"])
        stopped = self.box.run([CTL, "review-stop", "api", "199"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(stopped.stdout, "api #199: review stopped\n", stopped.stderr)
        self.assertIn("api PR 199: private review stopped from the terminal", self.box.state_file("actions.log"))
        self.assertEqual([call for call in self.box.mutations()], [], "nothing on GitHub")

    def test_a_private_pass_may_list_its_record_folder(self):
        """Seen 2026-10-07: a private recheck's `ls <state_dir>/self-review/api` was refused (don't-ask mode refuses a
        read-only command outside the session's folders, whatever the list says): the record folder is one of them."""
        self.review_mine(FAKE_CLAUDE="hang")
        args = self.box.wait_for(lambda: self.claude_args(), timeout=20, step=0.1)[-1]
        self.assertTrue(args[0].startswith("Review your own PR 199 "), args[0])
        folder = os.path.join(self.box.state, "self-review", "api")
        added = [os.path.realpath(args[at + 1]) for at, arg in enumerate(args) if arg == "--add-dir"]
        self.assertIn(os.path.realpath(folder), added)
        self.assertTrue(permrules.launched(args)["deny"])

    def test_a_private_review_that_dies_says_why_and_never_mentions_a_claim_or_lock(self):
        """The maintainer: "check error log claim lock came off or something": a private review has neither."""
        self.review_mine(FAKE_CLAUDE="fail")
        self.assertTrue(self.box.wait_for(lambda: Background.dead(self, "review-api-199"), step=0.1))
        self.set_clock(minutes=1)
        self.cycle()
        self.assertIn("api PR 199: private review failed: the session ended before its pass did (tmux review-api-199)",
                      self.box.state_file("actions.log"))
        [record] = [record for record in prwatch.read_errors(self.box.state) if "PR 199" in record["message"]]
        self.assertEqual(record["message"], "api PR 199: private review failed: the session ended before its pass did")
        self.assertTrue(record["fixHint"].startswith("Nothing was posted on GitHub. Review now on its My PRs card "
                                                     "starts it again."), record["fixHint"])
        for word in ("claim", "lock"):
            self.assertNotIn(word, record["fixHint"].lower() + record["detail"].lower())
        self.assertIn("error: Claude Code could not start", record["detail"])
        self.assertEqual(self.box.mutations(), [])

    def test_private_reviews_of_two_prs_in_one_repo_get_a_folder_each_removed_at_close(self):
        """Two private reviews' windows open in one checkout at once: each works in a worktree of pr-watch's clone of
        its own, removed when its window closes."""
        self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})   # a clone with a commit to work from
        self.box.repo("acme/api", lambda data: data["prs"].append(dict(
            next(pr for pr in data["prs"] if pr["number"] == 199), number=198, headRefOid="198" + "0" * 37)))
        self.review_mine()
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        self.review_mine(198)
        self.assertTrue(self.box.wait_for(lambda: (self.sessions().get("review-api-198") or {}).get("passEndedAt"),
                                          step=0.1), self.box.state_file("actions.log"))
        clone = os.path.join(self.box.state, "checkouts", "api")
        copies = [self.sessions()[f"review-api-{number}"]["copy"] for number in (199, 198)]
        self.assertEqual(copies, [os.path.join(self.box.state, "checkouts", ".passes", f"api-{number}")
                                  for number in (199, 198)])
        self.assertEqual([os.path.realpath(entry["cwd"]) for entry in self.box.lines("claude.log") if "args" in entry],
                         [os.path.realpath(copy) for copy in copies], "each session runs in its own folder")
        self.assertTrue(all(os.path.isfile(os.path.join(copy, "src", "app.py")) for copy in copies))
        self.assertEqual(len(self.box.git(clone, "worktree", "list").splitlines()), 3)
        closed = self.box.run([CTL, "review-stop", "api", "198"], env={"PR_WATCH_NOW": self.clock})   # Close
        self.assertEqual(closed.returncode, 0, closed.stderr)
        self.assertEqual([os.path.exists(copy) for copy in copies], [True, False])
        os.makedirs(os.path.join(self.box.state, "checkouts", ".private", "api-197"))   # one whose record was lost
        self.set_clock(minutes=40)                                          # the other window closed
        self.cycle()
        self.assertEqual(self.sessions(), {})
        self.assertEqual([os.path.exists(copy) for copy in copies], [False, False])
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="1981" + "0" * 36) for pr in data["prs"]
                                                if pr["number"] == 198])
        self.review_mine(198, FAKE_CLAUDE="hang")                           # the next start sweeps what is left
        self.assertTrue(self.box.wait_for(lambda: "review-api-198" in self.sessions(), step=0.1),
                        self.box.state_file("actions.log"))
        self.assertEqual(os.listdir(os.path.join(self.box.state, "checkouts", ".passes")), ["api-198"])
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "checkouts", ".private", "api-197")),
                         "an older version's folder goes too")
        self.box.run([CTL, "review-stop", "api", "198"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(len(self.box.git(clone, "worktree", "list").splitlines()), 1, "only the clone itself")


    def test_a_push_over_the_daily_limit_is_said_once_and_not_reviewed(self):
        self.review_mine()
        self.assertTrue(self.reviewed(MINE))
        self.box.edit_config(lambda c: c["auto_review"].update(max_per_day=1))   # the first pass used it
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="1991" + "0" * 36) for pr in data["prs"]
                                                if pr["number"] == 199])
        self.set_clock(minutes=40)
        self.cycle()
        self.cycle()
        said = self.box.state_file("actions.log")
        self.assertEqual(said.count("api PR 199: pushed 1991000: no private review: today's automatic reviews are "
                                    "done: the daily limit is 1"), 1, said)
        self.assertEqual(self.started(), ["review-api-199"])

    def reviewed_once(self, minutes=5):
        """api #199 reviewed in private at MINE, its window closed, quiet_minutes set: ready for pushes."""
        self.review_mine()
        self.assertTrue(self.reviewed(MINE))
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=minutes))
        self.set_clock(minutes=40)
        self.cycle()                                                        # its window closed
        self.assertEqual(self.started(), ["review-api-199"])

    def push_at(self, minute, **env):
        """A push of yours at T0 + minute, seen by the check at that minute."""
        head = f"{minute:0>4}" + "9" * 36
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=head) for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=minute)
        self.cycle(**env)

    def test_a_push_that_changes_much_of_the_pr_gets_a_full_review_again(self):
        """After the first review a push is a recheck, unless 40 % or more of the PR's lines changed since its last
        full review (GitHub's compare): self-start makes it a full one (bin/selfrecheck.py)."""
        self.reviewed_once()
        pushed = "0041" + "9" * 36
        self.box.repo("acme/api", lambda data: data.setdefault("compare", {}).update(
            {f"{MINE}...{pushed}": {"status": "ahead", "files": [{"filename": "src/app.py", "changes": 5}]}}))
        self.push_at(41)
        self.set_clock(minutes=46)
        self.cycle()                                                        # 5 min after the push: one pass
        self.assertTrue(self.reviewed(pushed), self.box.state_file("actions.log"))
        self.assertTrue(self.claude_args()[-1][0].startswith("Recheck your own PR 199 "), "queued as a recheck")
        record = self.record()
        self.assertEqual((record.get("fullHead"), record.get("recheck")), (pushed, None),
                         "5 of its 11 lines (45 %) changed since the review at 1990000: a full review")

    def test_pushes_get_one_private_review_once_they_stop(self):
        """The maintainer, on a PR waiting 28 min: "this is waiting very long time"; behind it, four private reviews
        of one PR in 15 minutes, one per push. Three pushes 2 min apart get one, 5 min after the last."""
        self.reviewed_once()
        for minute in (41, 43, 45):
            self.push_at(minute, FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"], "no pass while you push")
        listed = self.box.run([CTL, "status"], env={"PR_WATCH_NOW": self.clock, "TZ": "UTC"}).stdout
        self.assertIn("api#199: waiting until you stop pushing, starts 10:50 if no new push", listed)
        self.set_clock(minutes=49)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"], "4 min after the last push: still waiting")
        self.set_clock(minutes=50)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"] * 2, "5 min after the last push: one pass")
        said = self.box.state_file("actions.log")
        self.assertEqual(said.count("api PR 199: private review waits until you stop pushing"), 1, said)
        self.assertIn("api PR 199: private review waits no more: quiet 5 min", said)
        reads = [call for call in self.box.calls() if "isResolved comments(first: 100)" in " ".join(call["args"])]
        self.assertEqual(reads, [], "your own PR: no threads read")

    def test_a_steady_trickle_of_pushes_starts_one_at_3_times_the_wait_and_a_running_one_goes_on(self):
        self.reviewed_once()
        for minute in range(41, 56, 3):                                     # never 5 min quiet
            self.push_at(minute, FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"], "14 min of pushes: still waiting")
        self.push_at(56, FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"] * 2, "15 min after the first push: it starts")
        self.assertIn("api PR 199: private review waits no more: waited 15 min", self.box.state_file("actions.log"))
        self.push_at(57, FAKE_CLAUDE="hang")
        self.push_at(58, FAKE_CLAUDE="hang")
        self.assertEqual(self.closed().count("review-api-199"), 1, "the one that runs is never stopped")
        self.assertEqual(self.sessions()["review-api-199"].get("passEndedAt"), None)
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["pr"], entry["wait"]), (199, {"since": at(minutes=57)["PR_WATCH_NOW"], "pushes": True}),
                         "the next one waits for quiet")

    def edit_at(self, minute, body, **env):
        """An edit of api #199's description at T0 + minute, seen by the check at that minute."""
        self.box.repo("acme/api", lambda data: [pr.update(body=body) for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=minute)
        self.cycle(**env)

    def test_an_edited_description_is_reviewed_again_after_the_quiet_wait(self):
        """The maintainer: "pushed changes but still my prs show outdated suggestions": both findings were about the
        description, fixed by editing it, and with the same head the watcher saw nothing new."""
        self.reviewed_once()
        self.assertTrue(self.record().get("text"), "the review keeps the title and description it read")
        self.edit_at(41, "Fixes ABC-1.", FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"], "it waits as after a push")
        self.assertIn("api PR 199: title or description edited: short pass on the title and description queued",
                      self.box.state_file("actions.log"))
        self.set_clock(minutes=46)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"] * 2, "5 min after the edit: one pass")
        self.assertTrue(self.box.wait_for(lambda: self.box.state_file("self-review/api/199.start.json"), step=0.1))
        started = json.loads(self.box.state_file("self-review/api/199.start.json"))
        self.assertEqual((started["head"], started["text"] != self.record()["text"]), (MINE, True))
        self.set_clock(minutes=50)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.box.state_file("actions.log").count("description edited"), 1, "once per edit")

    def test_an_edit_while_its_pass_runs_is_counted_once_and_reviewed_after_it(self):
        """The pass read the old description; the edit seen meanwhile stays seen after it ends: one more review,
        counted once."""
        self.reviewed_once()
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=0))
        self.box.repo("acme/api", lambda data: [pr.update(title="Old title") for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=41)
        self.assertEqual(self.review_mine(FAKE_CLAUDE="hang").returncode, 0)
        self.assertTrue(self.box.wait_for(lambda: self.box.state_file("self-review/api/199.start.json"), step=0.1))
        self.edit_at(42, "Fixes ABC-1.", FAKE_CLAUDE="hang")
        prwatch.write_json(os.path.join(self.box.state, "self-review", "api", "199.new.json"), {"findings": []})
        ended = self.box.run(WATCH + ["self-end", "api", "199", "x"])
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertTrue(self.record().get("textSeen"), "the edit the pass did not read stays seen")
        self.edit_at(43, "Fixes ABC-1.", FAKE_CLAUDE="hang")
        self.assertEqual(self.box.state_file("actions.log").count("description edited"), 1)

    def test_an_edit_of_the_text_alone_gets_a_short_pass_that_keeps_the_code_findings(self):
        """Seen 2026-10-03: 8 full private reviews in one afternoon came from description edits alone, the head
        unchanged; the maintainer: "be more conservative on the token usage". The code was read at that head: the
        edit gets a short pass on the title and description, and the code's finding stays as it was."""
        self.reviewed_once(minutes=0)
        code = self.record()["findings"]
        text = [{"where": "description", "problem": "It names no test for the retry limit.", "fix": "Tests: test_limit."}]
        self.edit_at(41, "Fixes ABC-1.", FAKE_FINDINGS=json.dumps(text))
        self.assertTrue(self.box.wait_for(lambda: len(self.record()["findings"]) == 2, timeout=20, step=0.1),
                        self.box.lines("claude.log"))
        prompt = self.claude_args()[-1][0]
        self.assertTrue(prompt.startswith("Check the title and description of your own PR 199 "), prompt[:120])
        self.assertIn("Read only what a claim needs: no skill, no review of the code.", prompt)
        self.assertNotIn("pr-review skill", prompt)
        record = self.record()
        self.assertEqual(record["findings"][0], dict(code[0], since="earlier"), "the code's finding, as it was")
        self.assertEqual([(f["id"], f.get("where"), f["since"]) for f in record["findings"][1:]],
                         [("f2", "description", "new")])
        self.assertEqual((record["head"], record["fixed"]), (MINE, []))
        said = self.logged("api PR 199: title or description edited: short pass on the title and description queued",
                           "api PR 199: private review of the title and description at 1990000: 2 findings (1 new, 0 fixed)")
        self.assertIn("api PR 199: title or description edited: short pass on the title and description queued", said)
        self.assertIn("api PR 199: private review of the title and description at 1990000: 2 findings (1 new, 0 fixed)",
                      said)
        self.assertEqual(self.box.mutations(), [], "nothing goes to GitHub")

    def test_a_push_after_an_edit_makes_its_short_pass_a_review_of_its_code(self):
        """A push still gets a review of its code, also one that comes while the short pass waits in the queue."""
        self.reviewed_once()
        self.edit_at(41, "Fixes ABC-1.", FAKE_CLAUDE="hang")
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertTrue(entry.get("textOnly"), entry)
        self.push_at(43, FAKE_CLAUDE="hang")
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertNotIn("textOnly", entry, "the push reads more than the text")
        self.set_clock(minutes=48)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"] * 2)
        self.assertTrue(self.claude_args()[-1][0].startswith("Recheck your own PR 199 "),
                        "after the first review a push gets a recheck of its code (bin/selfrecheck.py)")
        self.assertNotIn("textOnly", self.sessions()["review-api-199"])

    def test_a_short_pass_at_a_head_that_moved_is_refused_and_queues_the_review_of_its_code(self):
        """A push that lands while the short pass starts: its entry left the queue at that start, so self-start
        refuses to read only the text and puts the review of its code in line in its place, not counted again."""
        self.reviewed_once()
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="2" * 40, body="Fixes ABC-1.") for pr in data["prs"]
                                                if pr["number"] == 199])
        counted = self.box.state_file("review-count.json")
        refused = self.box.run(WATCH + ["self-start", "api", "199", "s1", "--text"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(refused.returncode, 3, refused.stdout + refused.stderr)
        self.assertIn("the head moved from 1990000 to 2222222 since the last review: the push gets a review of its "
                      "code", refused.stdout)
        self.assertFalse(self.box.state_file("self-review/api/199.start.json"), "nothing to record")
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["pr"], entry["head"], entry.get("private"), entry.get("textOnly")),
                         (199, "2" * 40, True, None))
        self.assertEqual(self.box.state_file("review-count.json"), counted, "its event was counted already")
        usage = self.box.run(WATCH + ["self-start", "api", "199", "s1", "--none"])
        self.assertIn("usage: watch-prs.py self-start <repo> <pr> <session> [--text|--recheck]", usage.stderr)

    def test_a_short_pass_stopped_at_its_time_limit_is_tried_once_more_as_a_short_pass(self):
        self.reviewed_once(minutes=0)
        self.edit_at(41, "Fixes ABC-1.", FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("begun"), step=0.1))
        self.assertTrue(self.sessions()["review-api-199"]["textOnly"])
        self.set_clock(minutes=72)
        self.cycle(FAKE_CLAUDE="hang")                                      # stopped, in line again, and started
        self.assertIn("api PR 199: private review stopped: over its 30 min limit", self.box.state_file("actions.log"))
        self.assertEqual(self.started(), ["review-api-199"] * 3)
        self.assertTrue(self.claude_args()[-1][0].startswith("Check the title and description of your own PR 199 "))
        self.assertTrue(self.sessions()["review-api-199"]["textOnly"], "its one more try reads the text alone too")

    def test_review_now_after_an_edit_of_the_title_starts_a_full_review_in_place_of_its_short_pass(self):
        """Review now is a full review, also over the short pass on the text an edit put in line. An unchanged PR is
        no longer refused: test_review_mine_refuses_another_s_pr_and_runs_a_full_review_at_a_head_already_reviewed."""
        self.reviewed_once()
        self.box.repo("acme/api", lambda data: [pr.update(title="Retry with a limit") for pr in data["prs"]
                                                if pr["number"] == 199])
        self.set_clock(minutes=41)
        self.cycle()                                                        # a short pass on the text, in its wait
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertTrue(entry.get("textOnly"), entry)
        now = self.review_mine(FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #199: review starting in the background\n"), now.stderr)
        self.assertEqual(self.started(), ["review-api-199"] * 2)
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [], "its short pass left")
        self.assertTrue(self.box.wait_for(lambda: len(self.claude_args()) == 2, step=0.1), self.claude_args())
        prompt = self.claude_args()[-1][0]
        self.assertTrue(prompt.startswith("Review your own PR 199 "),
                        "a full review, not the short pass: " + prompt[:60])
        self.assertNotIn("textOnly", self.sessions()["review-api-199"])

    def test_a_record_from_before_the_hash_takes_the_text_it_sees_and_reviews_nothing(self):
        """No review of every PR of yours at the update: a record without its text counts as unchanged."""
        self.reviewed_once()
        record = self.record()
        record.pop("text")
        prwatch.write_json(os.path.join(self.box.state, "self-review", "api", "199.json"), record)
        self.edit_at(41, "Changed before the update.")
        self.assertEqual(self.started(), ["review-api-199"])
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [])
        self.assertTrue(self.record().get("text"), "it keeps the text it saw")
        self.edit_at(50, "Changed after the update.", FAKE_CLAUDE="hang")
        self.assertIn("api PR 199: title or description edited: short pass on the title and description queued",
                      self.box.state_file("actions.log"))

    def test_review_now_does_not_wait_for_your_pushes_to_stop(self):
        self.reviewed_once()
        self.push_at(41, FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"])
        now = self.review_mine(FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #199: review starting in the background\n"), now.stderr)
        self.assertEqual(self.started(), ["review-api-199"] * 2)

    def test_a_push_outside_the_working_hours_waits_for_quiet_too(self):
        """A push at 07:58 and one at 08:02 get one pass, not one at 08:00 and one more."""
        self.reviewed_once()
        self.box.edit_config(lambda c: c.update(working_hours={"on": True, "from": "00:00", "to": "00:01"}))
        self.push_at(41)
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["why"], entry["wait"]), ("hours", {"since": at(minutes=41)["PR_WATCH_NOW"], "pushes": True}))
        self.assertEqual(self.started(), ["review-api-199"])

    def test_quiet_minutes_0_reviews_each_push_at_once(self):
        self.reviewed_once(minutes=0)
        self.push_at(41, FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"] * 2)
        self.assertNotIn("waits until you stop pushing", self.box.state_file("actions.log"))

    def new_mine(self, number, head, lines=10, **fields):
        self.box.repo("acme/api", lambda data: data["prs"].append(dict({
            "number": number, "title": f"My change {number}", "author": {"login": "octo-reviewer"},
            "additions": lines, "deletions": 0, "headRefOid": head}, **fields)))

    def test_a_new_pr_of_yours_gets_a_private_review_by_itself_once(self):
        """The maintainer: "why are my PRs not being reviewed?": only a PR reviewed once was reviewed again."""
        head = "1980000000000000000000000000000000000198"
        self.new_mine(198, head)
        self.cycle()
        self.assertTrue(self.reviewed(head, number=198), self.box.state_file("actions.log"))
        self.assertIn("api PR 198: new PR: private review queued", self.box.state_file("actions.log"))
        self.assertEqual(self.started(), ["review-api-198"])
        self.assertEqual(self.box.mutations(), [], "nothing on GitHub")
        self.set_clock(minutes=40)
        self.cycle()                                                        # the same head: not in line again
        self.assertEqual(self.started(), ["review-api-198"])

    def test_a_pr_of_yours_open_before_the_update_gets_one_pass(self):
        self.box.mine_unseen()                                              # api #199, never reviewed in private
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-199"])
        self.stop(199)
        self.set_clock(minutes=40)
        self.cycle()
        self.cycle()
        self.assertEqual(self.started(), ["review-api-199"], "once per head, also after a Stop")
        self.assertEqual(self.box.state_file("actions.log").count("api PR 199: new PR: private review queued"), 1)

    def test_a_draft_of_yours_gets_one_too(self):
        head = "1970000000000000000000000000000000000197"
        self.new_mine(197, head, isDraft=True)
        self.cycle()
        self.assertTrue(self.reviewed(head, number=197), self.box.state_file("actions.log"))

    def test_your_open_prs_go_one_at_a_time_smallest_first(self):
        self.box.mine_unseen()                                              # api #199: 11 lines
        self.new_mine(198, "1980000000000000000000000000000000000198", lines=3)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-198"])
        self.assertEqual(sorted(entry["pr"] for entry in json.loads(self.box.state_file("background/queue.json"))),
                         [199])
        self.stop(198)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-198", "review-api-199"])

    def test_a_push_on_a_new_pr_of_yours_in_line_waits_again_with_its_new_size(self):
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=5))
        self.box.mine_unseen()
        self.cycle()
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["lines"], entry["wait"]), (11, {"since": at()["PR_WATCH_NOW"], "pushes": True}))
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="1991" + "0" * 36, additions=40)
                                                for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=3)
        self.cycle()
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["lines"], entry["at"]), (41, at(minutes=3)["PR_WATCH_NOW"]), "quiet counts from the push")
        said = self.box.state_file("actions.log")
        self.assertIn("api PR 199: pushed 1991000: private review queued", said)
        self.assertEqual(self.started(), [])
        self.assertEqual(sum(json.loads(self.box.state_file("review-count.json")).values()), 1,
                         "a push into the entry in line: one pass, counted once")

    def test_a_new_pr_of_yours_outside_the_working_hours_waits_for_them(self):
        self.box.edit_config(lambda c: c.update(working_hours={"on": True, "from": "00:00", "to": "00:01"}))
        self.box.mine_unseen()
        self.cycle()
        [entry] = json.loads(self.box.state_file("background/queue.json"))
        self.assertEqual((entry["pr"], entry["why"], entry.get("private")), (199, "hours", True))
        self.assertIn("api PR 199: new PR: private review when the working hours start", self.box.state_file("actions.log"))
        self.assertEqual((self.started(), self.box.state_file("review-count.json")), ([], ""), "counted when they start")

    def test_automatic_review_off_reviews_no_new_pr_of_yours(self):
        self.box.mine_unseen()
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        self.cycle()
        self.assertEqual((self.started(), self.record()), ([], None))
        self.assertEqual(self.box.state_file("background/queue.json") or "[]", "[]")

    def test_a_new_pr_of_yours_over_the_size_limit_is_said_and_not_reviewed(self):
        self.box.edit_config(lambda c: c["auto_review"].update(max_lines=5))
        self.box.mine_unseen()
        self.cycle()
        self.cycle()
        said = self.box.state_file("actions.log")
        self.assertEqual(len(re.findall(r"api PR 199: new PR: no private review: ", said)), 1, said)
        self.assertEqual(self.started(), [])

    def test_a_new_pr_of_yours_asked_for_already_is_not_put_in_line_again(self):
        self.box.mine_unseen()
        now = self.review_mine(FAKE_CLAUDE="hang")                          # Review now before the watcher saw it
        self.assertEqual(now.stdout, "api #199: review starting in the background\n", now.stderr)
        self.assertTrue(self.box.wait_for(lambda: "review-api-199" in self.sessions(), step=0.1))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.box.state_file("background/queue.json") or "[]", "[]")
        self.assertNotIn("new PR", self.box.state_file("actions.log"))
        self.assertEqual(sum(json.loads(self.box.state_file("review-count.json")).values()), 1, "counted once")

    def read_mine(self, **env):
        """The cards a check read (bin/cardread.py), as the dashboard shows them (/api/status): its card of api #199."""
        _, base, token = self.box.start_server(env=dict({"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"}, **env))

        def read():
            with urllib.request.urlopen(f"{base}/api/status?t={token}", timeout=60) as answer:
                data = json.load(answer)
            return data["fetchedAt"] and next((pr for pr in data["myPrs"] if pr["number"] == 199), None)
        return self.box.wait_for(read, step=0.2)

    def starts_by_itself(self):
        """dashboard/mine.py: whether api #199's card says its private review starts by itself."""
        code = ("import json, sys; sys.path.insert(0, 'dashboard'); import mine, background, prwatch; c = prwatch.load();"
                " r = next(e for e in c['repos'] if e['name'] == 'api'); print(json.dumps(mine.starts_by_itself("
                f"c, r, {{'number': 199, 'head': '{MINE}', 'lines': 11}}, mine.hands_over(c, background.active(c)[0]))))")
        out = self.box.run(["/usr/bin/python3", "-c", code], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(out.returncode, 0, out.stderr)
        return json.loads(out.stdout)

    def test_a_new_pr_of_yours_is_queued_by_the_check_never_by_the_dashboard(self):
        """One reader of GitHub: the page draws the cards the check read, and that check is the one place that
        decides. Its card says "Starts by itself" (no Review now) until the check queues it, once."""
        self.box.mine_unseen()
        card = self.read_mine(FAKE_CLAUDE="hang")
        self.assertEqual((card["queued"], card["background"], card["startsByItself"]), (None, None, True))
        self.assertEqual(self.box.state_file("background/queue.json") or "[]", "[]", "the dashboard queues nothing")
        self.cycle(FAKE_CLAUDE="hang")
        self.assertTrue(self.box.wait_for(lambda: self.started() == ["review-api-199"], step=0.1), self.started())
        self.assertFalse(self.starts_by_itself())
        self.cycle(FAKE_CLAUDE="hang")
        said = self.box.state_file("actions.log")
        self.assertEqual(said.count("api PR 199: new PR: private review queued"), 1, said)
        self.assertEqual(sum(json.loads(self.box.state_file("review-count.json")).values()), 1, "counted once")

    def test_with_automatic_review_off_nothing_starts_by_itself(self):
        self.box.mine_unseen()
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        self.assertFalse(self.starts_by_itself())
        card = self.read_mine()
        self.assertEqual((card["queued"], card["background"], card["startsByItself"]), (None, None, False))
        self.assertEqual(self.box.state_file("background/queue.json") or "[]", "[]")

    def test_in_manual_your_pr_waits_for_check_now(self):
        self.box.mine_unseen()
        self.box.edit_config(lambda c: c.update(check_interval=0))
        self.assertFalse(self.starts_by_itself(), "only Check now checks: Review now stays")
        card = self.read_mine()
        self.assertEqual((card["queued"], card["startsByItself"]), (None, False))
        self.assertEqual([key for key in ("nextCheckQueues", "autoHandled") if key in card], [],
                         "no My PRs row draws the stage line's Next check or result: the card carries neither")
        self.cycle()                                                        # Manual: no check by itself
        self.assertEqual(self.box.state_file("background/queue.json") or "[]", "[]")

    def queue_left(self):
        return [entry["pr"] for entry in json.loads(self.box.state_file("background/queue.json") or "[]")]

    def test_my_prs_auto_review_off_queues_no_new_pr_nor_push_and_on_again_reviews_them(self):
        """The maintainer: "need an autoreview toggle near auto rebase for my prs" (auto_review.mine.on, on unless
        off). Off: a new PR of yours and a push queue nothing, and its card offers Review now; on again, the next
        check queues what came meanwhile, and the next push is reviewed."""
        self.box.edit_config(lambda c: c["auto_review"].update(mine={"on": False}))
        self.box.mine_unseen()
        self.cycle()
        self.assertEqual((self.started(), self.record(), self.queue_left()), ([], None, []))
        self.assertFalse(self.starts_by_itself(), "its card offers Review now")
        pushed = "1991" + "0" * 36
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid=pushed) for pr in data["prs"] if pr["number"] == 199])
        self.set_clock(minutes=3)
        self.cycle()
        self.assertEqual((self.started(), self.queue_left()), ([], []), "a push neither")
        said = self.box.state_file("actions.log")
        self.assertNotIn("api PR 199: new PR", said)
        self.assertNotIn("api PR 199: pushed", said)
        on = self.box.run([CTL, "mine-review-on"])
        self.assertEqual(on.returncode, 0, on.stderr)
        self.assertIn("config changed: auto_review.mine.on: false → true (pr-watch-ctl)", self.box.state_file("settings.log"))
        self.set_clock(minutes=6)
        self.cycle()
        self.assertIn("api PR 199: new PR: private review queued", self.box.state_file("actions.log"))
        self.assertTrue(self.reviewed(pushed), self.box.state_file("actions.log"))
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="1992" + "0" * 36) for pr in data["prs"]
                                                if pr["number"] == 199])
        self.set_clock(minutes=40)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("api PR 199: pushed 1992000: private review queued", self.box.state_file("actions.log"))

    def test_turning_my_prs_auto_review_off_empties_your_queue_at_once_and_review_now_still_runs(self):
        """Off: the private reviews in line leave at once, one line each, the flip in settings.log; Review now on the
        card still runs a full one."""
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=5))
        self.box.mine_unseen()
        self.cycle()
        self.assertEqual((self.queue_left(), self.started()), ([199], []), "it waits until you stop pushing")
        off = self.box.run([CTL, "mine-review-off"])
        self.assertEqual(off.returncode, 0, off.stderr)
        self.assertEqual(self.queue_left(), [], "no cycle needed")
        self.assertIn("api PR 199: background review dropped from the queue: Auto review is off for My PRs",
                      self.box.state_file("actions.log"))
        self.assertIn("config changed: auto_review.mine.on: true → false (pr-watch-ctl)", self.box.state_file("settings.log"))
        self.assertEqual(json.loads(self.box.read("config.json"))["auto_review"]["mine"], {"on": False})
        now = self.review_mine(FAKE_CLAUDE="hang")
        self.assertEqual((now.returncode, now.stdout), (0, "api #199: review starting in the background\n"), now.stderr)
        self.assertTrue(self.box.wait_for(lambda: "review-api-199" in self.sessions(), step=0.1), "Review now runs")

    def test_a_private_review_in_line_when_the_switch_went_off_by_hand_leaves_at_its_start(self):
        """The start step reads the switch again just before a pass starts: config.json edited by hand (no save to
        drop it) leaves the entry in line; its start drops it and says why."""
        self.box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=5))
        self.box.mine_unseen()
        self.cycle()
        self.assertEqual(self.queue_left(), [199])
        self.box.edit_config(lambda c: c["auto_review"].update(mine={"on": False}))
        self.set_clock(minutes=6)                                           # its wait is over
        self.cycle()
        self.assertEqual((self.started(), self.queue_left()), ([], []))
        self.assertIn("api PR 199: private review not started: Auto review is off for My PRs",
                      self.box.state_file("actions.log"))


class AtOnce(unittest.TestCase):
    """The maintainer: "just like horizontal scaling with pods, I want to choose how many agents work at the same
    time for given jobs, like PR reviews and My PRs". Two queues, each with its own number at once
    (auto_review.at_once, 1 to 8, default 1): a private review never waits for a teammate's PR, nor the other way
    round; a pass in pr-watch's clone works in a worktree of its own; your own folder takes one pass at a time."""
    cycle, set_clock, sessions, started, closed, new_pr, stop, said = (
        Background.cycle, Background.set_clock, Background.sessions, Background.started, Background.closed,
        Background.new_pr, Background.stop, Background.said)
    setUp, review_mine, record, reviewed = (PrivateReview.setUp, PrivateReview.review_mine,   # api #215 out of the
                                            PrivateReview.record, PrivateReview.reviewed)      # fixture

    def line(self):
        listed = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); import prwatch, "
                               "background; print(json.dumps(background.listing(prwatch.load())['queue']))"],
                              env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(listed.returncode, 0, listed.stderr)
        return json.loads(listed.stdout)

    def at_once(self, **numbers):
        self.box.edit_config(lambda config: config["auto_review"].update(at_once=numbers))

    def cwds(self, count):
        """The folders the sessions run in, once `count` have started (the fake claude writes its line itself)."""
        def found():
            cwds = [os.path.realpath(entry["cwd"]) for entry in self.box.lines("claude.log") if "args" in entry]
            return cwds if len(cwds) >= count else None
        return self.box.wait_for(found, timeout=20, step=0.1) or []

    def with_commit(self):
        """A clone with a commit to work from: each pass in a worktree of its own."""
        self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})

    def test_a_private_review_and_a_teammate_pr_run_side_by_side(self):
        self.with_commit()
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220"])
        asked = self.review_mine(FAKE_CLAUDE="hang")      # yours: its own queue, free
        self.assertEqual(asked.stdout, "api #199: review starting in the background\n", asked.stderr)
        self.assertTrue(self.box.wait_for(lambda: "review-api-199" in self.sessions(), step=0.1))
        self.new_pr(221, 50)                              # PR reviews: its one slot busy
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220", "review-api-199"])
        self.assertEqual(self.line()["api#221"]["place"], 1, "first in its own queue")
        self.assertEqual((self.closed(), [s.get("passEndedAt") for s in self.sessions().values()]), ([], [None, None]))
        self.stop(220)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220", "review-api-199", "review-api-221"],
                         "a slot of its queue came free; yours still runs")

    def test_two_at_once_start_two_prs_of_one_repo_each_in_its_own_worktree(self):
        self.with_commit()
        self.at_once(prs=2)
        for number, lines in ((220, 5), (221, 9), (222, 50)):
            self.new_pr(number, lines)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220", "review-api-221"], "two at once, smallest first")
        copies = [os.path.join(self.box.state, "checkouts", ".passes", f"api-{number}") for number in (220, 221)]
        self.assertEqual([self.sessions()[f"review-api-{n}"]["copy"] for n in (220, 221)], copies)
        self.assertEqual(sorted(self.cwds(2)), sorted(os.path.realpath(copy) for copy in copies),
                         "never one folder for two passes")
        self.assertTrue(all(os.path.isfile(os.path.join(copy, "src", "app.py")) for copy in copies))
        self.assertEqual(self.line()["api#222"]["place"], 1)
        self.stop(220)
        self.assertFalse(os.path.exists(copies[0]), "its folder goes with its session")
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started()[-1], "review-api-222")
        self.assertTrue(self.box.wait_for(lambda: "review-api-222" in self.sessions(), step=0.1))
        for number in (221, 222):
            self.stop(number)
        clone = os.path.join(self.box.state, "checkouts", "api")
        self.assertEqual(len(self.box.git(clone, "worktree", "list").splitlines()), 1, "only the clone itself")

    def test_a_start_that_fails_holds_back_only_its_own_pr(self):
        """On 2026-10-09 storage #196's start failed with "tmux: command too long" at every check and ended the round:
        #195 waited behind it all night. Only that PR waits now, said once and tried again at each check; the others
        start in the same round."""
        self.with_commit()
        self.at_once(prs=3)
        for number, lines in ((220, 5), (221, 9), (222, 50)):
            self.new_pr(number, lines)
        for minute in (0, 1):                             # tried again at the next check: still too long
            self.set_clock(minutes=minute)
            self.cycle(FAKE_CLAUDE="hang", FAKE_TMUX_TOO_LONG="review-api-220")
        self.assertEqual(sorted(self.sessions()), ["review-api-221", "review-api-222"], "the others start")
        self.assertEqual(Background.queued(self), [220])
        self.assertEqual(json.loads(self.box.state_file("background/failing.json")),
                         {"api#220": {"why": "tmux: command too long", "since": "2026-09-25T10:00:00Z"}})
        self.assertEqual([line for line in self.said() if "not started" in line],
                         ["api PR 220: background review not started: tmux: command too long; it waits, tried again "
                          "at each check"], "said once")
        message = "api #220: background review not started: tmux: command too long"
        record = Background.errors(self)[message]
        self.assertEqual((record["severity"], record["link"], record["recoveredAt"]),
                         ("warning", "https://github.com/acme/api/pull/220", None))
        self.assertIn("the others start", record["fixHint"])
        self.assertNotIn("Background reviews not started: tmux: command too long", Background.errors(self))
        self.stop(221)
        self.set_clock(minutes=2)
        self.cycle(FAKE_CLAUDE="hang")                    # it fits now: it starts, and its hold goes
        self.assertIn("review-api-220", self.sessions())
        self.assertEqual(json.loads(self.box.state_file("background/failing.json")), {})
        self.assertEqual(Background.errors(self)[message]["recoveredAt"], "2026-09-25T10:02:00Z")

    def test_your_own_folder_takes_one_pass_at_a_time_another_repo_goes_on(self):
        folder = self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})
        self.box.edit_config(lambda config: config["repos"][0].update(folder=folder))
        self.at_once(prs=2)
        self.new_pr(220, 5)
        self.new_pr(221, 9)
        self.box.repo("acme/web", lambda data: data["prs"].append({
            "number": 90, "title": "Change 90", "author": {"login": "lena"}, "additions": 3, "deletions": 0,
            "headRefOid": f"{90:0>40}"}))
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(sorted(self.started()), ["review-api-220", "review-web-90"],
                         "api #221 waits for your folder; web goes on")
        self.assertIn(os.path.realpath(folder), self.cwds(2))
        self.assertEqual(len(self.box.git(folder, "worktree", "list").splitlines()), 1,
                         "pr-watch adds no worktree to your repo")
        self.assertEqual(self.line()["api#221"].get("folderBusy"), "api#220", "it says what it waits for")
        self.assertNotIn("place", self.line()["api#221"])
        asked = self.box.run([CTL, "review-now", "api", "221"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(asked.stdout, "api #221 moved to the front; it is queued: it starts at the first check after "
                                       "api #220, which works in api's own folder\n", asked.stderr)
        self.stop(220)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started()[-1], "review-api-221")

    def test_a_pr_whose_pass_runs_never_starts_a_second_one_beside_it(self):
        """A free slot is not for the same PR: pushed while its private review runs, it waits for that pass."""
        self.with_commit()
        self.at_once(mine=2)
        self.box.edit_config(lambda config: config["auto_review"].update(quiet_minutes=0))
        self.review_mine()                                # reviewed once: a push after it is a push
        self.assertTrue(self.reviewed(MINE))
        push = lambda head: self.box.repo("acme/api", lambda data: [pr.update(headRefOid=head) for pr in data["prs"]
                                                                    if pr["number"] == 199])
        push("1991" + "0" * 36)
        self.assertEqual(self.review_mine(FAKE_CLAUDE="hang").returncode, 0)
        self.assertTrue(self.box.wait_for(lambda: not self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("head") == "1991" + "0" * 36,
                                          timeout=20, step=0.1), "its self-start read 1991: the push after it is new")
        copy = self.sessions()["review-api-199"]["copy"]
        push("1992" + "0" * 36)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertIn("api#199", self.line(), "queued again for the new push")
        self.assertNotIn("place", self.line()["api#199"], "not before its pass ends")
        self.assertEqual((self.started(), self.closed()), (["review-api-199"] * 2, ["review-api-199"]),
                         "its first window closed by the second pass; the pass that runs goes on")
        self.assertTrue(os.path.isdir(copy), "in its own folder still")

    def test_a_lower_number_stops_nothing_and_starts_none_until_one_ends(self):
        self.with_commit()
        self.at_once(prs=2)
        for number, lines in ((220, 5), (221, 9), (222, 50)):
            self.new_pr(number, lines)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220", "review-api-221"])
        self.at_once(prs=1)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((len(self.started()), self.closed()), (2, []), "both run on")
        self.stop(220)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(len(self.started()), 2, "one still runs: the one slot is busy")
        self.stop(221)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started()[-1], "review-api-222")

    def test_the_daily_limit_counts_both_queues(self):
        self.with_commit()
        self.box.edit_config(lambda config: config["auto_review"].update(max_per_day=2))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")                    # 1: a teammate's PR
        self.assertEqual(self.review_mine(FAKE_CLAUDE="hang").returncode, 0)   # 2: yours
        self.assertTrue(self.box.wait_for(lambda: "review-api-199" in self.sessions(), step=0.1))
        self.stop(220)
        self.new_pr(221, 9)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-220", "review-api-199"], "the limit is reached: no third")
        self.assertNotIn("api#221", self.line())

    def test_among_yours_review_now_first_then_smallest_a_retry_last(self):
        entries = [{"repo": "api", "pr": 1, "lines": 1, "private": True, "retried": True, "at": "1"},
                   {"repo": "api", "pr": 2, "lines": 90, "private": True, "at": "2"},
                   {"repo": "api", "pr": 3, "lines": 9, "private": True, "at": "3"},
                   {"repo": "api", "pr": 4, "lines": 500, "private": True, "asked": True, "at": "4"},
                   {"repo": "api", "pr": 5, "lines": 700, "at": "5"}]
        ordered = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); import "
                                f"background; print([e['pr'] for e in background.in_order({entries!r})])"])
        self.assertEqual(ordered.stdout, "[5, 4, 3, 2, 1]\n", ordered.stderr)

    def test_the_number_at_once_reads_1_to_8_and_anything_else_as_1(self):
        cases = [None, {}, {"prs": 2}, {"prs": 9, "mine": 0}, {"prs": "3", "mine": True}, {"prs": "x"}, "2"]
        read = self.box.run(["/usr/bin/python3", "-c", "import sys; sys.path.insert(0, 'bin'); import prwatch; "
                             f"print([[prwatch.at_once({{'auto_review': {{'at_once': c}}}}, q) for q in ('prs', 'mine')]"
                             f" for c in {cases!r}])"])
        self.assertEqual(read.stdout, "[[1, 1], [1, 1], [2, 1], [8, 1], [3, 1], [1, 1], [1, 1]]\n", read.stderr)


class NoSecondEntry(unittest.TestCase):
    """The maintainer: "why are duplicate jobs in the queue". A push the watcher sees after a pass started at that
    same head queued a second review of it, shown until its start dropped it ("already reviewed"); and a running
    private review said "starting" for its whole pass. Now the head a running pass reads is never queued again."""
    setUp, cycle, set_clock, sessions, queued = (Background.setUp, Background.cycle, Background.set_clock,
                                                 Background.sessions, Background.queued)
    review_mine = PrivateReview.review_mine

    def python(self, code):
        """Runs `code` with prwatch, background, config and repo (api) at hand; returns what it printed, as JSON."""
        result = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); import prwatch, "
                               "background, mineevent; config = prwatch.load(); [repo] = [r for r in config['repos'] if "
                               f"r['name'] == 'api']; print(json.dumps({code}))"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def running_private(self):
        """api #199 reviewed in private at an older head, then a pass at MINE that runs (self-start, then it waits);
        api #215 out of the fixture."""
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 215]))
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump({"repo": "api", "pr": 199, "head": "a" * 40, "findings": [], "fixed": []}, out)
        now = self.review_mine(FAKE_CLAUDE="hang")
        self.assertEqual(now.returncode, 0, now.stderr)
        record = self.box.wait_for(lambda: (self.sessions().get("review-api-199") or {}).get("head"), timeout=20,
                                   step=0.1)
        self.assertEqual(record, MINE, "self-start's head, kept with the session")

    def listed(self):
        return sorted(self.python("background.listing(config)['queue']"))

    def edit_json(self, name, change):
        path = os.path.join(self.box.state, name)
        with open(path) as source:
            data = json.load(source)
        change(data)
        with open(path, "w") as out:
            json.dump(data, out)

    def test_a_push_to_the_head_a_private_review_reads_is_not_shown(self):
        """Kept in queue.json, never shown: it runs after the pass only if that pass records nothing."""
        self.running_private()
        said = self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4)")
        self.assertEqual(said[0], ["api PR 199: pushed 1990000: the running review already reads it", None])
        self.assertEqual((self.queued(), self.listed()), ([199], []))
        self.edit_json("background/sessions.json",            # the pass died: nothing recorded at MINE
                       lambda data: data["review-api-199"].update(passEndedAt="2026-09-25T10:05:00Z"))
        self.assertEqual(self.listed(), ["api#199"], "its push is not lost")
        self.edit_json("self-review/api/199.json", lambda data: data.update(head=MINE))
        self.assertEqual(self.listed(), [], "reviewed at that head: its start drops it")

    def test_a_stop_takes_the_hidden_entry_with_it(self):
        """A Stop you press is not tried again: the push it read does not start a new pass behind it."""
        self.running_private()
        self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4)")
        self.assertEqual(self.queued(), [199])
        Background.stop(self, 199)
        self.assertEqual(self.queued(), [])
        self.assertIn("api PR 199: its push of 1990000 leaves the queue with the stopped review",
                      self.box.state_file("actions.log"))

    def test_an_edit_alone_queues_a_short_pass_and_a_push_into_it_makes_it_full(self):
        """bin/myprs/textpass.py: an edit of the title or description at the head reviewed queues a pass on the text
        alone (another edit keeps it short; its retry after a time limit too); a push into its entry, a full one."""
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 215]))
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump({"repo": "api", "pr": 199, "head": MINE, "text": "t1", "findings": [], "fixed": []}, out)
        short = "[e.get('textOnly') for e in json.load(open(background.home(config, 'queue.json')))]"
        said = self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4, 't2')")
        self.assertEqual(said[0][0], "api PR 199: title or description edited: short pass on the title and "
                                     "description queued")
        self.assertEqual(self.python(short), [True])
        self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4, 't3')")
        self.assertEqual(self.python(short), [True], "another edit: still short")
        self.python("background.queue(config, repo, 199, 4, 'auto', retried=True, private=True, text_only=True)")
        self.assertEqual(self.python(short), [True], "its retry after a time limit: short too")
        said = self.python("mineevent.seen(config, repo, 199, 'c' * 40, 4, 't3')")
        self.assertEqual(said[0][0], "api PR 199: pushed ccccccc: private review queued")
        self.assertEqual(self.python(short), [None], "a push: the full review")
        self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4, 't4')")
        self.assertEqual(self.python(short), [None], "an edit into a full one in line: it stays full")

    def test_a_push_to_a_newer_head_than_the_private_review_reads_is_queued(self):
        self.running_private()
        newer = "c" * 40
        said = self.python(f"mineevent.seen(config, repo, 199, {newer!r}, 4)")
        self.assertEqual(said[0], ["api PR 199: pushed ccccccc: private review queued", None], "a newer head: queued")
        self.assertEqual((self.queued(), self.listed()), ([199], ["api#199"]))

    def test_an_edit_the_running_private_review_did_not_read_is_queued(self):
        self.running_private()
        said = self.python(f"mineevent.seen(config, repo, 199, {MINE!r}, 4, 'another text')")
        self.assertEqual(said[0][0], "api PR 199: pushed 1990000: private review queued", "not the text it read")
        self.assertEqual(self.listed(), ["api#199"])

    def test_an_entry_queued_before_for_the_head_it_reads_is_not_shown(self):
        """Seen live: "#62 · Reviewing now" and under it "#62 · again after the pass that runs now"."""
        self.running_private()
        path = os.path.join(self.box.state, "self-review", "api", "199.json")
        with open(path) as source:
            record = json.load(source)
        with open(path, "w") as out:                    # the watcher saw MINE: an entry from before this rule
            json.dump(dict(record, pushSeen=MINE), out)
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 199, "lines": 4, "why": "auto", "at": "2026-09-25T10:00:00Z",
                        "since": "2026-09-25T10:00:00Z", "private": True}], out)
        self.assertEqual(self.listed(), [], "never shown")
        self.edit_json("background/queue.json", lambda data: data[0].update(asked=True))
        self.assertEqual(self.listed(), ["api#199"], "a Review now is always shown")

    def test_a_running_private_review_says_it_has_begun(self):
        self.running_private()
        session = self.python("background.listing(config)['sessions']['api#199']")
        self.assertEqual((session["phase"], bool(session.get("begun"))), ("reviewing", True))
        steps = session["progress"]["steps"]                # its steps from its self-start on (bin/reviews/passloop.py)
        self.assertEqual([(step["state"], step["why"]) for step in steps if step["name"] in ("Lock", "Verdict")],
                         [("skipped", "a private review: no lock on GitHub"),
                          ("skipped", "a private review: no verdict on GitHub")])

    def test_a_push_to_the_head_someone_else_s_pass_reads_is_not_shown(self):
        self.cycle(FAKE_CLAUDE="hang")                  # api #215's pass claims HEAD and waits
        self.assertTrue(self.box.wait_for(lambda: self.python("prwatch.live_claims(config) and 1"), step=0.1),
                        "its claim, written whole")         # the file comes a moment before what it holds
        line = f"PR 215 (2 lines): pushed 0000000 -> {HEAD[:7]}"
        said = self.python(f"background.queue(config, repo, 215, 2, 'auto', event={line!r})")
        self.assertEqual(said, [["api PR 215: pushed 2150000: the running review already reads it", None]])
        self.assertEqual((self.queued(), self.listed()), ([215], []))
        claims = os.path.join(self.box.state, "claims")
        moved = os.path.join(self.box.tmp, "claims-aside")
        os.rename(claims, moved)                        # its claim gone with no mark: the push shows again
        self.assertEqual(self.listed(), ["api#215"])
        Background.mark(self, 215, HEAD)                # marked at that head: its start drops it
        self.assertEqual(self.listed(), [])
        os.rename(moved, claims)
        line = f"PR 215 (2 lines): pushed {HEAD[:7]} -> ddddddd"
        self.python(f"background.queue(config, repo, 215, 2, 'auto', event={line!r})")
        self.assertEqual(self.listed(), ["api#215"], "a newer head: shown, again after the pass that runs now")
        self.assertEqual(json.loads(self.box.state_file("background/queue.json"))[0]["head"], "ddddddd")


class GoFirst(unittest.TestCase):
    """The maintainer, on a PR waiting 28 min in line: "do you see a button there saying review now?". A PR in line
    can be sent to the front (Go first on its card, review-now / review-mine on it): it goes ahead of the ones that
    only came in, as a Review now; the pass that runs is never stopped."""
    cycle, set_clock, sessions, started, closed, new_pr, stop, queued, said, review_now = (
        Background.cycle, Background.set_clock, Background.sessions, Background.started, Background.closed,
        Background.new_pr, Background.stop, Background.queued, Background.said, Background.review_now)
    setUp, line = Background.setUp, AtOnce.line

    def test_go_first_on_the_last_in_line_starts_it_next(self):
        self.new_pr(220, 5)
        self.new_pr(221, 9)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 runs; 220, then 221 (smallest first) wait
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220, 221]))
        self.assertEqual((self.line()["api#220"]["place"], self.line()["api#221"]["place"]), (1, 2))
        moved = self.review_now(221)
        self.assertEqual((moved.returncode, moved.stdout),
                         (0, "api #221 moved to the front; it is first in the queue: it starts at the first check after "
                             "the review that runs now\n"), moved.stderr)
        line = self.line()
        self.assertEqual((line["api#221"]["place"], line["api#221"].get("front"), line["api#220"]["place"]), (1, True, 2))
        self.assertIn("api PR 221: background review sent to the front from the terminal", self.said())
        self.assertEqual(self.review_now(221).stdout, "api #221 is queued already\n", "pressed twice: moved once")
        self.assertEqual((self.closed(), "passEndedAt" in self.sessions()["review-api-215"]), ([], False),
                         "the pass that runs is not stopped")
        self.stop(215)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-221"], [220]))

    def test_go_first_on_a_retry_puts_it_first(self):
        """A retry after its time limit waits last, also one of a pass you asked for; sent to the front, it goes
        first."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 runs, 220 waits
        with open(os.path.join(self.box.state, "background", "queue.json")) as text:
            entries = json.load(text)
        entries.append({"repo": "api", "pr": 199, "lines": 1, "why": "auto", "at": at()["PR_WATCH_NOW"],
                        "retried": True, "asked": True})
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump(entries, out)
        self.assertEqual((self.line()["api#220"]["place"], self.line()["api#199"]["place"]), (1, 2))
        moved = self.review_now(199)
        self.assertTrue(moved.stdout.startswith("api #199 moved to the front; it is first in the queue"), moved.stderr)
        self.assertEqual((self.line()["api#199"]["place"], self.line()["api#199"].get("retried")), (1, True),
                         "still its one more try")

    def test_a_private_review_in_line_goes_first_among_yours(self):
        self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})   # each pass in a worktree of its own
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 215] + [
            dict(next(pr for pr in data["prs"] if pr["number"] == 199), number=198, headRefOid="198" + "0" * 37)]))
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")                    # 220 runs, and your new #198 beside it: My PRs busy
        self.assertTrue(self.box.wait_for(lambda: "review-api-198" in self.sessions(), step=0.1))
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:   # your push, in line
            json.dump([{"repo": "api", "pr": 199, "lines": 6, "why": "auto", "at": at()["PR_WATCH_NOW"],
                        "private": True}], out)
        moved = PrivateReview.review_mine(self)
        self.assertEqual((moved.returncode, moved.stdout),
                         (0, "api #199 moved to the front; it is first in the queue: it starts at the first check after "
                             "the review that runs now\n"), moved.stderr)
        self.assertEqual((self.line()["api#199"].get("asked"), self.line()["api#199"].get("front")), (True, True))
        self.assertIn("api PR 199: private review sent to the front from the terminal", self.box.state_file("actions.log"))
        self.assertEqual(PrivateReview.review_mine(self).stdout, "api #199 is queued already\n")
        self.assertEqual(self.closed(), [], "the pass that runs is not stopped")

    def test_go_first_order(self):
        entries = [{"repo": "api", "pr": 1, "lines": 1, "retried": True, "asked": True, "front": True, "at": "3"},
                   {"repo": "api", "pr": 2, "lines": 1, "retried": True, "asked": True, "at": "1"},
                   {"repo": "api", "pr": 3, "lines": 90, "asked": True, "front": True, "at": "2"},
                   {"repo": "api", "pr": 4, "lines": 5, "at": "0"}]
        ordered = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); import "
                                f"background; print([e['pr'] for e in background.in_order({entries!r})])"])
        self.assertEqual(ordered.stdout, "[3, 1, 4, 2]\n", "press order among the asks; a retry not sent: last")


class OwnOrder(unittest.TestCase):
    """The maintainer: "I want to be able to drag items in the review line and reorder them as I wish". Your order
    (the dashboard's drag, Move up / down; `queue-order`) decides which pass starts next; a PR that comes in later goes
    after the ones you placed; Review now and Go first still go to the very front; Reset: the automatic order again."""
    cycle, set_clock, sessions, started, new_pr, push, stop, queued, review_now = (
        Background.cycle, Background.set_clock, Background.sessions, Background.started, Background.new_pr,
        Background.push, Background.stop, Background.queued, Background.review_now)
    setUp, line = Background.setUp, AtOnce.line

    def order(self, *keys):
        return self.box.run([CTL, "queue-order", *[part for key in keys for part in key.split("#")]],
                            env={"PR_WATCH_NOW": self.clock})

    def places(self):
        return {key: (entry.get("place"), entry.get("placed")) for key, entry in self.line().items()}

    def test_your_order_decides_the_next_pass_and_a_new_pr_goes_after_it(self):
        self.new_pr(220, 5)
        self.new_pr(221, 9)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 runs; 220, then 221 (smallest first) wait
        self.assertEqual(self.places(), {"api#220": (1, None), "api#221": (2, None)})
        moved = self.order("api#221", "api#220", "api#999")   # one not queued (left meanwhile): skipped
        self.assertEqual((moved.returncode, moved.stdout), (0, "Queue reordered by you: api #221, api #220\n"),
                         moved.stderr)
        self.assertEqual(self.places(), {"api#221": (1, True), "api#220": (2, True)})
        self.assertIn("queue reordered by you: api #221, api #220 (from the terminal)", self.box.state_file("actions.log"))
        self.push(221, "e" * 40)                          # a newer event of a placed PR: its place stays
        self.new_pr(222, 1)                               # the smallest, but it came in later: after yours
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.places(), {"api#221": (1, True), "api#220": (2, True), "api#222": (3, None)})
        self.stop(215)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215", "review-api-221"], "the first of your order")
        self.assertEqual(self.places(), {"api#220": (1, True), "api#222": (2, None)}, "the rest keep your order")

    def test_go_first_still_goes_first_and_reset_brings_the_automatic_order_back(self):
        self.new_pr(220, 5)
        self.new_pr(221, 9)
        self.new_pr(222, 30)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 runs
        self.review_now(221)                              # Go first, then you drag it down: your order wins
        self.order("api#222", "api#221", "api#220")
        self.assertEqual(self.places(), {"api#222": (1, True), "api#221": (2, True), "api#220": (3, True)})
        moved = self.review_now(220)                      # Go first: out of your order, to the very front
        self.assertTrue(moved.stdout.startswith("api #220 moved to the front; it is first in the queue"), moved.stderr)
        self.assertEqual(self.places(), {"api#220": (1, None), "api#222": (2, True), "api#221": (3, True)})
        moved = self.review_now(221)                      # asked before, placed since: Go first sends it again
        self.assertTrue(moved.stdout.startswith("api #221 moved to the front; it is 2nd in the queue"), moved.stderr)
        self.assertEqual(self.places(), {"api#220": (1, None), "api#221": (2, None), "api#222": (3, True)},
                         "the asks in press order, then your order")
        reset = self.box.run([CTL, "queue-order", "reset"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((reset.returncode, reset.stdout), (0, "Queue back to the automatic order\n"), reset.stderr)
        self.assertEqual(self.places(), {"api#220": (1, None), "api#221": (2, None), "api#222": (3, None)},
                         "the asks in press order, then the automatic order")
        self.assertIn("queue back to the automatic order (from the terminal)", self.box.state_file("actions.log"))
        self.assertNotIn("placed", self.box.state_file("background/queue.json"))
        nothing = self.order("api#999")
        self.assertEqual((nothing.returncode, nothing.stderr), (1, "Nothing of that is queued now.\n"))

    def test_each_group_keeps_its_own_order_and_your_order_beats_the_long_wait(self):
        stamp = lambda minutes: at(minutes=minutes)["PR_WATCH_NOW"]   # noqa: E731
        entries = [{"repo": "api", "pr": 1, "lines": 900, "at": stamp(-60), "placed": 1},
                   {"repo": "api", "pr": 2, "lines": 700, "at": stamp(-60)},      # waited an hour: after yours
                   {"repo": "api", "pr": 3, "lines": 4, "at": stamp(0), "placed": 0},
                   {"repo": "api", "pr": 4, "lines": 999, "asked": True, "at": stamp(1)},
                   {"repo": "api", "pr": 5, "lines": 1, "private": True, "at": stamp(0), "placed": 2},
                   {"repo": "api", "pr": 6, "lines": 50, "private": True, "at": stamp(0), "placed": 3},
                   {"repo": "api", "pr": 7, "lines": 1, "private": True, "at": stamp(0)}]
        config = {"auto_review": {}, "repos": []}
        self.assertEqual([entry["pr"] for entry in background.in_order(entries, config, T0)], [4, 3, 1, 2, 5, 6, 7],
                         "Review now, your order, the long wait, the rest; yours after theirs")
        self.assertIsNone(prwatch.overdue(config, entries[0], T0), "placed: no \"goes first\" of its own")


class NoStarve(unittest.TestCase):
    """The maintainer, on a 516-line PR in line for 28 min behind smaller ones: "this is waiting very long time". A PR
    that waited auto_review.max_wait (15 min) or longer goes ahead of the smaller ones, oldest first; Review now still
    first; max_wait 0: smallest first always."""
    cycle, set_clock, sessions, started, new_pr, push, stop = (
        Background.cycle, Background.set_clock, Background.sessions, Background.started, Background.new_pr,
        Background.push, Background.stop)
    setUp, line = Background.setUp, AtOnce.line

    def test_a_big_pr_goes_first_once_it_waited_15_min_and_a_push_does_not_reset_its_wait(self):
        self.new_pr(230, 300)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 (2 lines) runs, 230 waits
        self.assertEqual(self.started(), ["review-api-215"])
        for minutes, number, lines in ((5, 220, 5), (10, 221, 8)):   # a smaller one comes while each pass runs
            self.new_pr(number, lines)
            if minutes == 10:
                self.push(230, "f" * 40)                  # a newer event of the big one: its wait goes on
            self.stop(self.started()[-1].rsplit("-", 1)[1])
            self.set_clock(minutes=minutes)
            self.cycle(FAKE_CLAUDE="hang")
            self.assertEqual(self.started()[-1], f"review-api-{number}", "smaller ones first, under 15 min")
        self.assertNotIn("waitingSince", self.line()["api#230"])
        self.new_pr(222, 3)
        self.set_clock(minutes=16)
        waited = self.line()["api#230"]
        self.assertEqual((waited["place"], waited["waitingSince"]), (1, at()["PR_WATCH_NOW"]),
                         "its wait counts from its first time in line")
        self.stop(221)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual(self.started(), ["review-api-215", "review-api-220", "review-api-221", "review-api-230"])
        self.assertNotIn("waitingSince", self.line()["api#222"])

    def order(self, entries, minutes, **review):
        config = {"auto_review": review, "repos": []}
        return [entry["pr"] for entry in background.in_order(entries, config, T0 + timedelta(minutes=minutes))]

    def test_review_now_first_then_the_ones_that_waited_oldest_first_then_smallest_a_retry_last(self):
        stamp = lambda minutes: at(minutes=minutes)["PR_WATCH_NOW"]   # noqa: E731
        entries = [{"repo": "api", "pr": 1, "lines": 900, "at": stamp(5), "since": stamp(-30)},
                   {"repo": "api", "pr": 2, "lines": 700, "at": stamp(-20)},
                   {"repo": "api", "pr": 3, "lines": 4, "at": stamp(0)},
                   {"repo": "api", "pr": 4, "lines": 999, "asked": True, "at": stamp(1)},
                   {"repo": "api", "pr": 5, "lines": 1, "retried": True, "at": stamp(-60)}]
        self.assertEqual(self.order(entries, 0), [4, 1, 2, 3, 5])
        self.assertEqual(self.order(entries, 0, max_wait=0), [4, 3, 2, 1, 5], "0: smallest first only")
        self.assertEqual(self.order(entries, -10), [4, 1, 3, 2, 5], "2 waited 10 min only")
        self.assertEqual([e["pr"] for e in background.in_order(entries)], [4, 3, 2, 1, 5], "no config: no wait")

    def test_its_wait_counts_only_while_it_could_start(self):
        stamp = lambda minutes: at(minutes=minutes)["PR_WATCH_NOW"]   # noqa: E731
        quiet = {"repo": "api", "pr": 1, "lines": 900, "at": stamp(-12), "since": stamp(-30),
                 "wait": {"since": stamp(-20), "unanswered": 1, "open": 1}}   # its author answered until 7 min ago
        small = {"repo": "api", "pr": 2, "lines": 5, "why": "auto", "at": stamp(0)}
        self.assertEqual(self.order([quiet, small], 0), [2, 1])
        self.assertEqual(self.order([quiet, small], 8), [1, 2])
        local = T0.astimezone()                           # the hours began 10 min ago; it came in the night before
        hours = {"on": True, "from": (local - timedelta(minutes=10)).strftime("%H:%M"),
                 "to": (local + timedelta(hours=3)).strftime("%H:%M")}
        night = {"repo": "api", "pr": 3, "lines": 900, "why": "hours", "at": stamp(-600)}
        config = {"auto_review": {}, "working_hours": hours, "repos": []}
        self.assertEqual([e["pr"] for e in background.in_order([night, small], config, T0)], [2, 3])
        self.assertEqual([e["pr"] for e in background.in_order([night, small], config, T0 + timedelta(minutes=5))],
                         [3, 2])
        later = dict(night, pr=4, lines=10, at=stamp(-500))   # both from the night: they waited as long, smallest first
        self.assertEqual([e["pr"] for e in background.in_order([night, later, small], config, T0 + timedelta(minutes=5))],
                         [4, 3, 2])


class SelfReviewRecord(unittest.TestCase):
    """bin/selfreview.py's record: what a pass wrote merged with the round before. No sandbox."""
    REPO = {"name": "api", "repo": "acme/api", "host": "github.com"}

    def test_a_finding_still_there_keeps_its_id_and_mark_and_one_not_named_counts_as_fixed(self):
        import selfreview
        old = {"head": "a" * 40, "findings": [
            {"id": "f1", "file": "a.py", "line": 1, "problem": "one", "mark": "done"},
            {"id": "f4", "file": "b.py", "line": 2, "problem": "two", "mark": "", "link": "https://x/b.py#L2"}]}
        new = selfreview.merge(self.REPO, 5, old, {"head": "b" * 40, "findings": [
            {"file": "a.py", "line": 3, "problem": "one", "fix": "", "earlier": "f1"},
            {"file": "c.py", "problem": "three", "earlier": "f9"}]}, "2026-09-25T10:00:00Z")
        self.assertEqual([(f["id"], f["since"], f["mark"], f["line"]) for f in new["findings"]],
                         [("f1", "earlier", "done", 3), ("f5", "new", "", None)])
        self.assertEqual(new["findings"][1]["link"], "https://github.com/acme/api/blob/" + "b" * 40 + "/c.py")
        self.assertEqual(new["fixed"], [{"id": "f4", "file": "b.py", "line": 2, "problem": "two", "link": "https://x/b.py#L2"}],
                         "a fixed finding keeps its line on GitHub, at the head it was found at")
        for bad in ({"head": "nope", "findings": []}, {"head": "b" * 40, "findings": [{"file": "x"}]}, []):
            with self.assertRaises(ValueError):
                selfreview.merge(self.REPO, 5, old, bad, "2026-09-25T10:00:00Z")
        odd = selfreview.merge(self.REPO, 5, old, {"head": "b" * 40, "findings": [
            {"problem": "one", "earlier": ["f1"]}, {"problem": "two", "earlier": "f4"}, {"problem": "2b", "earlier": "f4"}]}, "")
        self.assertEqual([(f["id"], f["since"]) for f in odd["findings"]], [("f5", "new"), ("f4", "earlier"), ("f6", "new")])

    def test_a_finding_about_the_description_has_no_file_or_line(self):
        import selfreview
        new = selfreview.merge(self.REPO, 5, {}, {"head": "b" * 40, "text": "abc", "findings": [
            {"where": "Description", "file": "src/a.py", "line": 113, "problem": "Names the wrong ticket.",
             "fix": "Fixes ABC-1."}, {"where": "elsewhere", "file": "a.py", "line": 2, "problem": "two"}]}, "")
        self.assertEqual([(f.get("where"), f["file"], f["line"], f["link"]) for f in new["findings"]],
                         [("description", "", None, "https://github.com/acme/api/pull/5"),
                          (None, "a.py", 2, "https://github.com/acme/api/blob/" + "b" * 40 + "/a.py#L2")])
        self.assertEqual(new["text"], "abc")
        later = selfreview.merge(self.REPO, 5, new, {"head": "b" * 40, "findings": []}, "")
        self.assertEqual([(f["id"], f.get("where")) for f in later["fixed"]], [("f1", "description"), ("f2", None)])

    def test_a_pass_on_the_text_alone_keeps_the_code_findings_and_adds_only_text_ones(self):
        """bin/myprs/textpass.py: the code was not read again, so its findings stay as they are (a mark, "fixed
        locally" too, and the work read before the push); only the text's are named again, fixed or new."""
        import selfreview
        old = {"head": "a" * 40, "local": {"patch": "p1"}, "summary": "the retry never stops", "findings": [
            {"id": "f1", "file": "a.py", "line": 1, "problem": "one", "mark": "fixed locally", "since": "new",
             "link": "https://x/a.py#L1"},
            {"id": "f3", "where": "description", "file": "", "line": None, "problem": "names ABC-2", "mark": "",
             "since": "new"},
            {"id": "f4", "where": "title", "file": "", "line": None, "problem": "too long", "mark": "", "since": "new"}]}
        new = selfreview.merge(self.REPO, 5, old, {"head": "a" * 40, "findings": [
            {"where": "description", "problem": "still names ABC-2", "earlier": "f3"},
            {"where": "description", "problem": "claims a test that is not there", "earlier": "f1"}],
            "summary": "the text is right now"}, "", True)
        self.assertEqual(new["findings"][0], dict(old["findings"][0], since="earlier"), "the code's, as it was")
        self.assertEqual([(f["id"], f["since"]) for f in new["findings"]], [("f1", "earlier"), ("f3", "earlier"),
                                                                            ("f5", "new")], "never a code finding's id")
        self.assertEqual([item["id"] for item in new["fixed"]], ["f4"], "the title's, fixed by the edit")
        self.assertEqual((new["local"], new["previousHead"], new["summary"]), ({"patch": "p1"}, "a" * 40,
                                                                               "the retry never stops"))
        with self.assertRaisesRegex(ValueError, "only the title and description"):
            selfreview.merge(self.REPO, 5, old, {"head": "a" * 40, "findings": [{"file": "b.py", "problem": "two"}]},
                             "", True)
        full = selfreview.merge(self.REPO, 5, old, {"head": "a" * 40, "findings": []}, "")
        self.assertEqual([item["id"] for item in full["fixed"]], ["f1", "f3", "f4"], "a full pass reads them all")

    def test_a_pass_on_the_text_alone_needs_the_head_reviewed_and_says_so_in_its_prompt(self):
        from myprs import api as myprs
        import selfreview
        record = {"head": "a" * 40}
        self.assertIsNone(myprs.text_refusal(record, {"headRefOid": "a" * 40}))
        self.assertIn("the head moved from aaaaaaa to bbbbbbb", myprs.text_refusal(record, {"headRefOid": "b" * 40}))
        self.assertIn("never reviewed in private", myprs.text_refusal({}, {"headRefOid": "a" * 40}))
        config = {"state_dir": "/tmp/state"}
        short, full = (selfreview.prompt(config, self.REPO, 5, "s1", "review-api-5", 30, 30, "/h", kind)
                       for kind in ("description", "full"))
        self.assertTrue(short.startswith("Check the title and description of your own PR 5 of acme/api "))
        self.assertIn("its findings stay as they are", short)
        self.assertNotIn("pr-review skill", short)
        self.assertTrue(full.startswith("Review your own PR 5 of acme/api "))
        self.assertIn("Start the pass in one call: /h/watch-prs.py self-start api 5 s1 --text (it prints", short)
        self.assertIn("Start the pass in one call: /h/watch-prs.py self-start api 5 s1 (it prints", full)
        lines = myprs.text_lines({"head": "a" * 40, "findings": [
            {"id": "f1", "file": "a.py", "line": 1, "problem": "one"}, {"id": "f2", "where": "title", "problem": "two"}]},
            {"title": "Retry", "body": "Fixes ABC-1.\r\nTests: test_limit."}, lambda item: f"  {item['id']}")
        self.assertEqual(lines, ["title: Retry", "description:\nFixes ABC-1.\nTests: test_limit.",
                                 "the code, reviewed at aaaaaaa: its findings stay as they are (pr-watch keeps them; "
                                 "for reference, never name them):", "  f1"], "the text's own: self-start's list")

    def test_current_compares_the_head_and_the_text_it_has(self):
        import selfreview
        text = selfreview.text_hash({"title": "T", "body": "B"})
        self.assertEqual(text, selfreview.text_hash({"title": "T", "body": "B\r\n"}), "line ends do not count")
        self.assertNotEqual(text, selfreview.text_hash({"title": "T", "body": "B2"}))
        record = {"head": "a" * 40, "text": text}
        self.assertTrue(selfreview.current(record, "a" * 40, text))
        self.assertFalse(selfreview.current(record, "a" * 40, selfreview.text_hash({"title": "T2", "body": "B"})))
        self.assertFalse(selfreview.current(record, "c" * 40, text))
        self.assertTrue(selfreview.current({"head": "a" * 40}, "a" * 40, text), "a record from before: unchanged")
        self.assertFalse(selfreview.current(None, "a" * 40, text))
        self.assertTrue(selfreview.edited(dict(record, textSeen="other"), "a" * 40), "the watcher saw an edit")
        self.assertFalse(selfreview.edited(dict(record, textSeen=text), "a" * 40), "the pass read the edit")
        self.assertFalse(selfreview.edited(dict(record, textSeen="other"), "c" * 40), "another head: a push")

    def test_self_end_records_the_head_self_start_read(self):
        """The head is the one self-start printed, whole: a draft with another one is refused, a short one is
        made whole (the page compares it with the PR's head)."""
        import selfreview
        box = Sandbox()
        self.addCleanup(box.close)
        config = {"state_dir": box.state}
        repo = dict(self.REPO, me="octo-reviewer")
        self.assertEqual(selfreview.end(config, repo, 199)[0], 1, "no self-start")
        prwatch.write_json(selfreview.start_path(config, "api", 199), {"head": MINE})
        for head, code in (("abcdef0", 1), ("1990000", 0)):
            prwatch.write_json(selfreview.draft_path(config, "api", 199), {"head": head, "findings": []})
            with mock.patch.object(prwatch, "log_action"):
                done, said = selfreview.end(config, repo, 199)
            self.assertEqual(done, code, said)
        self.assertEqual(selfreview.read(config, "api", 199)["head"], MINE)

    def test_self_start_says_when_the_pr_names_no_ticket_and_the_record_keeps_it(self):
        """A private review of a PR that names no ticket is told there is none to read (review it against its
        description); the record keeps it, for the card's "no ticket". A key in the title is the ticket."""
        import selfreview
        box = Sandbox()
        self.addCleanup(box.close)
        config, repo = {"state_dir": box.state}, dict(self.REPO, me="octo-reviewer")

        def review():
            started = box.run(WATCH + ["self-start", "api", "199", "session-a"])
            self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
            prwatch.write_json(selfreview.draft_path(config, "api", 199), {"head": MINE, "findings": []})
            with mock.patch.object(prwatch, "log_action"):
                self.assertEqual(selfreview.end(config, repo, 199)[0], 0)
            return started.stdout, selfreview.read(config, "api", 199)
        said, record = review()
        self.assertIn("ticket: none, no ticket named in the branch, title or description: there is no ticket to "
                      "read; review the PR against its description", said)
        self.assertIs(record.get("noTicket"), True)
        box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 199).update(title="ABC-7: mine"))
        self.assertNotIn("jira-fetch.sh", said, "no ticket, nothing to fetch")
        said, record = review()
        self.assertIn("ticket: ABC-7 (named in the title)", said)
        self.assertIn("ticket's text: ~/.claude/skills/jira-ticket/jira-fetch.sh ABC-7 prints it", said,
                      "the first review fetches the ticket and its parent (bin/myprs/criteria.py)")
        self.assertNotIn("noTicket", record)
        self.assertEqual(record["ticket"], "ABC-7", "the key its table is of")

    def test_the_list_lets_it_read_github_and_write_only_its_findings(self):
        import selfreview
        import selftools
        state = "/Users/me/Library/Application Support/PR Watch/state"
        rules = selftools.allowed_tools({"state_dir": state}, "api", background.spelled, "/x/bin")
        allowed = lambda command: permrules.matches(command, rules)
        for command in ("gh pr view 199 -R acme/api", "gh pr diff 199 -R acme/api", "gh pr checks 199 -R acme/api",
                        "git diff origin/main...HEAD", "git log --oneline -5", "git status"):
            self.assertTrue(allowed(command), command)
        for command in ("gh pr comment 199 --body x", "gh pr review 199 --approve", "gh api repos/acme/api/pulls",
                        "git push origin HEAD", "git commit -m x", "git reset --hard", "rm -rf /",
                        "git grep -Ogh x", "git fetch --upload-pack=gh .", "git fetch origin --upload-pack=gh"):
            self.assertFalse(allowed(command), command)
        denied = selftools.denied_tools(background.spelled)
        for command in ("git diff --output=/Users/me/.zshrc", "git log -p --output /tmp/x", "git show --ext-diff HEAD"):
            self.assertTrue(allowed(command) and permrules.matches(command, denied), command)
        self.assertEqual([rule for rule in rules if rule.startswith("Edit(")], [f"Edit(/{state}/self-review/api/**)"],
                         "its findings only")
        self.assertTrue(allowed(f"{os.path.join(REPO, 'bin', 'threadreply.py')} api 199 f1 'fixed: read it'"),
                        "it answers your session with pr-watch's command")
        self.assertNotIn("Monitor", rules, "nothing to watch")


class PastKept(unittest.TestCase):
    """save_sessions() keeps each record in past.json before sessions.json shows it: a reader that sees a pass's end
    in sessions.json (Reopen's first test waits for it) finds the head it read in past.json too. No sandbox."""

    def test_past_json_holds_a_record_before_sessions_json_shows_it(self):
        config = {"state_dir": tempfile.mkdtemp()}
        self.addCleanup(shutil.rmtree, config["state_dir"], True)
        os.makedirs(background.home(config))
        started = {"name": "review-api-215", "repo": "api", "pr": 215, "session": "s-1", "where": "/x", "copy": "/x",
                   "startedAt": "2026-09-25T10:00:00Z"}
        ended = dict(started, passEndedAt="2026-09-25T10:05:00Z", head=HEAD)
        write, seen = prwatch.write_json, []

        def written(path, data):
            if path == background.home(config, "sessions.json"):
                seen.append(reviews.latest(config, "api", 215))
            write(path, data)

        with mock.patch.object(prwatch, "write_json", side_effect=written):
            for record in (started, ended):
                background.save_sessions(config, {record["name"]: record})
        self.assertEqual(seen, [started, ended], "past.json as each write of sessions.json found it")


class Reopen(unittest.TestCase):
    """Open terminal on a PR whose pass's window closed: its latest session started again with `claude --resume`, in
    its own folder made again at the reviewed head; and the newer session wins: the hook refuses any change from an
    older one. The fake claude, tmux and gh in a sandbox; the clock from a file."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        self.box.reference_repo("acme/api", {"src/app.py": "print(1)\n"})   # a clone: each pass in a worktree
        self.clock = os.path.join(self.box.tmp, "now")
        self.set_clock()

    def set_clock(self, **when):
        move_clock(self.clock, **when)

    def cycle(self, **env):
        result = self.box.run(CYCLE, env=dict({"PR_WATCH_NOW": self.clock, "PR_WATCH_BEAT": "3600"}, **env))
        self.assertEqual(result.returncode, 0, result.stderr)

    def state(self, name, default):
        return json.loads(self.box.state_file(f"background/{name}") or json.dumps(default))

    def py(self, code, **env):
        """Python run as pr-watch would, in the sandbox: bin/ on the path."""
        return self.box.run(["/usr/bin/python3", "-c", f"import sys; sys.path.insert(0, {os.path.join(REPO, 'bin')!r})\n"
                             + code], env=dict({"PR_WATCH_NOW": self.clock}, **env))

    def reopen(self):
        return self.py("import background, prwatch\ntry:\n print(background.reopen(prwatch.load(), 'api', 215))\n"
                       "except background.Nothing as why:\n print('nothing:', why)")

    def log_of(self, session):
        path = os.path.join(self.box.home, ".claude", "projects", "-x", f"{session}.jsonl")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(json.dumps({"type": "user", "message": {"role": "user", "content": "Review PR 215"}}) + "\n")

    def hook(self, session, tool="Edit", command=None, background_name=None):
        call = {"tool_name": tool, "session_id": session,
                "tool_input": {"command": command, "description": "Read X — to see Y"} if command else {"file_path": "/x"}}
        env = dict(self.box.env, PR_WATCH_NOW=self.clock,       # a review window always has its tmux name in the env
                   PR_WATCH_BACKGROUND=background_name or "review-api-215")
        return subprocess.run([os.path.join(REPO, "bin", "background.py"), "why"], capture_output=True, text=True,
                              input=json.dumps(call), env=env)

    def test_the_session_is_kept_closed_and_reopened_with_its_memory_in_its_folder_made_again(self):
        self.box.edit_config(lambda c: c["auto_review"].update(models={"full": {"model": "opus"}}))
        self.cycle()                                      # claim, lock, mark, release
        name = "review-api-215"
        self.assertTrue(self.box.wait_for(lambda: self.state("sessions.json", {}).get(name, {}).get("passEndedAt"),
                                          timeout=20, step=0.1), self.box.lines("claude.log"))
        [kept] = self.state("past.json", {})["api#215"]
        record = self.state("sessions.json", {})[name]
        self.assertEqual({key: kept.get(key) for key in ("session", "where", "copy", "head")},
                         {"session": record["session"], "where": record["copy"], "copy": record["copy"], "head": HEAD})
        args = [entry["args"] for entry in self.box.lines("claude.log") if "args" in entry][0]
        self.assertEqual(args[args.index("--session-id") + 1], kept["session"], "the id pr-watch gave it")
        self.assertEqual(self.reopen().stdout.strip(), "nothing: its review session runs now: Open terminal opens it")
        self.set_clock(minutes=40)                        # its window closes; its folder goes
        self.cycle()
        self.assertEqual(self.state("sessions.json", {}), {})
        self.assertFalse(os.path.exists(kept["copy"]))
        self.assertEqual(self.reopen().stdout.strip(), "nothing: Claude Code no longer has its session")
        self.log_of(kept["session"])
        done = self.reopen()
        self.assertEqual(done.stdout.strip(), "review-api-215-2", done.stderr)
        self.assertTrue(os.path.isfile(os.path.join(kept["copy"], "src", "app.py")), "made again at the same path")
        resumed = self.box.wait_for(lambda: [entry for entry in self.box.lines("claude.log")
                                             if "--resume" in entry.get("args", [])], timeout=20, step=0.1)
        self.assertEqual(resumed[0]["args"][:2], ["--resume", kept["session"]])
        self.assertEqual(os.path.realpath(resumed[0]["cwd"]), os.path.realpath(kept["copy"]))
        self.assertTrue(permrules.launched(resumed[0]["args"])["allow"])
        self.assertEqual(permrules.launched(resumed[0]["args"])["deny"], reviewtools.denied_tools(),
                         "reopened, it still opens no page in your browser: gh browse and --web stay refused")
        self.assertEqual(resumed[0]["env"].get("GH_BROWSER"), "true", "and what no rule catches opens nothing")
        self.assertEqual((kept["kind"], resumed[0]["args"][resumed[0]["args"].index("--model") + 1]), ("full", "opus"),
                         "past.json keeps the pass's kind: reopened, it runs with that kind's model")
        self.assertIn("reopened with its memory (tmux review-api-215-2)", self.box.state_file("actions.log"))
        self.box.repo("acme/api", lambda data: [pr.update(headRefOid="2151" + "0" * 36) for pr in data["prs"]
                                                if pr["number"] == 215])
        self.set_clock(minutes=41)
        self.cycle(FAKE_CLAUDE="hang")                    # a push: a new pass, a new session, never its folder
        new = self.box.wait_for(lambda: (self.state("sessions.json", {}).get(name) or {}).get("copy"), timeout=20,
                                step=0.1)
        self.assertEqual(new, kept["copy"] + "-" + self.state("sessions.json", {})[name]["session"][:8])
        self.assertTrue(os.path.isdir(kept["copy"]) and os.path.isdir(new))
        self.box.run([CTL, "review-stop", "api", "215"], env={"PR_WATCH_NOW": self.clock})
        self.assertFalse(os.path.exists(new))
        self.assertTrue(os.path.isdir(kept["copy"]), "the reopened session's folder stays")
        self.set_clock(minutes=69)                        # 29 min after its last input: still open
        self.cycle()
        self.assertIn("review-api-215-2", self.state("reopened.json", {}))
        self.set_clock(minutes=71)
        self.cycle()
        self.assertEqual(self.state("reopened.json", {}), {}, "closed stay_open_minutes after its last input")
        self.assertFalse(os.path.exists(kept["copy"]), "its folder goes with it")
        self.assertIn("reopened review session closed", self.box.state_file("actions.log"))

    def test_a_newer_review_wins_the_older_session_may_read_but_changes_nothing(self):
        """The maintainer: "the new session is priority, I want the session to check before making any changes if a
        newer session is active and inform the user, and suggest to close the terminal and reopen it"."""
        folder = os.path.join(self.box.state, "background")
        os.makedirs(folder, exist_ok=True)
        old = {"session": "s-old", "name": "review-api-215", "repo": "api", "pr": 215, "head": "a" * 40,
               "startedAt": "2026-09-25T08:00:00Z", "passEndedAt": "2026-09-25T08:10:00Z"}
        with open(os.path.join(folder, "past.json"), "w") as out:
            json.dump({"api#215": [old]}, out)
        with open(os.path.join(folder, "reopened.json"), "w") as out:
            json.dump({"review-api-215-2": dict(old, tmux="review-api-215-2")}, out)
        for tool, command in (("Edit", None), ("Write", None), ("Bash", "gh pr review 215 --approve -R acme/api"),
                              ("Bash", "git -C /x commit -m y"), ("Bash", "rm /x/status")):
            with self.subTest(tool=tool, command=command):
                self.assertEqual(self.hook("s-old", tool, command).returncode, 0, "no newer review: allowed")
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"review-api-215": {"session": "s-new", "name": "review-api-215", "repo": "api", "pr": 215,
                                            "head": HEAD, "startedAt": "2026-09-25T09:58:00Z", "limit": 30,
                                            "stay": 30}}, out)
        refused = self.hook("s-old", "Edit")
        self.assertEqual(refused.returncode, 2)
        self.assertEqual(refused.stderr.strip(),
                         "A newer review of this PR (2150000) is running since "
                         + prwatch.when("2026-09-25T09:58:00Z", T0) + ". This session is about aaaaaaa: nothing it "
                         "changes now. Close this terminal and reopen it to get the new one.")
        for tool, command in (("Write", None), ("Bash", "gh pr review 215 --approve -R acme/api"),
                              ("Bash", "git -C /x commit -m y"), ("Bash", "rm /x/status"),
                              ("Bash", "gh api -X DELETE repos/acme/api/pulls/comments/1"),
                              ("Bash", "gh api --method PUT repos/acme/api/pulls/215/merge")):
            with self.subTest(refused=command or tool):
                self.assertEqual(self.hook("s-old", tool, command).returncode, 2)
        self.assertEqual(self.hook("other-id", "Edit", background_name="review-api-215-2").returncode, 2,
                         "found by its tmux name too (a resumed session's id may differ)")
        for tool, command in (("Read", None), ("Bash", "git -C /x log --oneline -3"), ("Bash", "gh pr diff 215")):
            with self.subTest(allowed=command or tool):
                self.assertEqual(self.hook("s-old", tool, command).returncode, 0, "reading stays allowed")
        self.assertEqual(self.hook("s-new", "Edit").returncode, 0, "the pass that runs is the newest")
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({}, out)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "head": HEAD, "at": "2026-09-25T09:59:00Z", "why": "auto"}], out)
        queued = self.hook("s-old", "Edit")
        self.assertEqual(queued.returncode, 2)
        self.assertIn("A newer review of this PR (2150000) is queued since", queued.stderr)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([], out)
        newer = {"session": "s-new", "repo": "api", "pr": 215, "head": HEAD, "startedAt": "2026-09-25T09:00:00Z",
                 "passEndedAt": "2026-09-25T09:20:00Z"}
        with open(os.path.join(folder, "past.json"), "w") as out:
            json.dump({"api#215": [old, newer]}, out)
        ran = self.hook("s-old", "Edit")
        self.assertEqual(ran.returncode, 2, "a newer pass that ran and closed since counts too")
        self.assertIn(f"(2150000) ran at {prwatch.when('2026-09-25T09:20:00Z', T0)}. This session is about aaaaaaa",
                      ran.stderr)
        with open(os.path.join(folder, "reopened.json"), "w") as out:
            json.dump({}, out)
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"review-api-215": dict(newer, name="review-api-215", limit=30, stay=30)}, out)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "head": "9" * 40, "at": "2026-09-25T09:59:00Z", "why": "auto"}], out)
        self.assertEqual(self.hook("s-new", "Write").returncode, 0,
                         "a pass's own window, open for questions with a push queued: its last writes go through")

    def test_the_latest_pass_is_the_one_reopened_and_close_closes_it(self):
        folder = os.path.join(self.box.state, "background")
        os.makedirs(folder, exist_ok=True)
        older, newer = ({"session": session, "name": "review-api-215", "repo": "api", "pr": 215,
                         "where": self.box.home, "head": head, "startedAt": started}
                        for session, head, started in (("s-1", "1" * 40, "2026-09-25T08:00:00Z"),
                                                       ("s-2", HEAD, "2026-09-25T09:00:00Z")))
        for record in (older, newer):
            self.log_of(record["session"])
        with open(os.path.join(folder, "past.json"), "w") as out:
            json.dump({"api#215": [older, newer]}, out)
        self.box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", "review-api-215-2", "-c",
                      self.box.home, "sleep", "300"])         # s-1, reopened before s-2 ran
        with open(os.path.join(folder, "reopened.json"), "w") as out:
            json.dump({"review-api-215-2": dict(older, tmux="review-api-215-2",
                                                         openedAt="2026-09-25T09:59:00Z",
                                                         lastInput="2026-09-25T09:59:00Z")}, out)
        done = self.reopen()
        self.assertEqual(done.stdout.strip(), "review-api-215-2", done.stderr)
        resumed = self.box.wait_for(lambda: [entry["args"][1] for entry in self.box.lines("claude.log")
                                             if entry.get("args", [""])[0] == "--resume"], timeout=20, step=0.1)
        self.assertEqual(resumed, ["s-2"], "the latest pass's session; the older one was closed first")
        self.assertEqual(self.state("reopened.json", {})["review-api-215-2"]["session"], "s-2")
        closed = self.box.run([CTL, "review-stop", "api", "215"], env={"PR_WATCH_NOW": self.clock})
        self.assertEqual((closed.returncode, closed.stdout.strip()), (0, "api #215: reopened session closed"))
        self.assertEqual(self.state("reopened.json", {}), {})

    def test_the_terminal_note_says_how_far_the_pr_moved(self):
        record = {"head": "1a2b3c4" + "0" * 33}
        self.assertEqual(background.note_of(record, "1a2b3c4", 0), "Review of 1a2b3c4")
        self.assertEqual(background.note_of(record, "5d6e7f8" + "1" * 33, 2),
                         "Review of 1a2b3c4 · the PR is now at 5d6e7f8 (2 pushes since)")
        self.assertEqual(background.note_of(record, "5d6e7f8", 1), "Review of 1a2b3c4 · the PR is now at 5d6e7f8 (1 push since)")
        self.assertEqual(background.note_of({}, "5d6e7f8", 1), "")


class ThreadWithTheReview(unittest.TestCase):
    """Your session answers a finding with one command (bin/threadreply.py); pr-watch keeps it under the finding and
    types it into the review's window (bin/threadcarry.py, bin/threadreview.py): its pass's, open for questions, else
    its session reopened with its memory, the message its first. The review answers the same way. No channel file. The
    maintainer: "what do channels do then if we found a solution without them?", then "yes queue it"."""
    cycle, set_clock, sessions, review_mine, record, reviewed, claude_args = (
        Background.cycle, Background.set_clock, Background.sessions, PrivateReview.review_mine, PrivateReview.record,
        PrivateReview.reviewed, PrivateReview.claude_args)
    log_of, py = Reopen.log_of, Reopen.py

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        self.box.repo("acme/api", lambda data: data.update(prs=[pr for pr in data["prs"] if pr["number"] != 215]))
        self.clock = os.path.join(self.box.tmp, "now")
        self.set_clock()
        findings = [{"file": "src/app.py", "line": 3, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
                    {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""}]
        self.review_mine(FAKE_FINDINGS=json.dumps(findings))
        self.assertTrue(self.reviewed(MINE), self.box.lines("claude.log"))
        self.assertTrue(self.box.wait_for(lambda: self.sessions()["review-api-199"].get("passEndedAt"), step=0.1))

    def reply(self, ids, text, **env):
        """The reply command as a session runs it; then the run that gives it (threadreply.py starts one by itself)."""
        said = self.py(f"import threadreply, threadcarry, prwatch\nconfig = prwatch.load()\n"
                       f"print(threadreply.reply(config, 'api', 199, {ids!r}, {text!r}, "
                       f"'review' if {bool(env.get('PR_WATCH_BACKGROUND'))!r} else 'you'))\n"
                       "for line in threadcarry.run(config, 'api', 199, found=[]): print(line)", **env)
        self.assertEqual(said.returncode, 0, said.stderr)
        return said.stdout

    def thread(self):
        return json.loads(self.box.state_file("talk.json") or "{}").get("api#199") or {}

    def sent(self):
        """What Enter sent from the review's window (the fake tmux keeps it under the pass's own name)."""
        return self.box.lines(os.path.join("tmux", "review-api-199.sent"))

    def test_a_reply_by_the_command_is_typed_into_the_reviews_window_and_shows_under_the_finding(self):
        self.box.at_prompt("review-api-199", self.sessions()["review-api-199"]["session"])   # it takes no messages
        said = self.reply("f1", "fixed locally: three tries now")
        self.assertIn("(0, 'sent to the review: pr-watch types it into its window, and brings its answer here')", said)
        self.assertIn("api PR 199: 1 message(s) of your session told to the review's window (tmux review-api-199): "
                      "sent", said)
        sent = self.sent()
        self.assertEqual(len(sent), 1)
        self.assertTrue(sent[0].startswith("pr-watch brings 1 message from your session, the Claude session on the "
                                           "branch of api #199"), sent[0])
        self.assertIn("your session (f1): fixed locally: three tries now", sent[0])
        self.assertIn(f"{os.path.join(REPO, 'bin', 'threadreply.py')} api 199 <id>", sent[0], "how it answers")
        self.assertEqual([one["text"] for one in self.thread()["log"]], ["fixed locally: three tries now"])
        self.assertEqual(list(self.thread().get("given", {}).items()), [("review", 1), ("you", 1)])
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "channels")), "no channel file")
        answered = self.reply("f1", "read it: f1 fixed locally", PR_WATCH_BACKGROUND="review-api-199")
        self.assertIn("sent to your session", answered)
        self.assertEqual(len(self.sent()), 1, "the review's own answer is not typed back into it")
        self.assertEqual([(one["who"], one["to"]) for one in self.thread()["log"]],
                         [("your session", "review"), ("review", "you")])

    def test_a_closed_reviews_session_is_reopened_with_your_message_as_its_first_and_its_list_lets_it_answer(self):
        session = self.sessions()["review-api-199"]["session"]
        self.set_clock(minutes=40)                        # its window closes
        self.cycle()
        self.assertEqual(self.sessions(), {})
        self.log_of(session)
        said = self.reply("f2", "why does it leak?")
        self.assertIn("the review's session reopened with its memory to answer your session", said)
        resumed = self.box.wait_for(lambda: [entry for entry in self.box.lines("claude.log")
                                             if "--resume" in entry.get("args", [])], timeout=20, step=0.1)
        args = resumed[0]["args"]
        self.assertTrue(args[0].startswith("pr-watch brings 1 message from your session"), args[0])
        self.assertIn("your session (f2): why does it leak?", args[0])
        self.assertEqual(args[1:3], ["--resume", session])
        self.assertEqual(os.path.realpath(args[args.index("--add-dir") + 1]),
                         os.path.realpath(os.path.join(self.box.state, "self-review", "api")), "it may list its record folder")
        tools = permrules.launched(args)["allow"]
        for script in ("threadreply.py", "selfmark.py", "localreview.py", "threadread.py"):
            self.assertIn(f"Bash({os.path.join(REPO, 'bin', script)} *)", tools, "it answers, marks and reads")
        self.assertFalse([rule for rule in tools if "channels" in rule or rule == "Monitor"], "no channel, no watch")
        reopened = json.loads(self.box.state_file("background/reopened.json"))["review-api-199-2"]
        self.assertTrue(reopened["thread"], "it answers your session: it holds no folder from a new pass")

    def test_a_new_review_session_for_your_message_may_list_its_record_folder(self):
        """Claude Code no longer has the review's session (no transcript): a new session answers
        (bin/threadreview.py fresh_session()), its record folder one of its folders, as the pass had."""
        self.set_clock(minutes=40)                        # its window closes
        self.cycle()
        said = self.reply("f2", "why does it leak?")
        self.assertIn("a new review session answers your session", said)
        fresh = self.box.wait_for(lambda: [entry for entry in self.box.lines("claude.log")
                                           if "--session-id" in entry.get("args", [])
                                           and entry["args"][0].startswith("pr-watch brings")], timeout=20, step=0.1)
        args = fresh[0]["args"]
        self.assertEqual(os.path.realpath(args[args.index("--add-dir") + 1]),
                         os.path.realpath(os.path.join(self.box.state, "self-review", "api")))
        self.assertTrue(permrules.launched(args)["deny"])
        self.assertEqual(fresh[0]["env"].get("GH_BROWSER"), "true", "gh opens no page in your browser")

    def tmux_bytes(self, window):
        """What tmux's server got for the new-session of `window` (launches.tmux_bytes())."""
        [args] = [args for args in self.box.tmux() if args[0] == "new-session" and window in args]
        return launches.tmux_bytes(args)

    def test_a_long_message_reopens_the_review_and_reaches_it_whole(self):
        """Bug (2026-10-09): your session's long message went on tmux's command line, which tmux
        refused as too long, so nobody answered. tmux now gets only the file it is read from (bin/firstprompt.py);
        the reopened session's first message is the whole text."""
        session = self.sessions()["review-api-199"]["session"]
        self.set_clock(minutes=40)                        # its window closes
        self.cycle()
        self.log_of(session)
        text = "why does it leak? " + "x" * 40 * 1024
        said = self.reply("f2", text)
        self.assertIn("the review's session reopened with its memory to answer your session", said)
        self.assertLess(self.tmux_bytes("review-api-199-2"), launches.TMUX_MAX)
        resumed = self.box.wait_for(lambda: [entry for entry in self.box.lines("claude.log")
                                             if "--resume" in entry.get("args", [])], timeout=20, step=0.1)
        self.assertIn(f"your session (f2): {text}", resumed[0]["args"][0])
        self.assertEqual(resumed[0]["args"][1:3], ["--resume", session])
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "jobs", session, "first-prompt.txt")),
                         "read once, then gone")

    def test_a_long_message_starts_a_new_review_session_with_the_whole_text(self):
        """The same when Claude Code no longer has the review's session: the new one (fresh_session()) starts, and
        its first message is the whole text."""
        self.set_clock(minutes=40)                        # its window closes
        self.cycle()
        text = "why does it leak? " + "x" * 40 * 1024
        said = self.reply("f2", text)
        self.assertIn("a new review session answers your session", said)
        self.assertLess(self.tmux_bytes("review-api-199-2"), launches.TMUX_MAX)
        [prompt] = self.box.prompts("pr-watch brings") or [""]
        self.assertIn(f"your session (f2): {text}", prompt)


class SessionExport(unittest.TestCase):
    """Export: a review session's Claude Code log as Markdown, in code (bin/activity/sessionlog.py). No sandbox."""

    def test_a_sample_log_becomes_the_expected_markdown(self):
        from activity import sessionlog
        lines = [
            {"type": "user", "timestamp": "2026-09-25T10:00:00Z", "message": {"role": "user", "content": "Review PR 7"}},
            {"type": "assistant", "timestamp": "2026-09-25T10:00:05Z", "message": {"role": "assistant", "content": [
                {"type": "thinking", "thinking": "hidden"}, {"type": "text", "text": "Reading the diff."},
                {"type": "tool_use", "id": "t1", "name": "Bash",
                 "input": {"command": "gh pr diff 7", "description": "Read the diff — to see what changed"}}]}},
            {"type": "user", "timestamp": "2026-09-25T10:00:06Z", "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "t1", "content": "\n".join(f"line {n}" for n in range(1, 10))}]}},
            {"type": "assistant", "timestamp": "2026-09-25T10:00:07Z", "message": {"role": "assistant", "content": [
                {"type": "tool_use", "id": "t2", "name": "Read", "input": {"file_path": "/x/a.py"}}]}},
            {"type": "user", "isMeta": True, "message": {"role": "user", "content": "<local-command>"}},
            {"type": "summary", "summary": "s"},
            {"type": "user", "timestamp": "2026-09-25T10:05:00Z", "message": {"role": "user", "content": "Why that?"}},
        ]
        path = os.path.join(self.tmp(), "s.jsonl")
        with open(path, "w") as out:
            out.write("\n".join(json.dumps(line) for line in lines) + "\nnot json\n")
        with mock.patch.object(sessionlog.clock, "when", lambda at, now=None: at[11:16]):
            text = sessionlog.markdown(path, "Review session: api #7", [("PR", "https://x/7"), ("Reviewed head", "1a2b3c4"),
                                                                        ("Empty", "")])
        self.assertEqual(text, "\n".join([
            "# Review session: api #7", "", "- **PR:** https://x/7", "- **Reviewed head:** 1a2b3c4", "",
            "## pr-watch · 10:00", "", "Review PR 7", "",
            "## Claude · 10:00", "", "Reading the diff.", "", "**Command**: Read the diff — to see what changed", "",
            "```sh", "gh pr diff 7", "```", "", "**Result**", "", "```", *[f"line {n}" for n in range(1, 7)], "```", "",
            "_… 3 more lines_", "", "**Read** `/x/a.py`", "",
            "## You · 10:05", "", "Why that?", ""]))

    def tmp(self):
        import tempfile
        folder = tempfile.mkdtemp(prefix="pr-watch-export-")
        self.addCleanup(lambda: __import__("shutil").rmtree(folder, ignore_errors=True))
        return folder


class SessionSteps(unittest.TestCase):
    """What a background session may run: it runs in don't-ask mode, so a step off its list, or not one plain command,
    is refused (seen live: a `~/` spelling, rm of its own status file, `; echo $?`, a `VAR=` prefix, a raw GraphQL
    mutation). No sandbox: the list itself, and the pr-review skill's text."""
    SKILL = os.path.join(REPO, "skills", "pr-review", "SKILL.md")
    PLAIN = "<!-- one plain command per Bash call -->"

    def test_the_list_has_the_skills_spellings_and_rm_only_in_its_own_folder(self):
        own = "/Users/me/Library/Application Support/PR Watch/state/background/review-api-215"
        tools = reviewtools.allowed_tools({"tickets_dir": "/Users/me/tickets"}, own, "/x/bin", background.spelled)
        skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
        for rule in (f"Bash({skills}/pr-review/config.sh *)", "Bash(~/.claude/skills/pr-review/config.sh *)",
                     f"Bash({skills}/jira-ticket/*)", "Bash(~/.claude/skills/jira-ticket/*)"):
            self.assertIn(rule, tools)
        self.assertEqual([tool for tool in tools if tool.startswith("Bash(rm")],
                         [f"Bash(rm '{own}'/*)", f'Bash(rm "{own}"/*)'], "its own folder, as a shell spells it")
        plain = reviewtools.allowed_tools({"tickets_dir": "/t"}, "/state/background/review-web-7", "/x/bin",
                                          background.spelled)
        self.assertEqual([tool for tool in plain if tool.startswith("Bash(rm")],
                         ["Bash(rm /state/background/review-web-7/*)"])
        self.assertFalse([tool for tool in tools if tool in ("Bash(rm *)", "Bash(*)", "Bash", "Edit", "Write")])

    def test_a_bash_call_with_no_why_in_its_description_is_refused(self):
        """The maintainer: "there's no why here": a session wrote none in 30 descriptions, the skill's rule
        notwithstanding. The session's hook refuses one without " — to <why>"; pr-watch's own steps need none."""
        def hook(command, description=None, tool="Bash", **more):
            given = dict({"command": command}, **({"description": description} if description is not None else {}))
            return subprocess.run([os.path.join(REPO, "bin", "background.py"), "why"], capture_output=True, text=True,
                                  input=json.dumps(dict({"tool_name": tool, "tool_input": given}, **more)))
        refused = hook("gh pr diff 7", "Read X")
        self.assertEqual((refused.returncode, refused.stderr),
                         (2, "Add ' — to <why>' to the description: what you want to know\n"), "exit 2: Claude Code refuses")
        for command, description in (("gh pr diff 7", ""), ("gh pr diff 7", None), ("cat a", "Read X —"),
                                     ("cat a", "Read X — to"), ("cat a", "— to see Y"), ("cat a", "Read X to see Y"),
                                     ("gh api repos/acme/api/pulls/7/reviews -X GET -f per_page=100", "List reviews")):
            with self.subTest(description=description):
                self.assertEqual(hook(command, description).returncode, 2)
        app = "'/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
        for command, description in (("gh pr diff 7", "Read X — to see Y"), ("cat a", "Read X - to see Y"),
                                     (f"{app}/watch-prs.py' start-pass api 7 s1", None),
                                     (f"{app}/review-status.py' --final acme/api 7 1 /x/status", ""),
                                     (f"{app}/refs.py' sync", None), ("~/.claude/skills/pr-review/config.sh me", None),
                                     ("/Users/me/.claude/skills/jira-ticket/fetch.sh ABC-1", None),
                                     ("rm /x/status", None), ("gh repo view --json nameWithOwner", None),
                                     ("gh api repos/acme/api/pulls/7/reviews --input /x/review.json", None)):
            with self.subTest(command=command):
                let = hook(command, description)
                self.assertEqual((let.returncode, let.stderr), (0, ""))
        self.assertEqual(hook("x", None, tool="Read").returncode, 0, "only Bash calls")
        self.assertEqual(hook("cat a", "Read X", agent_id="a1").returncode, 0,
                         "a helper agent's call: the table shows the agent's own description")
        broken = subprocess.run([os.path.join(REPO, "bin", "background.py"), "why"], input="not json",
                                capture_output=True, text=True)
        self.assertEqual(broken.returncode, 0, "never a refusal for a call it cannot read")

    def steps(self):
        """The skill's text, and each command of its blocks marked for a background session."""
        with open(self.SKILL) as source:
            text = source.read()
        blocks = re.findall(re.escape(self.PLAIN) + r"\s*```bash\n(.*?)```", text, re.S)
        self.assertGreaterEqual(len(blocks), 8, "the marked blocks are found")
        return text, [line.strip() for block in blocks for line in block.splitlines() if line.strip()]

    def test_every_step_a_background_session_runs_is_one_plain_command(self):
        text, commands = self.steps()
        for command in commands:
            with self.subTest(command=command):
                shaped = re.sub(r"<[\w./-]+>", "X", command)             # <pr>, <owner/repo>: the values written in
                for part in ("$", "`", "<<", "#"):
                    self.assertNotIn(part, shaped, "no variable, no $(...), no heredoc, no comment")
                tokens = list(shlex.shlex(shaped, posix=True, punctuation_chars=True))
                self.assertFalse({";", "&&", "||", "|", "&", ">", ">>", "<", "("} & set(tokens), tokens)
                self.assertNotRegex(tokens[0], r"^\w+=", "no VAR=value in front")
                self.assertNotIn("\\ ", command, "a backslash before a space is refused whatever the list says")
                self.assertNotIn(tokens[0], ("ls", "find"), "not on the list: the Glob tool finds files")
        steps = "\n".join(commands)
        for step in ("config.sh me", "<watch-prs.py> start-pass <repo> <pr> <session>",
                     "<watch-prs.py> end-pass <repo> <pr> <session> <head>", "<watch-prs.py> claim",
                     "<review-status.py> --final", "<watch-prs.py> hide",
                     "<watch-prs.py> resolve", "<watch-prs.py> threads", "<watch-prs.py> mark", "<watch-prs.py> release",
                     "<refs.py> sync", "rm <status-file>"):
            self.assertIn(step, steps)
        for gone in ("gh api graphql", "FINAL=1", "claim exit", "<bin>"):
            self.assertNotIn(gone, text, "the skill no longer tells a session to run it")

    def test_the_skill_finds_files_with_find_or_glob_never_ls(self):
        """Seen live: a pass ran `ls <tickets_dir>/<service>` to find its review record, and the list refused it.
        Claude Code 2.1.301 has no Grep or Glob tool (Errors 02322f97c03b): grep and find in Bash, the tools where
        there are some."""
        text = self.steps()[0]
        background_part = text[text.index("**In a background session: one plain command per Bash call.**"):]
        self.assertIn("look for files and folders\nwith `find` (or the Glob tool", background_part[:2000])
        self.assertIn("never `ls`: it is not on the\nlist", background_part[:2000])
        self.assertNotRegex(text, r"`(ls|find)` before", "no step tells a session to list a folder with ls")
        self.assertIn('a record of this head: `grep -rn "PR <pr>" <tickets_dir> --include=WORK.md`',
                      background_part[:3000], "not the shell glob of §1")
        listed = reviewtools.allowed_tools({"tickets_dir": "/t"}, "/state/b", "/x/bin", background.spelled)
        self.assertNotIn("Bash(ls", " ".join(listed))

    def test_each_step_is_on_the_list_as_the_prompt_spells_its_paths(self):
        """The desktop app's paths have a space: a script path a session builds from a folder ('<bin>'/refs.py)
        matches no rule. The prompt names each script as the list spells it, and the skill uses those."""
        app = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
        own = "/Users/me/Library/Application Support/PR Watch/state/background/review-api-215"
        config = {"tickets_dir": "/Users/me/tickets", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        prompt = background.prompt_of(config, {"name": "api", "repo": "acme/api", "host": "github.com"}, 215,
                                      "b1b2b3b4-0000-4000-8000-000000000215", own, app)
        rules = reviewtools.allowed_tools(config, own, app, background.spelled)
        given = {f"<{name}>": f"'{app}/{name}'" for name in ("watch-prs.py", "review-status.py", "refs.py", "review-plan.py")}
        given["<status-file>"] = f"'{own}'/status"
        for key, path in given.items():
            self.assertIn(path, prompt, key)
        for command in self.steps()[1]:
            for key, path in given.items():
                command = command.replace(key, path)
            with self.subTest(command=command):
                self.assertTrue(permrules.matches(command, rules), rules)


if __name__ == "__main__":
    unittest.main()
