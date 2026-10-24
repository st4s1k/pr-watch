"""A story keeps its decisions (decisions.py): each answer to a question for others, and each agreement you add with
its link. The private review reads them and gives each a verdict; when they disagree, the newest wins
(bin/myprs/ready.py): agree, nothing to do; a decision newer than the architecture is a doc lag, ready with a
heads-up; an architecture change newer and against it is not ready, and becomes a question for the architect. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api as myprs  # noqa: E402
from tickets import architectask, decisions, questions, work  # noqa: E402

AT = datetime(2026, 10, 20, 10, 0, tzinfo=timezone.utc)
THREAD = "https://example.slack.com/archives/C01/p1760"
ADR = "https://example.org/adr/019/abc123"
WHO = {"fixer": "you", "checks": {}, "conflict": "you", "rebase": "you"}
FACTS = {"number": 107, "base": "main", "current": True, "reviewDecision": "APPROVED", "mergeable": "MERGEABLE",
         "ci": {"failing": [], "runningChecks": []}}


def record(verdict, says="A cancel after check-in keeps the fee."):
    return {"findings": [], "acs": [], "decisions": [{"id": "d1", "verdict": verdict, "says": says, "link": ADR}]}


class Verdicts(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state)
        os.makedirs(work.folder(self.state, "ABC-8"))

    def test_kept_with_its_link_and_read_by_the_review(self):
        with self.assertRaises(ValueError):
            decisions.add(self.state, "ABC-8", "Refund the price and the fee.", "the thread", AT)
        kept = decisions.add(self.state, "ABC-8", "Refund the price and the fee.\nAgreed by both.", THREAD, AT)
        self.assertEqual(kept["id"], "d1")
        head, line = decisions.lines(self.state, "ABC-8")
        self.assertEqual(head, decisions.HEAD)
        self.assertTrue(line.startswith(f"decision d1 of 2026-10-20 ({THREAD}): Refund the price and the fee.; the "
                                        "full text:"), line)
        self.assertNotEqual(decisions.print_of(self.state, "ABC-8"), "", "a print the review keeps")
        self.assertEqual(decisions.print_of(self.state, "ABC-9"), "", "none: no print")

    def test_agree_ready(self):
        found = myprs.ready(FACTS, record("agree"), "main", [], WHO)
        self.assertEqual((found["ready"], found.get("headsUp")), (True, []))

    def test_doc_lag_ready_with_heads_up(self):
        found = myprs.ready(FACTS, record("doc lag", "cancels after check-in"), "main", [], WHO)
        self.assertEqual((found["ready"], found["headsUp"]),
                         (True, ["architecture not yet updated for cancels after check-in"]))

    def test_architecture_against_not_ready_and_question(self):
        found = myprs.ready(FACTS, record("against"), "main", [], WHO)
        self.assertFalse(found["ready"])
        self.assertEqual([(one["point"], one["owner"]) for one in found["missing"]], [(5, "the architect")])
        decisions.add(self.state, "ABC-8", "Refund the price and the fee.", THREAD, AT)
        asked = architectask.against(self.state, "ABC-8", "api", 107, record("against")["decisions"], AT)
        self.assertEqual(len(asked), 1)
        [row] = questions.listed(self.state, AT)
        self.assertEqual((row["role"], row["kind"]), ("architect", "blocks"))
        self.assertEqual(row["title"], "Architecture now says A cancel after check-in keeps the fee, the thread "
                                       "agreed Refund the price and the fee: which holds?")
        self.assertEqual(architectask.against(self.state, "ABC-8", "api", 107, record("against")["decisions"], AT), [],
                         "asked once per decision")

    def test_the_architect_s_answer_settles_the_decision(self):
        """Bug found in review: the old decision stayed "against" for good. Its answer replaces it: the review reads
        only the new one, and a new print starts its recheck."""
        decisions.add(self.state, "ABC-8", "Refund the price and the fee.", THREAD, AT)
        before = decisions.print_of(self.state, "ABC-8")
        [asked] = architectask.against(self.state, "ABC-8", "api", 107, record("against")["decisions"], AT)
        decisions.add(self.state, "ABC-8", "The architecture holds: keep the fee.", THREAD + "9", AT,
                      question=f"ABC-8/{asked}", settles="d1")
        self.assertEqual([line.split(" of ")[0] for line in decisions.lines(self.state, "ABC-8")[1:]], ["decision d2"])
        self.assertNotEqual(decisions.print_of(self.state, "ABC-8"), before)

    def test_the_review_s_verdicts_are_kept_and_carried(self):
        draft = {"ticket": "ABC-8", "decisions": [{"id": "d1", "verdict": "against", "says": "x", "link": ADR},
                                                  {"id": "d2", "verdict": "maybe"}, "d3"]}
        kept = myprs.decision_fields({}, draft, True)
        self.assertEqual(kept, {"decisions": [{"id": "d1", "verdict": "against", "says": "x", "link": ADR}]})
        self.assertEqual(myprs.decision_fields(kept, {"ticket": "ABC-8"}, True), kept, "a pass that gave none keeps them")
        self.assertEqual(myprs.decision_fields(kept, {"ticket": "ABC-9"}, False), {}, "another ticket: none")

    def test_add_a_decision_needs_its_link(self):
        class Host:
            lines = []
            clock = staticmethod(lambda: AT)
            log = lambda self, state_dir, line: self.lines.append(line)
        self.assertEqual(decisions.press(Host(), self.state, "ABC-8", "We keep the fee.", ""),
                         (400, {"ok": False, "message": questions.NO_LINK}))
        self.assertEqual(decisions.press(Host(), self.state, "ABC-8", "We keep the fee.", THREAD), (200, {"ok": True}))
        self.assertEqual([one["text"] for one in decisions.listed(self.state, "ABC-8")], ["We keep the fee."])

    def test_the_side_column_lists_a_story_s_decisions_newest_first(self):
        decisions.add(self.state, "ABC-8", "Refund the price and the fee.\nAgreed by both.", THREAD, AT)
        decisions.add(self.state, "ABC-8", "Keep the fee after check-in.", THREAD + "9", AT + timedelta(hours=1))
        answer = {"groups": [{"rows": [{"key": "ABC-8", "side": {}, "subtasks": []}, {"key": "ABC-9", "side": {}}]}]}
        rows = decisions.mark(answer, self.state)["groups"][0]["rows"]
        self.assertEqual([(one["id"], one["says"], one["link"]) for one in rows[0]["side"]["decisions"]],
                         [("d2", "Keep the fee after check-in.", THREAD + "9"),
                          ("d1", "Refund the price and the fee.", THREAD)])
        self.assertEqual(rows[0]["side"]["decisions"][0]["at"], "2026-10-20T11:00:00Z")
        self.assertEqual(rows[1]["side"]["decisions"], [])

    def test_add_a_decision_in_the_column_keeps_it_on_that_ticket(self):
        class Host:
            clock = staticmethod(lambda: AT)
            log = staticmethod(lambda state_dir, line: None)
        self.assertEqual(decisions.press(Host(), self.state, "ABC-8", "We keep the fee.", THREAD), (200, {"ok": True}))
        answer = {"groups": [{"rows": [{"key": "ABC-8", "side": {}}]}]}
        [row] = decisions.mark(answer, self.state)["groups"][0]["rows"]
        self.assertEqual([one["says"] for one in row["side"]["decisions"]], ["We keep the fee."])


if __name__ == "__main__":
    unittest.main()
