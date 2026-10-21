"""A failing check gets a short pass that investigates it and suggests a fix (bin/checkpass.py, bin/checkread.py,
bin/shortpass.py). The maintainer: "if tests fail, comment with an investigation result and fix suggestion". Its
look queues one pass per (head, check) from the cards' read; on others' PRs the findings are a section of the triage
note (one comment while there is none), gone when the checks turn green; yours stay on the card. No sandbox: plain
functions, gh answered here (nothing reaches GitHub)."""
import contextlib
import importlib.util
import io
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
import checkpass  # noqa: E402
import checkread  # noqa: E402
import ghbrowser  # noqa: E402
from guard import api as guard  # noqa: E402
import launches  # noqa: E402
from reviews import records  # noqa: E402
import passfolder  # noqa: E402
import permrules  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402
import selfreview  # noqa: E402
import shortpass  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD, NEXT = "1990000aaaa", "2000000bbbb"
URL = "https://github.com/acme/api/actions/runs/402246/job/9001"
NOTE = "**Triage — head `1990000`.** Nothing outstanding.\n"
FILE = "## test\nVerdict: infra, not this PR; a re-run should clear it.\n\n- What failed: the Kafka container crashed.\n"
BOTH = FILE + "\n## lint\nVerdict: the PR: `Optional<Order>` is unwrapped twice.\n\n- Suggestion: unwrap it once.\n"
YOURS = "## test\nVerdict: main's: fix the Kafka container's wait in its own small PR, then rebase this one on it.\n\n" \
        "- What failed: the Kafka container crashed.\n"   # your PR's red required check: its fix named


def check(name="test", required=True, url=URL, at="2026-10-07T08:00:00Z"):
    return {"name": name, "required": required, "url": url, "at": at}


def cards(head=HEAD, failing=(), mine=False, author="mia", draft=False):
    pr = {"number": 12, "head": head, "lines": 40, "author": author, "draft": draft,
          "ci": {"state": "red" if failing else "green", "failing": list(failing)}}
    return {"prs": [], "mine": [pr]} if mine else {"prs": [pr], "mine": []}


class GitHub:
    """gh's answers by what is asked; every call kept."""

    def __init__(self, comments=(), posted=88):
        self.calls, self.comments, self.posted = [], list(comments), posted

    def __call__(self, host, *args, payload=None, timeout=120):
        self.calls.append(args)
        if args[:3] == ("api", "-X", "POST"):
            return {"id": self.posted}
        if args[0] == "api" and "/comments?per_page=100" in args[-1]:
            return self.comments
        return None

    def writes(self):
        return [(args[2], next(arg for arg in args if str(arg).startswith("repos/")))
                for args in self.calls if args[:2] == ("api", "-X")]

    def body(self, method):
        found = [args for args in self.calls if args[:3] == ("api", "-X", method)]
        return next(arg for arg in found[-1] if str(arg).startswith("body="))[5:]


class Base(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "review_level": "full", "rules": [], "groups": {}, "repos": [API]}
        self.queued, self.events = [], []
        for name, value in (("review_decision", (True, "auto")), ("count_auto", None), ("login_problem", None)):
            patcher = mock.patch.object(prwatch, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.github = GitHub()
        patcher = mock.patch.object(prwatch, "gh", side_effect=lambda *a, **k: self.github(*a, **k))
        patcher.start()
        self.addCleanup(patcher.stop)

    def look(self, read, background_on=True, config=None):
        return checkpass.look(config or self.config, API, read, background_on,
                              queue=lambda *args: self.queued.append(args), log=self.events.append)

    def record(self):
        return failingchecks.of(self.state, "api", 12)

    def read_by_a_pass(self, names=("test",), head=HEAD, text=FILE):
        failingchecks.change(self.state, "api", 12, {"reading": {"head": head[:7], "names": list(names)}})
        own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, own, True)
        with open(os.path.join(own, failingchecks.FILE_NAME), "w") as out:
            out.write(text)
        return own


