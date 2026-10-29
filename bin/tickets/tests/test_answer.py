"""Send on a ticket's card (answer.py, through api.py's POST /api/tickets/answer): your answer goes to PR Watch's
session through the messenger with its question, then takes the question's place, so the row stops asking you. One
held for your approval is kept with its notice, and the row and Errors say so; one the session does not get keeps
the question and says why; a second press while the first tells is refused; nothing to answer, no session, an empty
or too long answer: refused. On the test kit, with the fake acts of startfixtures; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import answer, api, flowtables, start, starts, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402

QUESTION = "Which states count as void: only Voided, or Cancelled too?"


class Send(Setup):

    def started(self, kit, state="started", question=QUESTION):
        files.write_json(starts.path(self.state), {"ABC-8": {
            "key": "ABC-8", "repo": "api", "state": state, "session": "s1", "name": "ABC-8 · Implementing",
            "tmux": "pr-watch+dev-api-ABC-8", "where": "/w", "at": "2020-01-01T00:00:00Z"}})
        files.write_json(os.path.join(work.folder(self.state, "ABC-8"), work.RECORD), {})   # a step keeps a question
        work.step(self.state, "ABC-8", "plan", kit.clock())
        if question:
            work.ask(self.state, "ABC-8", question, kit.clock())

    def send(self, kit, text="Both: Voided and Cancelled"):
        return answer.answer(kit, self.state, self.acts, "ABC-8", text)

    def test_your_answer_goes_to_its_session_with_its_question_then_takes_its_place(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.assertEqual(self.send(kit), (200, {"ok": True}))
        self.assertEqual(self.acts.messages, [("s1", answer.ANSWER.format(
            mark=answer.mark("ABC-8", QUESTION, "Both: Voided and Cancelled"), question=QUESTION, key="ABC-8",
            text="Both: Voided and Cancelled"))])
        kept = work.record(self.state, "ABC-8")
        self.assertEqual((kept.get("question"), kept["asked"], kept["answer"], kept["answeredAt"]),
                         (None, QUESTION, "Both: Voided and Cancelled", "2026-10-06T10:00:00Z"))
        self.assertEqual(kit.lines, ["ABC-8: your answer on My tickets went to PR Watch's session"])
        self.assertEqual(self.send(kit), (409, {"ok": False, "message": "It asks you nothing now"}), "once")

    def test_your_answer_on_the_card_is_a_question_line_by_you(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        flowtables.asked(self.state, "ABC-8", "ask", "plan")
        self.send(kit)
        with open(os.path.join(self.state, "state-machine.log")) as source:
            lines = [line.split(" ", 1)[1] for line in source.read().splitlines()]
        self.assertEqual(lines[-1], "question ABC-8: asked in plan → answered by you v2")

    def test_one_held_for_your_approval_is_kept_with_its_notice(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.acts.told = ("held", "Approve the message in the session")
        self.assertEqual(self.send(kit)[0], 200)
        self.assertEqual(work.record(self.state, "ABC-8")["answerHeld"], "Approve the message in the session")
        self.assertEqual(kit.lines, ["ABC-8: your answer on My tickets went to PR Watch's session: it holds it for "
                                     "your approval"])
        self.assertEqual([args[:3] for kind, args, _ in kit.reported if kind == "report"],
                         [(start.SOURCE, "info", "ABC-8: your answer waits for your approval in PR Watch's session")],
                         "in Errors, as a held Build it")
        status, got = api.routes(kit, lambda config: {}, self.acts)["GET", api.TICKETS]({}, self.state)
        now = got["groups"][0]["rows"][0]["now"]
        self.assertEqual((now["text"], now["tone"]), ("approve your answer in its session.", "you"),
                         "the row asks you, amber")

    def test_one_the_session_does_not_get_keeps_the_question_and_says_why(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.acts.told = ("not reached", "the session is gone: no process of it runs")
        self.assertEqual(self.send(kit), (409, {"ok": False, "message": "Its session did not get your answer: the "
                                                "session is gone: no process of it runs"}))
        self.assertEqual(work.record(self.state, "ABC-8")["question"], QUESTION, "it still asks you")
        self.acts.tell = lambda config, record, text, once="": 1 / 0   # the messenger broke
        self.assertEqual(self.send(kit)[1]["message"], "Its session did not get your answer: division by zero")
        self.assertEqual(kit.lines, [])

    def test_a_second_press_while_the_first_tells_is_refused(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        told = self.acts.tell

        def meanwhile(config, record, text, once=""):     # the phone presses while the Mac's press tells
            self.assertEqual(self.send(kit, "Only Voided"), (409, {"ok": False, "message": "Your answer is on its way"}))
            return told(config, record, text, once)
        self.acts.tell = meanwhile
        self.assertEqual(self.send(kit)[0], 200)
        self.assertEqual(len(self.acts.messages), 1, "told once")
        self.assertEqual(self.send(kit)[1]["message"], "It asks you nothing now", "the lock went with the press")

    def test_nothing_to_answer_no_session_or_no_words_is_refused(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(self.send(kit), (409, {"ok": False, "message": "PR Watch's session is not on ABC-8"}))
        self.started(kit, state="ended")
        self.assertEqual(self.send(kit)[1]["message"], "PR Watch's session is not on ABC-8", "ended: Resume first")
        self.started(kit, question=None)
        self.assertEqual(self.send(kit)[1]["message"], "It asks you nothing now")
        self.started(kit)
        self.assertEqual(self.send(kit, "   ")[0], 400)
        self.assertEqual(self.send(kit, "x" * (answer.LONGEST + 1)), (400, {"ok": False, "message":
                                                                         "An answer is 1 to 20000 characters"}))
        self.assertEqual(self.acts.messages, [])

    def test_a_pasted_thread_of_20000_characters_goes_in_a_file_its_session_reads(self):
        """The messenger's model copies a message by hand within 120 s: a long answer goes in the ticket's folder and
        the message names it. One of up to 2000 characters, as before, goes in the message itself."""
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        thread = ("Ana 10:42\n(a). ADR-019 is about re-wrapping, a return is different.\n\n" * 400)[:20000].strip()
        self.assertEqual(self.send(kit, thread), (200, {"ok": True}), "a Slack or Jira thread fits")
        path = os.path.join(work.folder(self.state, "ABC-8"), answer.FILE)
        self.assertEqual(self.acts.messages, [("s1", answer.LONG.format(
            mark=answer.mark("ABC-8", QUESTION, thread), question=QUESTION, key="ABC-8", path=path))])
        self.assertNotIn("re-wrapping", self.acts.messages[0][1])
        with open(path, encoding="utf-8") as kept:
            self.assertEqual(kept.read(), thread, "every line of it")
        self.assertEqual(work.record(self.state, "ABC-8")["answer"], thread, "the card shows it all")
        self.assertEqual(answer.INLINE, 2000)

    def test_the_route_answers_with_the_tab_drawn_again(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        status, got = api.routes(kit, lambda config: {}, self.acts)["POST", api.ANSWER]({"key": "ABC-8", "text": "Both"},
                                                                                        self.state)
        self.assertEqual((status, got["ok"]), (200, True))
        shown = got["answer"]["groups"][0]["rows"][0]
        self.assertEqual((shown["now"]["text"], shown["card"]["questions"][0]["answer"]),
                         ("it has your answer and goes on.", "Your answer: Both"), "the row stops asking you")
        self.assertTrue(shown["now"]["title"].startswith("Planning · writing the plan"), shown["now"])


if __name__ == "__main__":
    unittest.main()
