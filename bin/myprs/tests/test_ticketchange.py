"""The ticket a private review read, and what changed in Jira since (bin/myprs/ticketchange.py): a print of the ticket
and its story (their text and their comments), and the words a change gets ("API-4816 edited"). On the host's fake
Jira: its answers from a table, no network. Seconds."""
import os
import re
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, jira  # noqa: E402
from myprs import api, ticketchange  # noqa: E402
from kit import Kit  # noqa: E402

SITE, AT = "https://jira.example.com", "2026-10-19T10:00:00Z"


def issue(key, text="Retries three times", comments=(), parent=None, total=None):
    """One issue as Jira's search gives it: a subtask with a parent, else a story."""
    return {"key": key, "fields": {
        "summary": f"{key} summary", "description": {"type": "doc", "content": [{"type": "text", "text": text}]},
        "comment": {"total": len(comments) if total is None else total,
                    "comments": [{"id": one, "updated": "2026-10-18T09:00:00.000+0000"} for one in comments]},
        "issuetype": {"subtask": parent is not None}, **({"parent": {"key": parent}} if parent else {})}}


def search(*issues):
    """The search's answer: the issues its JQL names."""
    found = {one["key"]: one for one in issues}
    return lambda body: {"issues": [found[key] for key in re.findall(r"[A-Z]+-\d+", body["jql"]) if key in found]}


def kit(*issues, **jira_kw):
    return Kit(jira=fakes.Jira({ticketchange.SEARCH: search(*issues)}, **jira_kw))


class Print(unittest.TestCase):

    def test_an_edited_description_and_a_new_comment_each_change_the_print(self):
        before = kit(issue("API-4816", comments=["1"]))
        self.addCleanup(before.close)
        first = api.ticket_prints(before, SITE, ["API-4816"])["API-4816"]
        self.assertEqual(first["count"], 1)
        self.assertIsNone(first["parent"], "a story has no parent")
        edited = kit(issue("API-4816", "Retries five times", comments=["1"]))
        commented = kit(issue("API-4816", comments=["1", "2"]))
        for other in (edited, commented):
            self.addCleanup(other.close)
        now_edited = api.ticket_prints(edited, SITE, ["API-4816"])["API-4816"]
        now_commented = api.ticket_prints(commented, SITE, ["API-4816"])["API-4816"]
        self.assertNotEqual(now_edited["text"], first["text"])
        self.assertEqual(now_edited["comments"], first["comments"], "an edit of the text alone")
        self.assertEqual(now_commented["text"], first["text"], "a comment alone")
        self.assertNotEqual(now_commented["comments"], first["comments"])
        self.assertEqual(now_commented["count"], 2)
        self.assertEqual(before.jira.calls[0][2]["fields"], ticketchange.FIELDS, "one search, only these fields")

    def test_a_snapshot_reads_the_subtask_and_its_story(self):
        here = kit(issue("API-4816", parent="API-4800"), issue("API-4800", comments=["7"]))
        self.addCleanup(here.close)
        read = api.ticket_snapshot(here, SITE, "API-4816", AT)
        self.assertEqual(read["at"], AT)
        self.assertEqual(sorted(read["keys"]), ["API-4800", "API-4816"])
        self.assertEqual(read["keys"]["API-4816"]["parent"], "API-4800")
        self.assertEqual(read["keys"]["API-4800"]["count"], 1)
        self.assertEqual(len(here.jira.calls), 2, "the subtask, then its story")

    def test_changes_say_which_ticket_and_how(self):
        story, task = issue("API-4800", comments=["7"]), issue("API-4816", parent="API-4800", comments=["1"])
        was = kit(story, task)
        self.addCleanup(was.close)
        read = api.ticket_snapshot(was, SITE, "API-4816", AT)
        same = api.ticket_prints(was, SITE, list(read["keys"]))
        self.assertEqual(api.ticket_changes(read, same), "", "nothing changed")
        now = kit(issue("API-4800", comments=["7", "8"]), issue("API-4816", "Retries five times", parent="API-4800",
                                                                comments=["1"]))
        self.addCleanup(now.close)
        self.assertEqual(api.ticket_changes(read, api.ticket_prints(now, SITE, list(read["keys"]))),
                         "API-4816 edited, API-4800 new comment")
        moved = issue("API-4816", parent="API-4800", comments=["1"])
        moved["fields"]["comment"]["comments"][0]["updated"] = "2026-10-19T09:00:00.000+0000"   # comment 1 edited
        changed = kit(story, moved)
        self.addCleanup(changed.close)
        self.assertEqual(api.ticket_changes(read, api.ticket_prints(changed, SITE, list(read["keys"]))),
                         "API-4816 comment changed")
        self.assertEqual(api.ticket_changes(read, {"API-4816": read["keys"]["API-4816"]}), "",
                         "a key Jira no longer gives is skipped")

    def test_a_key_gone_from_jira_leaves_the_others_read(self):
        known = search(issue("API-4816"))

        def refuses_a_gone_key(body):                     # Jira fails the whole search for one key it cannot find
            if "API-4700" in body["jql"]:
                raise jira.Failed(400, "HTTP 400")
            return known(body)

        here = Kit(jira=fakes.Jira({ticketchange.SEARCH: refuses_a_gone_key}))
        self.addCleanup(here.close)
        self.assertEqual(sorted(api.ticket_prints(here, SITE, ["API-4700", "API-4816"])), ["API-4816"])
        self.assertEqual(len(here.jira.calls), 3, "both at once, then each alone")

    def test_no_login_or_jira_down_gives_no_snapshot(self):
        out = kit(issue("API-4816"), signed=None)
        down = Kit(jira=fakes.Jira({ticketchange.SEARCH: jira.Failed(503, "HTTP 503")}))
        for one in (out, down):
            self.addCleanup(one.close)
        self.assertIsNone(api.ticket_snapshot(out, SITE, "API-4816", AT))
        self.assertEqual(out.jira.calls, [], "no login: no call")
        self.assertIsNone(api.ticket_snapshot(down, SITE, "API-4816", AT))
        self.assertIsNone(api.ticket_snapshot(down, "", "API-4816", AT), "no site")
        with self.assertRaises(jira.Failed):
            api.ticket_prints(down, SITE, ["API-4816"])


if __name__ == "__main__":
    unittest.main()