class Look(Base):

    def test_a_red_check_queues_one_pass_per_head_and_a_push_that_fails_it_again_another(self):
        self.look(cards())                             # the first look: nothing fails
        self.look(cards(failing=[check()]))
        self.assertEqual(self.queued, [(API, 12, 40, "auto", {"head": HEAD[:7], "names": ["test"]}, False)])
        self.assertEqual(self.events, ["api PR 12 (40 lines): test failed · review: failing-check pass"])
        self.assertEqual(prwatch.count_auto.call_count, 1, "counted toward the daily limit")
        self.look(cards(failing=[check()]))
        self.assertEqual(len(self.queued), 1, "the same check at the same head: no second pass")
        self.assertEqual(prwatch.count_auto.call_count, 1, "nor a second count")
        self.look(cards(head=NEXT, failing=[check()]))
        self.assertEqual(self.queued[-1][4], {"head": NEXT[:7], "names": ["test"]})
        self.look(cards(head=NEXT, failing=[check(), check("lint")]))
        self.assertEqual(len(self.queued), 3, "another check failing at that head: one more pass")

    def test_a_check_github_does_not_require_gets_no_pass_and_no_section_only_its_event_line(self):
        """Item: "A check GitHub does not require gets no failing-check pass …". On trading #198 (2026-10-12) the pass
        suggested splitting the PR, twice, to turn the size labeler green; the maintainer: "CI red should ignore PR
        size labeler, its non blocking", then "yes" to no pass for a check GitHub does not require."""
        labeler = check("labeler", False)
        self.look(cards())
        self.look(cards(failing=[labeler]))
        self.assertEqual(self.queued, [])
        self.assertEqual(self.events, ["api PR 12 (40 lines): labeler failed · review: no failing-check pass "
                                       "(not required)"])
        self.assertEqual(prwatch.count_auto.call_count, 0, "nothing counted toward the daily limit")
        self.look(cards(failing=[labeler]))
        self.assertEqual(len(self.events), 1, "its line once per head")
        self.assertEqual(checkpass.unread(self.record()), [], "checks-start has nothing to name")
        self.look(cards(head=NEXT, failing=[labeler], mine=True, author="me"))
        self.assertEqual(self.queued, [], "nor on your PR")
        self.assertEqual(self.github.writes(), [], "no section on GitHub")

    def test_an_older_pass_s_fold_of_a_check_github_does_not_require_leaves_the_section(self):
        self.look(cards())
        self.look(cards(failing=[check("labeler", False)]))
        failingchecks.change(self.state, "api", 12, {
            "found": {"labeler": {"verdict": "the PR: split it in two.", "details": "- x", "head": HEAD[:7]}},
            "posted": {"where": "comment", "id": 88, "block": "an older pass's section"}})
        self.assertEqual(failingchecks.block(self.record()), "")
        self.github.comments = [{"id": 88, "user": {"login": "me"}, "body": failingchecks.comment("an older one")}]
        self.look(cards(failing=[check("labeler", False)]))
        self.assertEqual(self.github.writes(), [("DELETE", "repos/acme/api/issues/comments/88")])

    def test_with_a_required_check_failing_too_one_pass_names_only_the_required_one(self):
        self.look(cards())
        self.look(cards(failing=[check(), check("labeler", False)]))
        self.assertEqual(self.queued, [(API, 12, 40, "auto", {"head": HEAD[:7], "names": ["test"]}, False)])
        self.assertEqual(self.events, ["api PR 12 (40 lines): test, labeler failed · review: failing-check pass"])
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        self.github = lambda host, *args, **kw: {"headRefOid": HEAD, "baseRefName": "main", "files": []}
        given = mock.Mock(side_effect=lambda repo, one, branch, mine=False: [f"=== {one['name']} read"])
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh_text", return_value="main"), \
                mock.patch.object(checkread, "check_text", given), contextlib.redirect_stdout(out):
            self.assertEqual(checkpass.start_info(self.config, API, 12, folder, folder), 0)
        self.assertIn("=== test read", out.getvalue())
        self.assertNotIn("labeler", out.getvalue(), "checks-start names the required one only")
        self.assertEqual(self.record()["reading"]["names"], ["test"])

    def test_the_first_look_only_notes_what_fails(self):
        self.look(cards(failing=[check()]))
        self.look(cards(failing=[check()]))
        self.assertEqual((self.queued, self.events), ([], []))

    def test_not_reviewed_gets_nothing_the_setting_off_no_pass_and_a_draft_is_not_looked_at(self):
        self.look(cards())
        level = dict(self.config, rules=[{"author": "mia", "review_level": "none"}])
        self.look(cards(failing=[check()]), config=level)
        self.assertEqual((self.queued, self.events), ([], []), "Not reviewed: no event either")
        self.look(cards(head=NEXT, failing=[check()]), config=dict(self.config, investigate_checks=False))
        self.assertEqual(self.queued, [])
        self.assertEqual(self.events, ["api PR 12 (40 lines): test failed · review: no failing-check pass (off)"])
        self.look(cards(head="3000000cccc", failing=[check()], draft=True))
        self.assertEqual(self.record()["head"], NEXT[:7], "another's draft: its record kept as it was")
        self.assertEqual(prwatch.count_auto.call_count, 0, "nothing counted")

    def test_your_own_pr_queues_a_private_pass_also_on_a_draft(self):
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[check()], mine=True, author="me", draft=True))
        self.assertEqual(self.queued[0][5], True)

    def test_your_pr_s_third_red_attempt_on_the_same_head_queues_a_new_pass_another_s_does_not(self):
        """Item: "A red required check on your PR is yours to fix". The maintainer (2026-10-08), on a PR whose run
        went red on attempts 1, 2 and 3, the third on another test, while one pass had read the first: "you say not
        this PR, check the ticket workflow about how we treat failing tests that are not ours"."""
        first, third = check(at="2026-10-08T08:00:00Z"), check(at="2026-10-08T08:40:00Z")
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[first], mine=True, author="me"))
        self.look(cards(failing=[first], mine=True, author="me"))
        self.assertEqual(len(self.queued), 1, "the same failure: one pass")
        self.look(cards(failing=[third], mine=True, author="me"))
        self.assertEqual(len(self.queued), 2, "a new failing attempt on the same head: a new pass")
        self.assertEqual(self.queued[-1][4], {"head": HEAD[:7], "names": ["test"]})
        self.assertEqual((self.record()["queued"], self.record()["tried"]), (["test"], {"test": third["at"]}))
        self.look(cards(failing=[third], mine=True, author="me"))
        self.assertEqual(len(self.queued), 2, "and only once")

    def test_another_s_new_failing_attempt_on_the_same_head_queues_no_new_pass(self):
        self.look(cards())
        self.look(cards(failing=[check(at="2026-10-08T08:00:00Z")]))
        self.look(cards(failing=[check(at="2026-10-08T08:40:00Z")]))
        self.assertEqual(len(self.queued), 1, "another's PR: one pass per head, as today")

    def test_a_check_that_turns_green_leaves_the_section_and_its_comment_goes_when_none_is_left(self):
        self.look(cards())
        self.look(cards(failing=[check()]))
        own = self.read_by_a_pass()
        self.assertEqual(checkpass.end(self.config, API, 12, own, private=False)[0], 0)
        self.assertEqual(self.github.writes(), [("POST", "repos/acme/api/issues/12/comments")])
        self.github.comments = [{"id": 88, "user": {"login": "me"}, "body": self.github.body("POST")}]
        self.look(cards(failing=[]))
        self.assertEqual(self.github.writes()[-1], ("DELETE", "repos/acme/api/issues/comments/88"))
        self.assertIsNone(self.record().get("posted"))
        self.github.comments = []
        self.look(cards(failing=[check()]))            # red again at the same head: no new pass, its reading again
        self.assertEqual([args[3] for args in self.queued], ["auto", None], "the first pass, then its drop when green")
        self.assertEqual(self.github.writes()[-1], ("POST", "repos/acme/api/issues/12/comments"))
        self.assertIn("<b>test</b> (required)", self.github.body("POST"))


class OnGitHub(Base):

    def setUp(self):
        super().setUp()
        self.look(cards())
        self.look(cards(failing=[check(), check("lint")]))

    def test_the_findings_go_into_the_triage_note_in_place_one_fold_per_check(self):
        self.github.comments = [{"id": 77, "user": {"login": "me"}, "body": NOTE}]
        self.assertEqual(checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)[0], 0)
        self.assertEqual(self.github.writes(), [("PATCH", "repos/acme/api/issues/comments/77")])
        body = self.github.body("PATCH")
        self.assertTrue(body.startswith(NOTE.rstrip()), "the note as the review wrote it, first")
        self.assertIn("**Failing checks at `1990000`**", body)
        self.assertIn("<summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — infra, not this PR; a re-run should "
                      "clear it.</summary>\n<br>\n\n- What failed: the Kafka container crashed.\n\n</details>", body)
        self.assertEqual(self.record()["posted"]["where"], "note")

    def test_checks_end_prints_the_section_as_posted_so_the_session_reads_no_comment(self):
        """Errors, 2026-10-07: a pass ran `gh pr view … --jq ".comments[-1].body"` only to check its words in the
        note, and was refused: its list has no gh read of the PR. checks-end now prints them, note or comment."""
        note = [{"id": 77, "user": {"login": "me"}, "body": NOTE}]
        for comments, said, method in ((note, "failing checks in its triage note", "PATCH"),
                                       ([], "failing checks posted as one comment", "POST")):
            with self.subTest(said=said):
                self.github.comments = comments
                code, message = checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)
                self.assertEqual(code, 0)
                self.assertEqual(message.split("\n")[:2], [f"api PR 12: {said}", "On GitHub it now reads:"])
                printed = "\n".join(message.split("\n")[2:])
                self.assertIn("<b>test</b> (required) — infra, not this PR", printed)
                self.assertIn(printed, self.github.body(method), "what GitHub got")

    def test_with_no_triage_note_one_comment_which_the_next_note_takes_in(self):
        checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)
        self.assertTrue(self.github.body("POST").startswith(failingchecks.comment("")[:20]))
        text = checkpass.into_note(self.config, API, 12, NOTE)
        self.assertIn("<b>test</b> (required)", text)
        self.assertTrue(text.startswith(NOTE.rstrip()))
        checkpass.noted(self.config, API, 12, 99)
        self.assertEqual(self.github.writes()[-1], ("DELETE", "repos/acme/api/issues/comments/88"))
        self.assertEqual(self.record()["posted"]["where"], "note")
        self.assertEqual(checkpass.into_note(self.config, API, 12, ""), "", "no note: none made of the section")

    def test_a_check_that_turns_green_leaves_the_note_s_section_and_the_section_goes_with_the_last(self):
        self.github.comments = [{"id": 77, "user": {"login": "me"}, "body": NOTE}]
        checkpass.end(self.config, API, 12, self.read_by_a_pass(names=("test", "lint"), text=BOTH), private=False)
        both = self.github.body("PATCH")
        self.assertIn("<b>lint</b> (required) — the PR: `Optional&lt;Order&gt;` is unwrapped twice.", both)
        self.github.comments = [{"id": 77, "user": {"login": "me"}, "body": both}]
        self.look(cards(failing=[check()]))            # lint green
        one = self.github.body("PATCH")
        self.assertIn("<b>test</b>", one)
        self.assertNotIn("<b>lint</b>", one)
        self.github.comments = [{"id": 77, "user": {"login": "me"}, "body": one}]
        self.look(cards(failing=[]))
        self.assertEqual(self.github.body("PATCH"), NOTE.rstrip() + "\n", "the note as the review wrote it")
        self.assertEqual(self.github.writes()[-1], ("PATCH", "repos/acme/api/issues/comments/77"))
        self.assertIsNone(self.record().get("posted"))

    def test_a_pass_whose_file_lacks_a_check_is_refused_and_nothing_is_posted(self):
        own = self.read_by_a_pass(names=("test", "lint"))
        code, message = checkpass.end(self.config, API, 12, own, private=False)
        self.assertEqual((code, message), (1, 'no "## lint" section'))
        self.assertEqual(self.github.writes(), [])
        self.assertEqual(checkpass.end(self.config, API, 12, own, private=False, none=True)[0], 0)


