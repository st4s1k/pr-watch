"""One watcher cycle (bin/pr-watchd.py) at a time, in a sandbox with the fake gh."""
import fcntl
import json
import math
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
from sandbox import Sandbox, set_clock  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
CARDS_CHECKS = "statusCheckRollup"                     # in the cards' query of a PR's checks (bin/cardread.py), not the look's
TEAMMATES_READ = "comments(last: 100) { nodes { id databaseId url createdAt body isMinimized"   # bin/teamcomments/read.py
WATCH = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]


def health(box):
    return json.loads(box.state_file("health.json") or "{}")


def two_minutes_on():
    """The clock two minutes on: a pause begun now is a minute old, so its held record is written (a drop under a
    minute shows nothing, 2026-10-15). Later starts keep this clock: one that went back would read as a wake."""
    return {"PR_WATCH_NOW": (datetime.now(timezone.utc) + timedelta(minutes=2)).strftime("%Y-%m-%dT%H:%M:%SZ")}


def errors(box):
    """errors.log: {message: record}."""
    return {record["message"]: record for record in map(json.loads, box.state_file("errors.log").splitlines())}


class Watcher(unittest.TestCase):
    def test_a_stale_pr_gets_no_hold_also_with_an_old_blocker_key(self):
        """The Stale-main guard left pr-watch: the repo's own workflow says it. web #77 ran on an old main, #81
        conflicts; an old config's "blocker" changes nothing."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [], "nothing posted")
            self.assertEqual([n for n in box.notifications() if " held" in " ".join(n)], [])
            state = health(box)
            self.assertEqual(state["lastGoodAt"], state["finishedAt"])
            self.assertEqual((state["repos"]["api"]["prs"], state["repos"]["web"]["prs"]), (5, 3))
            self.assertEqual(box.unhandled(), [])

    def test_wrong_login_posts_nothing_and_logs_once(self):
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r["reviews"].setdefault("77", []).append(
                {"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED", "commit_id": "7" * 40,
                 "submitted_at": "2026-09-25T10:00:00Z", "body": STALE_77}))   # the old guard's hold: not released
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [])
            failures = [line for line in box.state_file("actions.log").splitlines() if "login failed" in line]
            self.assertEqual(len(failures), 2, "one line per repo, not one per cycle")
            self.assertIn("gh is logged in as other-user, not octo-reviewer", failures[0])
            self.assertEqual(health(box)["repos"]["web"]["failures"], 2)
            wrong = "web login failed: gh is logged in as other-user, not octo-reviewer: nothing posted on github.com"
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

    def test_outside_the_working_hours_nothing_notifies(self):
        with Sandbox() as box:
            def setup(config):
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
            self.assertEqual(box.notifications()[notes:], [], "no notification at night")
            self.assertEqual(box.state_file("review-count.json"), "", "nothing counted")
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

    def test_a_pause_from_before_counts_as_manual(self):
        """Pause is gone (Manual is the one way to stop the automatic checks): a pause an older version left counts
        as Manual at the watcher's starts, which then check no PR; Check now still checks. The dashboard, an update
        or Install make it Manual for good (they rewrite the plist too)."""
        with Sandbox() as box:
            pause = os.path.join(box.state, ".pr-watchd.paused")
            with open(pause, "w") as out:
                json.dump({"since": "2026-01-01T10:00:00Z", "until": None}, out)
            calls = len(box.calls())
            box.run(CYCLE)
            with open(box.config) as source:
                every = json.load(source)["check_interval"]
            self.assertEqual((len(box.calls()), box.state_file(".pr-watchd.last"), every, os.path.exists(pause)),
                             (calls, "", 60, True))
            open(os.path.join(box.state, ".pr-watchd.check-now"), "w").close()
            box.run(CYCLE)
            self.assertNotEqual(box.state_file(".pr-watchd.last"), "", "Check now checks in Manual")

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

    def test_a_timed_pause_from_before_that_ran_out_does_not_count(self):
        with Sandbox() as box:
            with open(os.path.join(box.state, ".pr-watchd.paused"), "w") as out:
                json.dump({"since": "2026-01-01T10:00:00Z", "until": "2026-01-01T11:00:00Z"}, out)
            box.run(CYCLE)
            self.assertNotEqual(box.state_file(".pr-watchd.last"), "", "not Manual: it checks")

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
            self.assertEqual(state["repos"]["api"]["kind"], "offline", "the first repo met it: PR Watch paused there")
            self.assertEqual(state["paused"]["waitingFor"], ["GitHub"])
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
            box.run(CYCLE)
            self.assertTrue(all(entry["ok"] for entry in health(box)["repos"].values()), health(box))
            before = len(box.calls())
            box.hosts(lambda h: h["github.com"].update(hang=4))
            began = time.monotonic()
            box.run(CYCLE, env={"PR_WATCH_PROBE_TIMEOUT": "1"})
            self.assertLess(time.monotonic() - began, 4, "one short wait, not one per call")
            self.assertEqual([call["args"][:2] for call in box.calls()[before:]], [["api", "user"]])
            state = health(box)
            self.assertEqual(sorted(state["repos"]), sorted(names), "the repos it did not read keep their last check")
            self.assertEqual((state["repos"]["api"]["kind"], state["repos"]["api"]["error"]),
                             ("offline", "gh api user: timed out after 1 s"))
            self.assertTrue(all(state["repos"][name]["ok"] for name in names[1:]), "not read: PR Watch paused at api")
            self.assertEqual(state["unreachable"], {"github.com": "gh api user: timed out after 1 s"})
            self.assertFalse(state.get("checking"), "the check ended")
            self.assertEqual(sorted(state["failing"]), ["api login", "api watch"])
            self.assertEqual(state["paused"]["waitingFor"], ["GitHub"])
            box.hosts(lambda h: h["github.com"].pop("hang"))
            box.run(CYCLE)
            state = health(box)
            self.assertTrue(all(entry["ok"] for entry in state["repos"].values()), state)
            self.assertEqual((state["unreachable"], state["failing"]), ({}, {}))

    def test_a_host_lost_during_the_check_is_given_up_on_from_then(self):
        """The host answers the first call, then stops: the repos that met it wait once each, the ones not started yet
        fail at once with its error (4 repos are read at a time: the 5th and 6th start after one of them failed)."""
        with Sandbox() as box:
            names = ("docs", "infra", "app", "wiki")
            for name in names:
                box.readable_repo(f"acme/{name}")
            box.edit_config(lambda c: c["repos"].extend({"repo": f"acme/{name}", "name": name} for name in names))
            box.run(CYCLE)
            before = len(box.calls())
            box.flaky({"match": "pr list", "times": 99, "error": "dial tcp 10.0.0.1:443: i/o timeout"})
            box.run(CYCLE, env={"PR_WATCH_BACKOFF": "0"})
            calls = [" ".join(call["args"]) for call in box.calls()[before:]]
            self.assertFalse([call for call in calls if "acme/app" in call or "acme/wiki" in call], calls)
            self.assertEqual(health(box)["repos"]["api"]["kind"], "offline")
            self.assertTrue(health(box)["paused"], "the others wait for the pause's end")
            self.assertIn("i/o timeout", health(box)["unreachable"]["github.com"])

    def test_a_host_lost_in_the_batch_read_fails_the_look_as_any_network_failure(self):
        """A repo's one query cannot reach the host: reading its PRs one by one would fail at once too, so the look
        fails with that error (the watcher then gives up on the host), not with a second one."""
        with Sandbox() as box:
            box.flaky({"match": "graphql", "times": 99, "error": "dial tcp 10.0.0.1:443: i/o timeout"})
            child = box.run(WATCH + ["check", "web"], env={"PR_WATCH_COUNT": "1", "PR_WATCH_GIVE_UP": "1"})
            self.assertEqual(child.returncode, 1)
            self.assertEqual(child.stderr.strip().splitlines()[-1], "RuntimeError: gh api graphql: dial tcp 10.0.0.1:443: i/o timeout")
            self.assertNotIn("reading PR by PR", child.stderr)

    def test_a_check_writes_the_cards_the_page_draws_each_repo_read_right_after_its_look(self):
        """One reader of GitHub (the maintainer: "isn't check reading github pr states?"): the check reads what every
        card shows and writes it whole (bin/cardread.py), with the look's reasons; a repo it cannot read keeps its last
        good cards, greyed "as of" them, while the other repos' cards are this check's."""
        with Sandbox() as box:
            box.run(CYCLE)
            cards = json.loads(box.state_file("dashboard-cards.json"))
            self.assertEqual(sorted(cards["repos"]), ["api", "web"])
            api = cards["repos"]["api"]
            self.assertEqual((sorted(p["number"] for p in api["prs"]), [p["number"] for p in api["mine"]]),
                             ([203, 209, 212, 214, 215], [199]))
            looked = box.run(WATCH + ["check", "api"]).stdout.splitlines()
            self.assertEqual(sorted(p["number"] for p in api["prs"] if p["waitingForReview"]),
                             sorted(int(line.split()[1]) for line in looked if line.startswith("PR ")), "the look's lines")
            self.assertTrue({"api cards", "web cards"}.isdisjoint(health(box)["failing"]), health(box)["failing"])
            box.repo("acme/web", lambda r: r.update(error="gh: Not Found (HTTP 404)"))
            box.run(CYCLE)
            again = json.loads(box.state_file("dashboard-cards.json"))
            web = again["repos"]["web"]
            self.assertEqual((web["stale"], web["asOf"], web["errorKind"], len(web["prs"])),
                             (True, cards["repos"]["web"]["fetchedAt"], "repo", 3), "its last good cards")
            self.assertFalse(again["repos"]["api"]["stale"], "the other repo's cards are this check's")
            self.assertGreaterEqual(again["fetchedAt"], cards["fetchedAt"])
            self.assertEqual(oct(os.stat(os.path.join(box.state, "dashboard-cards.json")).st_mode & 0o777), "0o600")

    def test_a_check_writes_its_steps_and_each_pr_s_line(self):
        """The header's panel (bin/checksteps/): the check's four steps in the order it runs them, each with its
        seconds, and a line per PR of what changed since the check before (the maintainer, 2026-10-20, "lgtm")."""
        with Sandbox() as box:
            box.run(CYCLE)
            first = json.loads(box.state_file("check-steps.json"))
            self.assertEqual([(step["key"], step["state"]) for step in first["steps"]],
                             [("github", "done"), ("cards", "done"), ("act", "done"), ("jira", "skipped")])
            self.assertTrue(all(step["seconds"] >= 0 for step in first["steps"]))
            self.assertTrue(first["endedAt"])
            numbers = {(one["repo"], one["number"]) for one in first["prs"]}
            self.assertEqual({number for name, number in numbers if name == "api"}, {199, 203, 209, 212, 214, 215})
            self.assertGreaterEqual(len([one for one in numbers if one[0] == "web"]), 3)
            self.assertIn("first look", {line["text"] for one in first["prs"] for line in one["said"]})
            self.assertEqual([line["text"].split(":")[0] for line in first["steps"][2]["lines"]],
                             ["Auto-rebase", "Reviews", "Auto-merge", "Auto-push"])
            self.assertEqual(box.run(CYCLE, env={"DRY_RUN": "1"}).returncode, 0)
            self.assertEqual(json.loads(box.state_file("check-steps.json")), first, "a dry run writes nothing")
            box.run(CYCLE)
            again = json.loads(box.state_file("check-steps.json"))
            self.assertEqual(again["last"]["startedAt"], first["startedAt"], "the check before stays")
            self.assertEqual({line["text"] for one in again["prs"] for line in one["said"]} - {"no change"}, set(),
                             "nothing moved on GitHub between the two")

    def test_a_check_reads_each_pr_s_reviews_once_and_every_pr_s_checks_in_one_query(self):
        """The full suite: three tests job runs under 15 min. A check read a PR's reviews in its look and again in the
        cards' read, and each PR's checks in a GraphQL query of its own (GitHub counts each one against its limit): the
        cards' read takes the reviews the look read, and asks for all of a repo's PR checks in one query."""
        with Sandbox() as box:
            box.repo("acme/api", lambda r: r["runs"].update({f"209{'0' * 34}209": [
                {"name": "build", "status": "completed", "conclusion": "failure", "html_url": "https://ci/1"}]}))
            box.run(CYCLE)                                # the first check also sweeps once (prwatch.tidy): its reads
            before = len(box.calls())
            box.run(CYCLE)
            calls = [" ".join(call["args"]) for call in box.calls()[before:]]
            reviews = [call.split()[1] for call in calls if re.match(r"api repos/acme/\w+/pulls/\d+/reviews\?", call)]
            self.assertEqual(sorted(set(reviews)), sorted(reviews), "each PR's reviews once")
            checks = [call for call in calls if call.startswith("api graphql") and CARDS_CHECKS in call]
            self.assertEqual(len(checks), 2, "one query per repo")
            cards = json.loads(box.state_file("dashboard-cards.json"))["repos"]
            ci = {pr["number"]: pr["ci"]["state"] for pr in cards["api"]["prs"]}
            self.assertEqual((ci[209], ci[203], ci[215]), ("red", "green", "running"), "each PR's own checks")
            self.assertEqual(sorted(pr["number"] for pr in cards["web"]["prs"]), [77, 80, 81])
            self.assertNotIn("# reviews", box.state_file("events.log"), "the look's reviews are no event")

    def test_nine_repos_are_read_four_at_a_time(self):
        """Item "Read GitHub is slow": 9 repos read one after another took 81 s. Four are read at once, no more: with
        every `pr list` held (a look's first call), four looks start and the fifth waits for one of them."""
        with Sandbox() as box:
            names = [f"repo{number}" for number in range(7)]
            for name in names:
                box.readable_repo(f"acme/{name}")
            box.edit_config(lambda c: c["repos"].extend({"repo": f"acme/{name}", "name": name} for name in names))
            gate = os.path.join(box.home, "gate")
            open(gate, "w").close()
            check = subprocess.Popen(CYCLE, cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                     env=dict(box.env, FAKE_GH_GATE=gate, FAKE_GH_GATE_ON="pr list"))
            self.addCleanup(check.kill)
            lists = lambda: [call for call in box.calls() if call["args"][:2] == ["pr", "list"]]
            self.assertTrue(box.wait_for(lambda: len(lists()) >= 4, timeout=20), "four looks start at once")
            time.sleep(1.5)
            self.assertEqual(len(lists()), 4, "and the fifth waits for one of them")
            os.remove(gate)
            _, err = check.communicate(timeout=90)
            self.assertEqual(check.returncode, 0, err)
            self.assertEqual(len(json.loads(box.state_file("dashboard-cards.json"))["repos"]), 9)
            self.assertTrue(all(entry["ok"] for entry in health(box)["repos"].values()), health(box))

    def test_a_repo_s_prs_cost_one_graphql_query(self):
        """Item "Read GitHub is slow": each PR's reviews, conversation, review threads and checks were four reads of
        its own. One GraphQL query per repo (10 PRs at most) reads them all: no REST read of a PR's reviews or
        comments, and the cards take the look's checks, so the repo has one query in all."""
        with Sandbox() as box:
            box.run(CYCLE)                                # the first check also sweeps once (prwatch.tidy): its reads
            before = len(box.calls())
            box.run(CYCLE)
            calls = [" ".join(call["args"]) for call in box.calls()[before:] if "acme/web" in " ".join(call["args"])]
            self.assertEqual(len([call for call in calls if call.startswith("api graphql")]), 1, calls)
            self.assertEqual([call for call in calls if re.search(r"/(pulls|issues)/\d+/(reviews|comments)", call)], [])
            cards = json.loads(box.state_file("dashboard-cards.json"))["repos"]["web"]
            self.assertEqual(sorted(pr["number"] for pr in cards["prs"]), [77, 80, 81])

    def test_the_call_log_names_each_call_and_its_time(self):
        """Item "Read GitHub is slow", (3): each call's name, start, end and tries in the check's steps, so a slow repo
        shows which call and its retries: a main branch CI read that failed once on the network and went again."""
        with Sandbox() as box:
            clock = os.path.join(box.home, "now.txt")
            set_clock(clock, "2026-10-20T12:00:00Z")
            box.flaky({"match": "acme/api/commits", "times": 1, "error": "read tcp: connection reset by peer"})
            box.run(CYCLE, env={"PR_WATCH_NOW": clock, "FAKE_GH_SLOW": "1"})
            step = json.loads(box.state_file("check-steps.json"))["steps"][0]
            repos = {one["name"]: one for one in step["repos"]}
            self.assertEqual((sorted(repos), step["atOnce"]), (["api", "web"], 4))
            names = {call["name"] for call in repos["web"]["calls"]}
            self.assertLessEqual({"PR list", "repo", "main branch", "main branch CI", "GraphQL"}, names)
            ci = {call["name"]: call for call in repos["api"]["calls"]}["main branch CI"]
            self.assertEqual((ci["tries"], ci["slow"]), (2, True), "retried, so slow")
            self.assertLessEqual(ci["start"], ci["end"])
            self.assertFalse({call["name"]: call for call in repos["web"]["calls"]}["main branch CI"]["slow"])
            self.assertTrue(all(one["start"] <= one["end"] for one in repos.values()))

    def test_cards_are_the_same_as_before(self):
        """Reading GitHub faster (repos side by side, one query per repo) changes no card: the check's cards of the
        fixture repos, at a fixed time, equal the file the earlier way of reading wrote (tests/fixtures/cards-golden.json)."""
        def settled(value):                              # the moments of the read are the run's, the cards are not
            if isinstance(value, dict):
                return {key: settled(more) for key, more in value.items() if key not in ("fetchedAt", "readFrom")}
            return [settled(more) for more in value] if isinstance(value, list) else value
        with Sandbox(at=datetime(2026, 10, 20, 12, 0, 0, tzinfo=timezone.utc)) as box:
            box.run(CYCLE, env={"PR_WATCH_NOW": "2026-10-20T12:00:00Z"})
            cards = settled(json.loads(box.state_file("dashboard-cards.json")))
        with open(os.path.join(TESTS, "fixtures", "cards-golden.json")) as golden:
            self.assertEqual(cards, json.load(golden))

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
            self.assertTrue(first_web["repos"]["web"]["ok"], "web: the last check's, until its steps ran")
            state = health(box)
            self.assertEqual((state["repos"]["api"]["ok"], state["repos"]["api"]["kind"]), (False, "repo"))
            self.assertFalse(state.get("checking"))
            self.assertGreaterEqual(state["finishedAt"], finished)

    def test_a_failure_is_logged_once_and_its_recovery_once(self):
        """Item: while GitHub was down, the second failing step ("block", now "login") was logged every cycle."""
        with Sandbox() as box:
            box.hosts(lambda h: h["github.com"].update(state="down"))
            for _ in range(3):
                box.run(CYCLE)
            lines = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines()
                     if " failed: " in line or " still failing " in line]
            self.assertEqual(sorted(line.split(" failed: ")[0] for line in lines), ["api login", "api watch"],
                             "the first repo met it; PR Watch paused there, the next checks only ask if it answers")
            self.assertEqual(sorted(health(box)["failing"]), ["api login", "api watch"])
            box.run(CYCLE, env=two_minutes_on())
            down = errors(box)                          # the pause's one record for the host, info: no notification
            self.assertEqual([(r["source"], r["severity"], r["count"], r["link"], r["recoveredAt"]) for r in down.values()],
                             [("network", "info", 1, None, None)])
            self.assertEqual(list(down), ["Can't reach github.com from this Mac · check the VPN or the network (api)"])
            box.hosts(lambda h: h["github.com"].update(state="ok"))
            box.run(CYCLE)
            box.run(CYCLE)
            back = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines() if " recovered " in line]
            self.assertEqual(sorted(line.split(" recovered ")[0] for line in back), ["api login", "api watch"], back)
            self.assertEqual(health(box)["failing"], {})
            self.assertTrue(all(r["recoveredAt"] and r["count"] == 1 for r in errors(box).values()), errors(box))
            self.assertEqual(box.run(CYCLE, env={"DRY_RUN": "1"}).returncode, 0)
            box.hosts(lambda h: h["github.com"].update(state="down"))
            box.run(CYCLE, env={"DRY_RUN": "1"})
            self.assertEqual({r["count"] for r in errors(box).values()}, {1}, "a dry run writes nothing")

    def test_no_network_pauses_and_green_goes_on_with_a_check_at_once(self):
        """The maintainer: "if connection disappears assume it's paused", "resumed automatically if healthcheck is
        green". Paused, a start only asks whether GitHub answers (PR_WATCH_PAUSE_SECONDS=0 here: every start)."""
        with Sandbox() as box:
            box.run(CYCLE)
            box.hosts(lambda h: h["github.com"].update(state="down"))
            box.run(CYCLE)
            self.assertEqual(health(box)["paused"]["waitingFor"], ["GitHub"])
            before = len(box.calls())
            box.run(CYCLE)
            self.assertEqual({tuple(call["args"][:2]) for call in box.calls()[before:]}, {("api", "user")},
                             "the health check alone: no repo read")
            later = two_minutes_on()
            box.run(CYCLE, env=later)
            network = lambda: [r for r in errors(box).values() if r["source"] == "network"]   # noqa: E731
            self.assertEqual([(r["severity"], r["count"]) for r in network()], [("info", 1)], "one record, no more")
            box.hosts(lambda h: h["github.com"].update(state="ok"))
            box.run(CYCLE, env=later)
            state = health(box)
            self.assertIsNone(state["paused"])
            self.assertTrue(all(entry["ok"] for entry in state["repos"].values()), state)
            self.assertTrue(all(r["recoveredAt"] for r in network()), network())
            self.assertIn("went on: GitHub answered again", box.state_file("actions.log"))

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

    def test_each_repo_keeps_its_last_good_check(self):
        with Sandbox() as box:
            box.run(CYCLE)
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
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            box.run(CYCLE)
            self.assertEqual(said(before), [("api login failed: gh is logged in as other-user, not octo-reviewer: "
                                             "nothing posted on github.com", "Critical · watcher")],
                             "the error is quiet, not this; one notification for the cause every repo meets")
            self.assertEqual(box.unhandled(), [])

    def test_a_state_folder_it_cannot_write_to_is_left_to_the_dashboard(self):
        """Finding: with the state folder read-only, each check announced its critical errors again, once per repo
        (errors.log cannot keep what was said, and each check is a new process): the dashboard's State folder line
        says it, once."""
        with Sandbox() as box:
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
            queries = lambda: [call for call in box.calls() if call["args"][:2] == ["api", "graphql"]   # the look's,
                               and "name=web" in call["args"] and CARDS_CHECKS not in " ".join(call["args"])]   # not the cards'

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
            self.assertFalse([call for call in box.calls() if "number=81" in call["args"]
                              and CARDS_CHECKS not in " ".join(call["args"])], "no review of yours on #81")
            self.assertEqual(box.unhandled(), [])

    def test_main_moving_after_your_approval_is_no_news_and_a_push_after_it_is(self):
        """Item: an approved PR sat in Your turn with "main moved after your approval" and a Review now that refused.
        The repo's Stale main check makes the author update the branch; that push is the event."""
        with Sandbox() as box:
            events = lambda: [line for line in box.state_file("events.log").splitlines() if " api PR 203 " in line]
            box.run(CYCLE)
            before, noted = events(), len(box.notifications())
            box.repo("acme/api", lambda r: r.update(main_sha="7" * 40))     # #203 is approved by you at its head
            box.run(CYCLE)
            self.assertEqual((events(), len(box.notifications())), (before, noted), "no event, no notification")
            before = len(box.calls())
            self.assertNotIn("PR 203 ", box.run(WATCH + ["check", "api"]).stdout, "the card's Your turn reads this")
            self.assertFalse([call for call in box.calls()[before:] if "branches/main" in " ".join(call["args"])],
                             "the look does not even read main (the cards' read does, for My PRs)")
            box.repo("acme/api", lambda r: next(pr for pr in r["prs"] if pr["number"] == 203).update(
                headRefOid="3" * 40))                                       # the author updates the branch
            box.run(CYCLE)
            self.assertTrue(events()[-1].endswith(" api PR 203 (8 lines): pushed 2030000 -> 3333333 · review: auto"),
                            events())

    def test_an_edit_of_the_title_or_description_is_news_only_on_your_own_pr(self):
        """Item: a review of someone else's PR never asks about its description, so an edit of only its title or
        description at the head reviewed starts no pass; on your own PR it still gets the short pass on the text
        (bin/mineevent.py reads the `# mine` line's last field)."""
        with Sandbox() as box:
            look = lambda: box.run(WATCH + ["check", "api"], env={"PR_WATCH_COUNT": "1"}).stdout
            text_of_yours = lambda out: next(line for line in out.splitlines()
                                             if line.startswith("# mine 199 ")).split()[-1]
            before = look()
            self.assertNotIn("PR 203 ", before, "#203 is quiet: approved by you, nothing new")
            for number in (203, 199):                                       # someone else's and yours, same heads
                box.repo("acme/api", lambda r: next(pr for pr in r["prs"] if pr["number"] == number).update(
                    title="Rename MailCount to MaxMailsPerRun", body="Starts the job. Adds migration 018."))
            after = look()
            self.assertNotIn("PR 203 ", after, "someone else's PR: an edited title or description is no news")
            self.assertNotEqual(text_of_yours(after), text_of_yours(before),
                                "your own PR: the edit is news for its private review's short pass on the text")

    def test_another_reviewers_approval_with_no_text_is_not_news(self):
        """Item: on a Comments-only PR another reviewer's bare approval started a second pass that found nothing new,
        and the card sat in Your turn with "<them> replied" and Review now. Nor is one GitHub dismissed since. An
        approval with text, or with inline comments (drafted before the mark, sent after it), still is news."""
        ago = lambda minutes: (datetime.now(timezone.utc) - timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")
        approval = lambda number, login, minutes, body, state="APPROVED": {
            "id": number, "user": {"login": login}, "state": state, "submitted_at": ago(minutes), "body": body}
        with Sandbox() as box:                                              # web #77 is marked 1 h ago at its head
            events = lambda: [line for line in box.state_file("events.log").splitlines() if " web PR 77 " in line]
            box.run(CYCLE)
            before, noted = events(), len(box.notifications())
            box.repo("acme/web", lambda r: r["reviews"].update({"77": [
                approval(7710, "james", 30, ""), approval(7711, "mia", 20, " \n"),
                approval(7713, "bo", 25, "", "DISMISSED")]}))
            box.run(CYCLE)
            self.assertEqual((events(), len(box.notifications())), (before, noted), "no event, no notification")
            self.assertEqual(json.loads(box.state_file("review/web.json"))["77"]["silent"], [7710, 7711, 7713])
            asked = lambda: [call for call in box.calls() if "/reviews/" in " ".join(call["args"])
                             and "/comments" in " ".join(call["args"])]
            calls = len(asked())
            self.assertNotIn("PR 77 ", box.run(WATCH + ["check", "web"]).stdout, "the card's Your turn reads this")
            self.assertEqual(len(asked()), calls, "each is asked about once, not at every check")
            box.repo("acme/web", lambda r: (r["reviews"]["77"].append(approval(7714, "ana", 15, "")), r.setdefault(
                "review_comments", {}).update({"77": [{"id": 7720, "user": {"login": "ana"}, "created_at": ago(90),
                                                       "body": "One more case here.", "pull_request_review_id": 7714}]})))
            self.assertEqual(box.run(WATCH + ["check", "web", "77"]).stdout,
                             "PR 77 (320 lines): new replies or reviews from ana\n",
                             "its inline comment is news, also one drafted before the mark")
            box.repo("acme/web", lambda r: (r["review_comments"].pop("77"), r["reviews"]["77"].pop()))
            box.repo("acme/web", lambda r: r["reviews"]["77"].append(
                approval(7712, "james", 10, "Fine, but see the retry.")))
            box.run(CYCLE)
            self.assertTrue(events()[-1].endswith(" web PR 77 (320 lines): new replies or reviews from james"
                                                  " · review: auto"), events())

    def test_a_pr_with_over_100_reviews_is_read_on_its_own_comments_included(self):
        """The one query holds a PR's last 100 reviews and comments. A PR with more has the reviews GitHub's REST gives (its
        first 100): then the comments after the mark are asked for as ever, a reply under a line of code (a review of
        its own, the 101st) is named by them."""
        old = lambda number: {"id": 9000 + number, "user": {"login": "bo"}, "state": "COMMENTED", "body": "ok",
                              "submitted_at": "2025-01-01T09:00:00Z"}
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r["reviews"].update({"77": [old(n) for n in range(101)]}))
            before = len(box.calls())
            box.run(WATCH + ["check", "web", "77"])
            calls = [" ".join(call["args"]) for call in box.calls()[before:]]
            self.assertEqual(len([call for call in calls if re.search(r"issues/77/comments\?since|pulls/77/comments\?since", call)]), 2, calls)
            self.assertEqual(len([call for call in calls if "pulls/77/reviews?" in call]), 1, "its reviews, as before")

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
            self.assertEqual((alone.returncode, alone.stdout), (0, "PR 80 (52 lines): pushed 0800000 -> 0808080\n"))
            self.assertEqual(alone.stderr.count("\n"), 1, "only the query that failed, which the PR is then read alone for")
            self.assertIn("web: batch read failed, reading PR by PR: gh api graphql: gh: API rate limit exceeded", alone.stderr)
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

    def test_every_open_pr_is_read_not_the_first_30(self):
        """gh pr list gives 30 without --limit: with 41 open PRs the 11 oldest were never checked and their marks
        dropped, so one coming back was a "new PR" again."""
        with Sandbox() as box:
            box.run(CYCLE)
            box.repo("acme/api", lambda r: r["prs"].extend(
                {"number": n, "title": f"Change {n}", "author": {"login": "mia"}, "headRefOid": f"{n:040d}",
                 "additions": 3, "deletions": 1} for n in range(300, 335)))
            before = len(box.state_file("events.log").splitlines())
            box.run(CYCLE)
            events = box.state_file("events.log").splitlines()[before:]
            self.assertEqual(sorted(int(line.split(" PR ")[1].split()[0]) for line in events if "new PR by mia" in line),
                             list(range(300, 335)), "all 35 new ones")
            self.assertEqual(health(box)["repos"]["api"]["prs"], 40, "the 5 from before too")
            marks = json.loads(box.state_file("review/api.json"))
            self.assertTrue({"203", "209", "214"} <= set(marks), sorted(marks))
            box.run(CYCLE)
            self.assertEqual(len(box.state_file("events.log").splitlines()), before + len(events), "no second new PR")
            self.assertNotIn("open PRs or more", box.state_file("errors.log"))

    def test_a_full_pr_list_warns_and_keeps_the_marks_it_left_out(self):
        """A list that comes back at the limit (500) may leave out the oldest open PRs: a warning in Errors, and a
        mark goes only for a PR gh says is closed."""
        with Sandbox() as box:
            box.run(CYCLE)
            marks = json.loads(box.state_file("review/api.json"))
            with open(os.path.join(box.state, "review", "api.json"), "w") as out:   # one gh cannot read
                json.dump(dict(marks, **{"150": marks["203"]}), out)
            box.repo("acme/api", lambda r: r["prs"].extend(
                {"number": n, "title": f"Mine {n}", "author": {"login": "octo-reviewer"}, "headRefOid": f"{n:040d}"}
                for n in range(1000, 1500)))
            box.repo("acme/api", lambda r: next(p for p in r["prs"] if p["number"] == 209).update(state="CLOSED"))
            before = len(box.state_file("events.log").splitlines())
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            record = errors(box)["api: 500 open PRs or more: the oldest are not watched"]
            self.assertEqual((record["source"], record["severity"]), ("watcher", "warning"))
            marks = json.loads(box.state_file("review/api.json"))
            self.assertTrue({"203", "214"} <= set(marks), "left out of the list, still open: kept")
            self.assertNotIn("209", marks, "closed: dropped")
            self.assertIn("150", marks, "a read that fails keeps it")
            box.repo("acme/api", lambda r: r.update(prs=[p for p in r["prs"] if p["number"] < 1000]))
            box.run(CYCLE)
            self.assertEqual(box.state_file("events.log").splitlines()[before:], [], "no PR is new again")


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


