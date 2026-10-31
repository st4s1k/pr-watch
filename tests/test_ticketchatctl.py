"""The Ticket chat (bin/ticketchat/) through the top's commands (bin/ticketctl.py, bin/newticket/neededctl.py): the chat of a ticket's group on My PRs, which borrows the ticket's PR Watch session.
An answer typed in it goes as My tickets' card sends it, any other message in the chat's words; the session's ask, plan,
ticket-needed and PR show in its thread through its own commands; the summary gives the closed row's line. On the test kit
with fake acts: no tmux, no Claude Code, no Jira; seconds."""
import atexit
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
sys.path.insert(0, os.path.join(REPO, "tests"))
HOME = tempfile.mkdtemp(prefix="pr-watch-ticketchat-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
from chat import api as chat  # noqa: E402
from kit import Kit  # noqa: E402
import ticketctl  # noqa: E402
from newticket import neededctl as ticketneededctl  # noqa: E402
from ticketchat import api, summary  # noqa: E402
from tickets import api as tickets  # noqa: E402

T0 = datetime(2026, 10, 21, 14, 41, tzinfo=timezone.utc)
KEY = "ABC-8"
QUESTION = "Which states count as void: only Voided, or Cancelled too?"
START = {"key": KEY, "repo": "api", "state": "started", "session": "s-ticket", "name": "ABC-8 · Implementing",
         "tmux": "pr-watch+dev-api-ABC-8", "where": "/clone/abc-8", "model": "opus", "effort": "high"}


class ChatActs:
    """The chat part's acts: it launches and closes nothing (a borrowed session is not its to), and tells as said."""

    def __init__(self):
        self.told, self.closed = [], []

    def ctl(self):
        return "/pr-watch/bin/pr-watch-ctl.sh"

    def launch(self, config, record, prompt, tools):
        raise AssertionError("the Ticket chat launches nothing")

    def tell(self, config, record, text, once=""):
        self.told.append((record["session"], record["name"], record["where"], text[:-len(once) - 1] if once else text))
        return True, ""

    def reachable(self, config, record):
        return True

    def later(self, chat_id, work):
        work()

    def ended(self, config, record):
        return ""

    def close(self, config, record, why):
        self.closed.append(record["session"])

    def live(self, state_dir, record):
        return None


class TicketActs:
    """My tickets' acts, as an answer reaches them (the card's Send): what the messenger was told."""

    def __init__(self):
        self.messages, self.marks = [], []

    def tell(self, config, record, text, once=""):
        self.messages.append((record["session"], text))
        self.marks.append(once)
        return "sent", ""


def message(n, who, kind, text, **fields):
    return {"n": n, "who": who, "kind": kind, "text": text, "fields": fields}


class Ticket(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(config={"repos": [{"repo": "acme/api"}]})
        self.addCleanup(self.kit.close)
        self.state, self.acts, self.ticket_acts = self.kit.state_dir, ChatActs(), TicketActs()
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "repos": [{"repo": "acme/api"}]}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])
        chat.add_spec(api.make_spec(self.kit, lambda: self.ticket_acts))
        self.addCleanup(chat.SPECS.pop, api.NAME, None)
        tickets.settle_start(self.state, KEY, None, dict(START))

    def show(self, *args, **fields):
        return api.show(self.kit, self.acts, *args, **fields)

    def ctl(self, *words):
        return ticketctl.run(self.state, list(words), T0, show=self.show)

    def open(self):
        return chat.open_chat(self.kit, self.kit.config(), api.NAME, {"key": KEY}, self.acts)

    def send(self, chat_id, text):
        return chat.send(self.kit, self.kit.config(), chat_id, self.acts, text=text)

    def thread(self, chat_id, kind=None):
        return [one for one in chat.read(self.state, chat_id) if kind in (None, one["kind"])]

    def test_answer_typed_in_chat_reaches_session(self):
        self.assertEqual(self.ctl("step", KEY, "plan")[0], 0)
        self.assertEqual(self.ctl("ask", KEY, QUESTION)[0], 0)
        [found] = [one for one in chat.chats(self.state) if one["spec"] == api.NAME]
        [asked] = self.thread(found["id"], "ask")
        self.assertEqual((asked["who"], asked["text"], asked["fields"]["key"]), ("session", QUESTION, KEY))
        self.send(found["id"], "Both: Voided and Cancelled")
        [(session, told)] = self.ticket_acts.messages
        self.assertEqual(session, "s-ticket")
        self.assertIn("Their answer: Both: Voided and Cancelled", told)
        self.assertEqual(self.ticket_acts.marks, [tickets.answers.mark(KEY, QUESTION, "Both: Voided and Cancelled")])
        kept = tickets.work(self.state, KEY)
        self.assertEqual((kept.get("question"), kept["answer"]), (None, "Both: Voided and Cancelled"))
        self.assertEqual(self.acts.told, [], "an answer is sent as the card's, not twice")
        [mine] = self.thread(found["id"], "say")
        self.assertTrue(mine["fields"]["sent"])
        self.send(found["id"], "And one more thing")
        self.assertEqual(len(self.ticket_acts.messages), 1, "the question is answered: the next message is a message")
        self.assertEqual(len(self.acts.told), 1)

    def test_an_answer_the_session_does_not_get_stays_unsent(self):
        self.ctl("step", KEY, "plan")
        self.ctl("ask", KEY, QUESTION)
        found = self.open()
        self.ticket_acts.tell = lambda config, record, text, once="": ("not reached", "the session is gone")
        self.send(found["id"], "Both")
        [mine] = self.thread(found["id"], "say")
        self.assertEqual(mine["fields"]["sent"], False)
        [line] = self.thread(found["id"], "status")
        self.assertIn("Its session did not get your answer", line["text"])
        self.assertEqual(tickets.work(self.state, KEY)["question"], QUESTION, "it still asks")

    def test_chat_message_reaches_session_with_its_chat_words(self):
        found = self.open()
        self.assertEqual((found["session"], found["tmux"], found["where"]), ("s-ticket", START["tmux"], START["where"]))
        self.send(found["id"], "How does it treat a cancelled order?")
        [(session, name, where, text)] = self.acts.told
        self.assertEqual((session, name, where), ("s-ticket", "ABC-8 · Implementing", "/clone/abc-8"))
        for word in ("ABC-8's chat on My PRs", f"chat {found['id']}", "How does it treat a cancelled order?",
                     f"/pr-watch/bin/pr-watch-ctl.sh chat {found['id']} say", "pr-implement skill"):
            self.assertIn(word, text)
        self.assertEqual(self.ticket_acts.messages, [])
        self.send(found["id"], "x" * 2500)
        long = self.acts.told[-1][3]
        path = long.split("it is in ")[1].split(":")[0]
        self.assertTrue(os.path.isfile(path), long)
        self.assertNotIn("x" * 100, long)
        self.assertEqual(self.acts.closed, [])

    def test_the_page_is_told_which_messages_end_a_cards_wait(self):
        from chat import addresses
        self.open()
        record = next(one for one in chat.chats(self.state) if one["spec"] == api.NAME)
        self.assertEqual(addresses.public(record)["settles"], ["status", "pr-ready"], "the card's buttons go with these")

    def test_ask_plan_needed_and_pr_show_in_chat(self):
        os.makedirs(tickets.folder(self.state, KEY), exist_ok=True)
        with open(os.path.join(tickets.folder(self.state, KEY), tickets.PLAN), "w") as out:
            out.write("Repo: api\n- [planned] Cancel an order\n  Test: test_void\n- [planned] Tell its users\n")
        os.makedirs(os.path.join(self.state, "tickets"), exist_ok=True)
        with open(os.path.join(self.state, "tickets", "read.json"), "w") as out:    # no Jira login: the kept read
            json.dump({"at": "2026-10-21T14:00:00Z", "rows": [{"key": KEY, "sprint": None}]}, out)
        for words in (("step", KEY, "read"), ("step", KEY, "plan"), ("step", KEY, "planned"), ("ask", KEY, QUESTION),
                      ("unask", KEY, "your user had it posted"), ("step", KEY, "build"), ("step", KEY, "test"),
                      ("step", KEY, "pr")):
            self.assertEqual(self.ctl(*words)[0], 0, words)
        code, _ = ticketneededctl.run(self.state, [KEY, "--what", "A change in the web repo", "--why", "It is outside this ticket"],
                                      {"CLAUDE_CODE_SESSION_ID": "s-ticket"}, "2026-10-21T14:50:00Z", show=self.show)
        self.assertEqual(code, 0)
        [found] = [one for one in chat.chats(self.state) if one["spec"] == api.NAME]
        shown = [(one["who"], one["kind"]) for one in self.thread(found["id"])]
        self.assertEqual(shown, [("session", "plan"), ("session", "ask"), ("app", "status"), ("app", "status"),
                                 ("session", "pr-ready"), ("session", "ticket-needed")])
        plan, _, took, building, pr, needed = self.thread(found["id"])
        self.assertEqual(building["text"], "Building: the plan is approved.")
        self.assertEqual(plan["fields"]["label"], f"The plan · {KEY}")
        self.assertEqual(plan["text"], "Repo: api\n- [planned] Cancel an order\n- [planned] Tell its users")
        self.assertEqual(took["text"], "It took back its question: your user had it posted")
        self.assertEqual(pr["text"], "It opens its PR.")
        self.assertEqual((needed["fields"]["label"], needed["fields"]["key"]), ("A ticket is needed", KEY))
        self.assertIn("What: A change in the web repo", needed["text"])
        self.assertTrue(needed["fields"]["id"])
        ticketneededctl.run(self.state, [KEY, "--what", "a change in the WEB repo", "--why", "x"],
                            {"CLAUDE_CODE_SESSION_ID": "s-ticket"}, "2026-10-21T14:51:00Z", show=self.show)
        self.assertEqual(len(self.thread(found["id"], "ticket-needed")), 1, "asked again: shown once")

    def test_a_move_says_moved_once_and_never_that_no_session_runs(self):
        self.open()
        tickets.step(self.state, KEY, "plan", T0)
        launched = []
        acts = mock.Mock(launch=lambda config, story: launched.append(story))
        self.assertEqual(ticketctl.run(self.state, ["repo", KEY, "web"], T0, acts, show=self.show)[0], 2, "web is not watched")
        [found] = [one for one in chat.chats(self.state) if one["spec"] == api.NAME]
        self.assertEqual(self.thread(found["id"]), [], "a refused move shows nothing")
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "repos": [{"repo": "acme/api"}, {"repo": "acme/web"}]}, out)
        self.assertEqual(ticketctl.run(self.state, ["repo", KEY, "api"], T0, acts, show=self.show)[0], 2, "the same repo")
        self.assertEqual(self.thread(found["id"]), [])
        self.assertEqual(ticketctl.run(self.state, ["repo", KEY, "web"], T0, acts, show=self.show)[0], 0)
        self.assertEqual(launched, [KEY])
        self.assertEqual(tickets.start_record(self.state, KEY)["state"], "starting")
        chat.refresh(self.kit.config(), found, self.kit.clock())                # the page reads the chat meanwhile
        self.show(self.state, KEY, "status", "again", who="app")
        self.assertEqual([(one["who"], one["text"]) for one in self.thread(found["id"])],
                         [("app", "Moved to web: its session starts there."), ("app", "again")])

    def test_a_chat_that_cannot_show_does_not_fail_the_command(self):
        with mock.patch.object(chat, "open_chat", side_effect=RuntimeError("boom")):
            self.assertEqual(self.ctl("step", KEY, "plan"), (0, "ABC-8: step plan"))
            self.assertEqual(self.ctl("ask", KEY, QUESTION)[0], 0)
        self.assertEqual(tickets.work(self.state, KEY)["question"], QUESTION)
        [(kind, args, _)] = [one for one in self.kit.reported if one[0] == "report"][:1]
        self.assertEqual(args[:2], (api.SOURCE, "warning"))
        self.assertIn("boom", args[2])

    def test_line_waits_first_else_last(self):
        self.assertEqual(summary.line_of([]), ("", False))
        said = [message(1, "session", "say", "The ticket says 90 days."), message(2, "session", "working", "reading"),
                message(3, "app", "status", "Its session is back.")]
        self.assertEqual(summary.line_of(said), ("The ticket says 90 days.", False))
        asked = said + [message(4, "session", "ask", QUESTION), message(5, "session", "say", "Take your time.")]
        self.assertEqual(summary.line_of(asked), (QUESTION, True), "what waits for you comes before the last word")
        taken = asked + [message(6, "app", "status", "It took back its question: x")]
        self.assertEqual(summary.line_of(taken), ("Take your time.", False), "a question taken back is no wait")
        answered = asked + [message(6, "you", "say", "Both")]
        self.assertEqual(summary.line_of(answered), ("Both", False), "answered: the last thing said")
        plan = [message(1, "session", "plan", "Repo: api\n- [planned] x", label="The plan · ABC-8")]
        self.assertEqual(summary.line_of(plan), ("The plan · ABC-8", True))
        self.assertEqual(len(summary.line_of([message(1, "session", "say", "w " * 200)])[0]), summary.LONGEST)

    def test_a_plan_under_a_subtasks_key_builds_on_the_start_and_a_session_that_returns_is_found(self):
        os.makedirs(os.path.join(self.state, "tickets"), exist_ok=True)
        with open(os.path.join(self.state, "tickets", "read.json"), "w") as out:
            json.dump({"at": "2026-10-21T14:00:00Z", "rows": [{"key": "ABC-1"}],
                       "family": [{"key": "ABC-9", "subtask": True, "parent": {"key": "ABC-1"}}]}, out)
        self.show(self.state, "ABC-9", "ask", QUESTION)               # no session on ABC-1 yet: the chat is held
        [found] = [one for one in chat.chats(self.state) if one["spec"] == api.NAME]
        self.assertEqual((found["args"], found["state"], found["hold"]), ({"key": "ABC-1"}, "held", "nosession"))
        tickets.settle_start(self.state, "ABC-1", None, dict(START, key="ABC-1", name="ABC-1 · Implementing"))
        self.show(self.state, "ABC-9", "plan", "Repo: api", label="The plan · ABC-9")
        self.assertEqual(chat.get(self.state, found["id"])["state"], "started", "the session came back: the chat follows")
        plan = self.thread(found["id"], "plan")[0]
        self.assertEqual((plan["fields"]["key"], plan["fields"]["build"]), ("ABC-9", "ABC-1"))

    def test_the_summary_says_unread_until_the_chat_is_seen(self):
        routes = api.routes(self.kit)
        unread = lambda: routes["GET", "/api/ticketchat"]({"keys": [KEY]}, self.state)[1]["chats"][KEY]["unread"]  # noqa: E731
        found = self.open()
        self.ctl("step", KEY, "plan")
        self.ctl("ask", KEY, QUESTION)
        self.assertTrue(unread())
        chat.see(self.state, found["id"], chat.last_n(self.state, found["id"]))
        self.assertFalse(unread())
        self.send(found["id"], "Both")
        self.assertFalse(unread(), "a message of yours is not new to you")

    def test_summary_lists_only_open_chats(self):
        routes = api.routes(self.kit)
        get = lambda keys: routes["GET", "/api/ticketchat"]({"keys": [keys]}, self.state)  # noqa: E731
        self.assertEqual(get(KEY), (200, {"ok": True, "chats": {}}), "no chat yet: nothing opened")
        self.assertEqual(chat.chats(self.state), [])
        found = self.open()
        self.ctl("step", KEY, "plan")
        self.ctl("ask", KEY, QUESTION)
        other = chat.open_chat(self.kit, self.kit.config(), api.NAME, {"key": "ABC-9"}, self.acts)
        status, answer = get(f"{KEY},ABC-9,ABC-10")
        self.assertEqual(status, 200)
        self.assertEqual(answer["chats"][KEY], {"id": found["id"], "on": True, "line": QUESTION, "waits": True,
                                                "unread": True})
        self.assertEqual((answer["chats"]["ABC-9"]["id"], answer["chats"]["ABC-9"]["on"]), (other["id"], False),
                         "its session is not there")
        self.assertNotIn("ABC-10", answer["chats"])
        self.assertEqual(get("ABC-9")[1]["chats"].keys(), {"ABC-9"}, "only the keys asked for")


if __name__ == "__main__":
    unittest.main()