class Start(Base):

    def test_one_check_that_does_not_read_leaves_the_others_read(self):
        self.look(cards())
        self.look(cards(failing=[check("lint"), check()]))
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)

        def text(repo, one, branch, mine=False):
            if one["name"] == "lint":
                raise RuntimeError("gh: the log is not there yet")
            return [f"=== {one['name']} read"]

        self.github = lambda host, *args, **kw: {"headRefOid": HEAD, "baseRefName": "main", "files": []}
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh_text", return_value="main"), \
                mock.patch.object(checkread, "check_text", side_effect=text), contextlib.redirect_stdout(out):
            code = checkpass.start_info(self.config, API, 12, folder, folder)
        self.assertEqual(code, 0)
        self.assertIn("=== lint: could not read it: gh: the log is not there yet.", out.getvalue())
        self.assertIn("=== test read", out.getvalue())
        self.assertEqual(self.record()["reading"], {"head": HEAD[:7], "names": ["lint", "test"],
                                                    "failed": {"lint": check()["at"], "test": check()["at"]}})


class EndPass(Base):

    def test_the_triage_note_takes_the_section_in_and_the_comment_of_its_own_goes(self):
        spec = importlib.util.spec_from_file_location("watch_prs", os.path.join(REPO, "bin", "watch-prs.py"))
        watch = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(watch)
        self.look(cards())
        self.look(cards(failing=[check()]))
        checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)   # no note yet: its comment, 88
        self.github.comments = []
        posted = mock.patch.object(watch.prwatch, "gh", side_effect=lambda host, *args, **kw:
                                   {"id": 99} if "--jq" in args else self.github(host, *args, **kw))
        with posted:
            text = checkpass.into_note(self.config, API, 12, NOTE)
            said = watch.post_note(API, 12, text, "the note", lambda new: checkpass.noted(self.config, API, 12, new))
        self.assertIn("triage note posted (99)", said)
        self.assertEqual(self.github.writes()[-1], ("DELETE", "repos/acme/api/issues/comments/88"))
        self.assertEqual(self.record()["posted"]["id"], 99)


class Yours(Base):

    def test_a_private_one_writes_to_the_card_only(self):
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[check()], mine=True, author="me"))
        code, message = checkpass.end(self.config, API, 12, self.read_by_a_pass(text=YOURS), private=True)
        self.assertEqual((code, message), (0, "kept on the My PRs card; nothing went to GitHub"))
        self.assertEqual(self.github.calls, [])
        card = checkpass.card(self.config, "api", {"number": 12, "head": HEAD, "ci": {"failing": [check()]}})
        self.assertEqual(card["failing"][0]["found"]["verdict"],
                         "main's: fix the Kafka container's wait in its own small PR, then rebase this one on it.")
        moved = checkpass.card(self.config, "api", {"number": 12, "head": NEXT, "ci": {"failing": [check()]}})
        self.assertNotIn("found", moved["failing"][0], "a push: the reading was of the old head")

    def test_the_card_names_the_failing_test_the_pass_named_first(self):
        """Item: "My PRs' opened card ... lists the open items by owner", part 4: the row says the check's name and
        the failing test (dashboard/ui/mineitems/)."""
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[check()], mine=True, author="me"))
        named = YOURS.replace("the Kafka container crashed.", "`OrderTopicIT.publishes` timed out after 30 s.")
        self.assertEqual(checkpass.end(self.config, API, 12, self.read_by_a_pass(text=named), private=True)[0], 0)
        card = checkpass.card(self.config, "api", {"number": 12, "head": HEAD, "ci": {"failing": [check()]}})
        self.assertEqual(card["failing"][0]["found"]["failingTest"], "OrderTopicIT.publishes")

    def test_no_verdict_of_your_red_required_check_says_re_run_without_a_fix(self):
        """Item: "A red required check on your PR is yours to fix": checks-end refuses a verdict that says only
        "not this PR" or "re-run", names the check and keeps nothing; one not required may say so."""
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[check(), check("lint", False)], mine=True, author="me"))
        lint = "\n## lint\nVerdict: not this PR; re-run it.\n\n- What failed: the labeler's token.\n"
        code, message = checkpass.end(self.config, API, 12, self.read_by_a_pass(("test", "lint"), text=FILE + lint),
                                      private=True)
        self.assertEqual(code, 1)
        self.assertIn("the verdict of test says only re-run or not this PR", message)
        self.assertIn("in its own small PR to rebase this one on", message)
        self.assertNotIn("found", self.record(), "nothing kept")
        code, _ = checkpass.end(self.config, API, 12, self.read_by_a_pass(("test", "lint"), text=YOURS + lint),
                                private=True)
        self.assertEqual(code, 0, "lint is not required: it may")
        self.assertEqual(checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)[0], 0,
                         "another's PR keeps today's verdicts")


class Held(Base):

    def listed(self, sessions):
        from core import files
        self.config["auto_review"] = {"enabled": True}
        files.write_json(background.home(self.config, "queue.json"), [
            {"repo": "api", "pr": 12, "lines": 3, "why": "auto", "at": "2026-10-20T14:36:00Z", "checks": {"head": "a"}}])
        files.write_json(background.home(self.config, "sessions.json"), sessions)
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(prwatch, "live_claims", return_value={}):
            return background.listing(self.config)["checks"]["api#12"]

    def test_a_pass_in_line_names_the_open_review_window_it_waits_for(self):
        window = {"repo": "api", "pr": 12, "startedAt": "2026-10-20T14:00:00Z", "passEndedAt": "2026-10-20T14:20:00Z"}
        self.assertEqual(self.listed({"pr-watch-api-12": window}).get("windowOpen"), True)

    def test_a_pass_in_line_says_you_have_the_window_open(self):
        window = {"repo": "api", "pr": 12, "startedAt": "2026-10-20T14:00:00Z", "passEndedAt": "2026-10-20T14:20:00Z"}
        with mock.patch.object(reviews.sessionend, "busy", return_value=True):
            self.assertEqual(self.listed({"pr-watch-api-12": window}).get("windowOpen"), "open")

    def test_a_pass_in_line_says_the_review_owes_an_answer(self):
        window = {"repo": "api", "pr": 12, "startedAt": "2026-10-20T14:00:00Z", "passEndedAt": "2026-10-20T14:20:00Z",
                  "private": True}
        with mock.patch.object(reviewstop, "owed", return_value=True):
            self.assertEqual(self.listed({"pr-watch-api-12": window}).get("windowOpen"), "owes")

    def test_a_pass_in_line_names_no_wait_with_no_window_open(self):
        self.assertNotIn("windowOpen", self.listed({}))


