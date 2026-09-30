"""One watcher cycle (bin/pr-watchd.py) at a time, in a sandbox with the fake gh."""
import fcntl
import json
import os
import re
import shutil
import subprocess
import sys
import time
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
WATCH = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]


def health(box):
    return json.loads(box.state_file("health.json") or "{}")


def errors(box):
    """errors.log: {message: record}."""
    return {record["message"]: record for record in map(json.loads, box.state_file("errors.log").splitlines())}


def comment_reads(box):
    """The PRs whose comments the guard read to find its note ("web#77"); the "since" reads of the
    watch step are not these."""
    reads = (re.match(r"^repos/acme/(\w+)/issues/(\d+)/comments\?(?!since=)", arg)
             for call in box.calls() for arg in call.get("args", []))
    return {f"{read.group(1)}#{read.group(2)}" for read in reads if read}


class Watcher(unittest.TestCase):
    def test_guard_holds_stale_prs_and_links_the_notification(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            posted = {m["path"]: m["input"]["body"] for m in box.mutations() if m["method"] == "POST"}
            self.assertEqual(sorted(posted), ["repos/acme/web/pulls/77/reviews", "repos/acme/web/pulls/81/reviews"])
            self.assertTrue(posted["repos/acme/web/pulls/77/reviews"].startswith("Checks ran against main@c0c0c0c"))
            self.assertTrue(posted["repos/acme/web/pulls/81/reviews"].startswith("The branch conflicts with main"))
            held = [n for n in box.notifications() if "web #77 held: checks ran on old main" in n]
            self.assertTrue(held, box.notifications())
            self.assertIn("-open", held[0])
            self.assertEqual(held[0][held[0].index("-open") + 1], "https://github.com/acme/web/pull/77")
            self.assertEqual(held[0][held[0].index("-group") + 1], "web#77")
            state = health(box)
            self.assertEqual(state["lastGoodAt"], state["finishedAt"])
            self.assertEqual((state["repos"]["api"]["prs"], state["repos"]["web"]["prs"]), (5, 3))
            self.assertEqual(box.unhandled(), [])

    def test_wrong_login_posts_nothing_and_logs_once(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [])
            failures = [line for line in box.state_file("actions.log").splitlines() if "block failed" in line]
            self.assertEqual(len(failures), 2, "one line per repo, not one per cycle")
            self.assertIn("gh is logged in as other-user, not octo-reviewer", failures[0])
            self.assertEqual(health(box)["repos"]["web"]["failures"], 2)
            wrong = "web block failed: gh is logged in as other-user, not octo-reviewer: nothing posted on github.com"
            record = errors(box)[wrong]
            self.assertEqual((record["source"], record["severity"], record["count"]), ("watcher", "critical", 2),
                             "one record, counted each cycle")
            self.assertIn("⚙ Settings", record["fixHint"])

    def test_new_event_notification_is_short_and_opens_the_pr(self):
        with Sandbox() as box:
            box.run(CYCLE)
            notes = [n for n in box.notifications() if "api #215: new PR by lena" in n]
            self.assertTrue(notes, box.notifications())
            self.assertEqual(notes[0][notes[0].index("-open") + 1], "https://github.com/acme/api/pull/215")
            self.assertEqual(notes[0][notes[0].index("-subtitle") + 1], "review: auto")

    def test_outside_the_working_hours_nothing_notifies_and_the_guard_still_holds(self):
        with Sandbox() as box:
            def setup(config):
                config["repos"][1]["blocker"] = True
                config["auto_review"]["hours"] = {"from": "08:00", "to": "19:00"}
            box.edit_config(setup)
            before = len(box.state_file("events.log").splitlines())
            notes = len(box.notifications())
            night = {"TZ": "Asia/Tokyo", "PR_WATCH_NOW": "2026-09-25T12:30:00Z"}      # 21:30 local time
            result = box.run(CYCLE, env=night)
            self.assertEqual(result.returncode, 0, result.stderr)
            events = box.state_file("events.log").splitlines()[before:]
            self.assertTrue(events, "the cycle found news")
            self.assertTrue(all(line.endswith("review: notify only (outside 08:00–19:00)") for line in events), events)
            self.assertEqual(box.notifications()[notes:], [], "no notification at night: not the events, not the holds")
            self.assertEqual(box.state_file("review-count.json"), "", "nothing counted")
            posted = sorted(m["path"] for m in box.mutations() if m["method"] == "POST")
            self.assertEqual(posted, ["repos/acme/web/pulls/77/reviews", "repos/acme/web/pulls/81/reviews"],
                             "the Stale-main guard runs around the clock")
            box.repo("acme/api", lambda r: r["prs"].append({"number": 220, "title": "Later", "author": {"login": "mia"},
                                                              "headRefOid": "2" * 40, "additions": 5, "deletions": 1}))
            box.run(CYCLE, env=dict(night, PR_WATCH_NOW="2026-09-26T00:30:00Z"))      # 09:30 the next morning
            self.assertTrue(box.state_file("events.log").rstrip().endswith("api PR 220 (6 lines): new PR by mia: Later · review: auto"))
            self.assertTrue([n for n in box.notifications() if "api #220: new PR by mia" in n], "in the hours again")

    def test_at_night_only_a_critical_error_notifies(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(working_hours={"from": "08:00", "to": "19:00"}))
            report = ["/usr/bin/python3", "bin/prwatch.py", "report", "health"]
            night = {"TZ": "Asia/Tokyo", "PR_WATCH_NOW": "2026-09-25T12:30:00Z"}      # 21:30 local time
            box.run(report + ["error", "Something failed"], env=night)
            self.assertEqual(box.notifications(), [], "an error waits in the Errors panel")
            box.run(report + ["critical", "Watcher: not loaded"], env=night)
            self.assertEqual(len(box.notifications()), 1, "a critical one notifies at any hour")
            box.run(report + ["error", "Something else failed"], env=dict(night, PR_WATCH_NOW="2026-09-26T00:30:00Z"))
            self.assertEqual(len(box.notifications()), 2, "in the hours an error notifies")

    def test_a_broken_background_folder_never_stops_the_cycle(self):
        with Sandbox() as box:
            box.background_on()
            with open(os.path.join(box.state, "background"), "w") as out:      # a file where its folder should be
                out.write("x")
            for _ in range(2):
                result = box.run(CYCLE)
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(health(box)["lastGoodAt"], health(box)["finishedAt"], "every repo was read")
            failures = [line for line in box.state_file("actions.log").splitlines() if " background failed: " in line]
            self.assertEqual(len(failures), 1, "logged once, like a failing step")
            self.assertIn("api PR 215 (2 lines): new PR by lena", box.state_file("events.log"), "the event is logged")
            self.assertEqual(box.tmux(), [])
            os.remove(os.path.join(box.state, "background"))
            box.run(CYCLE)
            self.assertIn("background recovered (failing since ", box.state_file("actions.log"))
            dry = box.run(CYCLE, env={"DRY_RUN": "1"})
            self.assertIn("BACKGROUND on: 0 session(s), 0 queued, 0 new; a dry run starts and stops none", dry.stdout)

    def test_a_paused_cycle_checks_no_pr(self):
        """Only its update step runs (test_update.PausedOrManual)."""
        with Sandbox() as box:
            box.run([os.path.join(REPO, "bin", "prwatch.py"), "pause-write", "0"])
            calls = len(box.calls())
            box.run(CYCLE)
            self.assertEqual(len(box.calls()), calls)
            self.assertEqual(box.state_file(".pr-watchd.last"), "")

    def test_a_cycle_while_off_does_nothing_at_all(self):
        """Shut down: no PR check, not even the update step a pause keeps; the tick has nothing to do either."""
        with Sandbox() as box:
            box.run([os.path.join(REPO, "bin", "prwatch.py"), "off-write"])
            open(os.path.join(box.state, ".pr-watchd.check-now"), "w").close()
            box.run(CYCLE)
            self.assertEqual((box.calls(), box.state_file(".pr-watchd.last"), box.state_file(".pr-watchd.update-step")),
                             ([], "", ""))
            self.assertIn("since ", box.run([os.path.join(REPO, "bin", "prwatch.py"), "off-state"]).stdout)

    def test_shut_down_waits_for_the_check_that_runs(self):
        """Stopped in the middle, a check could leave a review started with no record: Shut down waits (45 s at
        most) while a check holds its lock."""
        with Sandbox() as box:
            wait = [os.path.join(REPO, "bin", "prwatch.py"), "wait-idle", "1"]
            with open(os.path.join(box.state, ".pr-watchd.lock"), "a") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.assertEqual(box.run(wait).returncode, 1, "a check runs")
            self.assertEqual(box.run(wait).returncode, 0)

    def test_manual_checks_prs_only_when_check_now_asked(self):
        """Manual (check_interval 0): a start of the LaunchAgent (every 5 min, for updates) checks no PR; a start Check
        now asked for does (it takes the flag pr-watch-ctl.sh run left), and so does a dry run by hand."""
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(check_interval=0))
            box.run(CYCLE)
            self.assertEqual((box.calls(), box.state_file(".pr-watchd.last")), ([], ""))
            flag = os.path.join(box.state, ".pr-watchd.check-now")
            open(flag, "w").close()
            dry = box.run(CYCLE, env={"DRY_RUN": "1"})
            self.assertIn("HEALTH ", dry.stdout, "a dry run by hand checks")
            self.assertTrue(os.path.exists(flag), "and leaves Check now's flag alone")
            box.run(CYCLE)
            self.assertNotEqual(box.state_file(".pr-watchd.last"), "")
            self.assertFalse(os.path.exists(flag), "taken")

    def test_timed_pause_ends_by_itself(self):
        with Sandbox() as box:
            with open(os.path.join(box.state, ".pr-watchd.paused"), "w") as out:
                json.dump({"since": "2026-01-01T10:00:00Z", "until": "2026-01-01T11:00:00Z"}, out)
            box.run(CYCLE)
            self.assertFalse(os.path.exists(os.path.join(box.state, ".pr-watchd.paused")))
            self.assertIn("pr-watch resumed", box.state_file("events.log"))
            self.assertNotEqual(box.state_file(".pr-watchd.last"), "")

    def test_github_down_keeps_the_last_good_time(self):
        """... and each repo's last good list of the PRs waiting for a pass (the desktop app's count)."""
        with Sandbox() as box:
            box.run(CYCLE)
            good = health(box)["lastGoodAt"]
            waiting = {name: entry["waiting"] for name, entry in health(box)["repos"].items()}
            self.assertIn(215, waiting["api"])
            box.hosts(lambda h: h["github.com"].update(state="down"))
            box.run(CYCLE)
            state = health(box)
            self.assertEqual(state["lastGoodAt"], good)
            self.assertEqual({name: entry["waiting"] for name, entry in state["repos"].items()}, waiting)
            self.assertIsNotNone(state["badSince"])
            self.assertEqual({e["kind"] for e in state["repos"].values()}, {"offline"})
            for line in box.state_file("actions.log").splitlines():   # gh's hint lines stay on the same line
                self.assertRegex(line, r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ ")

    def test_a_host_out_of_reach_costs_one_wait_then_every_call_to_it_gives_up_at_once(self):
        """Item: with the VPN off each gh call waited ~2 min for its timeout, 5 repos made one check 20+ min, and the
        chip said Stopped. The first call to a host is short (PR_WATCH_PROBE_TIMEOUT here, 10 s by default); once it
        cannot reach the host, every later call to it in the same check fails at once with that error. The next check
        tries again."""
        with Sandbox() as box:
            names = ("api", "web", "docs", "infra", "app")
            for name in names[2:]:
                box.readable_repo(f"acme/{name}")
            box.edit_config(lambda c: c["repos"].extend({"repo": f"acme/{name}", "name": name} for name in names[2:]))
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.run(CYCLE)
            self.assertTrue(all(entry["ok"] for entry in health(box)["repos"].values()), health(box))
            before = len(box.calls())
            box.hosts(lambda h: h["github.com"].update(hang=4))
            began = time.monotonic()
            box.run(CYCLE, env={"PR_WATCH_PROBE_TIMEOUT": "1"})
            self.assertLess(time.monotonic() - began, 4, "one short wait, not one per call")
            self.assertEqual([call["args"][:2] for call in box.calls()[before:]], [["api", "user"]])
            state = health(box)
            self.assertEqual(sorted(state["repos"]), sorted(names))
            self.assertEqual({(entry["kind"], entry["error"]) for entry in state["repos"].values()},
                             {("offline", "gh api user: timed out after 1 s")})
            self.assertEqual(state["unreachable"], {"github.com": "gh api user: timed out after 1 s"})
            self.assertFalse(state.get("checking"), "the check ended")
            self.assertLessEqual({f"{name} watch" for name in names} | {"web block"}, set(state["failing"]))
            self.assertEqual({record["error"] for record in state["failing"].values()},
                             {"gh api user: timed out after 1 s"}, "every step of every repo says so")
            box.hosts(lambda h: h["github.com"].pop("hang"))
            box.run(CYCLE)
            state = health(box)
            self.assertTrue(all(entry["ok"] for entry in state["repos"].values()), state)
            self.assertEqual((state["unreachable"], state["failing"]), ({}, {}))

    def test_a_host_lost_during_the_check_is_given_up_on_from_then(self):
        """The host answers the first call, then stops: the repo step that met it waits once, the other repos' steps
        fail at once with its error."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.run(CYCLE)
            before = len(box.calls())
            with open(os.path.join(box.fake, "fixtures", "flaky.json"), "w") as out:
                json.dump([{"match": "acme/api", "times": 99, "error": "dial tcp 10.0.0.1:443: i/o timeout"}], out)
            box.run(CYCLE, env={"PR_WATCH_BACKOFF": "0"})
            calls = [" ".join(call["args"]) for call in box.calls()[before:]]
            self.assertFalse([call for call in calls if "acme/web" in call], calls)
            self.assertEqual({entry["kind"] for entry in health(box)["repos"].values()}, {"offline"})
            self.assertIn("i/o timeout", health(box)["unreachable"]["github.com"])

    def test_a_host_lost_in_a_read_the_repo_step_survives_is_given_up_on_too(self):
        """A PR's thread read that cannot reach the host is caught (the other PRs still report), and its step works;
        watch-prs.py says so ("# unreachable"), and the watcher's other repos give up on the host at once."""
        def setup(r):
            r["reviews"]["77"] = [{"id": 7702, "user": {"login": "octo-reviewer"}, "state": "COMMENTED",
                                   "submitted_at": "2026-01-01T09:00:00Z", "body": "Notes inline."}]
        with Sandbox() as box:
            box.repo("acme/web", setup)
            box.edit_config(lambda c: c.update(repos=c["repos"][::-1]))   # web first
            with open(os.path.join(box.fake, "fixtures", "flaky.json"), "w") as out:
                json.dump([{"match": "graphql", "times": 99, "error": "dial tcp 10.0.0.1:443: i/o timeout"}], out)
            child = box.run(WATCH + ["check", "web"], env={"PR_WATCH_COUNT": "1", "PR_WATCH_GIVE_UP": "1"})
            self.assertEqual(child.returncode, 0, child.stderr)
            self.assertIn("\n# unreachable github.com gh api graphql: dial tcp 10.0.0.1:443: i/o timeout", child.stdout)
            before = len(box.calls())
            box.run(CYCLE)
            calls = [" ".join(call["args"]) for call in box.calls()[before:]]
            self.assertFalse([call for call in calls if "acme/api" in call], calls)
            self.assertTrue(health(box)["repos"]["web"]["ok"])
            self.assertEqual((health(box)["repos"]["api"]["ok"], health(box)["repos"]["api"]["kind"]), (False, "offline"))

    def test_health_is_written_as_the_check_goes(self):
        """Each repo's result is in health.json as soon as its steps ran, with "checking" and the hosts given up on so
        far: the dashboard knows a check runs and what it met. The last check's end stays until this one ends."""
        with Sandbox() as box:
            box.run(CYCLE)
            finished = health(box)["finishedAt"]
            box.repo("acme/api", lambda r: r.update(error="gh: Not Found (HTTP 404)"))
            box.run(CYCLE, env={"FAKE_GH_PEEK": os.path.join(box.state, "health.json")})
            [first_web] = [call["peek"] for call in box.calls() if call.get("peek") and "acme/web" in call["args"]][:1]
            self.assertTrue(first_web["checking"])
            self.assertEqual(first_web["finishedAt"], finished, "the last check's end, until this one ends")
            self.assertEqual((first_web["repos"]["api"]["ok"], first_web["repos"]["api"]["kind"]), (False, "repo"),
                             "api's result of this check, before web's steps")
            self.assertTrue(first_web["repos"]["web"]["ok"], "web: the last check's, until its steps ran")
            state = health(box)
            self.assertFalse(state.get("checking"))
            self.assertGreaterEqual(state["finishedAt"], finished)

    def test_a_failure_is_logged_once_and_its_recovery_once(self):
        """Item: while GitHub was down, the second failing step ("block") was logged every cycle."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.hosts(lambda h: h["github.com"].update(state="down"))
            for _ in range(3):
                box.run(CYCLE)
            lines = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines()
                     if " failed: " in line or " still failing " in line]
            self.assertEqual(sorted(line.split(" failed: ")[0] for line in lines),
                             ["api block", "api watch", "web block", "web watch"], lines)
            self.assertEqual(sorted(health(box)["failing"]), ["api block", "api watch", "web block", "web watch"])
            down = errors(box)                          # one record for the host, naming the repos
            self.assertEqual([(r["source"], r["severity"], r["count"], r["link"], r["recoveredAt"]) for r in down.values()],
                             [("network", "warning", 12, None, None)])
            self.assertEqual(list(down), ["Can't reach github.com from this Mac · check the VPN or the network (api, web)"])
            box.hosts(lambda h: h["github.com"].update(state="ok"))
            box.run(CYCLE)
            box.run(CYCLE)
            back = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines() if " recovered " in line]
            self.assertEqual(sorted(line.split(" recovered ")[0] for line in back),
                             ["api block", "api watch", "web block", "web watch"], back)
            self.assertEqual(health(box)["failing"], {})
            self.assertTrue(all(r["recoveredAt"] and r["count"] == 12 for r in errors(box).values()), errors(box))
            self.assertEqual(box.run(CYCLE, env={"DRY_RUN": "1"}).returncode, 0)
            box.hosts(lambda h: h["github.com"].update(state="down"))
            box.run(CYCLE, env={"DRY_RUN": "1"})
            self.assertEqual({r["count"] for r in errors(box).values()}, {12}, "a dry run writes nothing")

    def test_the_watcher_not_loaded_closes_once_it_runs_again(self):
        """Item: the critical "The watcher is not loaded: launchctl bootstrap failed" stayed open after the watcher ran
        again."""
        with Sandbox() as box:
            with open(os.path.join(box.state, "errors.log"), "w") as out:
                out.write(json.dumps({"id": "b1", "key": "background job|the watcher is not loaded: launchctl bootstrap "
                                      "failed: bootstrap failed: #: input/output error", "source": "background job",
                                      "severity": "critical", "count": 1, "firstSeen": "2026-09-28T10:00:00Z",
                                      "lastSeen": "2026-09-28T10:00:00Z", "message": "The watcher is not loaded: "
                                      "launchctl bootstrap failed: Bootstrap failed: 5: Input/output error"}) + "\n")
            box.run(CYCLE)
            [record] = [r for m, r in errors(box).items() if m.startswith("The watcher is not loaded")]
            self.assertIsNotNone(record.get("recoveredAt"), record)

    def test_what_was_posted_is_linked_in_actions_log_and_each_repo_keeps_its_last_good_check(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.run(CYCLE)
            held = [line for line in box.state_file("actions.log").splitlines() if " web PR 77: request changes: " in line]
            self.assertRegex(held[0], r"push so they run again\. · https://github\.com/acme/web/pull/77#pullrequestreview-\d+$",
                             "the Activity panel links the hold itself")
            good = health(box)
            self.assertEqual({name: entry["lastGoodAt"] for name, entry in good["repos"].items()},
                             {"api": good["finishedAt"], "web": good["finishedAt"]})
            box.repo("acme/web", lambda r: r.update(error="gh: Server Error (HTTP 500)"))
            box.run(CYCLE)
            now = health(box)
            self.assertEqual((now["repos"]["web"]["lastGoodAt"], now["repos"]["api"]["lastGoodAt"]),
                             (good["finishedAt"], now["finishedAt"]), "a failing repo keeps the time it last worked")

    def test_an_error_notifies_once_and_once_it_works_again_a_critical_one_also_when_notifications_are_off(self):
        def said(since):                                   # the error notifications after `since` others: (text, subtitle)
            return [(n[n.index("-message") + 1], n[n.index("-subtitle") + 1]) for n in box.notifications()[since:]
                    if n[n.index("-group") + 1].startswith("pr-watch-error-")]
        with Sandbox() as box:
            box.run(CYCLE)
            before = len(box.notifications())
            box.repo("acme/web", lambda r: r.update(error="gh: Server Error (HTTP 500)"))
            box.run(CYCLE)
            box.run(CYCLE)
            [(text, subtitle)] = said(before)
            self.assertTrue(text.startswith("web watch failed: ") and text.endswith("(HTTP 500)"), text)
            self.assertEqual(subtitle, "Error · watcher")
            note = box.notifications()[before]
            self.assertEqual(note[note.index("-open") + 1], "https://github.com/acme/web", "a click opens the repo")
            box.repo("acme/web", lambda r: r.pop("error"))
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual(said(before)[1:], [], "not yet: it may come back")
            later = (datetime.now(timezone.utc) + timedelta(minutes=11)).strftime("%Y-%m-%dT%H:%M:%SZ")
            box.run(["/usr/bin/python3", "bin/prwatch.py", "health"], env={"PR_WATCH_NOW": later})
            self.assertEqual(said(before)[1:], [("web watch works again", "Recovered · watcher")],
                             "10 min later: the dashboard's health check (or the next check) says so")
            before = len(box.notifications())
            box.run(["bin/pr-watch-ctl.sh", "notify-off"])
            box.repo("acme/web", lambda r: r.update(error="gh: Server Error (HTTP 500)"))
            box.edit_config(lambda c: c["repos"][0].update(blocker=True))
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            box.run(CYCLE)
            self.assertEqual(said(before), [("api block failed: gh is logged in as other-user, not octo-reviewer: nothing "
                                             "posted on github.com", "Critical · watcher")], "the error is quiet, not this")
            self.assertEqual(box.unhandled(), [])

    def test_a_state_folder_it_cannot_write_to_is_left_to_the_dashboard(self):
        """Finding: with the state folder read-only, each check announced its critical errors again, once per repo
        (errors.log cannot keep what was said, and each check is a new process): the dashboard's State folder line
        says it, once."""
        with Sandbox() as box:
            box.edit_config(lambda c: [repo.update(blocker=True) for repo in c["repos"]])
            box.run(CYCLE)
            before = len(box.notifications())
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            os.chmod(box.state, 0o555)
            try:
                for _ in range(2):
                    box.run(CYCLE)
            finally:
                os.chmod(box.state, 0o755)
            self.assertEqual([n for n in box.notifications()[before:] if "Critical · watcher" in n], [])

    def test_a_missing_repo_is_a_repo_error(self):
        """Item: "Could not resolve to a Repository" was counted as GitHub down."""
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r.update(
                error="GraphQL: Could not resolve to a Repository with the name 'acme/web'. (repository)"))
            box.run(CYCLE)
            state = health(box)
            self.assertEqual((state["repos"]["web"]["kind"], state["repos"]["api"]["ok"]), ("repo", True))

    def test_the_guard_never_holds_over_your_own_finding(self):
        """Item: the guard posted its hold on top of the reviewer's own finding (and could dismiss it later)."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.repo("acme/web", lambda r: r["reviews"].update({
                "77": [{"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."}],
                "81": [{"id": 8101, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T09:00:00Z", "body": "While reviewing the footer I found a bug."},
                       {"id": 8102, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T13:00:00Z",
                        "body": "The branch conflicts with main (now b0b0b0b), so no checks have run on 0810000. "
                                "Rebase on main and push so they run."}]}))
            def fine_81(r):                                # #81 now merges clean and its checks ran on the latest main:
                r["prs"][2].update(mergeable="MERGEABLE")  # before, the guard released its hold here
                r["runs"]["0810000000000000000000000000000000000081"] = [
                    {"name": "test", "status": "completed", "conclusion": "success",
                     "html_url": "https://github.com/acme/web/actions/runs/81",
                     "pull_requests": [{"base": {"sha": "b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0"}}]}]
            box.repo("acme/web", fine_81)
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            # #77 is stale: one plain comment says so; #81 is fine now: its hold stays on top of the finding
            self.assertEqual([(m["method"], m["path"]) for m in box.mutations() if m["method"] != "AUTH"],
                             [("POST", "repos/acme/web/issues/77/comments")], "no hold, no release")
            dry = box.run(CYCLE, env={"DRY_RUN": "1"}).stdout
            self.assertIn("CHECKED web PR 77: skipped: your own change request 7701 blocks it: CI on old main "
                          "already noted in a comment at this head", dry)
            self.assertIn("CHECKED web PR 81: skipped: your own change request 8101 blocks it", dry)

    def test_a_note_instead_of_a_hold_once_per_push(self):
        """The maintainer: on a PR my own change request blocks, a plain comment says main is stale."""
        head, pushed = "0770000000000000000000000000000000000077", "0771000000000000000000000000000000000077"
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r["reviews"].update({"77": [
                {"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                 "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."}]}))
            posted = lambda: [m for m in box.mutations() if m["method"] != "AUTH" and "/77/" in m["path"]]
            box.run(CYCLE)
            self.assertEqual(posted(), [], "the guard is off in web: no note")
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            dry = box.run(CYCLE, env={"DRY_RUN": "1"}).stdout
            self.assertIn("WOULD web PR 77: comment: Checks ran against main@c0c0c0c; main is now b0b0b0b.", dry)
            self.assertEqual(posted(), [], "a dry run posts nothing")
            box.run(CYCLE)
            self.assertEqual([(m["method"], m["path"]) for m in posted()],
                             [("POST", "repos/acme/web/issues/77/comments")], "one comment, no review, no dismissal")
            body = posted()[0]["input"]["body"]
            self.assertTrue(body.startswith("Checks ran against main@c0c0c0c; main is now b0b0b0b. "
                                            "Rebase on main and push so they run again."), body)
            self.assertTrue(body.endswith(f"<!-- pr-watch:stale-main {head} -->"), body)
            self.assertFalse([n for n in box.notifications() if any("web #77" in part for part in n)], "not a block")
            self.assertIn("web PR 77: comment: Checks ran against main@c0c0c0c", box.state_file("actions.log"))
            self.assertEqual(comment_reads(box), {"web#77"}, "comments are read only where a note is due")
            box.run(CYCLE)
            box.repo("acme/web", lambda r: r.update(main_sha="d0" * 20))   # main moves again, no push
            box.run(CYCLE)
            self.assertEqual(len(posted()), 1, "once per push")
            box.repo("acme/web", lambda r: r["issue_comments"].update({    # 100 other comments before the note
                "77": [{"id": 6000 + i, "user": {"login": "lena"}, "created_at": "2026-01-01T08:00:00Z",
                        "body": f"Comment {i}."} for i in range(100)] + r["issue_comments"]["77"]}))
            box.run(CYCLE)
            self.assertEqual(len(posted()), 1, "the note is found on the second page of comments")
            def push(r):
                r["prs"][0]["headRefOid"] = pushed
                r["runs"][pushed] = [dict(r["runs"][head][0], html_url="https://github.com/acme/web/actions/runs/78")]
            box.repo("acme/web", push)
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual([m["path"] for m in posted()], ["repos/acme/web/issues/77/comments"] * 2,
                             "one more after a push")
            self.assertTrue(posted()[1]["input"]["body"].endswith(f"<!-- pr-watch:stale-main {pushed} -->"))
            self.assertIn("main is now d0d0d0d", posted()[1]["input"]["body"])
            self.assertEqual(box.unhandled(), [])

    def test_a_comment_of_yours_resolved_by_someone_else_needs_a_pass(self):
        """Item: the author overruled a finding by resolving its thread, and nothing said so. web is on a second
        host here, and your threads come after 100 of anna's (the second page)."""
        head = "0770000000000000000000000000000000000077"

        def thread(number, path, author="octo-reviewer"):
            return {"id": f"PRRT_{number}", "path": path, "isResolved": False, "resolvedBy": None,
                    "comments": {"nodes": [{"author": {"login": author}}]}}

        def resolve(*who):                                 # (thread number, login) pairs; None: a deleted account
            def change(r):
                for thread_ in r["review_threads"]["77"]:
                    for number, login in who:
                        if thread_["id"] == f"PRRT_{number}":
                            thread_.update(isResolved=True, resolvedBy={"login": login} if login else None)
            return change

        def setup(r):
            r["host"] = "git.example.com"
            r["reviews"]["77"] = [{"id": 7702, "user": {"login": "octo-reviewer"}, "state": "COMMENTED",
                                   "submitted_at": "2026-01-01T09:00:00Z", "body": "Four notes inline."}]
            r["review_threads"] = {"77": [thread(900 + i, "docs/intro.md", "anna") for i in range(100)]
                                   + [thread(1, "src/checkout.py"), thread(2, "src/cart.py"), thread(3, "src/pay.py"),
                                      thread(4, "src/tax.py"), thread(5, "src/old.py"), thread(6, "src/ship.py")]}
        with Sandbox() as box:
            box.hosts(lambda h: h.update({"git.example.com": dict(h["github.com"], extra_repos=[])}))
            box.edit_config(lambda c: c["repos"][1].update(host="git.example.com"))
            box.repo("acme/web", setup)
            box.repo("acme/web", resolve((5, "octo-reviewer")))
            events = lambda: [line for line in box.state_file("events.log").splitlines() if " web PR 77 " in line]
            queries = lambda: [call for call in box.calls() if call["args"][:2] == ["api", "graphql"]
                               and "name=web" in call["args"]]
            box.run(CYCLE)
            self.assertEqual(events(), [], "a mark from before: the threads of now are its baseline")
            self.assertEqual(json.loads(box.state_file("review/web.json"))["77"]["threads"],
                             {"open": 5, "resolved": ["PRRT_5"]})
            box.repo("acme/web", resolve((1, "lena"), (900, "lena")))     # anna's thread is not yours
            box.run(CYCLE)
            self.assertTrue(events()[-1].endswith(" web PR 77 (320 lines): lena resolved your comment on "
                                                  "src/checkout.py · review: auto"), events())
            note = next(n for n in box.notifications() if "web #77: lena resolved your comment on src/checkout.py" in n)
            self.assertEqual(note[note.index("-open") + 1], "https://git.example.com/acme/web/pull/77")
            self.assertEqual({call["host"] for call in queries()}, {"git.example.com"})
            box.run(WATCH + ["mark", "web", "77", head])
            self.assertEqual(box.run(WATCH + ["check", "web"]).stdout, "", "marked: seen")
            box.repo("acme/web", resolve((2, "octo-reviewer"), (3, None)))    # yours does not count
            box.run(CYCLE)
            self.assertTrue(events()[-1].endswith(" web PR 77 (320 lines): someone resolved your comment on "
                                                  "src/pay.py · review: auto"), events())
            box.repo("acme/web", resolve((4, "mia")))
            box.run(CYCLE)
            self.assertTrue(events()[-1].endswith(" web PR 77 (320 lines): mia, someone resolved 2 of your comments"
                                                  " · review: auto"), events())
            reported, noted = len(events()), len(box.notifications())
            box.repo("acme/web", resolve((6, "mia")))
            box.run(CYCLE)
            self.assertEqual((len(events()), len(box.notifications())), (reported, noted),
                             "one more resolved by the same people is not news, as a second reply is not")
            self.assertEqual(box.run(WATCH + ["check", "web"]).stdout,
                             "PR 77 (320 lines): mia, someone resolved 3 of your comments\n", "the card counts all")
            box.run(WATCH + ["mark", "web", "77", head])
            asked = len(queries())
            box.run(CYCLE)
            self.assertEqual(len(queries()), asked, "none of yours open, no review since the mark: GitHub not asked")
            self.assertFalse([call for call in box.calls() if "number=81" in call["args"]], "no review of yours on #81")
            self.assertEqual(box.unhandled(), [])

    def test_a_failing_thread_query_hides_nothing_else(self):
        """Item: GraphQL has its own rate limit. When only it fails, the other PRs still report and the pass is
        still marked; the threads are read again at the next check."""
        head = "0770000000000000000000000000000000000077"

        def setup(r):
            r["reviews"]["77"] = [{"id": 7702, "user": {"login": "octo-reviewer"}, "state": "COMMENTED",
                                   "submitted_at": "2026-01-01T09:00:00Z", "body": "Notes inline."}]
            r["review_threads"] = {"77": [{"id": "PRRT_1", "path": "src/a.py", "isResolved": True,
                                           "resolvedBy": {"login": "lena"},
                                           "comments": {"nodes": [{"author": {"login": "octo-reviewer"}}]}}]}
            r["graphql_error"] = "gh: API rate limit exceeded for user ID 1. (HTTP 403)"
            next(pr for pr in r["prs"] if pr["number"] == 80)["headRefOid"] = "0808080808080808080808080808080808080808"
        with Sandbox() as box:
            box.repo("acme/web", setup)
            marks = lambda: json.loads(box.state_file("review/web.json"))["77"]
            check = box.run(WATCH + ["check", "web"])
            self.assertEqual((check.returncode, check.stdout), (0, "PR 80 (52 lines): pushed 0800000 -> 0808080\n"))
            self.assertIn("web PR 77: review threads not read: gh api graphql: gh: API rate limit exceeded", check.stderr)
            self.assertNotIn("threads", marks(), "no baseline from a failed read")
            alone = box.run(WATCH + ["check", "web", "80"])   # Review now: its PR alone, the others not read
            self.assertEqual((alone.returncode, alone.stdout, alone.stderr),
                             (0, "PR 80 (52 lines): pushed 0800000 -> 0808080\n", ""))
            before = marks()["at"]
            done = box.run(WATCH + ["mark", "web", "77", head])
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertIn("review threads not read", done.stderr)
            self.assertNotEqual(marks()["at"], before, "the pass is marked")
            self.assertNotIn("threads", marks())
            [record] = errors(box).values()
            self.assertEqual((record["message"], record["severity"], record["count"], record["link"]),
                             ("web PR 77: review threads not read: gh api graphql: gh: API rate limit exceeded for user "
                              "ID 1. (HTTP 403)", "warning", 2, "https://github.com/acme/web/pull/77"))
            box.repo("acme/web", lambda r: r.pop("graphql_error"))
            self.assertEqual(box.run(WATCH + ["check", "web"]).stdout, "PR 80 (52 lines): pushed 0800000 -> 0808080\n")
            self.assertEqual(marks()["threads"], {"open": 0, "resolved": ["PRRT_1"]}, "the baseline")

    def test_first_look_reviews_nothing_by_itself(self):
        with Sandbox() as box:
            os.remove(os.path.join(box.state, ".reported.json"))       # a fresh install: nothing seen yet
            shutil.rmtree(os.path.join(box.state, "review"))
            before = len(box.state_file("events.log").splitlines())
            box.run(CYCLE)
            events = box.state_file("events.log").splitlines()[before:]
            self.assertEqual(len(events), 7, events)
            self.assertTrue(all(line.endswith("review: notify only (first look)") for line in events), events)
            self.assertEqual(box.state_file("review-count.json"), "")
            counts = [n for n in box.notifications() if any("open PRs to review" in part for part in n)]
            self.assertEqual(len(counts), 2, "one count per repo, not one per PR")
            box.repo("acme/api", lambda r: r["prs"].append({"number": 220, "title": "Later", "author": {"login": "mia"},
                                                              "headRefOid": "2" * 40, "additions": 5, "deletions": 1}))
            box.run(CYCLE)
            self.assertTrue(box.state_file("events.log").rstrip().endswith("api PR 220 (6 lines): new PR by mia: Later · review: auto"))
            self.assertEqual(json.loads(box.state_file("review-count.json")).popitem()[1], 1)


FINISHED = ("### \U0001F7E2 reviewed: all 6 steps done\n\n\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\n\n"
            "| | Step | What it does | State |\n|---|---|---|---|\n\nFinished 10:40 UTC.")


def web(box):
    """The web repo's fixture as the fake gh keeps it now."""
    with open(os.path.join(box.fake, "fixtures", "repos", "acme__web.json")) as found:
        return json.load(found)


def folded(box):
    """The GraphQL ids folded away (minimizeComment), in order."""
    return [m["fields"]["id"] for m in box.mutations()
            if m["path"] == "graphql" and "minimizeComment" in m["fields"]["query"]]


STALE_77 = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."
HEAD_77, PUSHED_77 = "0770000000000000000000000000000000000077", "0771000000000000000000000000000000000077"
MAIN, OLD_MAIN = "b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0", "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0"


def run_on(base):
    return [{"name": "test", "status": "completed", "conclusion": "success",
             "html_url": "https://github.com/acme/web/actions/runs/1", "pull_requests": [{"base": {"sha": base}}]}]


class StaleMessages(unittest.TestCase):
    """The maintainer: "stale messages, like the progress in lock, or stale main, are not hidden", and "can't have old
    locks hanging around". What the guard released, or no longer holds, folds away at once; one hold at a time."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))

    def mine(self, number):
        """octo-reviewer's reviews on one web PR: [(id, state, minimized, body start)]."""
        return [(r["id"], r["state"], bool(r.get("minimized")), r["body"][:30])
                for r in web(self.box)["reviews"].get(str(number), []) if r["user"]["login"] == "octo-reviewer"]

    def test_a_released_hold_folds_away_and_a_standing_one_stays(self):
        self.box.repo("acme/web", lambda r: r["runs"].update({"0800000000000000000000000000000000000080": run_on(MAIN)}))
        result = self.box.run(CYCLE)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.mine(80), [(8002, "DISMISSED", True, STALE_77[:30])], "released and folded at once")
        self.assertEqual(folded(self.box), ["PRR_8002"], "the new holds on #77 and #81 stay shown")
        self.assertEqual([state for _, state, _, _ in self.mine(77) + self.mine(81)], ["CHANGES_REQUESTED"] * 2)
        self.assertEqual(self.box.unhandled(), [])

    def test_a_second_copy_of_a_standing_hold_goes(self):
        self.box.repo("acme/web", lambda r: r["reviews"]["80"].insert(1, dict(r["reviews"]["80"][1], id=7999,
                                                                              submitted_at="2026-01-01T09:00:00Z")))
        self.box.run(CYCLE)
        self.assertEqual(self.mine(80), [(7999, "DISMISSED", True, STALE_77[:30]),
                                         (8002, "CHANGES_REQUESTED", False, STALE_77[:30])], "one hold at a time")
        self.assertEqual(folded(self.box), ["PRR_7999"])

    def test_a_rebase_after_a_conflict_hold_swaps_it_for_one_hold_that_waits_for_the_checks(self):
        self.box.run(CYCLE)
        [(conflict, _, _, words)] = self.mine(81)
        self.assertTrue(words.startswith("The branch conflicts"))
        pushed = "0811000000000000000000000000000000000081"
        self.box.repo("acme/web", lambda r: r["prs"][2].update(headRefOid=pushed, mergeable="MERGEABLE"))
        self.box.run(CYCLE)
        [old, new] = self.mine(81)
        self.assertEqual(old, (conflict, "DISMISSED", True, words), "released and folded in the same cycle")
        self.assertEqual(new[1:3], ("CHANGES_REQUESTED", False))
        body = web(self.box)["reviews"]["81"][-1]["body"]
        self.assertEqual(body, "Checks have not run on 0811000 against main@b0b0b0b yet. The hold goes once they have.")
        self.assertTrue(any("web #81 held: checks not run on the latest main yet" in n for n in self.box.notifications()))
        self.box.run(CYCLE)
        self.assertEqual(len(self.mine(81)), 2, "one hold at a time, not posted again")
        self.box.repo("acme/web", lambda r: r["runs"].update({pushed: run_on(MAIN)}))
        self.box.run(CYCLE)
        self.assertEqual([(state, shown) for _, state, shown, _ in self.mine(81)], [("DISMISSED", True)] * 2,
                         "its checks ran on the latest main: nothing left, nothing shown")

    def test_a_hold_posted_meanwhile_is_not_posted_again(self):
        """Seen: the same hold posted twice in the same second. The reviews are read again right before posting."""
        other = {"id": 7790, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                 "submitted_at": "2026-01-01T09:00:00Z", "body": STALE_77}
        # the cycle reads #77's reviews for the watch step, then for the guard; the third read is the one right
        # before posting: another poster's hold lands just before it
        self.box.repo("acme/web", lambda r: r.update(later_reviews={"77": {"read": 3, "reviews": [other]}}))
        result = self.box.run(CYCLE)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.mine(77), [(7790, "CHANGES_REQUESTED", False, STALE_77[:30])], "one hold")
        self.assertNotIn("repos/acme/web/pulls/77/reviews", [m["path"] for m in self.box.mutations()])
        self.assertIn("repos/acme/web/pulls/81/reviews", [m["path"] for m in self.box.mutations()])

    def test_the_guard_note_folds_away_once_it_no_longer_holds(self):
        """After a push, and after checks on the latest main; never someone else's comment or review."""
        def setup(r):
            r["reviews"]["77"] = [
                {"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                 "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."},
                {"id": 7702, "user": {"login": "anna"}, "state": "DISMISSED", "submitted_at": "2026-01-01T09:00:00Z",
                 "body": STALE_77}]
            r["issue_comments"]["77"] = [{"id": 4001, "user": {"login": "anna"}, "created_at": "2026-01-01T09:00:00Z",
                                          "body": f"> quoted\n<!-- pr-watch:stale-main {HEAD_77} -->"}]
        self.box.repo("acme/web", setup)
        self.box.run(CYCLE)
        notes = [c for c in web(self.box)["issue_comments"]["77"] if c["user"]["login"] == "octo-reviewer"]
        self.assertEqual(len(notes), 1)
        self.box.run(CYCLE)
        self.assertEqual(folded(self.box), [], "it still holds: it stays")
        self.box.repo("acme/web", lambda r: (r["prs"][0].update(headRefOid=PUSHED_77),
                                             r["runs"].update({PUSHED_77: run_on(OLD_MAIN)})))
        self.box.run(CYCLE)
        self.assertEqual(folded(self.box), [f"IC_{notes[0]['id']}"], "a push came after it")
        now = [c for c in web(self.box)["issue_comments"]["77"] if c["user"]["login"] == "octo-reviewer"]
        self.assertEqual(len(now), 2, "a new note at the new head, still stale")
        self.box.repo("acme/web", lambda r: r["runs"].update({PUSHED_77: run_on(MAIN)}))
        self.box.run(CYCLE)
        self.assertEqual(folded(self.box), [f"IC_{notes[0]['id']}", f"IC_{now[1]['id']}"], "checks on the latest main")
        self.box.run(CYCLE)
        self.assertEqual(len(folded(self.box)), 2, "once")
        self.assertFalse(web(self.box)["issue_comments"]["77"][0].get("minimized"), "anna's comment is hers")
        self.assertFalse(web(self.box)["reviews"]["77"][1].get("minimized"), "and so is her review")
        self.assertIn("web PR 77: folded away the guard's old note (a push came after it)", self.box.state_file("actions.log"))


class Tidy(unittest.TestCase):
    """The sweep: once after an update, and `watch-prs.py tidy <repo>`: only pr-watch's own, only what no longer holds."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)

        def review(id_, state, body, login="octo-reviewer", **more):
            return dict({"id": id_, "user": {"login": login}, "state": state, "body": body,
                         "submitted_at": "2026-09-25T10:00:00Z"}, **more)

        def note(id_, head, login="octo-reviewer"):
            return {"id": id_, "user": {"login": login}, "created_at": "2026-09-25T10:00:00Z",
                    "body": f"{STALE_77}\n\n<!-- pr-watch:stale-main {head} -->"}
        self.box.repo("acme/web", lambda r: (r["reviews"].update({"77": [
            review(1, "DISMISSED", STALE_77),                                  # a released hold: folds
            review(2, "DISMISSED", "reviewing: starting."),                    # a released lock: folds
            review(3, "DISMISSED", STALE_77, login="anna"),                    # someone else's
            review(4, "DISMISSED", "Please add a test."),                      # a finding
            review(5, "DISMISSED", STALE_77, minimized=True),                  # folded already
            review(6, "CHANGES_REQUESTED", STALE_77)]}),                       # a hold that stands
            r["issue_comments"].update({"77": [
                note(11, "0" * 40),                                            # an older head: folds
                note(12, HEAD_77),                                             # this head, still stale: stays
                note(13, "0" * 40, login="anna"),                              # someone else's
                {"id": 14, "user": {"login": "octo-reviewer"}, "created_at": "2026-09-25T10:00:00Z",
                 "body": "Thanks, looks good."}]})))                           # a comment of yours, not the guard's

    def test_the_sweep_folds_only_what_of_pr_watch_no_longer_holds(self):
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout),
                         (0, "web PR 77: folded away 1 released hold, 1 released lock, 1 old note\n"), tidy.stderr)
        self.assertEqual(folded(self.box), ["PRR_1", "PRR_2", "IC_11"])
        self.box.repo("acme/web", lambda r: r["runs"].update({HEAD_77: run_on(MAIN)}))
        again = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((again.stdout, folded(self.box)[3:]), ("web PR 77: folded away 1 old note\n", ["IC_12"]),
                         "its checks ran on the latest main: the note no longer holds")
        self.assertEqual(self.box.run(WATCH + ["tidy", "web"]).stdout, "nothing to fold away on web\n")

    def test_the_latest_finished_lock_stays_shown_and_older_ones_fold(self):
        """The finished lock is the record of what the review did: only the latest pass's stays shown. An older
        finished one, and a stopped pass's lock (it never says "reviewed:"), fold away; one still standing never."""
        done = "### \U0001F7E2 reviewed: all 6 steps done · Finished 10:40 UTC\n\n<details>…</details>"

        def review(id_, state, body):
            return {"id": id_, "user": {"login": "octo-reviewer"}, "state": state, "body": body,
                    "submitted_at": "2026-09-25T10:00:00Z"}
        self.box.repo("acme/web", lambda r: (r["reviews"].update({"77": [
            review(21, "DISMISSED", done),                                     # an older pass: folds
            review(22, "DISMISSED", "### \U0001F7E1 reviewing: step 3 of 6, Code"),   # a stopped pass: folds
            review(23, "DISMISSED", done)]}), r["issue_comments"].update({"77": []})))  # the latest: stays
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout), (0, "web PR 77: folded away 2 released locks\n"), tidy.stderr)
        self.assertEqual(folded(self.box), ["PRR_21", "PRR_22"])
        self.box.repo("acme/web", lambda r: r["reviews"]["77"].append(review(24, "CHANGES_REQUESTED", done)))
        self.assertEqual(self.box.run(WATCH + ["tidy", "web"]).stdout, "web PR 77: folded away 1 released lock\n",
                         "a newer pass pushed its finished body: the one before it folds, the new one holds the merge")
        self.assertEqual(folded(self.box), ["PRR_21", "PRR_22", "PRR_23"])
        self.assertEqual(self.box.unhandled(), [])

    def test_nothing_while_gh_posts_as_someone_else_and_a_failure_goes_to_errors(self):
        self.box.hosts(lambda h: h["github.com"].update(login="someone-else"))
        other = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((other.returncode, other.stderr, folded(self.box)),
                         (1, "nothing folded away: gh is logged in as someone-else, not octo-reviewer: nothing folded "
                             "away on github.com\n", []))
        self.box.hosts(lambda h: h["github.com"].update(login="octo-reviewer"))
        self.box.repo("acme/web", lambda r: r.update(graphql_error="gh: Server Error (HTTP 502)"))
        failed = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual(failed.returncode, 1)
        self.assertIn("not folded away: PR 77: gh api graphql: gh: Server Error (HTTP 502)", failed.stdout)
        [record] = errors(self.box).values()               # one record for the three PRs, the last one's link
        self.assertEqual((record["source"], record["count"], record["message"], record["link"]),
                         ("Stale-main guard", 3, "web PR 81: stale guard messages not folded away: gh api graphql: gh: "
                          "Server Error (HTTP 502)", "https://github.com/acme/web/pull/81"))

    def test_the_watcher_sweeps_once_after_an_update(self):
        os.remove(os.path.join(self.box.state, ".pr-watchd.tidied"))
        self.box.run(CYCLE)
        self.assertEqual(folded(self.box), ["PRR_1", "PRR_2", "IC_11"], "the guard is off in web: the sweep still runs")
        self.assertIn("web PR 77: folded away 1 released hold, 1 released lock, 1 old note",
                      self.box.state_file("actions.log"))
        self.assertEqual(json.loads(self.box.state_file(".pr-watchd.tidied")), {"round": "1", "left": []})
        queries = lambda: [c for c in self.box.calls() if c["args"][:2] == ["api", "graphql"]]
        before = len(queries())
        self.box.repo("acme/web", lambda r: r["reviews"]["77"].append(
            {"id": 7, "user": {"login": "octo-reviewer"}, "state": "DISMISSED", "body": STALE_77,
             "submitted_at": "2026-09-25T11:00:00Z"}))
        self.box.run(CYCLE)
        self.assertEqual(len(queries()), before, "once")


class PassSteps(unittest.TestCase):
    """watch-prs.py release, hide, resolve and threads: a pass's GraphQL steps as one plain command each, and the
    safety net at the end of every pass. Seen live: a background session's own fold step was refused (don't-ask
    mode), and its finished lock stayed on the PR in full."""

    def setUp(self):
        self.box = Sandbox(seed=False)
        self.addCleanup(self.box.close)

        def review(id_, state, body, login="octo-reviewer", **more):
            return dict({"id": id_, "user": {"login": login}, "state": state, "body": body,
                         "submitted_at": "2026-09-25T10:00:00Z"}, **more)
        self.box.repo("acme/api", lambda data: data["reviews"].update({"215": [
            review(1, "DISMISSED", FINISHED),                                         # the latest finished lock: stays
            review(2, "CHANGES_REQUESTED", "### \U0001F7E1 reviewing: step 2 of 6, Ticket"),   # a lock that holds
            review(3, "DISMISSED", "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push "
                                   "so they run again."),                             # a hold of the guard
            review(4, "DISMISSED", "The header overlaps the menu. Please add a test."),   # a finding
            review(5, "DISMISSED", FINISHED, login="anna"),                           # someone else's
            review(6, "DISMISSED", "reviewing: starting.", minimized=True),           # folded already
            review(7, "DISMISSED", "reviewing: starting.", node_id="PRR_kwDOseven"),  # a stopped pass's lock
        ]}))

    def folded(self):
        return [m["fields"]["id"] for m in self.box.mutations()
                if m["path"] == "graphql" and "minimizeComment" in m["fields"]["query"]]

    def test_the_end_of_a_pass_folds_away_what_no_longer_holds_but_the_latest_finished_lock(self):
        release = self.box.run(WATCH + ["release", "api", "215", "session-a"])
        self.assertEqual((release.returncode, release.stdout),
                         (0, "nothing to release on api PR 215\nfolded away 2 released locks or holds on api PR 215\n"),
                         release.stderr)
        self.assertEqual(self.folded(), ["PRR_3", "PRR_kwDOseven"], "the guard's released hold too; the latest "
                                                                     "finished lock stays shown: what the review did")
        again = self.box.run(WATCH + ["release", "api", "215", "session-a"])
        self.assertEqual((again.stdout, len(self.folded())), ("nothing to release on api PR 215\n", 2), "folded once")
        self.assertEqual((errors(self.box) if self.box.state_file("errors.log") else {}, self.box.unhandled()), ({}, []))

    def test_nothing_is_folded_while_gh_posts_as_someone_else_and_a_failure_never_stops_the_release(self):
        self.box.hosts(lambda h: h["github.com"].update(login="someone-else"))
        other = self.box.run(WATCH + ["release", "api", "215", "session-a"])
        self.assertEqual((other.returncode, other.stdout.splitlines()[-1], self.folded()),
                         (0, "lock not folded away: gh is logged in as someone-else, not octo-reviewer: nothing "
                             "folded away on github.com", []))
        self.box.hosts(lambda h: h["github.com"].update(login="octo-reviewer"))
        self.box.repo("acme/api", lambda data: data.update(graphql_error="gh: API rate limit exceeded (HTTP 403)"))
        failed = self.box.run(WATCH + ["release", "api", "215", "session-a"])
        self.assertEqual((failed.returncode, self.folded()), (0, []), failed.stderr)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["severity"], record["message"], record["link"]),
                         ("review passes", "warning", "api PR 215: finished review lock not folded away: gh api graphql: "
                          "gh: API rate limit exceeded (HTTP 403)", "https://github.com/acme/api/pull/215"))
        self.assertIn("Hide → Outdated", record["fixHint"])

    def test_hide_resolve_and_threads(self):
        def threads(data):
            data["review_threads"] = {"215": [
                {"id": "PRRT_1", "isResolved": False, "isOutdated": True, "resolvedBy": None, "path": "src/app.py",
                 "line": 31, "comments": {"nodes": [
                     {"databaseId": 7011, "author": {"login": "octo-reviewer"},
                      "body": "The reminder is read first.\n\nExpected: send first."},
                     {"databaseId": 7012, "author": {"login": "lena"}, "body": "done"}]}},
                {"id": "PRRT_2", "isResolved": True, "resolvedBy": {"login": "lena"}, "path": "README.md", "line": 3,
                 "comments": {"nodes": [{"databaseId": 7013, "author": {"login": "octo-reviewer"}, "body": "Typo."}]}}]}
        self.box.repo("acme/api", threads)
        hide = self.box.run(WATCH + ["hide", "api", "215", "4"])
        self.assertEqual((hide.returncode, hide.stdout, self.folded()),
                         (0, "folded away review 4 on api PR 215\n", ["PRR_4"]))
        missing = self.box.run(WATCH + ["hide", "api", "215", "99"])
        self.assertEqual((missing.returncode, missing.stderr),
                         (1, "hide failed: gh api repos/acme/api/pulls/215/reviews/99: gh: Not Found (HTTP 404)\n"))
        listed = self.box.run(WATCH + ["threads", "api", "215"])
        self.assertEqual(listed.stdout, "PRRT_1 open outdated src/app.py:31 comment 7011\n"
                                        "  octo-reviewer: The reminder is read first. Expected: send first.\n"
                                        "  lena: done\n"
                                        "PRRT_2 resolved by lena README.md:3 comment 7013\n"
                                        "  octo-reviewer: Typo.\n")
        resolved = self.box.run(WATCH + ["resolve", "api", "PRRT_1"])
        self.assertEqual((resolved.returncode, resolved.stdout), (0, "resolved thread PRRT_1 on api\n"))
        self.assertTrue(self.box.run(WATCH + ["threads", "api", "215"]).stdout.startswith(
            "PRRT_1 resolved by octo-reviewer outdated src/app.py:31"))
        self.assertEqual(self.box.run(WATCH + ["threads", "api", "209"]).stdout, "no review threads on api PR 209\n")
        for wrong in (["hide", "api", "215"], ["hide", "api", "x", "4"], ["resolve", "api"], ["threads", "api", "PRRT_1"]):
            self.assertTrue(self.box.run(WATCH + wrong).stderr.startswith("usage: watch-prs.py "), wrong)
        self.assertEqual(self.box.unhandled(), [])


