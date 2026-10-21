"""A ticket's session says a ticket is needed (bin/newticket/needed.py): the ask is kept once, Open a ticket and Chat about
it start the New ticket chat as a subtask of the story assigned to you, and a created ticket reaches the asking session. A
fake Jira: no real Jira write, seconds."""
import io
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api as chat  # noqa: E402
from core import fakes  # noqa: E402
from kit import Kit  # noqa: E402
from newticket import api, ctl, draft, needed  # noqa: E402
from newticket.tests.test_newticket import ANSWERS, BODY, ECHO, SITE, Acts  # noqa: E402

ISSUE = "/rest/api/3/issue"
SUBTASK = {"id": "12", "name": "Sub-task", "subtask": True}
STORY = "SHOP-4953"
WHAT = "Refund a cancelled order in the payments service"
KEPT = {"key": "SHOP-1", "story": "SHOP-4953", "what": "A change", "why": "A reason", "session": "", "notes": "", "at": ""}
WHY = "The change is in another repo, outside this ticket's criteria"


class Needed(unittest.TestCase):

    def setUp(self):
        for one in (api.SPEC, ECHO):
            chat.add_spec(one)
        self.addCleanup(lambda: [chat.SPECS.pop(name, None) for name in ("New ticket", "echo")])
        self.acts = Acts()
        types = ANSWERS[ISSUE + "/createmeta/SHOP/issuetypes"]["issueTypes"] + [SUBTASK]
        self.jira = fakes.Jira(dict(ANSWERS, **{ISSUE + "/createmeta/SHOP/issuetypes": {"issueTypes": types},
                                                ISSUE + "/createmeta/SHOP/issuetypes/12": ANSWERS[ISSUE + "/createmeta/SHOP/issuetypes/10"],
                                                "/rest/api/3/myself": {"accountId": "me-1"}}))
        self.kit = Kit(config={"jira_site": SITE, "jira_team": "SHOP-Owls", "repos": []}, jira=self.jira)
        self.addCleanup(self.kit.close)
        self.after = []
        self.routes = api.routes(self.kit, self.acts, lambda config, found: self.after.append(found))

    def asked(self, what=WHAT, key="SHOP-4954", session="s-ask"):
        return needed.ask(self.kit.state_dir, key, STORY, what, WHY, session, "notes of the session", "2026-10-21T10:00:00Z")

    def post(self, what, **body):
        return self.routes["POST", f"/api/newticket/needed/{what}"](body, self.kit.state_dir)

    def text_of(self, chat_id):
        record = chat.get(self.kit.state_dir, chat_id)
        return chat.spec_of("New ticket").context(self.kit.config(), record["args"])

    def test_an_ask_is_kept_once_and_asked_again(self):
        first, again = self.asked()
        self.assertEqual((first["count"], first["state"], again), (1, "open", False))
        second, again = self.asked(what="  refund a CANCELLED order   in the payments service ")
        self.assertEqual((second["id"], second["count"], again), (first["id"], 2, True))
        other, again = self.asked(what="Another change")
        self.assertNotEqual(other["id"], first["id"])
        self.assertEqual(len(needed.listed(self.kit.state_dir)), 2)
        for words in ({"what": "x" * 301}, {"what": ""}, {"why": "two\nlines"}, {"why": ""}, {"key": "not a key"}):
            with self.assertRaises(ValueError, msg=words):
                needed.ask(self.kit.state_dir, **dict(KEPT, **words))

    def test_open_a_ticket_drafts_a_subtask_of_the_story_assigned_to_you(self):
        found, _ = self.asked()
        status, answer = self.post("open", id=found["id"], how="open")
        self.assertEqual(status, 200)
        found_draft = draft.load(self.kit.state_dir, answer["chat"]["id"])["fields"]
        self.assertEqual((found_draft["type"], found_draft["parent"], found_draft["project"], found_draft["assignee"], found_draft["sprint"]),
                         ("Subtask", STORY, "SHOP", "me", ""))
        context = self.text_of(answer["chat"]["id"])
        for words in (WHAT, WHY, STORY, "Draft it now"):
            self.assertIn(words, context)
        self.assertEqual(self.post("open", id=found["id"], how="open")[1]["chat"]["id"], answer["chat"]["id"], "a second press, the same chat")
        self.assertEqual(self.post("open", id="zzzz", how="open")[0], 404)

    def test_chat_about_it_talks_first(self):
        found, _ = self.asked()
        _, answer = self.post("open", id=found["id"], how="chat")
        chat_id = answer["chat"]["id"]
        self.assertIn("draft only when your user says so", self.text_of(chat_id))
        self.assertNotIn("Draft it now", self.text_of(chat_id))
        self.assertEqual(self.post("open", id=found["id"], how="open")[1]["chat"]["id"], chat_id)
        said = [one["text"] for one in chat.read(self.kit.state_dir, chat_id) if one["who"] == "you"]
        self.assertEqual(said, ["Draft it now."])

    def test_create_from_an_ask_sends_a_subtask_and_calls_after(self):
        found, _ = self.asked()
        chat_id = self.post("open", id=found["id"], how="open")[1]["chat"]["id"]
        path = os.path.join(self.kit.folder, "body.md")
        with open(path, "w") as out:
            out.write(BODY)
        for argv in (["set", "summary=Refund in payments", "like=SHOP-120"], ["body", path]):
            with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
                self.assertEqual(ctl.main(self.kit, [chat_id, *argv], {}), 0)
        status, answer = self.routes["POST", "/api/newticket/create"]({"chat": chat_id}, self.kit.state_dir)
        self.assertEqual((status, answer["key"]), (200, "SHOP-4999"))
        [posted] = [call for call in self.jira.calls if call[1] == ISSUE and call[2] is not None]
        fields = posted[2]["fields"]
        self.assertEqual((fields["issuetype"], fields["parent"], fields["assignee"]), ({"id": "12"}, {"key": STORY}, {"accountId": "me-1"}))
        [after] = self.after
        self.assertEqual((after["id"], after["created"], after["state"]), (found["id"], "SHOP-4999", "created"))
        self.assertEqual([one["id"] for one in needed.untold(self.kit.state_dir)], [found["id"]])
        self.assertTrue(needed.take_tell(self.kit.state_dir, found["id"]))
        self.assertFalse(needed.take_tell(self.kit.state_dir, found["id"]), "one sender takes the telling")
        self.assertEqual(needed.untold(self.kit.state_dir), [])
        [shown] = self.routes["GET", "/api/newticket/needed"]({}, self.kit.state_dir)[1]["asks"]
        self.assertEqual(shown["line"], "SHOP-4999 created · SHOP-4954's session told the key")
        self.assertEqual(self.post("dismiss", id=found["id"])[0], 200)
        self.assertEqual(needed.listed(self.kit.state_dir), [], "hidden once you closed its line")

    def test_not_needed_and_a_closed_chat(self):
        found, _ = self.asked()
        other, _ = self.asked(what="Another change")
        needed.dismiss(self.kit.state_dir, other["id"])
        self.assertEqual([one["id"] for one in needed.listed(self.kit.state_dir)], [found["id"]])
        chat_id = self.post("open", id=found["id"], how="chat")[1]["chat"]["id"]
        self.assertEqual(needed.listed(self.kit.state_dir)[0]["state"], "chat")
        chat.close(self.kit, self.kit.config(), chat_id, self.acts)
        self.assertEqual(needed.listed(self.kit.state_dir)[0]["state"], "open", "nothing was created: its buttons are back")
        self.assertEqual(self.post("dismiss", id=found["id"])[0], 200)
        self.assertEqual(needed.listed(self.kit.state_dir), [])

    def test_a_press_on_an_ask_that_is_no_longer_waiting_does_nothing(self):
        """The page may show old buttons: a ticket made, or an ask dropped, since."""
        found, _ = self.asked()
        chat_id = self.post("open", id=found["id"], how="chat")[1]["chat"]["id"]
        needed.created(self.kit.state_dir, chat_id, "SHOP-5000")
        self.assertEqual(self.post("open", id=found["id"], how="open")[0], 404)
        self.assertEqual(needed.get(self.kit.state_dir, found["id"])["state"], "created")
        other, _ = self.asked(what="Another change")
        needed.dismiss(self.kit.state_dir, other["id"])
        self.assertEqual(self.post("open", id=other["id"], how="open")[0], 404)
        self.assertEqual(needed.get(self.kit.state_dir, other["id"])["state"], "not needed")
        self.assertEqual(self.post("dismiss", id=other["id"])[0], 404, "not needed already")

    def test_the_asks_are_listed_with_their_words(self):
        found, _ = self.asked()
        self.asked()
        status, answer = self.routes["GET", "/api/newticket/needed"]({}, self.kit.state_dir)
        [one] = answer["asks"]
        self.assertEqual((status, one["say"], one["again"], one["count"]), (200, "A ticket is needed", "asked again", 2))
        self.assertIn("SHOP-4954's session", one["from"])
        self.post("open", id=found["id"], how="chat")
        [one] = self.routes["GET", "/api/newticket/needed"]({}, self.kit.state_dir)[1]["asks"]
        self.assertIn("New ticket chat started", one["line"])


if __name__ == "__main__":
    unittest.main()