class Due(Base):

    def test_a_pass_in_line_leaves_it_the_check_its_checks_go_green(self):
        self.look(cards())
        self.look(cards(failing=[check()]))
        self.queued.clear()
        self.look(cards(failing=[check()]))
        self.assertEqual(self.queued, [], "still red: stays")
        self.look(cards())
        self.assertEqual(self.queued, [(API, 12, None, None, True, False)], "green: taken off the line")
        self.queued.clear()
        self.look(cards())
        self.assertEqual(self.queued, [], "taken off once")

    def test_a_pass_in_line_starts_only_while_its_checks_still_fail_unread_at_its_head(self):
        self.look(cards())
        self.look(cards(failing=[check()]))
        entry = {"pr": 12, "checks": {"head": HEAD[:7], "names": ["test"]}}
        self.assertEqual(checkpass.still_due(self.config, API, entry), "")
        self.assertIsNone(checkpass.still_due(dict(self.config, investigate_checks=False), API, entry))
        self.assertIsNone(checkpass.still_due(self.config, API, dict(entry, checks={"head": "0000000"})))
        checkpass.end(self.config, API, 12, self.read_by_a_pass(), private=False)
        self.assertIsNone(checkpass.still_due(self.config, API, entry), "read already")

    def test_a_review_naming_a_likely_cause_never_skips_the_pass(self):
        """The maintainer, 2026-10-21 (auth #262): the pass always runs, whatever the review's findings say."""
        self.look(cards())
        self.look(cards(failing=[check()]))
        path = selfreview.record_path(self.config, "api", 12)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        prwatch.write_json(path, {"repo": "api", "pr": 12, "head": HEAD, "reviewedAt": "2026-10-20T14:00:00Z", "findings": [
            {"id": "f1", "file": "a.py", "line": 1, "problem": "likely cause: the failing test", "fix": "f",
             "since": "new", "mark": ""}]})
        entry = {"pr": 12, "checks": {"head": HEAD[:7], "names": ["test"]}}
        self.assertEqual(checkpass.still_due(self.config, API, entry), "")

    def test_your_pr_s_new_failure_on_the_same_head_is_read_again(self):
        """Item: "A red required check on your PR is yours to fix": once a pass read attempt 1, attempt 3's failure is
        unread: its pass starts and checks-start gives it, with the failure it reads."""
        first, third = check(at="2026-10-08T08:00:00Z"), check(at="2026-10-08T08:40:00Z")
        self.look(cards(mine=True, author="me"))
        self.look(cards(failing=[first], mine=True, author="me"))
        own = self.read_by_a_pass(text=YOURS)          # its file; checks-start gives the reading
        self.github = lambda host, *args, **kw: {"headRefOid": HEAD, "baseRefName": "main", "files": []}
        given = mock.Mock(return_value=["=== test read"])
        with mock.patch.object(prwatch, "gh_text", return_value="main"), \
                mock.patch.object(checkread, "check_text", given), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(checkpass.start_info(self.config, API, 12, own, own), 0)
        self.assertEqual(given.call_args.kwargs, {"mine": True}, "checks-start reads it as yours")
        self.assertEqual(self.record()["reading"]["failed"], {"test": first["at"]})
        with open(os.path.join(own, failingchecks.FILE_NAME), "w") as out:   # checks-start removed the old one
            out.write(YOURS)
        self.assertEqual(checkpass.end(self.config, API, 12, own, private=True)[0], 0)
        self.assertEqual(self.record()["found"]["test"]["failed"], first["at"])
        entry = {"pr": 12, "checks": {"head": HEAD[:7], "names": ["test"]}, "private": True}
        self.assertIsNone(checkpass.still_due(self.config, API, entry), "attempt 1 read")
        self.look(cards(failing=[third], mine=True, author="me"))
        self.assertEqual(checkpass.still_due(self.config, API, entry), "", "attempt 3: unread")
        self.assertEqual(checkpass.unread(self.record()), [third])
        self.assertEqual(checkpass.unread(dict(self.record(), mine=False)), [], "another's: read at this head")


