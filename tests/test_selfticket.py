"""A ticket edit or a new Jira comment after the private review makes the PR not ready and starts a recheck by itself
(bin/selfticket.py, bin/myprs/ticketchange.py): each check's Jira read compares the ticket and its story with the
print the review kept, marks the review out of date, and the next check queues one recheck (bin/selfnews.py). The
maintainer, 2026-10-19: ready is "the latest status quo, architecture + ticket + slack + jira corrections". On the
test kit: its fake Jira answers from a table, a state folder of its own. Seconds."""
import io
import json
import os
import re
import sys
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
from core import fakes, jira  # noqa: E402
from myprs import api as myprs  # noqa: E402
import mineevent  # noqa: E402
import prwatch  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
import selfticket  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import decisions, ticketroot  # noqa: E402

SEARCH = "/rest/api/3/search/jql"
SITE, HEAD, TEXT = "https://jira.example.com", "1990000aaaa", "texthash0001"
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}


def issue(key, text="Retries three times", comments=(), parent=None):
    return {"key": key, "fields": {
        "summary": f"{key} summary", "description": {"type": "doc", "content": [{"type": "text", "text": text}]},
        "comment": {"total": len(comments), "comments": [{"id": one, "updated": "2026-10-18"} for one in comments]},
        "issuetype": {"subtask": parent is not None}, **({"parent": {"key": parent}} if parent else {})}}


def search(issues):
    """The search's answer from `issues` ({key: issue}, changed by a test meanwhile)."""
    return lambda body: {"issues": [issues[key] for key in re.findall(r"[A-Z]+-\d+", body["jql"]) if key in issues]}


