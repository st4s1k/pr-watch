"""Unit-ish checks of the decisions: what each card says, when the chip turns red, what Unblock may touch,
how config values and log lines are read. No server, no subprocess except review-status.py in dry run."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-unit-")
os.environ["HOME"] = UNIT_HOME                     # nothing here may read or write the real home folder
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
import prwatch  # noqa: E402
import server  # noqa: E402
import setup  # noqa: E402

ME = {"name": "web", "repo": "acme/web", "host": "github.com", "me": "octo"}


def stamp(minutes_ago=0):
    return (datetime.now(timezone.utc) - timedelta(minutes=minutes_ago)).strftime("%Y-%m-%dT%H:%M:%SZ")


def review(id_, state, body, login="octo", minutes_ago=10):
    return {"id": id_, "user": {"login": login}, "state": state, "body": body, "submitted_at": stamp(minutes_ago)}


HOLD = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."
LOOKALIKE = "Checks ran against the old schema only. Please add a migration test."   # a person's finding


class ReviewFacts(unittest.TestCase):
    def test_hold_is_found_and_real_findings_are_not(self):
        facts = server.review_facts(ME, 80, [review(1, "CHANGES_REQUESTED", "Please add a test.", minutes_ago=300),
                                             review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=40)],
                                    "https://github.com/acme/web/pull/80")
        self.assertTrue(facts["rebaseBlock"])
        self.assertEqual(facts["rebaseKind"], "old-main")
        self.assertEqual(facts["rebaseAsks"], 1)
        self.assertTrue(facts["rebaseUrl"].endswith("#pullrequestreview-2"))
        self.assertFalse(facts["liveLock"])

    def test_a_finding_that_starts_like_a_hold_is_a_finding(self):
        facts = server.review_facts(ME, 81, [review(3, "CHANGES_REQUESTED", LOOKALIKE)], "https://x/pull/81")
        self.assertFalse(facts["rebaseBlock"], "Unblock would dismiss a real finding")
        self.assertEqual(facts["rebaseAsks"], 0)
        self.assertTrue(facts["changesRequested"])
        self.assertEqual(facts["changesBy"], ["octo"])
        self.assertFalse(prwatch.is_guard_ask(LOOKALIKE))
        self.assertFalse(prwatch.is_guard_ask("The branch conflicts with main in the footer, please look."))
        self.assertTrue(prwatch.is_guard_ask(HOLD))

    def test_lock_is_parsed_and_never_counts_as_changes_requested(self):
        body = ("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜ looking for problems\n\n"
                "⏳ **Waiting for:** the verify checks\n\nUpdated 10:00 UTC.")
        facts = server.review_facts(ME, 214, [review(5, "CHANGES_REQUESTED", body)], "https://x/pull/214")
        self.assertTrue(facts["liveLock"])
        self.assertFalse(facts["changesRequested"])
        lock = facts["lock"]
        self.assertEqual((lock["step"], lock["of"], lock["name"]), (4, 6, "Find"))
        self.assertEqual(lock["detail"], "looking for problems")
        self.assertEqual(lock["waiting"], "the verify checks")
        self.assertTrue(lock["url"].endswith("#pullrequestreview-5"))

    def test_other_reviewers_change_request_is_linked(self):
        facts = server.review_facts(ME, 9, [review(7, "CHANGES_REQUESTED", "Rename this.", login="anna")], "https://x/pull/9")
        self.assertTrue(facts["changesRequested"])
        self.assertEqual(facts["changesBy"], ["anna"])
        self.assertTrue(facts["changesUrl"].endswith("#pullrequestreview-7"))

    def test_lock_body_from_review_status_script(self):
        """The body review-status.py really writes is read back as step, detail and waiting."""
        folder = tempfile.mkdtemp()
        status = os.path.join(folder, "status")
        with open(status, "w") as out:
            out.write("3 reading the code, 9 of 19 files\nthe build\n")
        body = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), "github.com/acme/api", "7",
                               "1", status], env=dict(os.environ, DRY_RUN="1"), capture_output=True, text=True).stdout
        parsed = server.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["name"]), (3, "Code"))
        self.assertEqual(parsed["detail"], "reading the code, 9 of 19 files")
        self.assertEqual(parsed["waiting"], "the build")
        self.assertRegex(parsed["updated"], r"^\d\d:\d\d$")

    def test_lock_age_uses_the_updated_line(self):
        server.LOCK_SEEN.clear()
        old = (datetime.now(timezone.utc) - timedelta(minutes=12)).strftime("%H:%M")
        rev = review(9, "CHANGES_REQUESTED", f"### reviewing: step 2 of 6, Ticket\n\nUpdated {old} UTC.", minutes_ago=30)
        changed = server.lock_time(("web", 1, 9), rev, server.parse_lock(rev["body"]))
        age = (datetime.now(timezone.utc) - changed).total_seconds()
        self.assertGreater(age, 600)
        self.assertEqual(server.lock_state(age), "stuck")
        self.assertEqual(server.lock_state(400), "slow")
        self.assertEqual(server.lock_state(30), "ok")


class Turns(unittest.TestCase):
    def pr(self, **kw):
        base = {"number": 1, "author": "james", "defaultBranch": "main", "base": "main", "ci": {"state": "green"},
                "mergeable": "MERGEABLE", "draft": False}
        base.update(kw)
        return base

    def test_turn_order(self):
        self.assertEqual(server.turn_of(self.pr(liveLock=True, waitingForReview="pushed a -> b")), "reviewing")
        self.assertEqual(server.turn_of(self.pr(waitingForReview="new PR by x: t")), "me")
        self.assertEqual(server.turn_of(self.pr(draft=True)), "done")
        self.assertEqual(server.turn_of(self.pr(reviewDecision="APPROVED")), "done")
        self.assertEqual(server.turn_of(self.pr(reviewDecision="APPROVED", mergeable="CONFLICTING")), "author")
        self.assertEqual(server.turn_of(self.pr(rebaseBlock=True)), "author")
        self.assertEqual(server.turn_of(self.pr()), "author")

    def test_reasons_are_one_plain_sentence(self):
        said = lambda **kw: server.reason_of(self.pr(**kw), server.turn_of(self.pr(**kw)))
        self.assertEqual(said(waitingForReview="new replies or reviews from james"), "james replied")
        self.assertEqual(said(waitingForReview="pushed abc -> def"), "james pushed new commits")
        self.assertEqual(said(waitingForReview="main moved to abc1234 after the approval"), "main moved after your approval")
        self.assertEqual(said(rebaseBlock=True, rebaseKind="old-main"), "Author must rebase: CI ran on old main")
        self.assertEqual(said(rebaseBlock=True, rebaseKind="conflicts"), "Author must rebase: conflicts with main")
        self.assertEqual(said(changesRequested=True, changesBy=["anna"]), "Author must fix: changes requested by anna")
        self.assertEqual(said(ci={"state": "red"}), "Author must fix: CI red")
        self.assertEqual(said(draft=True), "Draft")



MAIN, OLD = "b" * 40, "c" * 40


class GuardPlan(unittest.TestCase):
    """prwatch.guard_plan: the one decision the watcher acts on and the "Will block now" preview lists."""

    def plan(self, reviews=(), base=OLD, unblocked=None, **pr):
        fields = dict({"number": 77, "author": {"login": "lena"}, "isDraft": False, "baseRefName": "main",
                       "headRefOid": "7" * 40, "mergeable": "MERGEABLE"}, **pr)
        runs = [{"name": "test", "pull_requests": [{"base": {"sha": base}}]}] if base else []
        return prwatch.guard_plan(fields, list(reviews), runs, "main", MAIN, "octo", unblocked)

    def test_what_would_block(self):
        self.assertEqual(prwatch.would_block(self.plan()), "CI on old main")
        self.assertEqual(prwatch.would_block(self.plan(mergeable="CONFLICTING", base=MAIN)), "merge conflicts")
        self.assertTrue(self.plan()["body"].startswith("Checks ran against main@ccccccc; main is now bbbbbbb."))
        self.assertIsNone(prwatch.would_block(self.plan(base=MAIN)))
        self.assertIsNone(prwatch.would_block(self.plan(base=None)), "no run yet: nothing to say")

    def test_never_blocks_what_the_watcher_skips(self):
        self.assertEqual(self.plan(isDraft=True)["action"], "skip")
        self.assertEqual(self.plan(baseRefName="release")["action"], "skip")
        self.assertEqual(self.plan(author={"login": "octo"})["action"], "skip")
        self.assertEqual(self.plan(unblocked="7" * 40)["action"], "skip")
        self.assertEqual(self.plan(unblocked="8" * 40)["action"], "hold", "a new push ends the unblock")
        lock = review(5, "CHANGES_REQUESTED", "### reviewing: step 2 of 6, Ticket")
        self.assertEqual(self.plan([lock])["action"], "skip")

    def test_a_standing_hold_is_not_listed_again(self):
        self.assertEqual(self.plan([review(1, "CHANGES_REQUESTED", HOLD)])["action"], "already")
        # the guard's hold, then a real change request of mine: still blocked by me, nothing new is posted
        later = [review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=60), review(2, "CHANGES_REQUESTED", "Add a test.")]
        self.assertEqual(self.plan(later)["action"], "already")
        self.assertIsNone(prwatch.would_block(self.plan(later)))

    def test_an_approval_after_the_hold_means_a_new_hold(self):
        approved = [review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=60), review(2, "APPROVED", "ok")]
        plan = self.plan(approved)
        self.assertEqual((plan["action"], [a["id"] for a in plan["asks"]]), ("replace", [1]))
        self.assertEqual(prwatch.would_block(plan), "CI on old main")

    def test_the_guard_recognises_exactly_its_own_words(self):
        for fields in ({}, {"mergeable": "CONFLICTING", "base": MAIN}):
            body = self.plan(**fields)["body"]
            self.assertTrue(prwatch.is_guard_ask(body), body)
            self.assertEqual(self.plan([review(1, "CHANGES_REQUESTED", body)], **fields)["action"], "already")
        # a finding of mine that starts like a hold is not one: the guard posts its own hold
        plan = self.plan([review(1, "CHANGES_REQUESTED", LOOKALIKE)])
        self.assertEqual((plan["action"], plan["asks"]), ("hold", []))
        self.assertIsNone(prwatch.standing_hold([review(1, "CHANGES_REQUESTED", LOOKALIKE)], "octo"))

    def test_release_once_checks_ran_on_the_latest_main(self):
        plan = self.plan([review(1, "CHANGES_REQUESTED", HOLD)], base=MAIN)
        self.assertEqual(plan["action"], "release")
        self.assertIsNone(prwatch.would_block(plan))


class Age(unittest.TestCase):
    """The age on a card is the time of the thing its reason names, not of the newest log line."""
    EVENTS = [("2026-09-25T09:00:00Z", "new PR by james: Add a thing"),
              ("2026-09-25T13:05:31Z", "new replies or reviews from james")]

    def since(self, turn, events=EVENTS, marked=None, **pr):
        return server.since_of(pr, turn, list(events), marked)

    def test_a_hold_after_the_reply_does_not_reset_it(self):
        # actions.log (the guard's hold at 14:10:49) is not read for a "your turn" card at all
        self.assertEqual(self.since("me", waitingForReview="new replies or reviews from james", rebaseBlock=True,
                                    holdAt="2026-09-25T14:10:49Z"), "2026-09-25T13:05:31Z")
        self.assertIsNone(self.since("me", waitingForReview="pushed a -> b"), "not logged yet: no age")

    def test_author_turn_uses_the_hold_the_request_the_run_or_the_last_look(self):
        self.assertEqual(self.since("author", rebaseBlock=True, holdAt="2026-09-25T14:10:49Z"), "2026-09-25T14:10:49Z")
        self.assertEqual(self.since("author", changesRequested=True, changesAt="2026-09-25T11:00:00Z"),
                         "2026-09-25T11:00:00Z")
        self.assertEqual(self.since("author", ci={"state": "red", "redAt": "2026-09-25T12:00:00Z"}), "2026-09-25T12:00:00Z")
        self.assertEqual(self.since("author", marked="2026-09-25T10:00:00Z", ci={"state": "green"}), "2026-09-25T10:00:00Z")
        self.assertEqual(self.since("author", mergeable="CONFLICTING"), "2026-09-25T13:05:31Z")

    def test_the_status_reads_only_events_log(self):
        folder = tempfile.mkdtemp()
        saved = server.WATCH_DIR
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.write("2026-09-25T13:05:31Z api PR 209 (291 lines): new replies or reviews from james · review: auto\n")
        with open(os.path.join(folder, "actions.log"), "w") as out:
            out.write(f"2026-09-25T14:10:49Z api PR 209: request changes: {HOLD}\n")
        try:
            server.WATCH_DIR = folder
            lines = server.event_lines()
        finally:
            server.WATCH_DIR = saved
        self.assertEqual(lines, {("api", 209): [("2026-09-25T13:05:31Z", "new replies or reviews from james")]})


class Health(unittest.TestCase):
    W = {"running": True, "installed": True, "paused": None, "secondsAgo": 20, "interval": 60, "lastCheck": stamp()}

    def test_levels(self):
        ok = server.health_of(self.W, {"lastGoodAt": stamp(), "repos": {"api": {"ok": True}}})
        self.assertEqual((ok["level"], ok["kind"]), ("green", "ok"))
        paused = server.health_of(dict(self.W, paused={"since": stamp(40), "until": None}), {})
        self.assertEqual((paused["level"], paused["kind"]), ("grey", "paused"))
        stopped = server.health_of(dict(self.W, running=False), {})
        self.assertEqual((stopped["level"], stopped["text"]), ("red", "Stopped"))
        late = server.health_of(dict(self.W, secondsAgo=900), {})
        self.assertEqual((late["level"], late["text"]), ("red", "Stopped"))

    def test_github_down_and_repeated_failures(self):
        down = {"badSince": stamp(10), "repos": {"api": {"ok": False, "kind": "down", "error": "error connecting"},
                                                  "web": {"ok": False, "kind": "down", "error": "error connecting"}}}
        chip = server.health_of(self.W, down)
        self.assertEqual((chip["level"], chip["kind"], chip["since"]), ("amber", "down", down["badSince"]))
        failing = {"repos": {"api": {"ok": False, "kind": "error", "step": "block", "failures": 3, "error": "x"},
                             "web": {"ok": True}}}
        self.assertEqual(server.health_of(self.W, failing)["text"], "api: block failed 3 times")

    def test_one_failed_check_is_never_ok(self):
        http500 = {"ok": False, "kind": "error", "step": "watch", "failures": 1, "error": "gh api: HTTP 500"}
        both = server.health_of(self.W, {"lastGoodAt": stamp(5), "repos": {"api": dict(http500), "web": dict(http500)}})
        self.assertEqual((both["level"], both["text"]), ("amber", "GitHub error in api, web"))
        mixed = {"repos": {"api": {"ok": False, "kind": "down", "step": "watch", "failures": 1, "error": "error connecting"},
                           "web": dict(http500)}}
        self.assertEqual(server.health_of(self.W, mixed)["text"], "GitHub error in api, web")
        one = server.health_of(self.W, {"repos": {"api": dict(http500), "web": {"ok": True}}})
        self.assertEqual((one["level"], one["text"]), ("amber", "api: watch failed"))
        fetch = {"repos": ["web"], "kind": "error", "detail": "web: HTTP 500"}
        seen = server.health_of(self.W, {"repos": {"api": {"ok": True}, "web": {"ok": True}}}, fetch=fetch)
        self.assertEqual((seen["level"], seen["text"]), ("amber", "GitHub error in web"),
                         "the banner shows an error: the chip does not say OK")

    def test_auth_and_wrong_login_are_red(self):
        auth = {"repos": {"api": {"ok": False, "kind": "auth", "error": "gh auth login"}}}
        self.assertEqual(server.health_of(self.W, auth)["text"], "gh not logged in")
        wrong = {"repos": {"api": {"ok": False, "kind": "error", "error": "gh is logged in as bob, not octo: nothing posted"}}}
        chip = server.health_of(self.W, wrong)
        self.assertEqual((chip["level"], chip["text"]), ("red", "gh is logged in as bob, not octo"))


class Words(unittest.TestCase):
    def test_short_event(self):
        self.assertEqual(prwatch.short_event("api", "PR 209 (291 lines): new replies or reviews from james"),
                         ("api #209: reply from james", 209))
        self.assertEqual(prwatch.short_event("api", "PR 7 (3 lines): pushed abc1234 -> def5678")[0], "api #7: new push")

    def test_timeline_wording_uses_the_guard_words(self):
        held = prwatch.describe("web PR 77: request changes: " + HOLD, "action")
        self.assertEqual((held["short"], held["kind"]), ("web #77 held: checks ran on old main", "held"))
        released = prwatch.describe("web PR 77: dismiss 5 (runs on main b0b0b0b)", "action")
        self.assertEqual(released["short"], "web #77 released: checks now on latest main")
        for why in ("guard turned off", "watcher removed"):
            said = prwatch.describe(f"web PR 80: released from the dashboard ({why})", "action")
            self.assertEqual((said["short"], said["kind"]), (f"web #80 released: {why}", "released"))

    def test_errors_are_one_line(self):
        self.assertEqual(prwatch.one_line("error connecting to api.github.com\ncheck your internet connection"),
                         "error connecting to api.github.com check your internet connection")

    def test_recent_skips_the_extra_lines_of_an_old_multi_line_error(self):
        folder = tempfile.mkdtemp()
        saved = server.WATCH_DIR
        with open(os.path.join(folder, "actions.log"), "w") as out:
            out.write(f"{stamp(3)} api block failed: gh api repos/acme/api: error connecting to api.github.com\n"
                      "check your internet connection or https://githubstatus.com\n"
                      f"{stamp(1)} web PR 77: request changes: {HOLD}\n")
        try:
            server.WATCH_DIR = folder
            items = server.tail("actions.log", "action", {})
        finally:
            server.WATCH_DIR = saved
        self.assertEqual([item["short"] for item in items], ["api: block failed", "web #77 held: checks ran on old main"])

    def test_failure_kinds(self):
        self.assertEqual(prwatch.failure_kind("error connecting to api.github.com"), "down")
        self.assertEqual(prwatch.failure_kind("To get started with GitHub CLI, please run:  gh auth login"), "auth")
        self.assertEqual(prwatch.failure_kind("HTTP 404: Not Found"), "error")

    def test_applescript_text_keeps_unicode(self):
        self.assertEqual(prwatch.applescript_text('a "b" · c'), '"a \\"b\\" · c"')


class Config(unittest.TestCase):
    def test_guard_alias(self):
        config = {"github_host": "github.com", "me": "octo"}
        self.assertFalse(prwatch.repo_entry(config, {"repo": "a/b", "stale_main_guard": False})["blocker"])
        self.assertTrue(prwatch.repo_entry(config, {"repo": "a/b"})["blocker"])
        self.assertFalse(prwatch.repo_entry(config, {"repo": "a/b", "blocker": False, "stale_main_guard": True})["blocker"])

    def test_example_values_are_found(self):
        with open(os.path.join(REPO, "config.example.json")) as source:
            example = json.load(source)
        self.assertEqual(prwatch.example_values(example), ["me", "repos.0", "repos.1", "repos.2"])
        fresh = setup.new_config("github.com", "octo", ["acme/api", "acme/web"])
        self.assertEqual(prwatch.example_values(fresh), [])
        self.assertEqual([r["name"] for r in fresh["repos"]], ["api", "web"])
        for key in ("jira_site", "jira_team", "tickets_dir", "reference_repos", "auto_update"):
            self.assertIn(key, example, key)
            self.assertIn(key, example["_help"], key)

    def test_timed_pause_runs_out(self):
        folder = tempfile.mkdtemp()
        config = {"state_dir": folder}
        prwatch.set_paused(config, 3600)
        self.assertIsNotNone(prwatch.pause_state(config)["until"])
        prwatch.write_json(prwatch.pause_path(config), {"since": stamp(120), "until": stamp(60)})
        self.assertIsNone(prwatch.pause_state(config))
        self.assertIsNotNone(prwatch.pause_state(config, raw=True))
        prwatch.set_paused(config)
        self.assertIsNone(prwatch.pause_state(config)["until"])


class Hook(unittest.TestCase):
    def test_merge_keeps_other_settings_and_backs_up(self):
        folder = tempfile.mkdtemp()
        os.makedirs(os.path.join(folder, ".claude"))
        path = os.path.join(folder, ".claude", "settings.local.json")
        with open(path, "w") as out:
            json.dump({"permissions": {"allow": ["Bash(ls:*)"]}}, out)
        status, _, backup, _ = setup.merge_hook(folder, dry=True)
        self.assertEqual(status, "would add")
        with open(path) as saved:
            self.assertNotIn("hooks", json.load(saved))
        status, _, backup, _ = setup.merge_hook(folder)
        self.assertEqual(status, "added")
        self.assertTrue(os.path.exists(backup))
        with open(path) as saved:
            merged = json.load(saved)
        self.assertEqual(merged["permissions"], {"allow": ["Bash(ls:*)"]})
        self.assertIn("bin/session-start.sh", merged["hooks"]["SessionStart"][0]["hooks"][0]["command"])
        self.assertEqual(setup.merge_hook(folder)[0], "present")

    def test_rules_carry_the_real_paths(self):
        rules = setup.rules({"label": "x.pr-watch"}, hook_dirs=["/tmp/some-repo"])
        self.assertTrue(any("x.pr-watch.plist" in rule for rule in rules))
        self.assertIn('"Edit(/tmp/some-repo/.claude/settings.local.json)"', rules)


if __name__ == "__main__":
    unittest.main()