class Reads(unittest.TestCase):

    def test_red_then_green_on_the_same_commit_is_flaky(self):
        self.assertTrue(checkread.flaky([(1, "failure"), (2, "success")], []))
        self.assertTrue(checkread.flaky([(1, "failure")], [(402300, "success")]))
        self.assertFalse(checkread.flaky([(1, "failure"), (2, "failure")], []))

    def test_what_checks_start_prints_says_flaky_and_shows_the_log_main_s_runs_and_artifacts(self):
        answers = {
            "repos/acme/api/actions/runs/402246": {"id": 402246, "run_attempt": 2, "workflow_id": 7, "name": "CI",
                                                   "event": "pull_request", "head_sha": HEAD,
                                                   "path": ".github/workflows/ci.yml"},
            "repos/acme/api/actions/runs/402246/attempts/1/jobs?per_page=100": {"jobs": [{"name": "test",
                                                                                          "conclusion": "success"}]},
            "repos/acme/api/actions/runs/402246/attempts/2/jobs?per_page=100": {"jobs": [{"name": "test",
                                                                                          "conclusion": "failure"}]},
            f"repos/acme/api/actions/runs?head_sha={HEAD}&per_page=30": {"workflow_runs": []},
            "repos/acme/api/actions/workflows/7/runs?branch=main&per_page=10": {"workflow_runs": [
                {"id": 370194, "created_at": "2026-08-05T10:00:00Z", "head_sha": "8662ef5aa", "conclusion": "success",
                 "run_attempt": 2}]},
            "repos/acme/api/actions/runs/370194/attempts/1": {"id": 370194, "run_attempt": 1, "conclusion": "failure"},
            "repos/acme/api/actions/runs/402246/artifacts?per_page=100": {"artifacts": [{"name": "trivy-report",
                                                                                        "size_in_bytes": 2048}]},
        }
        log = "test\tRun tests\t2026-10-07T08:00:01.0Z [ERROR] ContainerLaunch Container startup failed\n" \
              "test\tRun tests\t2026-10-07T08:00:02.0Z BUILD FAILURE"
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])), \
                mock.patch.object(prwatch, "gh_text", return_value=log):
            said = "\n".join(checkread.check_text(API, check(), "main"))
        self.assertIn("attempts on this commit: 1 success, 2 failure", said)
        self.assertIn("workflow CI (ci.yml) · run 402246", said, "the name checks-runs takes")
        self.assertIn("a flaky check, not the PR. Say so; no code change.", said)
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])), \
                mock.patch.object(prwatch, "gh_text", return_value=log):
            yours = "\n".join(checkread.check_text(API, check(), "main", mine=True))
        self.assertIn("a flaky test, still yours to fix: name the fix", yours)
        self.assertNotIn("not the PR", yours, "your PR: never not the PR")
        self.assertIn("[ERROR] ContainerLaunch Container startup failed", said)
        self.assertNotIn("Run tests\t", said, "gh's job and step columns left out")
        self.assertIn("run 370194 · 2026-08-05 · 8662ef5 · attempt 1 failure, attempt 2 success", said)
        self.assertIn("trivy-report (2048 bytes)", said)

    def test_main_s_run_shows_every_attempt_not_only_its_newest(self):
        """Item: "A failing check's pass says "slower since <commit>" …, and main's runs show every attempt". A pass
        on #74 said main's run on its base "is still queued": GitHub lists a run by its newest attempt, and its
        attempts 1 and 2 had failed. Each attempt's result is on the run's line; a run of one attempt reads no
        attempt."""
        answers = {
            "repos/acme/api/actions/workflows/7/runs?branch=main&per_page=10": {"workflow_runs": [
                {"id": 405537, "created_at": "2026-10-08T09:00:00Z", "head_sha": "4055370aa", "conclusion": None,
                 "status": "queued", "run_attempt": 3},
                {"id": 405400, "created_at": "2026-10-07T09:00:00Z", "head_sha": "4054000bb", "conclusion": "success",
                 "status": "completed", "run_attempt": 1}]},
            "repos/acme/api/actions/runs/405537/attempts/1": {"id": 405537, "run_attempt": 1, "status": "completed",
                                                              "conclusion": "failure"},
            "repos/acme/api/actions/runs/405537/attempts/2": {"id": 405537, "run_attempt": 2, "status": "completed",
                                                              "conclusion": "failure"},
        }
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])) as gh:
            said = checkread.main_runs(API, 7, "main")
        self.assertEqual(said, ["  run 405537 · 2026-10-08 · 4055370 · attempt 1 failure, attempt 2 failure, "
                                "attempt 3 queued",
                                "  run 405400 · 2026-10-07 · 4054000 · success"])
        self.assertEqual([call.args[-1] for call in gh.call_args_list if "/attempts/" in call.args[-1]],
                         ["repos/acme/api/actions/runs/405537/attempts/1",
                          "repos/acme/api/actions/runs/405537/attempts/2"], "the newest attempt is the run's own")

    def test_checks_log_of_a_green_run_gives_its_whole_log_where_a_timing_test_s_number_is(self):
        """A timing test's verdict compares its number on main's runs ("slower since <commit>", 850 → 5090 ms), and a
        green run has no failed log: checks-log gives its whole log, saved or short, and says so."""
        whole = "test\tRun tests\t2026-10-07T08:00:01.0Z checkout_p99_ms=850\n" \
                "test\tRun tests\t2026-10-07T08:00:02.0Z BUILD SUCCESS"
        logs = {"--log-failed": "", "--log": whole}
        own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, own, True)
        with mock.patch.object(prwatch, "gh_text", side_effect=lambda host, *args, **kw: logs[args[-1]]) as gh:
            said = checkread.READS["checks-log"](API, ["405400", "--whole"], own)
        path = os.path.join(own, "logs", "run-405400.log")
        self.assertEqual(said, f"run 405400 has no failed log: its whole log (2 lines) is in {path}: Read and grep it "
                               "there.")
        with open(path, encoding="utf-8") as saved:
            self.assertIn("checkout_p99_ms=850", saved.read())
        self.assertEqual([call.args[-1] for call in gh.call_args_list], ["--log-failed", "--log"],
                         "its failed log first: a red run's stays its failed log")
        with mock.patch.object(prwatch, "gh_text", side_effect=lambda host, *args, **kw: logs[args[-1]]):
            short = checkread.READS["checks-log"](API, ["405400"], own)
        self.assertTrue(short.startswith("--- run 405400 has no failed log: its whole log, short\n"), short)
        self.assertIn("checkout_p99_ms=850", short)

    def test_checks_log_reads_an_attempt_before_the_newest(self):
        """main's run 405537 failed on attempts 1 and 2 and waits for a third: gh has no log of the queued newest
        attempt, so checks-log <run> --attempt <n> reads an earlier one's, saved apart from the run's own."""
        log = "test\tRun tests\t2026-10-08T08:00:01.0Z checkout_p99_ms=3766\n" \
              "test\tRun tests\t2026-10-08T08:00:02.0Z [ERROR] p99 3766 ms over 2000"
        own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, own, True)
        with mock.patch.object(prwatch, "gh_text", return_value=log) as gh:
            said = checkread.READS["checks-log"](API, ["405537", "--attempt", "2", "--whole"], own)
        path = os.path.join(own, "logs", "run-405537-attempt-2.log")
        self.assertEqual(said, f"run 405537 attempt 2's whole failed log (2 lines) is in {path}: Read and grep it "
                               "there.")
        self.assertEqual(gh.call_args.args, ("github.com", "run", "view", "405537", "-R", "acme/api", "--attempt",
                                             "2", "--log-failed"))
        with mock.patch.object(prwatch, "gh_text", return_value=log) as gh:
            short = checkread.READS["checks-log"](API, ["405537", "--attempt", "1"], own)
        self.assertIn("checkout_p99_ms=3766", short)
        self.assertIn("--attempt", gh.call_args.args)

    def test_only_the_same_job_of_a_run_for_the_same_event_counts_as_the_same_commit(self):
        answers = {
            f"repos/acme/api/actions/runs?head_sha={HEAD}&per_page=30": {"workflow_runs": [
                {"id": 1, "workflow_id": 7, "event": "push", "conclusion": "success"},
                {"id": 2, "workflow_id": 7, "event": "pull_request", "conclusion": "failure"},
                {"id": 3, "workflow_id": 8, "event": "pull_request", "conclusion": "success"},
                {"id": 402246, "workflow_id": 7, "event": "pull_request", "conclusion": "failure"}]},
            "repos/acme/api/actions/runs/2/jobs?per_page=100": {"jobs": [{"name": "test", "conclusion": "success"},
                                                                         {"name": "lint", "conclusion": "failure"}]},
        }
        run = {"id": 402246, "workflow_id": 7, "event": "pull_request", "head_sha": HEAD}
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])) as gh:
            self.assertEqual(checkread.same_commit(API, run, "test"), [(2, "success")])
        self.assertNotIn("repos/acme/api/actions/runs/1/jobs?per_page=100", [call.args[-1] for call in gh.call_args_list],
                         "a push run tests the branch alone: not read")

    def test_checks_log_whole_saves_the_whole_failed_log_in_its_folder_and_says_where(self):
        """Errors 02ca1e071d3e (2026-10-08): a pass was refused `gh run view 405552 --log-failed --repo … > <its
        scratchpad>/pr-405552.log`, to Grep the whole log for the test order and the timings. checks-log <run> --whole
        saves it in the pass's own folder as gh prints it and says where; without --whole: the short view, no file."""
        log = "test\tRun tests\t2026-10-08T08:00:01.0Z Tests run: 412, Failures: 1\n" \
              "test\tRun tests\t2026-10-08T08:00:09.0Z [ERROR] OrderNfrTest.p95 took 2.4 s"
        own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, own, True)
        with mock.patch.object(prwatch, "gh_text", return_value=log) as gh:
            said = checkread.READS["checks-log"](API, ["405552", "--whole"], own)
        path = os.path.join(own, "logs", "run-405552.log")
        self.assertEqual(said, f"run 405552's whole failed log (2 lines) is in {path}: Read and grep it there.")
        with open(path, encoding="utf-8") as saved:
            self.assertEqual(saved.read(), log + "\n", "the whole log as gh prints it: its time stamps too")
        self.assertEqual(gh.call_args.args, ("github.com", "run", "view", "405552", "-R", "acme/api", "--log-failed"))
        with mock.patch.object(prwatch, "gh_text", return_value=log):
            short = checkread.READS["checks-log"](API, ["405553"], own)
        self.assertIn("--- its error lines (2 of 2)", short)
        self.assertNotIn("2026-10-08T08:00:09", short, "the short view drops the time stamps")
        self.assertEqual(os.listdir(os.path.join(own, "logs")), ["run-405552.log"], "the short view writes no file")

    def test_checks_runs_lists_a_workflow_s_last_runs_on_every_branch(self):
        """Errors, 2026-10-07: a pass was refused `gh run list --repo … --workflow code-quality.yml --limit 15`, to see
        if the check fails on other PRs too and if it ever passes. checks-runs prints that, branch and event too."""
        answers = {"repos/acme/api/actions/workflows/code-quality.yml/runs?per_page=15": {"workflow_runs": [
            {"id": 405077, "created_at": "2026-10-07T09:00:00Z", "head_branch": "main", "event": "push",
             "head_sha": "8662ef5aa", "conclusion": "failure"},
            {"id": 405001, "created_at": "2026-10-06T09:00:00Z", "head_branch": "feature/x", "event": "pull_request",
             "head_sha": "1234567bb", "conclusion": "success", "run_attempt": 2}]},
                   "repos/acme/api/actions/runs/405001/attempts/1": {"id": 405001, "conclusion": "failure"}}
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])):
            said = checkread.READS["checks-runs"](API, ["code-quality.yml"], "/s/own")
        self.assertEqual(said.splitlines(), [
            "code-quality.yml: its last 2 runs on every branch, newest first",
            "  run 405077 · 2026-10-07 · main · push · 8662ef5 · failure",
            "  run 405001 · 2026-10-06 · feature/x · pull_request · 1234567 · attempt 1 failure, attempt 2 success"])

    def test_checks_summary_shows_a_run_s_jobs_and_a_red_job_s_failed_steps_and_annotations(self):
        """Errors, 2026-10-07: a pass was refused `gh run view 405077 --repo …`, main's last run of the workflow, to
        see if it got past the same action. checks-summary prints the run, each job, and a red job's failed steps and
        annotations; a green job's are not read."""
        answers = {
            "repos/acme/api/actions/runs/405077": {"id": 405077, "name": "Code Quality", "workflow_id": 7,
                                                   "path": ".github/workflows/code-quality.yml", "head_branch": "main",
                                                   "event": "push", "head_sha": "8662ef5aa", "conclusion": "failure",
                                                   "created_at": "2026-10-07T09:00:00Z"},
            "repos/acme/api/actions/runs/405077/jobs?per_page=100": {"jobs": [
                {"id": 11, "name": "build", "conclusion": "success", "steps": [{"number": 1, "name": "Checkout",
                                                                               "conclusion": "success"}]},
                {"id": 12, "name": "checkstyle", "conclusion": "failure", "steps": [
                    {"number": 1, "name": "Checkout", "conclusion": "success"},
                    {"number": 4, "name": "Run checkstyle", "conclusion": "failure"},
                    {"number": 5, "name": "Upload report", "conclusion": "skipped"}]}]},
            "repos/acme/api/check-runs/12/annotations?per_page=20": [
                {"annotation_level": "failure", "path": "src/Order.java", "start_line": 42,
                 "message": "Line is longer than 120 characters"}],
        }
        with mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: answers.get(args[-1])) as gh:
            said = checkread.READS["checks-summary"](API, ["405077"], "/s/own")
        self.assertEqual(said.splitlines(), [
            "workflow Code Quality (code-quality.yml)",
            "run 405077 · 2026-10-07 · main · push · 8662ef5 · failure",
            "job build · success",
            "job checkstyle · failure",
            "  step 4 Run checkstyle · failure",
            "    failure · src/Order.java:42 · Line is longer than 120 characters"])
        self.assertNotIn("repos/acme/api/check-runs/11/annotations?per_page=20",
                         [call.args[-1] for call in gh.call_args_list], "a green job's annotations are not read")

    def test_the_workflow_checks_runs_takes_is_its_file_s_name_or_else_its_id(self):
        self.assertEqual(checkread.workflow_file({"path": ".github/workflows/code-quality.yml", "workflow_id": 7}),
                         "code-quality.yml")
        self.assertEqual(checkread.workflow_file({"workflow_id": 7}), "7", "no path: its id")
        for path in ("dynamic/github-code-scanning/codeql", "acme/.github/.github/workflows/x.yml@refs/heads/main"):
            self.assertEqual(checkread.workflow_file({"path": path, "workflow_id": 9}), "9", "not the repo's own file")

    def test_a_check_of_another_ci_has_only_its_page(self):
        self.assertEqual(checkread.ids("https://ci.example.com/build/12"), (None, None))
        self.assertEqual(checkread.ids(URL), (402246, 9001))
        said = checkread.check_text(API, check(url="https://ci.example.com/build/12"), "main")
        self.assertIn("Not a GitHub Actions job", said[1])