class Check(unittest.TestCase):
    """The check marks, the next check queues."""

    def setUp(self):
        self.issues = {"API-4816": issue("API-4816", comments=["1"], parent="API-4800"),
                       "API-4800": issue("API-4800", comments=["7"])}
        self.kit = Kit(jira=fakes.Jira({SEARCH: search(self.issues)}))
        self.addCleanup(self.kit.close)
        spawn = mock.patch.object(ticketroot, "spawn")      # no process asks Jira
        spawn.start()
        self.addCleanup(spawn.stop)
        self.config = {"state_dir": self.kit.state_dir, "jira_site": SITE + "/", "repos": [API]}
        with open(os.path.join(self.kit.state_dir, "dashboard-cards.json"), "w") as cards:
            json.dump({"fetchedAt": None, "repos": {"api": {"mine": [{"number": 5, "head": HEAD}]}}}, cards)

    def reviewed(self, number=5, read=True):
        """A record of PR `number` reviewed at HEAD under API-4816, with the print of its ticket then (read)."""
        record = {"repo": "api", "pr": number, "head": HEAD, "text": TEXT, "ticket": "API-4816", "findings": []}
        if read:
            record[myprs.TICKET_READ] = myprs.ticket_snapshot(self.kit, SITE, "API-4816", "2026-10-19T09:00:00Z")
        path = selfreview.record_path(self.config, "api", number)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            json.dump(record, out)
        self.kit.jira.calls.clear()

    def record(self, number=5):
        return selfreview.read(self.config, "api", number)

    def news(self):
        return selfnews.news(self.config, API, 5, HEAD, TEXT)

    def test_an_edited_description_marks_the_pr_not_ready_and_queues_one_recheck(self):
        self.reviewed()
        self.assertTrue(selfreview.up_to_date(self.record(), HEAD, TEXT), "reviewed as it is")
        self.issues["API-4816"] = issue("API-4816", "Retries five times", comments=["1"], parent="API-4800")
        selfticket.check(self.kit, self.config)
        self.assertEqual(myprs.ticket_words(self.record()), "API-4816 edited")
        self.assertFalse(selfreview.up_to_date(self.record(), HEAD, TEXT), "not ready: its review is out of date")
        self.assertEqual([call[1] for call in self.kit.jira.calls].count(SEARCH), 1, "one search for every key")
        self.assertEqual(len(self.kit.jira.calls), 2, "the search, and who you are (your status comment is no change)")
        self.assertIn("api PR 5: API-4816 edited since its private review", self.kit.lines[-1])
        self.assertEqual(self.news(), "ticket")
        self.assertIsNone(self.news(), "one recheck per change")
        selfticket.check(self.kit, self.config)
        self.assertIsNone(self.news(), "the same change seen again: no second recheck")

    def test_the_card_says_it_starts_by_itself_until_the_check_queues_it(self):
        self.reviewed()
        self.issues["API-4816"] = issue("API-4816", "Retries five times", comments=["1"], parent="API-4800")
        selfticket.check(self.kit, self.config)
        self.assertEqual(selfnews.unseen(self.config, "api", 5, HEAD), "ticket", "Starts by itself, no Review now")
        self.news()
        self.assertIsNone(selfnews.unseen(self.config, "api", 5, HEAD), "queued")

    def test_a_recheck_that_could_not_read_jira_gets_another(self):
        self.reviewed()
        self.issues["API-4816"] = issue("API-4816", "Retries five times", comments=["1"], parent="API-4800")
        selfticket.check(self.kit, self.config)
        self.assertEqual(self.news(), "ticket")
        record = self.record()                            # its recheck ended with no new print: the mark stays
        record["reviewedAt"] = "2026-10-19T11:00:00Z"
        selfreview.prwatch.write_json(selfreview.record_path(self.config, "api", 5), record)
        selfticket.check(self.kit, self.config)
        self.assertEqual(myprs.ticket_words(self.record()), "API-4816 edited")
        self.assertEqual([self.news(), self.news()], ["ticket", None], "one more recheck")

    def test_a_new_comment_on_the_subtask_does_the_same(self):
        self.reviewed()
        self.issues["API-4816"] = issue("API-4816", comments=["1", "2"], parent="API-4800")
        selfticket.check(self.kit, self.config)
        self.assertEqual(myprs.ticket_words(self.record()), "API-4816 new comment")
        self.assertEqual([self.news(), self.news()], ["ticket", None])

    def test_new_decision_marks_review_stale(self):
        """A decision added to the story (an answer to a question for others, or an agreement with its link) marks
        the review out of date, as a ticket edit does; a recheck reads it, and its print takes the mark away."""
        self.reviewed()
        selfticket.check(self.kit, self.config)
        self.assertFalse(myprs.ticket_marked(self.record()), "no decision yet")
        decisions.add(self.config["state_dir"], "API-4816", "Refund the price and the fee.",
                      "https://example.slack.com/archives/C01/p1", prwatch.clock())
        selfticket.check(self.kit, self.config)
        self.assertEqual(myprs.ticket_words(self.record()), "API-4816 decision added")
        self.assertEqual([self.news(), self.news()], ["ticket", None], "one recheck")

    def test_nothing_changed_queues_none(self):
        self.reviewed()
        selfticket.check(self.kit, self.config)
        self.assertFalse(myprs.ticket_marked(self.record()))
        self.assertIsNone(self.news())
        self.assertTrue(selfreview.up_to_date(self.record(), HEAD, TEXT))

    def test_a_record_from_before_takes_the_ticket_as_it_is(self):
        self.reviewed(read=False)
        selfticket.check(self.kit, self.config)
        record = self.record()
        self.assertEqual(sorted(record[myprs.TICKET_READ]["keys"]), ["API-4800", "API-4816"], "the ticket, its story")
        self.assertFalse(myprs.ticket_marked(record), "nothing to compare with: no mark")
        self.issues["API-4800"] = issue("API-4800", "A new story text", comments=["7"])
        selfticket.check(self.kit, self.config)
        self.assertEqual(myprs.ticket_words(self.record()), "API-4800 edited", "the next change marks it")

    def test_a_closed_pr_is_not_read(self):
        self.reviewed(number=6)                           # not on the cards: merged or closed
        selfticket.check(self.kit, self.config)
        self.assertEqual(self.kit.jira.calls, [])

    def test_jira_down_marks_nothing_and_tells_the_errors_panel(self):
        self.reviewed()
        self.kit.jira.answers[SEARCH] = jira.Failed(503, "HTTP 503")
        selfticket.check(self.kit, self.config)
        self.assertFalse(myprs.ticket_marked(self.record()))
        kind, args, fields = self.kit.reported[-1]
        self.assertEqual((kind, args[0], args[1]), ("report", "Jira", "warning"))
        self.assertIn("HTTP 503", args[2])
        self.assertTrue(fields["recovers"])
        self.kit.jira.answers[SEARCH] = search(self.issues)
        selfticket.check(self.kit, self.config)
        self.assertEqual(self.kit.reported[-1][:2], ("recovered", ("Jira", selfticket.FAILED)))