class Schedule(unittest.TestCase):
    """The LaunchAgent starts the watcher every 10 s (PR_WATCH_TICK=1, as its plist sets it); such a start checks
    only check_interval (60 s here) after the end of the last check, or when Check now asked. On the test clock: a
    file PR_WATCH_NOW names, which the fake gh moves on while a check runs when FAKE_GH_SLOW asks it to."""
    T0 = datetime(2026, 9, 28, 10, 0, tzinfo=timezone.utc)

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.clock = os.path.join(self.box.home, "clock")
        self.at(0)

    def at(self, seconds):
        """The test clock, `seconds` after T0."""
        with open(self.clock, "w") as out:
            out.write((self.T0 + timedelta(seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%SZ"))

    def since(self, name):
        """Seconds from T0 to one of the watcher's marks; None when it has none."""
        stamp = self.box.state_file(name).strip()
        return (datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc) - self.T0).total_seconds() \
            if stamp else None

    def tick(self, **env):
        """One start of the LaunchAgent. Returns how many gh calls it made."""
        calls = len(self.box.calls())
        started = self.box.run(CYCLE, env=dict({"PR_WATCH_TICK": "1", "PR_WATCH_NOW": self.clock}, **env))
        self.assertEqual(started.returncode, 0, started.stderr)
        return len(self.box.calls()) - calls

    def test_a_start_checks_only_an_interval_after_the_last_check_ended(self):
        self.assertGreater(self.tick(), 0, "no check yet: the first start checks")
        self.assertEqual(self.since(".pr-watchd.done"), 0)
        started = self.box.state_file(".pr-watchd.last")
        self.at(59)
        self.assertEqual(self.tick(), 0, "59 s after its end: nothing, not a gh call")
        self.assertEqual((self.box.state_file(".pr-watchd.last"), self.since(".pr-watchd.done")), (started, 0))
        self.at(60)
        self.assertGreater(self.tick(), 0)
        self.assertEqual(self.since(".pr-watchd.done"), 60)
        self.box.edit_config(lambda c: c.update(check_interval=300))   # Settings: no reload, the next start reads it
        self.at(120)
        self.assertEqual(self.tick(), 0)
        self.at(360)
        self.assertGreater(self.tick(), 0)
        with open(os.path.join(self.box.state, ".pr-watchd.done"), "w") as out:   # the clock was set back an hour
            out.write((self.T0 + timedelta(seconds=360 + 3600)).strftime("%Y-%m-%dT%H:%M:%SZ"))
        self.assertGreater(self.tick(), 0, "an end in the future does not hold the checks back for an hour")

    def test_a_check_longer_than_the_interval_has_the_next_one_an_interval_after_its_end(self):
        """Started at T0 and slow (each gh call 10 s on the test clock), it ends well after the old next start
        (T0 + 60 s): the next check comes 60 s after its end, and the start at the old slot after it does nothing."""
        self.assertGreater(self.tick(FAKE_GH_SLOW="10"), 0)
        ended = self.since(".pr-watchd.done")
        self.assertGreater(ended, 120, "the check took more than two intervals")
        self.at(ended - ended % 60 + 60)                  # the old slot right after its end (T0 + 180 s, ...)
        self.assertEqual(self.tick(), 0)
        self.at(ended + 59)
        self.assertEqual(self.tick(), 0)
        self.at(ended + 60)
        self.assertGreater(self.tick(), 0)

    def test_two_starts_never_both_check_and_check_now_during_one_runs_right_after_it(self):
        """A check runs (it holds .pr-watchd.lock): a start that would check leaves it alone, and Check now's flag waits
        for the start after that check, which checks although the interval has not passed."""
        self.tick()
        flag = os.path.join(self.box.state, ".pr-watchd.check-now")
        with open(os.path.join(self.box.state, ".pr-watchd.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)              # a check runs
            self.at(70)
            self.assertEqual(self.tick(), 0, "due, but a check runs: none at the same time")
            open(flag, "w").close()                       # Check now pressed meanwhile
            self.assertEqual(self.tick(), 0)
            self.assertTrue(os.path.exists(flag), "the flag waits")
            with open(os.path.join(self.box.state, ".pr-watchd.done"), "w") as out:
                out.write((self.T0 + timedelta(seconds=74)).strftime("%Y-%m-%dT%H:%M:%SZ"))   # that check ends
        self.at(75)
        self.assertGreater(self.tick(), 0, "the start right after that check (it ended 1 s ago) takes the flag")
        self.assertFalse(os.path.exists(flag))
        self.at(80)
        self.assertEqual(self.tick(), 0, "taken: the next check an interval after this one")

    def test_check_now_pressed_during_a_check_has_it_check_again_right_after(self):
        """launchd starts no second copy of a job that runs, and in Manual the next start is 5 min away: the start that
        checks finds Check now's flag again at its end and checks once more, at once. Each check asks gh once who it
        is logged in as: two such calls, two checks."""
        self.box.edit_config(lambda c: c.update(check_interval=0))
        flag, gate = os.path.join(self.box.state, ".pr-watchd.check-now"), os.path.join(self.box.home, "gate")
        open(flag, "w").close()                           # Check now: this start checks
        open(gate, "w").close()                           # and waits at its first gh call
        env = dict(self.box.env, PR_WATCH_TICK="1", PR_WATCH_NOW=self.clock, FAKE_GH_GATE=gate)
        start = subprocess.Popen(CYCLE, cwd=REPO, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(start.kill)
        self.assertTrue(self.box.wait_for(self.box.calls), "the check runs")
        self.assertFalse(os.path.exists(flag), "taken by it")
        open(flag, "w").close()                           # Check now pressed during it
        os.remove(gate)
        _, err = start.communicate(timeout=60)
        self.assertEqual(start.returncode, 0, err)
        self.assertFalse(os.path.exists(flag), "taken by the check right after")
        self.assertEqual(len([call for call in self.box.calls() if call["args"][:2] == ["api", "user"]]), 2)
        self.assertEqual(self.tick(), 0, "and no third one")

    def test_a_failed_check_counts_too(self):
        """A check that breaks (here health.json cannot be written) still marks its end: the next start is an interval
        later, not at the next tick."""
        os.makedirs(os.path.join(self.box.state, "health.json"))
        calls = len(self.box.calls())
        broken = self.box.run(CYCLE, env={"PR_WATCH_TICK": "1", "PR_WATCH_NOW": self.clock})
        self.assertNotEqual(broken.returncode, 0)
        self.assertGreater(len(self.box.calls()), calls)
        self.assertEqual(self.since(".pr-watchd.done"), 0)
        self.at(10)
        self.assertEqual(self.tick(), 0)

    def test_outside_the_working_hours_a_check_every_after_hours_interval(self):
        """Tokyo, working hours 08:00-19:00: T0 is 19:00 there, the hours start at T0 + 13 h. Outside them a check every
        after_hours_interval (1 h by default) and the update step alone between two; Off: none until the hours start,
        whose first check comes at once. Check now checks at night too; Manual keeps its rule."""
        self.box.edit_config(lambda c: c.update(working_hours={"from": "08:00", "to": "19:00"}))
        tokyo = {"TZ": "Asia/Tokyo"}
        self.assertGreater(self.tick(**tokyo), 0, "no check yet: the first start checks")
        self.at(60)
        self.assertEqual(self.tick(**tokyo), 0, "a minute later: nothing at night")
        self.assertEqual(self.since(".pr-watchd.update-step"), 60, "the update step alone, on its own schedule")
        self.at(3599)
        self.assertEqual(self.tick(**tokyo), 0)
        self.at(3600)
        self.assertGreater(self.tick(**tokyo), 0, "an hour after the last one")
        self.box.edit_config(lambda c: c.update(after_hours_interval=0))   # Off
        self.at(3600 * 3)
        self.assertEqual(self.tick(**tokyo), 0)
        open(os.path.join(self.box.state, ".pr-watchd.check-now"), "w").close()
        self.assertGreater(self.tick(**tokyo), 0, "Check now checks at night")
        self.at(13 * 3600 - 1)
        self.assertEqual(self.tick(**tokyo), 0, "07:59: still none")
        self.at(13 * 3600)
        self.assertGreater(self.tick(**tokyo), 0, "08:00: the first check of the hours, at once")
        self.at(13 * 3600 + 60)
        self.assertGreater(self.tick(**tokyo), 0, "then every check_interval")
        self.box.edit_config(lambda c: c.update(check_interval=0, after_hours_interval=3600))
        self.at(3600 * 20)                                # 03:00 the next night, in Manual
        self.assertEqual(self.tick(**tokyo), 0, "Manual: only Check now, day and night")
        self.assertEqual(self.since(".pr-watchd.update-step"), 3600 * 20)

    def test_manual_and_pause_keep_their_rules(self):
        """Manual: a start (launchd's every 5 min) runs the update step alone; one Check now asked for checks. Paused:
        the update step alone, every 5 min; a timed pause that ran out ends at the next start, which checks when due.
        A config.json that cannot be read, or whose check_interval is not a number: nothing, quietly (it would say so
        every 10 s)."""
        self.box.edit_config(lambda c: c.update(check_interval=0))
        self.assertEqual(self.tick(), 0)
        self.assertEqual((self.since(".pr-watchd.update-step"), self.box.state_file(".pr-watchd.done")), (0, ""))
        open(os.path.join(self.box.state, ".pr-watchd.check-now"), "w").close()
        self.assertGreater(self.tick(), 0)
        self.box.edit_config(lambda c: c.update(check_interval=60))
        until = (datetime.now(timezone.utc) + timedelta(hours=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(self.box.state, ".pr-watchd.paused"), "w") as out:
            json.dump({"since": "2026-01-01T10:00:00Z", "until": until}, out)
        self.at(600)
        self.assertEqual(self.tick(), 0)
        self.assertEqual(self.since(".pr-watchd.update-step"), 600)
        self.at(899)
        self.tick()
        self.assertEqual(self.since(".pr-watchd.update-step"), 600, "not again within 5 min")
        self.at(900)
        self.tick()
        self.assertEqual(self.since(".pr-watchd.update-step"), 900)
        with open(os.path.join(self.box.state, ".pr-watchd.paused"), "w") as out:
            json.dump({"since": "2026-01-01T10:00:00Z", "until": "2026-01-01T11:00:00Z"}, out)
        self.assertGreater(self.tick(), 0, "the pause ran out: checks again")
        self.assertIn("pr-watch resumed", self.box.state_file("events.log"))
        self.box.edit_config(lambda c: c.update(check_interval="1m"))   # written by hand
        quiet = self.box.run(CYCLE, env={"PR_WATCH_TICK": "1"})
        self.assertEqual((quiet.returncode, quiet.stdout, quiet.stderr), (0, "", ""))
        with open(self.box.config, "w") as out:
            out.write("{ broken")
        quiet = self.box.run(CYCLE, env={"PR_WATCH_TICK": "1"})
        self.assertEqual((quiet.returncode, quiet.stdout, quiet.stderr), (0, "", ""))
        self.assertIn("JSONDecodeError", self.box.run(CYCLE).stderr, "a run by hand says it")


if __name__ == "__main__":
    unittest.main()
