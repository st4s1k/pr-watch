"""New ticket on the test kit (tests/kit.py): the chat of its spec, the draft its session builds with `ticket-draft`, and
the Jira ticket PR Watch's server creates or edits only on a press. A fake Jira: no real Jira write, seconds."""
import io
import json
import os
import sys
import threading
import time
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api as chat  # noqa: E402
from core import fakes, jira  # noqa: E402
from kit import Kit  # noqa: E402
from newticket import adf, api, clean, ctl, draft, jiraplan  # noqa: E402
from guard import api as guard, bashcall  # noqa: E402

SITE = "https://shop.example.test"
ISSUE = "/rest/api/3/issue"
FIELDS = [
    {"fieldId": "summary", "name": "Summary", "required": True, "schema": {"type": "string"}},
    {"fieldId": "customfield_10050", "name": "Team", "required": True, "hasDefaultValue": False,
     "schema": {"type": "option", "custom": "com.shop:select"}, "allowedValues": [{"id": "1", "value": "Owls"}, {"id": "2", "value": "Foxes"}]},
    {"fieldId": "labels", "name": "Labels", "required": False, "schema": {"type": "array", "items": "string"}},
    {"fieldId": "assignee", "name": "Assignee", "required": False, "schema": {"type": "user"}},
    {"fieldId": "customfield_10020", "name": "Sprint", "required": False, "schema": {"type": "array", "items": "json"}},
]
SIBLING = {"fields": {"parent": {"key": "SHOP-4100"}, "customfield_10050": {"id": "1", "value": "Owls"}, "labels": ["checkout"],
                      "assignee": {"accountId": "a1"}, "customfield_10020": [{"id": 1233}]}}
ANSWERS = {
    ISSUE + "/createmeta/SHOP/issuetypes": {"issueTypes": [{"id": "10", "name": "Task"}, {"id": "11", "name": "Story"}]},
    ISSUE + "/createmeta/SHOP/issuetypes/10": {"fields": FIELDS},
    ISSUE + "/createmeta/SHOP/issuetypes/11": {"fields": FIELDS},
    ISSUE + "/SHOP-120": SIBLING,
    ISSUE: {"key": "SHOP-4999"},
    "/rest/api/3/issueLink": {},
    "/rest/api/3/issueLinkType": {"issueLinkTypes": [{"name": "Blocks", "inward": "is blocked by", "outward": "blocks"},
                                                      {"name": "Relates", "inward": "relates to", "outward": "relates to"}]},
}
BODY = "# SHOP-120 · Refund a cancelled order\n\n## Context\n\nA cancelled order keeps its payment.\n\n## Acceptance criteria\n\n" \
       "1. **Cancel a paid order**  \n   **Given** a paid order  \n   **When** it is cancelled  \n   **Then** it is refunded\n\n" \
       "2. **Cancel a free order**  \n   **Given** a free order  \n   **When** it is cancelled  \n   **Then** nothing is refunded\n"
ECHO = chat.Spec(name="echo", tools=("note",))


class Acts:
    """The real Acts' stand-in: it launches nothing."""

    def __init__(self):
        self.closed = []

    def ctl(self):
        return "/pr-watch/bin/pr-watch-ctl.sh"

    def launch(self, config, record, prompt, tools):
        return {"session": "s1", "tmux": f"pr-watch+chat-{record['id']}", "model": "m", "effort": "e"}

    def tell(self, config, record, text, once=""):
        return True, ""

    def reachable(self, config, record):
        return True

    def later(self, chat_id, work):
        work()

    def ended(self, config, record):
        return ""

    def close(self, config, record, why):
        self.closed.append(why)

    def live(self, state_dir, record):
        return None


