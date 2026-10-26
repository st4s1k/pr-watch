"""A chat message that fails once is tried again and arrives once (bin/chat/session.py deliver, resend, sweep): the
line says what happened in plain words, its button follows what runs, a send that may have arrived (timed out) is
looked at later and not marked "Not sent", a borrowed chat whose session has no socket waits. Fake acts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api, session, spec as specs, thread  # noqa: E402
from chat.tests.chatcase import ChatCase  # noqa: E402

FOUND = {"session": "ticket-s1", "tmux": "pr-watch+ticket-1", "name": "ticket A-1", "where": "/clone", "model": "m", "effort": "e"}
BORROWER = specs.Spec(name="borrower", skill="writing-std", kind="planning",
                      borrow=specs.Borrow(session=lambda config, args: dict(FOUND),
                                          told=lambda config, chat, text, ctl: f"FROM CHAT: {text}",
                                          deliver=lambda config, chat, text: None))
BUSY_WHY = "API Error: 529 Overloaded. This is a server-side issue, usually temporary — try again in a moment."


class Delivery(ChatCase):

    def send(self, kit, chat, text="hello"):
        api.send(kit, kit.config(), chat["id"], self.acts, text=text)
        return thread.read(kit.state_dir, chat["id"])

    def lines(self, kit, chat):
        return [one for one in thread.read(kit.state_dir, chat["id"]) if one["kind"] == "status"]

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())

    def test_a_busy_failure_says_it_in_plain_words_with_send_again(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(False, BUSY_WHY)]
        self.send(kit, chat)
        [line] = self.lines(kit, chat)
        self.assertEqual((line["text"], line["fields"]["action"]), ("Claude's servers were busy; not sent.", "send-again"))
        [mine] = self.thread(kit, chat, "say")
        self.assertIs(mine["fields"]["sent"], False)

    def test_a_line_never_ends_in_two_dots(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(False, "the send to /tmp/x.sock failed.")]
        self.send(kit, chat)
        self.assertEqual(self.lines(kit, chat)[0]["text"], "Not sent: the send to /tmp/x.sock failed.")

    def test_a_gone_session_keeps_start_and_send(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.gone = "its window is gone"
        self.send(kit, chat)
        [line] = self.lines(kit, chat)
        self.assertEqual((line["text"], line["fields"]["action"]), ("Not sent: its session is gone.", "start-and-send"))

    def test_a_message_carries_a_mark_of_its_chat_and_number(self):
        kit = self.kit()
        chat = self.open(kit)
        [mine] = self.send(kit, chat)
        self.assertEqual(self.acts.marks, [f"(chat {chat['id']} · message {mine['n']})"])
        self.assertEqual(self.acts.told, [(chat["id"], "hello")])

    def test_a_send_that_may_have_arrived_writes_no_line_and_waits_for_a_look(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(None, "the send to /tmp/x.sock timed out")]
        self.send(kit, chat)
        self.assertEqual(self.lines(kit, chat), [])
        kit.clock.move(minutes=2)
        self.check(kit)
        self.assertEqual(len(self.acts.told), 1, "within ten minutes nothing goes again")
        kit.clock.move(minutes=9)
        self.check(kit)
        self.assertEqual(len(self.acts.told), 2)
        self.assertEqual(self.acts.marks[0], self.acts.marks[1], "the same mark: the log tells whether it arrived")
        [mine] = self.thread(kit, chat, "say")
        self.assertIs(mine["fields"]["sent"], True)
        kit.clock.move(minutes=6)
        self.check(kit)
        self.assertEqual(len(self.acts.told), 2, "sent: never again")

    def test_a_failed_one_is_not_sent_again_by_a_check_only_by_a_click(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(False, BUSY_WHY)]
        self.send(kit, chat)
        kit.clock.move(minutes=10)
        self.check(kit)
        self.assertEqual(len(self.acts.told), 1)
        api.send(kit, kit.config(), chat["id"], self.acts, start=True)
        self.assertEqual(len(self.acts.told), 2)
        [mine] = self.thread(kit, chat, "say")
        self.assertIs(mine["fields"]["sent"], True)

    def test_a_failed_message_does_not_hold_back_the_ones_after_it(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(False, BUSY_WHY), (None, "the send timed out")]
        self.send(kit, chat, "one")
        self.send(kit, chat, "two")
        kit.clock.move(minutes=11)
        self.check(kit)
        self.assertEqual([text for _, text in self.acts.told], ["one", "two", "two"], "two is looked at again, one waits for a click")

    def test_a_new_message_goes_after_the_older_unsent_ones(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.hold = True
        self.send(kit, chat, "one")
        self.acts.hold = False
        self.send(kit, chat, "two")
        self.assertEqual([text for _, text in self.acts.told], ["one", "two"])

    def test_a_send_that_keeps_timing_out_says_so_after_three_rounds(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.replies = [(None, "the send to /tmp/x.sock timed out")] * 3
        self.send(kit, chat)
        for _ in range(2):
            kit.clock.move(minutes=11)
            self.check(kit)
        [line] = self.lines(kit, chat)
        self.assertEqual((line["text"], line["fields"]["action"]), (session.SLOW, "send-again"))
        kit.clock.move(minutes=11)
        self.check(kit)
        self.assertEqual(len(self.acts.told), 3, "a failed one waits for a click")

    def test_the_server_answers_before_the_message_is_delivered(self):
        kit = self.kit()
        chat = self.open(kit)
        self.acts.hold = True
        self.send(kit, chat)
        self.assertEqual(self.acts.told, [])
        [work] = self.acts.later_work
        work()
        self.assertEqual(len(self.acts.told), 1)
        [mine] = self.thread(kit, chat, "say")
        self.assertIs(mine["fields"]["sent"], True)

    def test_a_pasted_text_is_named_pasted_text(self):
        kit = self.kit()
        chat = self.open(kit)
        api.send(kit, kit.config(), chat["id"], self.acts, text="see", texts=[{"name": "", "text": "long text"}])
        [mine] = self.thread(kit, chat, "say")
        self.assertEqual(mine["fields"]["attachments"][0]["name"], "pasted text")


class Borrowed(ChatCase):

    def setUp(self):
        super().setUp()
        api.add_spec(BORROWER)
        self.addCleanup(specs.SPECS.pop, "borrower", None)

    def test_a_ticket_chat_without_a_socket_waits_and_sends_when_the_socket_is_back(self):
        kit = self.kit()
        chat = self.open(kit, "borrower", key="A-1")
        self.acts.socketless = True
        api.send(kit, kit.config(), chat["id"], self.acts, text="how is it going?")
        self.assertEqual(self.acts.told, [])
        [line] = [one for one in self.thread(kit, chat, "status")]
        self.assertEqual((line["text"], line["fields"].get("action")), (session.WAITS, None))
        self.acts.socketless = False
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.told, [(chat["id"], "FROM CHAT: how is it going?")])
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(self.acts.told), 1)
        self.assertEqual([one["text"] for one in self.thread(kit, chat, "status")], [session.WAITS])

    def test_a_ticket_chat_whose_session_went_during_the_send_waits_instead_of_failing(self):
        kit = self.kit()
        chat = self.open(kit, "borrower", key="A-1")
        self.acts.replies = [(False, "the session is gone: no process of it runs")]
        self.acts.hold = True
        api.send(kit, kit.config(), chat["id"], self.acts, text="hello")
        self.acts.socketless = True
        self.acts.later_work.pop()()
        [mine] = self.thread(kit, chat, "say")
        self.assertEqual((mine["fields"]["sent"], mine["fields"].get("notsent")), (False, False))
        self.assertEqual([one["text"] for one in self.thread(kit, chat, "status")], [session.WAITS])
        self.acts.socketless, self.acts.hold = False, False
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(self.acts.told), 2, "it goes when the session runs again")

    def test_a_second_message_while_it_waits_does_not_repeat_the_line(self):
        kit = self.kit()
        chat = self.open(kit, "borrower", key="A-1")
        self.acts.socketless = True
        api.send(kit, kit.config(), chat["id"], self.acts, text="one")
        api.send(kit, kit.config(), chat["id"], self.acts, text="two")
        self.assertEqual([one["text"] for one in self.thread(kit, chat, "status")], [session.WAITS])


if __name__ == "__main__":
    unittest.main()
