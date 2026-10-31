"""A chat that borrows a session (bin/chat/session.py's refresh(), Spec.borrow): it launches nothing, never stops or closes
the session it borrows, holds while none runs and finds it again, sends in the use's words or by the use's own deliver.
The test kit with a fake Acts that raises on a launch; seconds."""
import io
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api, spec as specs, thread  # noqa: E402
from chat.tests.chatcase import Acts  # noqa: E402
from kit import Kit  # noqa: E402

FOUND = {"session": "ticket-s1", "tmux": "pr-watch+ticket-1", "name": "ticket A-1", "where": "/clone", "model": "m", "effort": "e"}
BORROWER = specs.Spec(name="borrower", skill="writing-std", kind="planning", tools=("note",),
                      borrow=specs.Borrow(session=lambda config, args: dict(FOUND) if args.get("on", True) else None,
                                          told=lambda config, chat, text, ctl: f"FROM CHAT {chat['id']}: {text}",
                                          deliver=lambda config, chat, text: (True, "") if text == "answer" else None))


class Borrowed(unittest.TestCase):

    def setUp(self):
        api.add_spec(BORROWER)
        self.addCleanup(specs.SPECS.pop, "borrower", None)

    def kit(self):
        self.acts = Acts()
        kit = Kit()
        api.register(kit, self.acts)
        self.addCleanup(kit.close)
        return kit

    def open(self, kit, name="borrower", **args):
        return api.open_chat(kit, kit.config(), name, args, self.acts)

    def thread(self, kit, chat, kind=None):
        return [one for one in thread.read(kit.state_dir, chat["id"]) if kind in (None, one["kind"])]

    def test_borrowed_chat_launches_nothing(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1")
        self.assertEqual(self.acts.launched, [])
        self.assertEqual((chat["state"], chat["session"], chat["tmux"], chat["where"], chat["name"]),
                         ("started", "ticket-s1", "pr-watch+ticket-1", "/clone", "ticket A-1"))
        self.assertEqual(self.thread(kit, chat), [])

    def test_borrowed_chat_never_closes_its_session(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1")
        routes = api.routes(kit, self.acts)
        self.assertEqual(routes["POST", "/api/chat/stop"]({"id": chat["id"]}, kit.state_dir)[0], 409)
        self.assertEqual(routes["POST", "/api/chat/close"]({"id": chat["id"]}, kit.state_dir)[0], 409)
        self.assertTrue(routes["GET", "/api/chat"]({"id": [chat["id"]]}, kit.state_dir)[1]["chat"]["borrowed"])
        kit.clock.move(minutes=31)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.acts.gone = "its window is gone"
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.closed, [])
        self.assertNotEqual(thread.get(kit.state_dir, chat["id"])["state"], "ended")

    def test_borrowed_chat_without_session_holds(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1", on=False)
        self.assertEqual((chat["state"], chat["hold"]), ("held", "nosession"))
        api.send(kit, kit.config(), chat["id"], self.acts, text="anyone?")
        [mine] = self.thread(kit, chat, "say")
        self.assertEqual(mine["fields"]["sent"], False)
        self.assertEqual(self.acts.told, [])
        lines = [one["text"] for one in self.thread(kit, chat, "status")]
        self.assertEqual(lines.count("No session runs for this ticket."), 1)

    def test_a_chat_with_no_start_at_all_holds_with_the_old_line(self):
        api.add_spec(specs.Spec(name="moving", skill="writing-std", kind="planning", tools=("note",),
                                borrow=specs.Borrow(session=lambda config, args: None, told=BORROWER.borrow.told,
                                                    deliver=BORROWER.borrow.deliver, waiting=lambda config, args: bool(args.get("on")))))
        self.addCleanup(specs.SPECS.pop, "moving", None)
        kit = self.kit()
        none = self.open(kit, "moving", key="A-1")
        self.assertEqual((none["state"], none["hold"]), ("held", "nosession"))
        self.assertEqual([one["text"] for one in self.thread(kit, none)], ["No session runs for this ticket."])
        coming = self.open(kit, "moving", key="A-2", on=True)
        self.assertEqual((coming["state"], coming["hold"]), ("held", "moving"))
        self.assertEqual(self.thread(kit, coming), [], "a session on its way is not said to be missing")

    def test_borrowed_chat_finds_its_session_again(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1", on=False)
        thread.update(kit.state_dir, chat["id"], args={"key": "A-1", "on": True})   # the ticket was started
        api.send(kit, kit.config(), chat["id"], self.acts, text="hello")
        self.assertEqual(self.acts.told, [(chat["id"], f"FROM CHAT {chat['id']}: hello")])
        self.assertEqual(self.acts.launched, [])

    def test_borrowed_chat_follows_a_resume_in_its_ctl(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1")
        self.addCleanup(FOUND.update, session=FOUND["session"])
        FOUND["session"] = "ticket-s2"                  # the ticket's session was resumed: a new id
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = api.run_ctl(kit, [chat["id"], "say", "hi"], {"CLAUDE_CODE_SESSION_ID": "ticket-s2"})
        self.assertEqual(code, 0, err.getvalue())
        self.assertEqual(thread.get(kit.state_dir, chat["id"])["session"], "ticket-s2")

    def test_borrowed_chat_read_and_sweep_find_the_session_and_send_what_waited(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1", on=False)
        api.send(kit, kit.config(), chat["id"], self.acts, text="anyone?")
        thread.update(kit.state_dir, chat["id"], args={"key": "A-1", "on": True})   # the ticket was resumed
        routes = api.routes(kit, self.acts)
        self.assertEqual(routes["GET", "/api/chat"]({"id": [chat["id"]]}, kit.state_dir)[1]["chat"]["state"], "started")
        thread.update(kit.state_dir, chat["id"], state="held", hold="nosession", session="", tmux="")
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(self.acts.told, [(chat["id"], f"FROM CHAT {chat['id']}: anyone?")], "what waited goes, once")
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(len(self.acts.told), 1)

    def test_a_text_the_use_sent_itself_is_not_waiting_for_a_chat_answer(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1")
        api.send(kit, kit.config(), chat["id"], self.acts, text="answer")
        kit.clock.move(minutes=11)
        routes = api.routes(kit, self.acts)
        self.assertFalse(routes["GET", "/api/chat"]({"id": [chat["id"]]}, kit.state_dir)[1]["noAnswer"])
        api.send(kit, kit.config(), chat["id"], self.acts, text="a question")
        kit.clock.move(minutes=11)
        self.assertTrue(routes["GET", "/api/chat"]({"id": [chat["id"]]}, kit.state_dir)[1]["noAnswer"])

    def test_borrowed_deliver_goes_first(self):
        kit = self.kit()
        chat = self.open(kit, key="A-1")
        api.send(kit, kit.config(), chat["id"], self.acts, text="answer")
        self.assertEqual(self.acts.told, [], "the use sent it itself")
        [mine] = self.thread(kit, chat, "say")
        self.assertTrue(mine["fields"]["sent"])
        api.send(kit, kit.config(), chat["id"], self.acts, text="a question")
        self.assertEqual(self.acts.told, [(chat["id"], f"FROM CHAT {chat['id']}: a question")])


if __name__ == "__main__":
    unittest.main()