def allowed(command):
    """True when the failing-check pass's list lets `command` through and its launch does not refuse it."""
    return permrules.runs(command, checkpass.allowed_tools("/s/own", background.spelled, "/h"),
                          checkpass.denied_tools(background.spelled))


class Session(unittest.TestCase):

    def test_its_list_has_its_commands_the_log_as_written_reading_and_writing_only_in_its_folder(self):
        tools = checkpass.allowed_tools("/s/own", background.spelled, "/h")
        self.assertIn("Bash(gh run view * --log-failed)", tools)
        for step in ("checks-start", "checks-log", "checks-artifact", "checks-end"):
            self.assertIn(f"Bash(/h/watch-prs.py {step} *)", tools)
        self.assertEqual([tool for tool in tools if tool.startswith(("Edit", "Write"))],
                         ["Edit(//s/own/**)", "Write(//s/own/**)"])
        self.assertNotIn("Bash(gh *)", tools)

    def test_the_refused_comment_read_stays_off_its_list_and_its_prompt_says_checks_end_prints_it(self):
        """The list stays tight (DECISIONS "A background session's allowed list stays tight"): the step it was
        refused gets a pr-watch command, checks-end, which prints the section; the prompt says so."""
        tools = checkpass.allowed_tools("/s/own", background.spelled, "/h")
        refused = 'gh pr view 84 --repo acme/api --json comments --jq ".comments[-1].body"'
        self.assertFalse(permrules.matches(refused, tools))
        text = checkpass.prompt({"state_dir": "/s"}, API, 12, "s1", "pr-watch-api-12", "/s/own", False, 20, 30, "/h")
        self.assertIn("and prints them as posted; do not read the PR's comments with gh, they are not on your list",
                      text)

    def test_its_list_reads_the_pr_s_base_head_and_checks_as_its_prompt_writes_it(self):
        """Errors, 2026-10-07: a failing-check pass on a red stale-main check was refused `gh pr view 74 --repo …
        --json baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup`, to see which base branch the
        check looked up. That exact read is on its list and in its prompt; the PR's comments stay off."""
        tools = checkpass.allowed_tools("/s/own", background.spelled, "/h")
        fields = "baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup"
        for read in (f"gh pr view 74 --repo github.com/acme/api --json {fields}",
                     f"gh pr view 74 --repo acme/api --json {fields}", f"gh pr view 74 -R acme/api --json {fields}"):
            self.assertTrue(permrules.matches(read, tools), read)
        for other in ("gh pr view 74 --repo acme/api --json comments", "gh pr view 74 --repo acme/api",
                      f"gh pr view 74 --repo acme/api --json {fields} --web"):
            self.assertFalse(permrules.matches(other, tools), other)
        for private in (False, True):
            text = checkpass.prompt({"state_dir": "/s"}, API, 74, "s1", "pr-watch-api-74", "/s/own", private, 20, 30,
                                    "/h")
            self.assertIn(f"gh pr view 74 --repo github.com/acme/api --json {fields} as written", text,
                          "its host too: on GitHub Enterprise gh would ask github.com")

    def test_the_four_refused_reads_of_a_workflow_s_runs_a_run_and_git_log_are_covered(self):
        """Errors e23934bb3e7f, e0b7fddc7546, a7c7555fc14a, 05952d71e156 (2026-10-07): a pass was refused `gh run view
        405077 --repo …` (a run's summary), `gh run list --repo … --workflow code-quality.yml --limit 15` and the same
        for pr-size-labeler.yml (a workflow's runs), and `git -C <its folder> log --oneline -8 origin/main -- <the
        workflows>`. The list stays tight (DECISIONS "A background session's allowed list stays tight"): the gh reads
        are pr-watch commands, git's reads run in its folder without -C, as its prompt says."""
        for read in ("/h/watch-prs.py checks-summary api 86 s1 405077",
                     "/h/watch-prs.py checks-runs api 86 s1 code-quality.yml",
                     "/h/watch-prs.py checks-runs api 86 s1 pr-size-labeler.yml",
                     "git log --oneline -8 origin/main -- .github/workflows/code-quality.yml "
                     ".github/workflows/pr-size-labeler.yml",
                     "git show origin/main:.github/workflows/code-quality.yml", "git diff origin/main...HEAD"):
            self.assertTrue(allowed(read), read)
        for other in ("gh run view 405077 --repo acme/api --web", "gh run list --repo acme/api",
                      "gh api repos/acme/api",
                      "git -C /s/own log --oneline -8", "git diff --output=/s/x origin/main", "git log --ext-diff -p",
                      "git diff HEAD '--output=/s/x'", "git diff HEAD {--output=/s/x,}",
                      "gh run view 405077 --web --log-failed", "gh run view 405077 -w --log-failed",
                      "gh run view 405077 -vw --log-failed",
                      f"gh pr view 86 --web --repo acme/api --json {checkpass.PR_READ}",
                      f"gh pr view 86 -cw --repo acme/api --json {checkpass.PR_READ}",
                      "git push origin HEAD", "git checkout main", "git grep -Ocat x"):
            self.assertFalse(allowed(other), other)
        for private in (False, True):
            text = checkpass.prompt({"state_dir": "/s"}, API, 86, "s1", "pr-watch-api-86", "/s/own", private, 20, 30,
                                    "/h")
            for said in ("git runs in this folder, no git -C", "/h/watch-prs.py checks-runs api 86 s1 <its file's name",
                         "/h/watch-prs.py checks-summary api 86 s1 <run>", "No other gh command is on your list."):
                self.assertIn(said, text)

    def test_a_whole_failed_log_comes_in_a_file_by_the_one_spelling_its_prompt_names(self):
        """Errors 02ca1e071d3e (2026-10-08): a pass was refused `gh run view 405552 --log-failed --repo … > …/pr-405552
        .log`: its rule matches only with --log-failed at the end, and its prompt said "as written" but not "no > and
        no --repo". The list stays tight (DECISIONS "A background session's allowed list stays tight"): the prompt
        names checks-log <run> --whole, on its list; the refused spellings stay refused."""
        self.assertTrue(allowed("/h/watch-prs.py checks-log api 74 s1 405552 --whole"))
        for refused in ("gh run view 405552 --log-failed --repo acme/api > /s/own/pr-405552.log",
                        "gh run view 405552 --log-failed --repo acme/api"):
            self.assertFalse(allowed(refused), refused)
        for private in (False, True):
            text = checkpass.prompt({"state_dir": "/s"}, API, 74, "s1", "pr-watch-api-74", "/s/own", private, 20, 30,
                                    "/h")
            self.assertIn("A run's whole failed log, saved in a file of your own folder to Read and grep: "
                          "/h/watch-prs.py checks-log api 74 s1 <run> --whole (it prints the file's path; not gh run "
                          "view).", text)
            self.assertNotIn("--log-failed", text, "one spelling for a whole log")
        fits = lambda *more: shortpasses.command_of("checks-log")[2](["api", "74", "s1", *more])   # noqa: E731
        self.assertTrue(fits("405552", "--whole"))
        self.assertTrue(fits("405552"))
        self.assertTrue(fits("405552", "--attempt", "2"))
        self.assertTrue(fits("405552", "--attempt", "2", "--whole"))
        for wrong in (("405552", "--all"), ("405552", "--whole", "x"), ("--whole",), ("405552", ">"),
                      ("405552", "--attempt"), ("405552", "--attempt", "0"), ("405552", "--whole", "--attempt", "2"),
                      ("405552", "--attempt", "x"), ("405552", "--attempt", "2", "x")):
            self.assertFalse(fits(*wrong), wrong)

    def test_its_launch_refuses_git_s_options_that_run_a_command_or_write_a_file_and_gh_s_browser(self):
        """git's reads come with the private review's refusals (bin/guard/gitreads.py), passed at its launch with gh's --web
        and grep's, rg's and find's (bin/guard/searchreads.py); a conflict pass, which has git's reads but no gh, gets git's
        and the search refusals only."""
        denied = checkpass.denied_tools(background.spelled)
        self.assertEqual(shortpass.launch_flags(checkpass, background.spelled), ["--disallowedTools", *denied])
        self.assertEqual(denied[:len(guard.git_reads_refused())], guard.git_reads_refused())
        self.assertIn("Bash(git *--output*)", denied, "quoted too: no space before the option")
        self.assertEqual(denied[len(guard.git_reads_refused()):-len(guard.searches_refused())], ghbrowser.denied(),
                         "the private review's --web refusals")
        self.assertEqual(denied[-len(guard.searches_refused()):], guard.searches_refused(), "grep's, rg's and find's")
        conflict = shortpass.module({"conflict": {"files": ["a.py"]}})
        self.assertEqual(shortpass.launch_flags(conflict, background.spelled),
                         ["--disallowedTools", *guard.git_reads_refused(), *guard.searches_refused()])

    def test_its_commands_on_the_list_are_the_ones_watch_prs_runs_and_each_read_checks_its_arguments(self):
        self.assertEqual([(shortpasses.command_of(name) or ("none",))[0] for name in checkpass.COMMANDS],
                         ["checks"] * len(checkpass.COMMANDS))
        self.assertEqual(set(checkread.READS), set(checkpass.READ_COMMANDS))
        self.assertEqual(set(checkread.READS), set(checkpass.COMMANDS) - {"checks-start", "checks-end"})
        fits = lambda action, *more: shortpasses.command_of(action)[2](["api", "86", "s1", *more])
        self.assertTrue(fits("checks-runs", "code-quality.yml"))
        self.assertTrue(fits("checks-runs", "7"))
        for wrong in ("../x.yml", ".github/workflows/code-quality.yml", "a;b", "-x"):
            self.assertFalse(fits("checks-runs", wrong), wrong)
        self.assertTrue(fits("checks-summary", "405077"))
        self.assertFalse(fits("checks-summary", "main"))

    def test_its_prompt_reads_attempts_first_and_says_where_the_findings_go(self):
        config = {"state_dir": "/s"}
        text = checkpass.prompt(config, API, 12, "s1", "pr-watch-api-12", "/s/own", False, 20, 30, "/h")
        self.assertIn("/h/watch-prs.py checks-start api 12 s1", text)
        self.assertIn("its attempts (a flaky check only when this same commit went red, then green", text)
        self.assertIn("in the PR's triage note", text)
        mine = checkpass.prompt(config, API, 12, "s1", "pr-watch-api-12", "/s/own", True, 20, 30, "/h")
        self.assertIn("nothing goes to GitHub", mine)

    def test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix(self):
        """Item: "A red required check on your PR is yours to fix": the ticket-workflow skill's rule. Its verdict
        names the fix, in this PR or its own small PR to rebase on; flaky only red, then green on one commit."""
        config = {"state_dir": "/s"}
        mine = checkpass.prompt(config, API, 12, "s1", "pr-watch-api-12", "/s/own", True, 20, 30, "/h")
        for said in ("A red required check is theirs to fix, whoever broke it: never only re-run and wait.",
                     "a flaky test only when this same commit went red, then green; still theirs to fix",
                     "main's, still theirs to fix, in its own small PR",
                     "the fix: in this PR, or in its own small PR to rebase this one on",
                     'never "not this PR" or "re-run" alone'):
            self.assertIn(said, mine)
        self.assertNotIn("there: not this PR", mine)
        self.assertNotIn("the PR innocent", mine)
        others = checkpass.prompt(config, API, 12, "s1", "pr-watch-api-12", "/s/own", False, 20, 30, "/h")
        self.assertNotIn("theirs to fix", others, "another's PR keeps today's verdicts")
        self.assertIn("main's runs (the same failure there: not this PR", others)

    def test_its_prompt_says_slower_since_a_commit_for_a_timing_test_that_climbs(self):
        """Item: "A failing check's pass says "slower since <commit>" when a timing test climbs …". On #74 a pass
        called a p99 of 5.09 s against 2 s flaky and said to re-run, while the number had climbed on main run after
        run (850 ms before a merged PR, 3766 and 3098 on main, 5090 on #74). The maintainer confirmed: "slower since
        <commit> (850 → 5090 ms)", flaky only red then green on one commit, never move a test out of the required
        job."""
        for private in (False, True):
            text = checkpass.prompt({"state_dir": "/s"}, API, 74, "s1", "pr-watch-api-74", "/s/own", private, 20, 30,
                                    "/h")
            for said in ("a timing test (a measured number against a limit",
                         "the same number in main's earlier runs' logs (checks-log <run> --whole, then grep its name; "
                         "a green run's is its whole log)",
                         'the verdict is "slower since <commit>", the first commit it climbed at, with the numbers '
                         "(850 → 5090 ms): a re-run stays red",
                         "only when this same commit went red, then green",
                         "each run's line has every attempt, the newest last",
                         "Never suggest moving a failing test out of the required job.",
                         "slower since <commit>, flaky or infra"):
                self.assertIn(said, text, private)

    def test_its_prompt_never_suggests_splitting_the_pr(self):
        """Item: "A check GitHub does not require gets no failing-check pass, and no pass ever suggests splitting a
        PR". On trading #198 a pass twice suggested a split to turn the size labeler green."""
        for private in (False, True):
            text = checkpass.prompt({"state_dir": "/s"}, API, 198, "s1", "pr-watch-api-198", "/s/own", private, 20,
                                    30, "/h")
            self.assertIn("Never suggest splitting the PR, whatever the check fails on.", text, private)
            self.assertNotIn("not required", text, private)