class Ticket(unittest.TestCase):

    def setUp(self):
        for one in (api.SPEC, ECHO):
            chat.add_spec(one)
        self.addCleanup(lambda: [chat.SPECS.pop(name, None) for name in ("New ticket", "echo")])

    def kit(self, **answers):
        self.acts = Acts()
        self.jira = fakes.Jira(dict(ANSWERS, **answers))
        kit = Kit(config={"jira_site": SITE, "jira_team": "SHOP-Owls", "repos": []}, jira=self.jira)
        self.addCleanup(kit.close)
        self.routes = api.routes(kit, self.acts)
        return kit

    def open(self, kit, name="New ticket"):
        return chat.open_chat(kit, kit.config(), name, {}, self.acts)

    def ctl(self, kit, chat_id, *argv, environ=None):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = ctl.main(kit, [chat_id, *argv], environ or {})
        return code, out.getvalue(), err.getvalue()

    def thread(self, kit, record, kind=None):
        return [one for one in chat.read(kit.state_dir, record["id"]) if kind in (None, one["kind"])]

    def body_file(self, kit, text=BODY):
        path = os.path.join(kit.folder, "body.md")
        with open(path, "w") as out:
            out.write(text)
        return path

    def prepared(self, kit, *more):
        """A chat with a draft that is ready to create: project, parent, the sibling to copy, a summary and a body."""
        record = self.open(kit)
        for argv in (["set", "summary=Refund a cancelled order", "project=SHOP", "parent=SHOP-4100", "like=SHOP-120", *more],
                     ["body", self.body_file(kit)]):
            self.assertEqual(self.ctl(kit, record["id"], *argv)[0], 0)
        return record

    def writes(self):
        return [call for call in self.jira.calls if call[2] is not None or (len(call) > 3 and call[3])]

    def press(self, kit, record, what="create", **extra):
        return self.routes["POST", f"/api/newticket/{what}"]({"chat": record["id"], **extra}, kit.state_dir)

    def test_button_draft_is_task_unassigned(self):
        kit = self.kit()
        record = self.open(kit)
        code, _, _ = self.ctl(kit, record["id"], "set", "summary=Refund a cancelled order", "project=SHOP", "parent=SHOP-4100")
        self.assertEqual(code, 0)
        self.assertEqual(self.ctl(kit, record["id"], "show")[0], 0)
        fields = draft.load(kit.state_dir, record["id"])["fields"]
        self.assertEqual((fields["type"], fields["assignee"], fields["sprint"]), ("Task", "", ""))
        [card] = self.thread(kit, record, "draft")
        self.assertIn('Draft 1 · Task · "Refund a cancelled order"', card["fields"]["label"])
        self.assertEqual(chat.spec_of("New ticket").buttons, {"draft": ("Create in Jira…",)})

    def test_four_changes_one_line(self):
        kit = self.kit()
        record = self.open(kit)
        code, _, _ = self.ctl(kit, record["id"], "set", "type=Story", "sprint=1234 (Sprint 42)", "assignee=me",
                              "link=is blocked by SHOP-4664")
        self.assertEqual(code, 0)
        [line] = self.thread(kit, record, "changed")
        for word in ("Story", "Sprint 42", "me", "is blocked by SHOP-4664"):
            self.assertIn(word, line["text"])
        _, shown = self.routes["GET", "/api/newticket/draft"]({"chat": [record["id"]]}, kit.state_dir)
        self.assertEqual((shown["type"], shown["sprint"], shown["assignee"], shown["links"]),
                         ("Story", "Sprint 42", "me", ["is blocked by SHOP-4664"]))
        self.assertEqual(draft.load(kit.state_dir, record["id"])["fields"]["sprint"], "1234")

    def test_undo_puts_back(self):
        kit = self.kit()
        record = self.open(kit)
        self.ctl(kit, record["id"], "set", "summary=First")
        self.ctl(kit, record["id"], "set", "summary=Second")
        second = self.thread(kit, record, "changed")[-1]
        done, _ = chat.undo(kit.config(), record["id"], second["n"])
        self.assertTrue(done)
        self.assertEqual(draft.load(kit.state_dir, record["id"])["fields"]["summary"], "First")

    def test_unknown_field_exit_2(self):
        kit = self.kit()
        record = self.open(kit)
        for argv in (["set", "colour=red"], ["set", "summary"], ["set", "link=blocks nothing"], ["frobnicate"]):
            self.assertEqual(self.ctl(kit, record["id"], *argv)[0], 2, argv)
        self.assertEqual(self.thread(kit, record, "changed"), [])

    def test_other_session_refused(self):
        kit = self.kit()
        record, other = self.open(kit), self.open(kit, "echo")
        self.assertEqual(self.ctl(kit, record["id"], "set", "summary=A", environ={"CLAUDE_CODE_SESSION_ID": "someone-else"})[0], 2)
        self.assertEqual(self.ctl(kit, record["id"], "set", "summary=A", environ={"CLAUDE_CODE_SESSION_ID": "s1"})[0], 0)
        self.assertEqual(self.ctl(kit, other["id"], "set", "summary=A")[0], 2, "not a New ticket chat")

    def test_create_posts_once_on_press(self):
        kit = self.kit()
        record = self.prepared(kit, "link=relates to SHOP-9")
        self.assertEqual(self.writes(), [], "nothing is written before the press")
        status, answer = self.press(kit, record)
        self.assertEqual((status, answer["key"]), (200, "SHOP-4999"))
        [posted] = [call for call in self.writes() if call[1] == ISSUE]
        fields = posted[2]["fields"]
        self.assertEqual((fields["project"], fields["issuetype"], fields["summary"], fields["parent"]),
                         ({"key": "SHOP"}, {"id": "10"}, "Refund a cancelled order", {"key": "SHOP-4100"}))
        self.assertEqual((fields["customfield_10050"], fields["labels"]), ({"id": "1"}, ["checkout"]))
        self.assertTrue(not {"assignee", "customfield_10020"} & fields.keys(), "assignee and sprint stay empty")
        self.assertEqual(fields["description"]["type"], "doc")
        [linked] = [call for call in self.writes() if call[1] == "/rest/api/3/issueLink"]
        self.assertEqual(linked[2]["type"], {"name": "Relates"})
        self.assertEqual(api.created(kit.state_dir), {"SHOP-4999"})
        self.assertIsNone(draft.load(kit.state_dir, record["id"]))
        self.assertEqual(chat.get(kit.state_dir, record["id"])["state"], "ended")
        self.assertIn("SHOP-4999 created", self.thread(kit, record, "status")[-1]["text"])
        self.assertEqual(self.press(kit, record)[0], 404, "a second press finds no draft")

    def test_duplicate_asks_anyway(self):
        kit = self.kit()
        record = self.prepared(kit, "looks-like=SHOP-77")
        status, answer = self.press(kit, record)
        self.assertEqual((status, answer["message"]), (409, "SHOP-77 looks close. Create anyway?"))
        self.assertEqual([call for call in self.writes() if call[1] == ISSUE], [])
        self.assertEqual(self.press(kit, record, anyway=True)[0], 200)

    def test_required_missing_409(self):
        kit = self.kit()
        record = self.open(kit)
        self.ctl(kit, record["id"], "set", "summary=A", "project=SHOP")
        status, answer = self.press(kit, record)
        self.assertEqual(status, 409)
        self.assertIn("Team", answer["message"])
        self.assertIn("ask in the chat", answer["message"])
        self.assertEqual(self.writes(), [])
        code, out, _ = self.ctl(kit, record["id"], "needs")
        self.assertEqual(code, 0)
        self.assertIn("Team", out)
        self.assertIn("Owls", out)

    def test_jira_401_keeps_draft_reports(self):
        kit = self.kit(**{ISSUE: jira.Refused(401, "HTTP 401")})
        record = self.prepared(kit)
        status, answer = self.press(kit, record)
        self.assertEqual(status, 409)
        self.assertIn("Jira refused", answer["message"])
        self.assertIsNotNone(draft.load(kit.state_dir, record["id"]))
        self.assertEqual(chat.get(kit.state_dir, record["id"])["state"], "started")
        [(kind, args, _)] = kit.reported
        self.assertEqual(kind, "report")
        self.assertNotIn("Refund", " ".join(map(str, args)), "no ticket text in the record")

    def test_edit_changed_since_read_rereads(self):
        before = {"fields": {"summary": "Old title", "updated": "T1", "description": adf.to_adf("Old body")}}
        kit = self.kit(**{ISSUE + "/SHOP-130": before})
        record = self.open(kit)
        self.assertEqual(self.ctl(kit, record["id"], "edit", "SHOP-130")[0], 0)
        self.ctl(kit, record["id"], "set", "summary=New title")
        self.ctl(kit, record["id"], "body", self.body_file(kit))
        self.jira.answers[ISSUE + "/SHOP-130"] = {"fields": {"summary": "Someone's title", "updated": "T2",
                                                             "description": adf.to_adf("Someone's body")}}
        status, answer = self.press(kit, record, "update")
        self.assertEqual(status, 409)
        self.assertIn("Changed in Jira since it was read", answer["message"])
        self.assertEqual([call for call in self.writes()], [])
        _, shown = self.routes["GET", "/api/newticket/draft"]({"chat": [record["id"]]}, kit.state_dir)
        self.assertEqual((shown["before"]["summary"], shown["after"]["summary"]), ("Someone's title", "New title"))
        status, answer = self.press(kit, record, "update")
        self.assertEqual((status, answer["key"]), (200, "SHOP-130"))
        [put] = self.writes()
        self.assertEqual((put[1], put[3], put[2]["fields"]["summary"]), (ISSUE + "/SHOP-130", "PUT", "New title"))
        self.assertEqual(put[2]["fields"]["description"]["type"], "doc")
        self.assertEqual(api.created(kit.state_dir), set(), "an edit is not a created ticket")

    def test_markdown_roundtrip(self):
        with open(os.path.join(REPO, "skills", "write-ticket", "references", "example.md"), encoding="utf-8") as source:
            text = source.read() + "\n```\ncurl -X POST /cancel\n```\n"
        kit = self.kit()
        record = self.open(kit)
        self.assertEqual(self.ctl(kit, record["id"], "body", self.body_file(kit, text))[0], 0)
        body = draft.load(kit.state_dir, record["id"])["body"]
        doc = adf.to_adf(adf.unwrap(body))
        kinds = {node["type"] for node in doc["content"]}
        self.assertTrue({"heading", "orderedList", "table", "codeBlock", "bulletList"} <= kinds, kinds)
        self.assertIn("link", json.dumps(doc))
        self.assertIn("1. ", adf.text_of(doc))
        self.assertIn("Cancel", adf.text_of(doc))

    def test_a_link_has_the_blocker_as_its_inward_issue(self):
        kit = self.kit()
        record = self.prepared(kit, "link=is blocked by SHOP-9", "link=blocks SHOP-8")
        self.assertEqual(self.press(kit, record)[0], 200)
        blocked, blocks = [call[2] for call in self.writes() if call[1] == "/rest/api/3/issueLink"]
        self.assertEqual((blocked["type"], blocked["inwardIssue"], blocked["outwardIssue"]),
                         ({"name": "Blocks"}, {"key": "SHOP-9"}, {"key": "SHOP-4999"}), "SHOP-9 blocks the new ticket")
        self.assertEqual((blocks["inwardIssue"], blocks["outwardIssue"]), ({"key": "SHOP-4999"}, {"key": "SHOP-8"}))

    def test_a_link_the_site_lacks_is_asked_not_guessed(self):
        kit = self.kit()
        record = self.open(kit)
        code, _, err = self.ctl(kit, record["id"], "set", "link=duplicates SHOP-9")
        self.assertEqual(code, 2)
        for words in ("duplicates", "is blocked by", "relates to"):
            self.assertIn(words, err)
        self.assertEqual((draft.load(kit.state_dir, record["id"]) or {"fields": {"links": []}})["fields"]["links"], [])

    def test_a_link_comes_off_the_preview(self):
        kit = self.kit()
        record = self.prepared(kit, "link=is blocked by SHOP-9", "link=relates to SHOP-8")
        status, answer = self.routes["POST", "/api/newticket/unlink"]({"chat": record["id"], "key": "SHOP-9"}, kit.state_dir)
        self.assertEqual(status, 200, answer)
        _, shown = self.routes["GET", "/api/newticket/draft"]({"chat": [record["id"]]}, kit.state_dir)
        self.assertEqual(shown["links"], ["relates to SHOP-8"])
        self.press(kit, record)
        self.assertEqual([call[2]["type"] for call in self.writes() if call[1] == "/rest/api/3/issueLink"], [{"name": "Relates"}])

    def test_the_session_is_told_which_link_for_which_meaning(self):
        kit = self.kit()
        text = chat.spec_of("New ticket").context(kit.config(), {})
        for words in ("is blocked by", "blocks", "relates to", "never a link"):
            self.assertIn(words, text)

    def test_custom_fields_take_the_shape_of_their_kind(self):
        meta = [{"fieldId": "customfield_1", "name": "F1", "schema": {"type": "array", "items": "option"}},
                {"fieldId": "customfield_2", "name": "F2", "schema": {"type": "array", "items": "string"}},
                {"fieldId": "customfield_3", "name": "F3", "schema": {"type": "number"}},
                {"fieldId": "customfield_4", "name": "F4", "schema": {"type": "option"}}]
        found = {"fields": dict(draft.START, labels=[], links=[], customfield_1="10,11", customfield_2="a,b", customfield_3="5",
                                customfield_4="7"), "shown": {"customfield_1": "Payments, Orders"}}
        sent = jiraplan._own(found, meta, "")
        self.assertEqual((sent["customfield_1"], sent["customfield_2"], sent["customfield_3"], sent["customfield_4"]),
                         ([{"id": "10"}, {"id": "11"}], ["a", "b"], 5.0, {"id": "7"}))
        found["fields"]["customfield_3"] = "five"
        with self.assertRaises(ValueError):
            jiraplan._own(found, meta, "")

    def test_a_press_after_the_draft_changed_asks_to_look_again(self):
        kit = self.kit()
        record = self.prepared(kit)
        seen = draft.load(kit.state_dir, record["id"])["version"]
        self.ctl(kit, record["id"], "set", "summary=Changed after you looked")
        status, answer = self.press(kit, record, version=seen)
        self.assertEqual((status, answer.get("changed")), (409, True))
        self.assertEqual(self.writes(), [])
        self.assertEqual(self.press(kit, record, version=seen + 1)[0], 200)

    def test_two_presses_at_once_make_one_ticket(self):
        kit = self.kit(**{ISSUE: lambda body: (time.sleep(0.3), {"key": "SHOP-4999"})[1]})
        record = self.prepared(kit)
        answers = []
        threads = [threading.Thread(target=lambda: answers.append(self.press(kit, record)[0])) for _ in range(2)]
        for one in threads:
            one.start()
        for one in threads:
            one.join()
        self.assertEqual(sorted(answers), [200, 404])
        self.assertEqual(len([call for call in self.writes() if call[1] == ISSUE]), 1)

    def test_editing_a_second_ticket_keeps_nothing_of_the_first(self):
        first = {"fields": {"summary": "First", "updated": "T1", "description": adf.to_adf("First body")}}
        second = {"fields": {"summary": "Second", "updated": "T2", "description": adf.to_adf("Second body")}}
        kit = self.kit(**{ISSUE + "/SHOP-1": first, ISSUE + "/SHOP-2": second})
        record = self.open(kit)
        self.ctl(kit, record["id"], "edit", "SHOP-1")
        self.ctl(kit, record["id"], "body", "# T\n\nA new body for the first.")
        self.ctl(kit, record["id"], "edit", "SHOP-2")
        found = draft.load(kit.state_dir, record["id"])
        self.assertEqual((found["key"], found["fields"]["summary"], found["body"], found["before"]["updated"]), ("SHOP-2", "Second", "", "T2"))

    def test_the_body_is_the_quoted_markdown_or_a_file(self):
        kit = self.kit()
        record = self.open(kit)
        self.assertEqual(self.ctl(kit, record["id"], "body", "# Title\n\n## Context\n\nText")[0], 0)
        self.assertEqual(draft.load(kit.state_dir, record["id"])["body"], "## Context\n\nText")
        self.assertEqual(self.ctl(kit, record["id"], "body", "no such file")[0], 2)
        self.assertEqual(self.ctl(kit, record["id"], "body")[0], 2)

    def test_a_one_line_body_with_backslash_n_keeps_its_headings(self):
        """Claude Code refuses a quoted newline followed by `#`; the session sends the line breaks as `\\n` instead."""
        kit = self.kit()
        record = self.open(kit)
        line = "Intro.\\n\\n## User story\\nAs a user, I want a heading.\\n\\n## Behaviour\\nIt stays."
        self.assertNotIn("\n", line)
        limits = guard.limits([kit.folder], ctl_words=["ticket-draft"])
        self.assertEqual(bashcall.refusal(f'pr-watch-ctl.sh ticket-draft {record["id"]} body "{line}"', kit.folder, {}, limits), "")
        self.assertEqual(self.ctl(kit, record["id"], "body", line)[0], 0)
        self.assertEqual(draft.load(kit.state_dir, record["id"])["body"],
                         "Intro.\n\n## User story\nAs a user, I want a heading.\n\n## Behaviour\nIt stays.")

    def test_jira_400_says_what_it_found_wrong_and_is_not_an_error_record(self):
        kit = self.kit(**{ISSUE: jira.Failed(400, "HTTP 400", "Team: required")})
        record = self.prepared(kit)
        status, answer = self.press(kit, record)
        self.assertEqual(status, 409)
        self.assertIn("Team: required", answer["message"])
        self.assertIn("Ask in the chat", answer["message"])
        self.assertEqual(kit.reported, [], "yours to fix in the chat, not Errors'")

    def test_the_addresses_take_only_a_new_ticket_chat(self):
        kit = self.kit()
        record = self.prepared(kit)
        other = self.open(kit, "echo")
        for path in ("/etc/passwd", "../../x", other["id"], "zz"):
            self.assertEqual(self.routes["GET", "/api/newticket/draft"]({"chat": [path]}, kit.state_dir)[0], 404, path)
            self.assertEqual(self.routes["POST", "/api/newticket/create"]({"chat": path}, kit.state_dir)[0], 404, path)
        self.assertEqual(self.routes["GET", "/api/newticket/draft"]({"chat": [record["id"]]}, kit.state_dir)[0], 200)

    def test_the_secret_cut_keeps_plain_words_and_cuts_real_secrets(self):
        for line in ("Given the access token: expired", "returns token=abc on login", "the password is reset by mail"):
            self.assertEqual(clean.clean(line), (line, []), line)
        for line in ("curl -u me@x.test:s3cretpass https://j.test", "key AKIAABCDEFGHIJKLMNOP", "ATATT3xFfGF0abcdefghijklmnopqrstuvwxyz",
                     "GH_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123", "password: hunter two"):
            self.assertEqual(clean.clean(line)[0], clean.CUT_LINE, line)

    def test_a_pasted_secret_is_cut_from_the_body(self):
        kit = self.kit()
        record = self.open(kit)
        text = "# T\n\nlog:\ntoken ghp_abcdefghijklmnopqrstuvwxyz0123456789\npassword: hunter two\nfine line\n"
        self.assertEqual(self.ctl(kit, record["id"], "body", self.body_file(kit, text))[0], 0)
        body = draft.load(kit.state_dir, record["id"])["body"]
        self.assertTrue("ghp_" not in body and "hunter" not in body and "fine line" in body, body)

    def test_an_edit_needs_the_ticket(self):
        kit = self.kit()
        record = self.open(kit)
        self.assertEqual(self.ctl(kit, record["id"], "edit", "SHOP-1")[0], 1, "Jira has no answer")


if __name__ == "__main__":
    unittest.main()
