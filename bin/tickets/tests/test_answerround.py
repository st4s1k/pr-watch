"""Your answers to a round of questions on a ticket's card (answerround.py, through POST /api/tickets/mark): Accept
keeps its recommended answer and tells the session nothing; Accept all fills the open ones and leaves a written one;
your own words and a change are kept too; the marks survive a new read; the last answer sends the whole round as one
message, in order, saying which were accepted; one the session does not get leaves that question open; a stale page is
refused. On the test kit, with the fake acts of startfixtures; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import answer, answerround, api, card, starts, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402

ROUND = [{"question": "Which states count as void?", "recommended": "Voided and Cancelled", "why": "ADR-019"},
         {"question": "Which table?", "recommended": "void_event", "why": "the only one"},
         {"question": "Keep the old column?", "recommended": "", "why": ""}]


class Marks(Setup):

    def started(self, kit, questions=ROUND):
        files.write_json(starts.path(self.state), {"ABC-8": {
            "key": "ABC-8", "repo": "api", "state": "started", "session": "s1", "name": "ABC-8 · Implementing",
            "tmux": "pr-watch+dev-api-ABC-8", "where": "/w", "at": "2020-01-01T00:00:00Z"}})
        files.write_json(os.path.join(work.folder(self.state, "ABC-8"), work.RECORD), {})
        work.step(self.state, "ABC-8", "plan", kit.clock())
        work.ask(self.state, "ABC-8", questions, kit.clock())

    def press(self, kit, *asked):
        return answerround.mark(kit, self.state, self.acts, "ABC-8", list(asked))

    def marks(self):
        return work.record(self.state, "ABC-8").get("marks")

    def test_accept_marks_one_answer_and_tells_nothing(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.assertEqual(self.press(kit, {"n": 0, "accept": True}), (200, {"ok": True}))
        self.assertEqual(self.acts.messages, [])
        self.assertEqual(self.marks(), [{"text": "Voided and Cancelled", "accepted": True}, None, None])

    def test_accept_all_fills_the_open_ones_and_keeps_a_written_one(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 0, "text": "Only Voided"})
        self.assertEqual(self.press(kit, {"n": 0, "accept": True}, {"n": 1, "accept": True}), (200, {"ok": True}))
        self.assertEqual(self.marks(), [{"text": "Only Voided", "accepted": False},
                                        {"text": "void_event", "accepted": True}, None])
        self.assertEqual(self.acts.messages, [])

    def test_the_last_answer_sends_one_message_with_every_answer_in_order(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 0, "accept": True}, {"n": 1, "accept": True})
        self.assertEqual(self.acts.messages, [])
        self.assertEqual(self.press(kit, {"n": 2, "text": "Drop it"}), (200, {"ok": True}))
        text = ("1. Which states count as void?\n   Accepted your recommended answer: Voided and Cancelled\n"
                "2. Which table?\n   Accepted your recommended answer: void_event\n"
                "3. Keep the old column?\n   Their answer: Drop it")
        self.assertEqual(self.acts.messages, [("s1", answer.ROUND.format(
            mark=answer.mark("ABC-8", "1. Which states count as void? 2. Which table? 3. Keep the old column?", text),
            text=text, key="ABC-8"))])
        kept = work.record(self.state, "ABC-8")
        self.assertEqual((kept.get("question"), kept.get("marks")), (None, None))
        self.assertEqual(kept["round"], [
            {"question": "Which states count as void?", "answer": "Voided and Cancelled", "accepted": True},
            {"question": "Which table?", "answer": "void_event", "accepted": True},
            {"question": "Keep the old column?", "answer": "Drop it", "accepted": False}])

    def test_marks_survive_a_new_read(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 1, "accept": True}, {"n": 2, "text": "Drop it"})
        got = card.question(work.record(self.state, "ABC-8"))
        self.assertEqual([one["said"] for one in got["round"]], ["", "Accepted: void_event", "Your answer: Drop it"])
        self.assertEqual((got["left"], got["acceptAll"]), (1, True))

    def test_a_question_with_no_recommended_answer_refuses_accept_and_takes_a_written_one(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        status, got = self.press(kit, {"n": 2, "accept": True})
        self.assertEqual((status, got["message"]), (400, "It has no recommended answer to accept"))
        self.assertEqual(self.press(kit, {"n": 2, "text": "Drop it"})[0], 200)
        self.assertEqual(self.press(kit, {"n": 7, "accept": True})[0], 400, "no such question")
        self.assertEqual(self.press(kit, {"n": 0, "text": "  "})[0], 400, "no words")

    def test_change_clears_a_mark_before_the_round_goes(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 0, "accept": True})
        self.press(kit, {"n": 0, "clear": True})
        self.assertEqual(self.marks(), [None, None, None])

    def test_a_last_answer_its_session_does_not_get_leaves_that_question_open(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 0, "accept": True}, {"n": 1, "accept": True})
        self.acts.told = ("not reached", "the session is gone")
        status, got = self.press(kit, {"n": 2, "text": "Drop it"})
        self.assertEqual((status, got["message"]), (409, "Its session did not get your answer: the session is gone"))
        self.assertEqual(self.marks()[2], None, "the last one is not kept")
        self.assertTrue(work.record(self.state, "ABC-8")["question"], "it still asks you")

    def test_a_new_question_or_one_taken_back_drops_the_marks_and_a_changed_question_keeps_none(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.press(kit, {"n": 0, "accept": True})
        self.assertFalse(work.keep_marks(self.state, "ABC-8", "another question", [None]), "it asks another now")
        work.ask(self.state, "ABC-8", ROUND, kit.clock())
        self.assertIsNone(self.marks())
        self.press(kit, {"n": 0, "accept": True})
        work.unask(self.state, "ABC-8", "answered elsewhere", kit.clock())
        self.assertIsNone(self.marks())

    def test_a_press_for_a_round_it_no_longer_asks_is_refused_and_a_move_to_another_repo_drops_the_marks(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        keep = work.keep_marks
        work.keep_marks = lambda *args: False             # the session asked another question between read and write
        try:
            status, got = self.press(kit, {"n": 0, "accept": True})
        finally:
            work.keep_marks = keep
        self.assertEqual((status, got["message"]), (409, "It asks you nothing now"))
        self.press(kit, {"n": 0, "accept": True})
        self.assertIsNotNone(self.marks())
        work.moved(self.state, "ABC-8")
        self.assertIsNone(self.marks())

    def test_nothing_asked_or_no_session_is_refused(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(self.press(kit, {"n": 0, "accept": True})[1]["message"], "PR Watch's session is not on ABC-8")
        self.started(kit, questions="Voided only?")
        self.assertEqual(self.press(kit, {"n": 0, "accept": True})[1]["message"], "It asks you nothing now")

    def test_the_route_refuses_a_mark_from_a_stale_page(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        post = api.routes(kit, lambda config: {}, self.acts)["POST", api.MARK]
        status, got = post({"key": "ABC-8", "version": "99.99", "marks": [{"n": 0, "accept": True}]}, self.state)
        self.assertEqual(status, 409)
        self.assertIsNone(self.marks())
        status, got = post({"key": "ABC-8", "marks": [{"n": 0, "accept": True}]}, self.state)
        self.assertEqual((status, got["ok"]), (200, True))
        shown = got["answer"]["groups"][0]["rows"][0]["card"]["questions"][0]
        self.assertEqual(shown["round"][0]["said"], "Accepted: Voided and Cancelled")


if __name__ == "__main__":
    unittest.main()