class Launch(Base):

    def test_a_failing_check_pass_starts_with_git_s_refusals_after_its_list(self):
        """background.start() passes the kind's launch_flags() after its allowed list, as a private review's."""
        args = launches.new_session(dict(self.config, auto_review={}), API, {"pr": 12, "checks": {"head": HEAD}},
                                    self.state, datetime(2026, 10, 7, 8, 0, tzinfo=timezone.utc), "s-1",
                                    os.path.join(self.state, "bin"))
        self.assertTrue(args[args.index(launches.CLAUDE) + 1].startswith("Investigate the failing checks of PR 12 "))
        self.assertEqual(permrules.launched(args)["deny"], checkpass.denied_tools(background.spelled))

    def test_a_failing_check_pass_gets_its_own_folder_as_one_of_its_folders(self):
        """Seen 2026-10-20 (v1.213.0): its `grep` of the log checks-log --whole saved there was refused."""
        args = launches.new_session(dict(self.config, auto_review={}), API, {"pr": 12, "checks": {"head": HEAD}},
                                    self.state, datetime(2026, 10, 7, 8, 0, tzinfo=timezone.utc), "s-1",
                                    os.path.join(self.state, "bin"))
        own = records.home(self.config, records.session_name(API["name"], 12))
        added = [args[at + 1] for at, arg in enumerate(args) if arg == "--add-dir"]
        self.assertEqual(added.count(own), 1, added)