class Tidy(unittest.TestCase):
    """The sweep: once after an update, and `watch-prs.py tidy <repo>`: the Stale-main guard left pr-watch, so a hold of
    it still standing is released (never a finding, never one on top of your own change request) and what of pr-watch's
    own no longer holds folds away."""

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
            review(6, "CHANGES_REQUESTED", STALE_77)]}),                       # a hold that stands: released
            r["issue_comments"].update({"77": [
                note(11, "0" * 40),                                            # an older head: folds
                note(12, HEAD_77),                                             # this head: folds too
                note(13, "0" * 40, login="anna"),                              # someone else's
                {"id": 14, "user": {"login": "octo-reviewer"}, "created_at": "2026-09-25T10:00:00Z",
                 "body": "Thanks, looks good."}]})))                           # a comment of yours, not the guard's

    def test_the_sweep_releases_the_old_guards_holds_and_folds_only_what_of_pr_watch_no_longer_holds(self):
        gone = "the Stale-main guard left pr-watch"
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout), (0, (
            f"web PR 77: released from the update ({gone}): 6\n"
            "web PR 77: folded away 2 released holds, 1 released lock, 2 old notes\n"
            f"web PR 80: released from the update ({gone}): 8002\n"
            "web PR 80: folded away 1 released hold\n")), tidy.stderr)
        self.assertEqual(folded(self.box), ["PRR_1", "PRR_2", "PRR_6", "IC_11", "IC_12", "PRR_8002"])
        dismissed = [(m["path"], m["fields"].get("message")) for m in self.box.mutations() if m["method"] == "PUT"]
        self.assertEqual(dismissed, [("repos/acme/web/pulls/77/reviews/6/dismissals", f"released: {gone}"),
                                     ("repos/acme/web/pulls/80/reviews/8002/dismissals", f"released: {gone}")],
                         "only the guard's own standing holds: never anna's, never a finding")
        self.assertEqual(self.box.run(WATCH + ["tidy", "web"]).stdout, "nothing to fold away on web\n")

    def test_a_hold_on_top_of_your_own_finding_or_under_a_review_stays(self):
        """Dismissing a hold on top of your own change request would lift your finding (GitHub counts your latest
        review); a review that runs holds the PR itself."""
        def review(id_, state, body):
            return {"id": id_, "user": {"login": "octo-reviewer"}, "state": state, "body": body,
                    "submitted_at": f"2026-09-25T10:0{id_ % 10}:00Z"}
        self.box.repo("acme/web", lambda r: (r["reviews"].update({
            "77": [review(31, "CHANGES_REQUESTED", "The total is wrong. Please add a test."),
                   review(32, "CHANGES_REQUESTED", STALE_77)],
            "80": [review(33, "CHANGES_REQUESTED", STALE_77), review(34, "CHANGES_REQUESTED", "reviewing: starting.")]}),
            r["issue_comments"].update({"77": []})))
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout), (1, "not folded away: PR 80: a review runs on it: its old hold is "
                                                             "released once the review ends\n"), tidy.stderr)
        self.assertEqual([m for m in self.box.mutations() if m["method"] != "AUTH"], [])
        self.box.repo("acme/web", lambda r: r["reviews"]["80"][1].update(state="DISMISSED"))   # the review ended
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout), (0, "web PR 80: released from the update (the Stale-main guard left "
                                                             "pr-watch): 33\nweb PR 80: folded away 1 released hold, 1 released "
                                                             "lock\n"), tidy.stderr)
        self.assertEqual([m["path"] for m in self.box.mutations() if m["method"] == "PUT"],
                         ["repos/acme/web/pulls/80/reviews/33/dismissals"], "never #77's, under my own finding")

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
            review(23, "DISMISSED", done)], "80": []}), r["issue_comments"].update({"77": []})))  # the latest: stays
        tidy = self.box.run(WATCH + ["tidy", "web"])
        self.assertEqual((tidy.returncode, tidy.stdout), (0, "web PR 77: folded away 2 released locks\n"), tidy.stderr)
        self.assertEqual(folded(self.box), ["PRR_21", "PRR_22"])
        self.box.repo("acme/web", lambda r: r["reviews"]["77"].append(review(24, "CHANGES_REQUESTED", done)))
        self.assertEqual(self.box.run(WATCH + ["tidy", "web"]).stdout, "web PR 77: folded away 1 released lock\n",
                         "a newer pass pushed its finished body: the one before it folds, the new one holds the merge")
        self.assertEqual(folded(self.box), ["PRR_21", "PRR_22", "PRR_23"])
        self.assertEqual(self.box.unhandled(), [])

    def test_a_hold_under_a_review_waits_and_the_watcher_sweeps_that_repo_again(self):
        self.box.repo("acme/web", lambda r: r["reviews"].update({"80": [
            dict(r["reviews"]["80"][1]), {"id": 8003, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                                          "body": "reviewing: starting.", "submitted_at": "2026-12-31T10:00:00Z"}]}))
        with open(os.path.join(self.box.state, ".pr-watchd.tidied"), "w") as out:
            json.dump({"round": "1", "left": []}, out)
        self.box.run(CYCLE)
        self.assertEqual(json.loads(self.box.state_file(".pr-watchd.tidied")), {"round": "2", "left": ["web"]})
        self.assertNotIn("8002/dismissals", json.dumps(self.box.mutations()))
        self.box.repo("acme/web", lambda r: r["reviews"]["80"][1].update(state="DISMISSED"))   # the pass ended
        self.box.run(CYCLE)
        self.assertEqual(json.loads(self.box.state_file(".pr-watchd.tidied")), {"round": "2", "left": []})
        self.assertIn("repos/acme/web/pulls/80/reviews/8002/dismissals", [m["path"] for m in self.box.mutations()])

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
                         ("Stale-main guard", 3, "web PR 81: the old Stale-main guard's messages not released or folded "
                          "away: gh api graphql: gh: Server Error (HTTP 502)", "https://github.com/acme/web/pull/81"))

    def test_the_watcher_sweeps_once_after_an_update(self):
        """The update from a release with the guard: its standing holds released once, its files gone; an old config's
        blocker: false changes nothing."""
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=False))
        with open(os.path.join(self.box.state, ".pr-watchd.tidied"), "w") as out:
            json.dump({"round": "1", "left": []}, out)              # the guard's release swept round 1 already
        for name in ("unblocked.json", "guard-notes.json", ".pr-watchd.no-block"):
            with open(os.path.join(self.box.state, name), "w") as out:
                out.write("{}")
        old = [("watcher", "web", "web block failed: gh is logged in as other-user, not octo-reviewer: nothing posted on "
                "github.com"), ("Stale-main guard", "web", "web PR 81: stale guard messages not folded away: HTTP 502")]
        with open(os.path.join(self.box.state, "errors.log"), "w") as out:   # the guard's records: its step never runs again
            for n, (source, repo, message) in enumerate(old):
                out.write(json.dumps({"id": f"o{n}", "key": f"{source}|{repo}|{message.lower()}", "source": source,
                                      "repo": repo, "severity": "critical", "count": 1, "message": message,
                                      "firstSeen": "2026-09-30T10:00:00Z", "lastSeen": "2026-09-30T10:00:00Z"}) + "\n")
        self.box.run(CYCLE)
        self.assertTrue(all(errors(self.box)[message].get("recoveredAt") for _, _, message in old), errors(self.box))
        self.assertEqual(folded(self.box), ["PRR_1", "PRR_2", "PRR_6", "IC_11", "IC_12", "PRR_8002"])
        log = self.box.state_file("actions.log")
        self.assertIn("web PR 80: released from the update (the Stale-main guard left pr-watch): 8002", log)
        self.assertIn("web PR 77: folded away 2 released holds, 1 released lock, 2 old notes", log)
        self.assertEqual(json.loads(self.box.state_file(".pr-watchd.tidied")), {"round": "2", "left": []})
        self.assertEqual([name for name in ("unblocked.json", "guard-notes.json", ".pr-watchd.no-block")
                          if os.path.exists(os.path.join(self.box.state, name))], [])
        # each check asks again for the cards' checks, the merged PRs (bin/merged/) and the teammates' comments of
        # your PRs (bin/teamcomments/read.py, at every check): not counted
        queries = lambda: [c for c in self.box.calls() if c["args"][:2] == ["api", "graphql"]
                           and not any(word in " ".join(c["args"])
                                       for word in (CARDS_CHECKS, "search(query:", TEAMMATES_READ))]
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
        set_clock(self.clock, self.T0 + timedelta(seconds=seconds))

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
        (T0 + 60 s): the next check comes 60 s after its end, and the start at the old slot after it does nothing (an
        end on a minute is that slot itself: the next minute was the next check, and the test failed on it)."""
        self.assertGreater(self.tick(FAKE_GH_SLOW="10"), 0)
        ended = self.since(".pr-watchd.done")
        self.assertGreater(ended, 120, "the check took more than two intervals")
        self.at(math.ceil(ended / 60) * 60)               # the old slot at or right after its end (T0 + 180 s, ...)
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

    def test_manual_keeps_its_rules_and_a_pause_from_before_is_manual(self):
        """Manual: a start (launchd's every 5 min) runs the update step alone; one Check now asked for checks. A pause
        an older version left counts as Manual at each tick. A config.json that cannot be read, or whose check_interval is not a number: nothing, quietly (it would say so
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
        self.assertEqual(self.tick(), 0, "a pause from before: Manual, no PR check")
        self.assertEqual(self.since(".pr-watchd.update-step"), 600)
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
