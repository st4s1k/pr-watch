"""A review and your session settle each finding together (bin/settle/, bin/settlefinding.py): the review's verdict
marks the finding when it settles it, a finding gone to you is the person's alone and your session hears it, your pick
on the card goes to your session, a fix that only narrows the problem is refused, and the card ends clean (nothing
waits on a settled finding). Plain functions on a temporary state folder: no install, no dashboard, no session."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
from myprs import api as myprs  # noqa: E402
import devtell  # noqa: E402
from myprs import findingwords  # noqa: E402
import mine  # noqa: E402
import prwatch  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import settlefinding  # noqa: E402
import threadcard  # noqa: E402
import threadcarry  # noqa: E402
import threadreview  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 7, 9, 30, tzinfo=timezone.utc)
T1 = datetime(2026, 10, 7, 9, 31, tzinfo=timezone.utc)
HEAD = "1" * 40
TARGET = {"session": "s1", "name": "API-12", "cwd": "/work/api", "busy": False, "since": None,   # on the PR's branch
          "messaging": True}


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com"}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [self.repo]}
        os.makedirs(self.config["state_dir"])
        self.save({"head": HEAD, "branch": "feature/retry", "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
             "fix": "for _ in range(3):", "mark": ""},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.",
             "fix": "with connect() as db:", "mark": ""}]})
        myprs.put_auto_fix(self.config, "api", 199, True, "test")    # the PR's own Auto-fix, on its card

    def save(self, review):
        path = selfreview.record_path(self.config, "api", 199)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            json.dump(review, out)

    def finding(self, key):
        return next(item for item in selfreview.read(self.config, "api", 199)["findings"] if item["id"] == key)

    def verdict(self, key, verdict, *texts, snippet=""):
        return settlefinding.record_verdict(self.config, "api", 199, key, verdict, list(texts), snippet, now=T0)

    def to_you(self):
        return [message for message in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                if message["to"] == thread.YOU]

    def go_to_you(self, key="f1"):
        code, said, tell = self.verdict(key, "repeated", "Three tries, then an error", "Retry until the deadline")
        self.assertEqual(code, 0, said)
        return said, tell


class Verdicts(Base):

    def test_not_a_problem_marks_the_finding_with_its_why(self):
        code, said, tell = self.verdict("f1", "not a problem", "the caller retries once only")
        self.assertEqual(code, 0, said)
        self.assertFalse(tell)
        self.assertEqual((self.finding("f1")["mark"], self.finding("f1")["why"]),
                         ("not relevant", "the caller retries once only"))
        line = settle.card(selfreview.read(self.config, "api", 199)["findings"],
                           settle.of(self.config["state_dir"], "api", 199))["findings"]["f1"]
        self.assertEqual(line["text"], "agreed: not a problem (the caller retries once only)")

    def test_a_fallback_taken_is_left_as_is_settled_not_fixed(self):
        code, said, _ = self.verdict("f2", "left as is", "a dead host still blocks for 5 s")
        self.assertEqual(code, 0, said)
        self.assertEqual((self.finding("f2")["mark"], self.finding("f2")["why"]),
                         ("left as is", "a dead host still blocks for 5 s"))
        self.assertEqual([item["id"] for item in findingwords.open_findings(selfreview.read(self.config, "api", 199))],
                         ["f1"])
        shown = settle.card(selfreview.read(self.config, "api", 199)["findings"], {})
        self.assertEqual(shown["findings"]["f2"]["text"], "left as is: a dead host still blocks for 5 s")
        self.assertNotIn("fixed", shown["findings"]["f2"]["text"])

    def test_a_finding_gone_to_you_tells_your_session_with_both_positions(self):
        said, tell = self.go_to_you()
        self.assertTrue(tell)
        self.assertIn("the person's call", said)
        messages = self.to_you()
        self.assertEqual([(one["ids"], one["kind"]) for one in messages], [(["f1"], thread.SETTLE)])
        self.assertIn("Three tries, then an error", messages[0]["text"])
        self.assertIn("Retry until the deadline", messages[0]["text"])
        self.assertIn("Leave it until they pick", messages[0]["text"])

    def test_a_finding_you_marked_on_the_card_takes_no_verdict(self):
        selfmark.mark(self.config, "api", 199, "f1", "done", by_hand=True)
        code, said, _ = self.verdict("f1", "agreed", "bound the retry")
        self.assertEqual(code, 1)
        self.assertIn("final", said)
        self.assertEqual(settle.of(self.config["state_dir"], "api", 199), {})

    def test_an_unknown_finding_is_refused(self):
        self.assertEqual(self.verdict("f9", "agreed", "x")[0], 1)

    def test_a_better_fix_agreed_replaces_the_review_s_on_the_card(self):
        self.verdict("f1", "round", "Three tries, then an error", "Retry until the caller's deadline")
        code, said, _ = self.verdict("f1", "agreed", "the caller's deadline, at most 3 tries",
                                     snippet="retry(until=deadline, tries=3)")
        self.assertEqual(code, 0, said)
        self.assertEqual(self.finding("f1")["fix"], "retry(until=deadline, tries=3)")
        self.assertIn("retry(until=deadline, tries=3)", findingwords.finding_text(self.finding("f1")))
        self.assertEqual(self.finding("f1")["mark"], "", "open until the review reads the staged change")

    def test_a_round_after_not_a_problem_opens_the_finding_again(self):
        self.verdict("f1", "not a problem", "the caller retries once only")
        code, said, _ = self.verdict("f1", "round", "The batch job calls it in a loop", "It runs once a day")
        self.assertEqual(code, 0, said)
        self.assertEqual((self.finding("f1")["mark"], self.finding("f1").get("why")), ("", None))
        line = settle.card(selfreview.read(self.config, "api", 199)["findings"],
                           settle.of(self.config["state_dir"], "api", 199))["findings"]["f1"]
        self.assertEqual(line["text"], "debating · round 1")


class Marks(Base):

    def test_the_review_cannot_mark_a_finding_gone_to_you_and_you_can(self):
        self.go_to_you()
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "done")
        self.assertFalse(ok)
        self.assertIn("your call", message)
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "left as is", "the race stays", by_hand=True)
        self.assertTrue(ok, message)
        self.assertEqual(self.finding("f1")["mark"], "left as is")

    def test_an_agreed_fix_is_marked_fixed_only_after_the_review_read_the_staged_change(self):
        self.verdict("f1", "round", "Three tries, then an error", "Retry until the deadline")
        self.verdict("f1", "agreed", "deadline from the caller, at most 3 tries")
        ok, message = selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY)
        self.assertFalse(ok)
        self.assertIn("localreview.py read", message)

    def test_left_as_is_is_a_mark_of_the_card_s_box_and_the_review_s_command(self):
        self.assertIn("left as is", selfreview.MARKS)
        self.assertEqual(selfmark.WORDS["left as is"], "left as is")


class Pick(Base):

    def test_your_pick_is_the_agreed_fix_and_your_session_is_told_to_build_it(self):
        self.go_to_you()
        ok, message = mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f1", "mark": "pick:session"})
        self.assertTrue(ok, message)
        entry = settle.of(self.config["state_dir"], "api", 199)["f1"]
        self.assertEqual((entry["state"], entry["fix"], entry["by"]), ("agreed", "Retry until the deadline", "you"))
        self.assertEqual(self.finding("f1")["mark"], "")   # still open: built, staged, then checked by the review
        last = self.to_you()[-1]
        self.assertIn("the person picked your fix: Retry until the deadline", last["text"])
        self.assertIn("do not commit or push: when every fix is staged", last["text"], "Auto-push is on by default")

    def test_with_the_pr_s_auto_fix_off_a_pick_still_goes_to_your_session(self):
        self.go_to_you()
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        ok, _ = mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f1", "mark": "pick:review"})
        self.assertTrue(ok)
        last = self.to_you()[-1]
        self.assertEqual(last["kind"], thread.SETTLE)
        self.assertIn("the person picked the review's fix: Three tries, then an error", last["text"])
        planned = threadcarry.plan(self.config, "api", 199, {}, self.to_you(), [TARGET])
        self.assertIn("the person picked the review's fix", planned[2], "a press is yours: it goes with Auto-fix off")

    def test_a_pick_alone_with_auto_fix_off_has_no_change_nothing_line(self):
        self.go_to_you()
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f1", "mark": "pick:session"})
        text = devtell.carried("api", 199, "feature/retry", self.to_you(), False)
        self.assertIn("That is their say, also with Auto-fix off", text)
        self.assertNotIn("change nothing until they say", text)
        reply = {"from": "review", "who": "review", "ids": ["f2"], "text": "why?", "kind": thread.REPLY}
        self.assertIn("change nothing until they say", devtell.carried("api", 199, "", [reply], False))

    def test_your_pick_is_final_for_the_review(self):
        self.go_to_you()
        mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f1", "mark": "pick:session"})
        code, said, _ = self.verdict("f1", "not a problem", "the caller retries once only")
        self.assertEqual(code, 1)
        self.assertIn("final", said)
        self.assertEqual(self.finding("f1")["mark"], "")

    def test_a_finding_not_gone_to_you_takes_no_pick(self):
        ok, _ = mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f1", "mark": "pick:review"})
        self.assertFalse(ok)


class BestFix(Base):

    def draft(self, **fields):
        return {"head": HEAD, "summary": "s", "findings": [
            dict({"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "catch it"},
                 **fields)]}

    def test_a_fix_that_only_narrows_the_problem_is_refused_at_self_end(self):
        with self.assertRaises(ValueError) as refused:
            selfreview.merge(self.repo, 199, None, self.draft(closes=False), "2026-10-07T09:30:00Z")
        self.assertIn("only narrows", str(refused.exception))
        self.assertIn("src/retry.py", str(refused.exception))

    def test_a_fallback_beside_the_full_fix_is_kept_with_what_it_leaves_open(self):
        record = selfreview.merge(self.repo, 199, None, self.draft(fix="for _ in range(3):", fallback="log it",
                                                                    stays="the retry still loops"),
                                  "2026-10-07T09:30:00Z")
        item = record["findings"][0]
        self.assertEqual((item["fix"], item["fallback"], item["stays"]),
                         ("for _ in range(3):", "log it", "the retry still loops"))
        text = findingwords.finding_text(item)
        self.assertIn("Fallback, which leaves open the retry still loops:", text)

    def test_the_review_is_told_the_rule_and_may_record_each_round(self):
        self.assertIn("checked to close the problem", selfreview.FINDINGS_FILE)
        tools = " ".join(selftools.thread_tools(lambda path: [path]))
        self.assertIn("settlefinding.py", tools)


class Words(Base):

    def test_the_review_s_rules_settle_by_evidence_not_by_the_author_s_word(self):
        text = threadreview.text_of(self.config, "api", 199, [{"from": "you", "ids": ["f1"], "text": "why?"}])
        self.assertIn("settlefinding.py", text)
        self.assertIn(" api 199 <id> agreed", text)
        self.assertIn("the better fix wins", text)
        self.assertNotIn("author's call", text)
        self.assertNotIn("author's word", text)

    def test_your_session_is_told_to_take_the_fix_or_answer_with_a_better_one(self):
        self.assertIn("answer with a better one or with evidence", findingwords.ask(True))
        self.assertIn("leave the push to your user", findingwords.ask(True))


class CardEndsClean(Base):

    def test_a_settled_or_your_call_finding_waits_for_nobody_s_answer(self):
        state = self.config["state_dir"]
        for key in ("f1", "f2"):
            thread.say(state, "api", 199, thread.YOU, thread.REVIEW, [key], "is this still a problem?", T0)
            thread.told(state, "api", 199, [key], T1)         # told again after it asked: not answered since
        self.go_to_you("f1")
        shown = threadcard.of(self.config, "api", 199, selfreview.read(self.config, "api", 199), lambda: [], now=T1)
        self.assertEqual(set(shown["waiting"]), {"f2"})
        self.assertEqual(set(shown["told"]), {"f2"})
        selfmark.mark(self.config, "api", 199, "f2", "not relevant", "the caller retries once")
        shown = threadcard.of(self.config, "api", 199, selfreview.read(self.config, "api", 199), lambda: [], now=T1)
        self.assertEqual(shown["waiting"], {})
        self.assertEqual(shown["told"], {})

    def test_a_finding_gone_to_you_is_not_told_as_work_to_a_new_session(self):
        self.go_to_you("f1")
        planned = threadcarry.plan(self.config, "api", 199, {}, [], [TARGET])
        self.assertEqual(planned[4], ["f2"])
        self.assertNotIn("The retry never stops.", planned[2])
        self.assertIn("The connection leaks.", planned[2])

    def test_merged_prs_lose_their_debates(self):
        self.go_to_you()
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertEqual(settle.read(self.config["state_dir"]), {})


class StateLog(Base):
    """A finding the review closes leaves "asked" in the state log at once (bin/settle/findstates.py closed()), and a
    merged or closed PR ends the findings still open."""

    def setUp(self):
        super().setUp()
        review = selfreview.read(self.config, "api", 199)
        review["findings"].append({"id": "f3", "file": "src/x.py", "line": 3, "problem": "Third.", "fix": "x", "mark": ""})
        self.save(review)

    def lines(self):
        path = os.path.join(self.config["state_dir"], "state-machine.log")
        if not os.path.exists(path):
            return []
        with open(path) as source:
            return [line.split(" ", 1)[1].split(" · ")[0] for line in source.read().splitlines() if " finding " in line]

    def mark(self, key, value, by_hand=False):
        ok, said = selfmark.mark(self.config, "api", 199, key, value, "", by_hand=by_hand)
        self.assertTrue(ok, said)

    def test_marks_close_each_asked_finding_with_one_line(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1", "f2", "f3"])
        self.mark("f1", "done")
        self.mark("f2", "not relevant")
        self.mark("f3", "left as is")
        self.assertEqual(self.lines()[3:], ["finding api#199/f1: asked → agreed by session v2",
                                            "finding api#199/f2: asked → not a problem by session v2",
                                            "finding api#199/f3: asked → left as is by session v2"])
        self.assertFalse([line for line in self.lines() if "would refuse" in line])

    def test_a_card_mark_is_a_line_by_you(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1"])
        self.mark("f1", "done", by_hand=True)
        self.assertEqual(self.lines()[-1], "finding api#199/f1: asked → agreed by you v2")
        self.assertFalse([line for line in self.lines() if "would refuse" in line])

    def test_a_finding_never_asked_or_a_mark_taken_off_adds_no_line(self):
        self.mark("f1", "done")
        self.assertEqual(self.lines(), [])
        settle.asked(self.config["state_dir"], "api", 199, ["f2"])
        self.mark("f2", "")
        self.assertEqual(self.lines(), ["finding api#199/f2: none → asked by session v1"])

    def test_asked_agreed_asked_then_a_mark_ends_in_agreed(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1"])
        self.verdict("f1", "agreed", "bound it")
        settle.asked(self.config["state_dir"], "api", 199, ["f1"])
        self.mark("f1", "done")
        self.assertEqual(self.lines()[-1], "finding api#199/f1: asked → agreed by session v4")

    def test_a_merged_pr_ends_its_open_findings_once(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1", "f2"])
        self.verdict("f2", "agreed", "bound it")
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertEqual([line for line in self.lines() if "ended" in line],
                         ["finding api#199/f1: asked → ended by app v2", "finding api#199/f2: agreed → ended by app v3"])
        count = len(self.lines())
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertEqual(len(self.lines()), count)

    def test_a_pr_with_only_an_asked_finding_still_ends_with_its_merge(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1"])
        self.assertEqual(settle.read(self.config["state_dir"]), {})
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertEqual(self.lines()[-1], "finding api#199/f1: asked → ended by app v2")


if __name__ == "__main__":
    unittest.main()