class Commands(unittest.TestCase):
    """Its commands, as bin/shortpasses/ runs them: checks-start in the pass's own folder, a read, checks-end on yours
    or another's PR; a gh failure is said, never raised."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config, self.own = {"state_dir": self.state, "repos": [API]}, os.path.join(self.state, "own")

    def command(self, action, *more):
        return checkpass.command(self.config, action, ["api", "12", "s1", *more], API, 12, "s1", self.own)

    def test_its_start_makes_its_own_folder_and_reads_where_the_pass_works(self):
        with mock.patch.object(passfolder, "short_folder", return_value="/work") as folder, \
                mock.patch.object(checkpass, "start_info", return_value=0) as started:
            self.assertEqual(self.command("checks-start"), (0, ""))
        folder.assert_called_once_with(self.config, API, 12, "s1", "checks")
        started.assert_called_once_with(self.config, API, 12, self.own, "/work")
        self.assertTrue(os.path.isdir(self.own))

    def test_a_read_prints_what_it_read(self):
        with mock.patch.dict(checkread.READS, {"checks-summary": lambda repo, args, own: f"summary of {args[0]}"}):
            self.assertEqual(self.command("checks-summary", "405077"), (0, "summary of 405077"))

    def test_its_end_keeps_yours_on_the_card_and_a_failure_is_said(self):
        failingchecks.change(self.state, "api", 12, {"mine": True, "head": "1990000"})
        with mock.patch.object(checkpass, "end", return_value=(0, "kept")) as ended:
            self.assertEqual(self.command("checks-end", "--none"), (0, "kept"))
        ended.assert_called_once_with(self.config, API, 12, self.own, True, none=True)
        with mock.patch.object(checkpass, "end", side_effect=RuntimeError("HTTP 502")):
            self.assertEqual(self.command("checks-end"), (1, "checks-end failed: HTTP 502"))


class Kinds(unittest.TestCase):

    def test_each_short_pass_is_named_by_its_key_and_listed_apart(self):
        self.assertEqual(shortpass.kind({"checks": {"head": "a"}}), "checks")
        self.assertEqual(shortpass.kind({"conflict": {"files": ["a"]}}), "conflict")
        self.assertIsNone(shortpass.kind({"private": True}))
        self.assertIs(shortpass.module({"checks": {"head": "a"}}), checkpass)
        self.assertIsNone(shortpass.module({"pr": 1}))
        self.assertEqual(shortpass.noun({"checks": {"head": "a"}}), "failing-check pass")
        self.assertEqual(shortpass.noun({"conflict": {"files": ["a"]}}), "conflict pass")
        self.assertEqual(shortpass.slot({"checks": {"head": "a"}, "pr": 1}), {"checks": {"head": "a"}})
        self.assertEqual(shortpass.taken({"checks": {"head": "a"}}), {"checks": True})
        self.assertIsNone(shortpass.data({"checks": True}), "a drop carries no data")
        listing = {"conflicts": {"api#12": {"why": "auto"}}, "checks": {"api#12": {"why": "hours"}}}
        self.assertEqual(shortpass.queued(listing, "api#12"), {"conflictQueued": {"why": "auto"},
                                                               "checksQueued": {"why": "hours"}})

    def test_short_passes_wait_after_the_full_reviews_of_their_queue(self):
        entries = [{"repo": "api", "pr": 1, "checks": {"head": "a"}, "lines": 1, "at": "1"},
                   {"repo": "api", "pr": 2, "lines": 900, "at": "2"},
                   {"repo": "api", "pr": 3, "conflict": {"files": ["a"]}, "lines": 1, "at": "0"}]
        self.assertEqual([e["pr"] for e in background.in_order(entries)], [2, 3, 1])


if __name__ == "__main__":
    unittest.main()
