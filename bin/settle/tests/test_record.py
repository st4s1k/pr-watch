"""The settle feature on the test kit (tests/kit.py): each finding's debate round by round, what goes to you, your pick,
the card's words and the best fix rule. Seconds: no install, no dashboard, no session."""
import os
import sys
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settle import api as settle  # noqa: E402
from kit import Kit  # noqa: E402

REVIEW_FIX = "Bound the retry to 3 tries and give up with an error"
SESSION_FIX = "Retry until the deadline the caller passes"


class Base(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir
        self.now = self.kit.clock()

    def verdict(self, verdict, *texts, finding="f1", minutes=0):
        at = self.now + timedelta(minutes=minutes)
        return settle.settle(self.state, "api", 199, finding, verdict, list(texts), at)

    def entry(self, finding="f1"):
        return settle.of(self.state, "api", 199).get(finding) or {}


class Rounds(Base):

    def test_a_round_without_agreement_is_debating_with_its_count(self):
        ok, message = self.verdict("round", REVIEW_FIX, SESSION_FIX)
        self.assertTrue(ok, message)
        self.assertEqual((self.entry()["state"], self.entry()["round"]), ("debating", 1))
        self.assertEqual(message, "f1: debating · round 1")
        self.verdict("round", "A deadline still retries a dead host forever", "The caller's deadline is 5 s", minutes=1)
        self.assertEqual((self.entry()["state"], self.entry()["round"]), ("debating", 2))

    def test_three_rounds_without_agreement_go_to_you_with_both_positions(self):
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        self.verdict("round", "A dead host still retries until the deadline", "The deadline is short: 5 s")
        ok, message = self.verdict("round", "Three tries keep the queue moving", "The load test passes with it")
        self.assertTrue(ok, message)
        entry = self.entry()
        self.assertEqual(entry["state"], "your call")
        self.assertEqual(entry["why"], "3 rounds without agreement")
        self.assertEqual((entry["review"], entry["session"]),
                         ("Three tries keep the queue moving", "The load test passes with it"))

    def test_a_repeated_position_ends_the_debate_early(self):
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        ok, _ = self.verdict("round", "A dead host retries forever", "  retry UNTIL the deadline the caller passes. ")
        self.assertTrue(ok)
        self.assertEqual(self.entry()["state"], "your call")
        self.assertEqual(self.entry()["why"], "a position repeated")
        self.assertEqual(self.entry()["round"], 2)

    def test_the_review_may_say_a_round_repeated(self):
        self.verdict("repeated", REVIEW_FIX, "Same as before, in other words")
        self.assertEqual((self.entry()["state"], self.entry()["why"]), ("your call", "a position repeated"))

    def test_a_finding_gone_to_you_takes_no_verdict(self):
        self.verdict("repeated", REVIEW_FIX, SESSION_FIX)
        for verdict, texts in (("agreed", [REVIEW_FIX]), ("round", ["new", "newer"]), ("not a problem", ["why"])):
            ok, message = self.verdict(verdict, *texts)
            self.assertFalse(ok, verdict)
            self.assertIn("they pick on the card", message)
        self.assertEqual(self.entry()["state"], "your call")

    def test_a_verdict_takes_its_own_texts(self):
        self.assertFalse(self.verdict("round", REVIEW_FIX)[0])
        self.assertFalse(self.verdict("agreed", "  ")[0])
        self.assertFalse(self.verdict("maybe", "x")[0])
        self.assertEqual(settle.of(self.state, "api", 199), {})

    def test_agreed_keeps_the_fix_both_took(self):
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        ok, message = self.verdict("agreed", "deadline from the caller, at most 3 tries")
        self.assertTrue(ok, message)
        entry = self.entry()
        self.assertEqual((entry["state"], entry["fix"], entry["by"]),
                         ("agreed", "deadline from the caller, at most 3 tries", "review"))
        self.assertEqual(message, "f1: agreed: deadline from the caller, at most 3 tries")

    def test_not_a_problem_and_left_as_is_keep_their_why(self):
        self.verdict("not a problem", "the caller retries once only", finding="f1")
        self.verdict("left as is", "a dead host still blocks for 5 s", finding="f2")
        self.assertEqual((self.entry("f1")["state"], self.entry("f1")["why"]),
                         ("not a problem", "the caller retries once only"))
        self.assertEqual((self.entry("f2")["state"], self.entry("f2")["why"]),
                         ("left as is", "a dead host still blocks for 5 s"))

    def test_merged_or_closed_prs_lose_their_debates(self):
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        settle.settle(self.state, "web", 7, "f1", "agreed", ["x"], self.now)
        self.assertEqual(settle.drop(self.state, ["api#199"]), ["api#199"])
        self.assertEqual(set(settle.read(self.state)), {"web#7"})

    def test_a_new_review_keeps_only_the_debates_of_findings_it_still_has(self):
        for key in ("f1", "f2", "f3"):
            self.verdict("repeated", REVIEW_FIX, SESSION_FIX, finding=key)
        before = [{"id": "f1", "mark": ""}, {"id": "f2", "mark": "fixed locally"}, {"id": "f3", "mark": ""}]
        after = [{"id": "f1", "mark": ""}, {"id": "f2", "mark": ""}, {"id": "f4", "mark": ""}]   # f3 fixed, f4 new
        settle.reviewed(self.state, "api", 199, before, after)
        self.assertEqual(set(settle.of(self.state, "api", 199)), {"f1"},
                         "f2 was fixed locally and found again, f3 was fixed: they start with no debate")
        settle.reviewed(self.state, "api", 199, after, [{"id": "f3", "mark": ""}])   # an id used again
        self.assertEqual(settle.of(self.state, "api", 199), {})


class Lines(Base):

    def lines(self):
        with open(os.path.join(self.state, "state-machine.log")) as source:
            return [line.split(" ", 1)[1] for line in source.read().splitlines() if " finding " in line]

    def test_each_verdict_is_one_finding_line(self):
        settle.asked(self.state, "api", 199, ["f1"])
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        self.verdict("agreed", "deadline from the caller")
        self.assertEqual([line.split(" · ")[0] for line in self.lines()], [
            "finding api#199/f1: none → asked by session v1",
            "finding api#199/f1: asked → debating by session v2",
            "finding api#199/f1: debating → agreed by session v3"])
        self.assertTrue(self.lines()[-1].endswith(" · f1: agreed: deadline from the caller"), self.lines()[-1])
        settle.asked(self.state, "api", 199, [])
        self.assertEqual(len(self.lines()), 3, "no ids: nothing")

    def test_a_pick_of_yours_is_a_line_by_you(self):
        self.verdict("repeated", REVIEW_FIX, SESSION_FIX)
        settle.pick(self.state, "api", 199, "f1", "session", self.now)
        self.assertEqual([line.split(" · ")[0] for line in self.lines()], [
            "finding api#199/f1: none → your call by session v1",
            "finding api#199/f1: your call → agreed by you v2"])

    def test_asked_on_a_finding_left_as_is_logs_would_refuse(self):
        self.verdict("left as is", "a dead host still blocks for 5 s")
        settle.asked(self.state, "api", 199, ["f1"])
        self.assertTrue(self.lines()[-1].startswith("would refuse finding api#199/f1: left as is → asked by session v2"),
                        self.lines()[-1])


class Pick(Base):

    def test_your_pick_makes_that_side_s_position_the_agreed_fix(self):
        self.verdict("repeated", REVIEW_FIX, SESSION_FIX)
        ok, message = settle.pick(self.state, "api", 199, "f1", "session", self.now)
        self.assertTrue(ok, message)
        entry = self.entry()
        self.assertEqual((entry["state"], entry["fix"], entry["by"]), ("agreed", SESSION_FIX, "you"))

    def test_your_pick_is_final_for_the_review(self):
        self.verdict("repeated", REVIEW_FIX, SESSION_FIX)
        settle.pick(self.state, "api", 199, "f1", "review", self.now)
        for verdict, texts in (("not a problem", ["why"]), ("round", ["new", "newer"]), ("agreed", ["other"])):
            ok, message = self.verdict(verdict, *texts)
            self.assertFalse(ok, verdict)
            self.assertIn("final", message)
        self.assertEqual((self.entry()["state"], self.entry()["fix"]), ("agreed", REVIEW_FIX))

    def test_only_a_finding_gone_to_you_takes_a_pick(self):
        self.verdict("round", REVIEW_FIX, SESSION_FIX)
        self.assertFalse(settle.pick(self.state, "api", 199, "f1", "review", self.now)[0])
        self.verdict("repeated", REVIEW_FIX, SESSION_FIX)
        self.assertFalse(settle.pick(self.state, "api", 199, "f1", "both", self.now)[0])
        self.assertEqual(self.entry()["state"], "your call")


def finding(key, mark="", why="", by=None):
    return {"id": key, "problem": "p", "mark": mark, **({"why": why} if why else {}), **({"markBy": by} if by else {})}


class Words(unittest.TestCase):

    def test_each_state_has_its_line(self):
        debating = {"state": "debating", "round": 2}
        agreed = {"state": "agreed", "fix": "bound the retry"}
        call = {"state": "your call", "why": "3 rounds without agreement", "review": "3 tries", "session": "deadline"}
        cases = [
            (finding("f1"), debating, "debating · round 2"),
            (finding("f1"), agreed, "agreed: bound the retry · your session builds it"),
            (finding("f1", "fixed locally"), agreed, "agreed: bound the retry · fixed, checked by the review"),
            (finding("f1", "done"), None, "fixed, checked by the review"),
            (finding("f1", "not relevant", "the caller retries once"), {"state": "not a problem"},
             "agreed: not a problem (the caller retries once)"),
            (finding("f1", "left as is", "a dead host still blocks for 5 s"), {"state": "left as is"},
             "left as is: a dead host still blocks for 5 s"),
            (finding("f1"), call, "your call · 3 rounds without agreement"),
            (finding("f1", "not relevant", "not now", "you"), call, "your mark: not a problem (not now)"),
            (finding("f1"), dict(agreed, by="you"), "agreed: bound the retry · you picked it, your session builds it"),
            (finding("f1", "fixed locally"), debating, "fixed, checked by the review"),
        ]
        for item, entry, text in cases:
            self.assertEqual(settle.card([item], {"f1": entry} if entry else {})["findings"]["f1"]["text"], text)
        line = settle.card([finding("f1")], {"f1": call})["findings"]["f1"]
        self.assertEqual((line["kind"], line["review"], line["session"]), ("call", "3 tries", "deadline"))

    def test_an_open_finding_with_no_debate_has_no_line(self):
        self.assertEqual(settle.card([finding("f1")], {})["findings"], {})

    def test_a_call_leaves_the_top_line_to_the_amber_needs_your_call(self):
        """The card's first line ends with "needs your call" (bin/needsyou.py): the top line does not say it twice."""
        call = {"state": "your call", "why": "a position repeated", "review": "a", "session": "b"}
        self.assertEqual(settle.card([finding("f1"), finding("f2")], {"f1": call})["top"], "")
        self.assertEqual(settle.calls([finding("f1"), finding("f2")], {"f1": call, "f2": call}), ["f1", "f2"])

    def test_all_settled_with_a_fix_staged_is_ready_to_push(self):
        findings = [finding("f1", "fixed locally"), finding("f2", "left as is", "5 s block"),
                    finding("f3", "not relevant", "the caller retries once")]
        shown = settle.card(findings, {})
        self.assertEqual(shown["top"], "all agreed · ready to push")
        self.assertEqual(settle.quiet(findings, {}), {"f1", "f2", "f3"})

    def test_left_as_is_counts_as_settled_not_fixed(self):
        findings = [finding("f1", "left as is", "5 s block"), finding("f2", "done")]
        self.assertEqual(settle.card(findings, {})["top"], "")   # nothing waits for your push: the card's own words
        self.assertEqual(settle.card(findings, {})["findings"]["f1"]["kind"], "left")

    def test_one_still_open_is_not_ready(self):
        findings = [finding("f1", "fixed locally"), finding("f2")]
        self.assertEqual(settle.card(findings, {"f2": {"state": "debating", "round": 1}})["top"], "")

    def test_your_session_is_told_no_finding_gone_to_you(self):
        call = {"state": "your call", "why": "a position repeated", "review": "a", "session": "b"}
        review = {"head": "1" * 40, "findings": [finding("f1"), finding("f2"), finding("f3", "done")]}
        self.assertEqual([item["id"] for item in settle.work(review, {"f1": call})["findings"]], ["f2", "f3"])
        self.assertEqual(settle.work(review, {"f1": call})["head"], "1" * 40)
        self.assertEqual(settle.work(None, {}), {"findings": []})

    def test_a_finding_gone_to_you_waits_for_nobody_s_answer(self):
        call = {"state": "your call", "why": "a position repeated", "review": "a", "session": "b"}
        self.assertEqual(settle.quiet([finding("f1"), finding("f2")], {"f1": call}), {"f1"})

    def test_the_review_s_rules_name_its_command_and_the_rounds(self):
        rules = settle.rules("/app/settlefinding.py", "api", 199)
        self.assertIn('/app/settlefinding.py api 199 <id> agreed "<the fix in a few words>"', rules)
        self.assertIn("3 rounds", rules)
        self.assertIn("give in only to evidence", rules)


class BestFix(unittest.TestCase):

    def test_a_fix_that_only_narrows_the_problem_is_not_offered_as_the_fix(self):
        self.assertIn("only narrows", settle.fix_problem({"problem": "p", "fix": "catch it", "closes": False}))
        self.assertEqual(settle.fix_problem({"problem": "p", "fix": "lock the row", "closes": True}), "")
        self.assertEqual(settle.fix_problem({"problem": "p", "fix": "lock the row"}), "")

    def test_a_fallback_goes_only_beside_the_full_fix_and_says_what_it_leaves_open(self):
        self.assertIn("beside the full fix",
                      settle.fix_problem({"problem": "p", "fallback": "name it in the CHANGELOG", "stays": "the race"}))
        self.assertIn('"stays"', settle.fix_problem({"problem": "p", "fix": "lock", "fallback": "name it"}))
        item = {"problem": "p", "fix": "lock the row", "fallback": "name it in the CHANGELOG", "stays": "the race"}
        self.assertEqual(settle.fix_problem(item), "")
        self.assertEqual(settle.fix_fields(item), {"fallback": "name it in the CHANGELOG", "stays": "the race"})
        self.assertEqual(settle.fix_fields({"problem": "p", "fix": "lock"}), {})

    def test_the_findings_file_says_the_rule(self):
        self.assertIn("checked to close the problem", settle.FIX_RULE)
        self.assertIn('"fallback"', settle.FIX_RULE)


if __name__ == "__main__":
    unittest.main()