class Start(Check):
    """The recheck the mark queued: no wait for pushes, and its start reads the ticket again and keeps a new print."""

    def started(self):
        pr = {"number": 5, "title": "[API-4816] Retry the upload", "body": "Bounds the retry.", "state": "OPEN",
              "author": {"login": "me"}, "headRefOid": HEAD + "0" * 29, "headRefName": "api-4816-retry",
              "baseRefName": "main", "additions": 9, "deletions": 1, "changedFiles": 1,
              "url": "https://github.com/acme/api/pull/5"}
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=pr), mock.patch.object(prwatch.HOST, "jira", self.kit.jira), \
                redirect_stdout(out):
            self.assertEqual(selfstart.start_info(dict(self.config, reference_repos=[]), API, 5), 0, out.getvalue())
        with open(selfreview.start_path(self.config, "api", 5)) as begun:
            return out.getvalue(), json.load(begun)

    def test_a_marked_review_starts_by_reading_the_ticket_again(self):
        self.reviewed()
        self.issues["API-4816"] = issue("API-4816", "Retries five times", comments=["1"], parent="API-4800")
        selfticket.check(self.kit, self.config)
        said, begun = self.started()
        self.assertIn(myprs.TICKET_CHANGED_LINE.format(say="API-4816 edited"), said.splitlines())
        self.assertIn("ticket's text: ", said, "the fetch of the ticket and its parent")
        self.assertTrue(begun[myprs.TICKET_REREAD])
        self.assertEqual(sorted(begun[myprs.TICKET_READ]["keys"]), ["API-4800", "API-4816"], "the print it reads")
        self.assertEqual(myprs.ticket_changes(begun[myprs.TICKET_READ],
                                              myprs.ticket_prints(self.kit, SITE, ["API-4800", "API-4816"])), "")

    def test_an_unmarked_review_has_no_change_to_read(self):
        self.reviewed()
        said, begun = self.started()
        self.assertNotIn(myprs.TICKET_REREAD, begun)
        self.assertNotIn("ticket: changed since the last review", said)
        self.assertIn(myprs.TICKET_READ, begun, "a full review reads the ticket: it keeps a print of it too")

    def test_the_recheck_goes_in_line_with_no_wait_for_pushes(self):
        self.assertEqual(mineevent.EVENTS["ticket"][1], "recheck")
        queued = []
        with mock.patch.object(mineevent.background, "active", return_value=(True, "")), \
                mock.patch.object(mineevent.minereview, "on", return_value=True), \
                mock.patch.object(mineevent.localreview, "news", return_value="ticket"), \
                mock.patch.object(mineevent.background, "listing", return_value={"queue": {}, "sessions": {}}), \
                mock.patch.object(mineevent.prwatch, "review_decision", return_value=(True, "")), \
                mock.patch.object(mineevent.prwatch, "count_auto"), \
                mock.patch.object(mineevent.background, "queue", lambda *a, **kw: queued.append(kw) or []):
            said = mineevent.seen(self.config, API, 5, HEAD, 9, TEXT)
        self.assertEqual(queued[0]["pushed"], False)
        self.assertIn("ticket changed since its private review: recheck queued", said[0][0])


if __name__ == "__main__":
    unittest.main()
