"""The Jira comments of a story's opened card (jiracomments.py, GET /api/tickets/comments): the comments your Jira
account posted on the story and on each of its subtasks, newest first, each with its link; an edited one says when;
a first line from Jira's rich text; none gives no rows; a failed read says why; no login reads nothing. On the test
kit, with a fake Jira; seconds."""
import os
import sys
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, jira  # noqa: E402
from kit import Kit  # noqa: E402
from startfixtures import SITE, row  # noqa: E402
from tickets import api, jiracomments, left, move, read  # noqa: E402

ME = {"accountId": "me-1", "displayName": "Me"}
ANA = {"accountId": "ana-1", "displayName": "Ana"}


def text(*words):
    return {"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": w} for w in words]}]}


def comment(id, who, body, created, updated=None):
    return {"id": id, "author": who, "body": body, "created": created, "updated": updated or created}


def page(*comments):
    return {"startAt": 0, "maxResults": 100, "total": len(comments), "comments": list(comments)}


class Setup(unittest.TestCase):

    def setUp(self):
        zone = mock.patch.dict(os.environ, {"TZ": "Etc/GMT-3"})   # UTC+3, as Jira's +0300 stamps
        zone.start()
        time.tzset()
        self.addCleanup(lambda: (zone.stop(), time.tzset()))

    def kit(self, answers):
        self.jira = fakes.Jira(dict({left.ME: ME}, **answers))
        kit = Kit(config={"jira_site": SITE}, jira=self.jira)
        self.addCleanup(kit.close)
        files.write_json(read.path(kit.state_dir), {
            "site": SITE, "at": "2026-10-16T10:00:00Z", "rows": [row("ABC-2", parent="ABC-1", subtask=True)],
            "family": [row("ABC-1", parent=None), row("ABC-3", parent="ABC-1", subtask=True)]})
        return kit

    def listed(self, kit, key="ABC-1"):
        return jiracomments.listed(kit, kit.state_dir, key)


class Listed(Setup):

    def test_lists_the_story_s_and_subtasks_comments_by_you_newest_first(self):
        kit = self.kit({move.issue("ABC-1") + "/comment": page(
            comment("10", ME, text("first"), "2026-10-16T09:00:00.000+0300"),
            comment("11", ANA, text("not mine"), "2026-10-16T10:00:00.000+0300")),
            move.issue("ABC-2") + "/comment": page(comment("20", ME, text("later"), "2026-10-16T17:20:00.000+0300")),
            move.issue("ABC-3") + "/comment": page(comment("30", ME, text("theirs, mine"), "2026-10-16T12:00:00.000+0300"))})
        status, got = self.listed(kit)
        self.assertEqual((status, got["ok"]), (200, True))
        self.assertEqual([(r["key"], r["id"], r["at"]) for r in got["rows"]],
                         [("ABC-2", "20", "16 Oct 17:20"), ("ABC-3", "30", "16 Oct 12:00"), ("ABC-1", "10", "16 Oct 09:00")])
        self.assertEqual(got["rows"][0]["url"], f"{SITE}/browse/ABC-2?focusedCommentId=20")
        self.assertEqual(got["rows"][0]["line"], "later")

    def test_an_edited_comment_says_its_edit_time(self):
        kit = self.kit({move.issue("ABC-1") + "/comment": page(
            comment("10", ME, text("a"), "2026-10-16T17:20:00.000+0300", "2026-10-16T17:31:00.000+0300"),
            comment("11", ME, text("b"), "2026-10-15T17:20:00.000+0300", "2026-10-16T09:02:00.000+0300"),
            comment("12", ME, text("c"), "2026-10-14T17:20:00.000+0300")),
            move.issue("ABC-2") + "/comment": page(), move.issue("ABC-3") + "/comment": page()})
        got = {r["id"]: r["edited"] for r in self.listed(kit)[1]["rows"]}
        self.assertEqual(got, {"10": "edited 17:31", "11": "edited 16 Oct 09:02", "12": ""})

    def test_the_first_line_of_an_adf_body_and_its_whole_text(self):
        body = {"type": "doc", "content": [
            {"type": "paragraph", "content": [{"type": "mention", "attrs": {"text": "@ana"}}, {"type": "text", "text": " the chart"},
                                             {"type": "hardBreak"}, {"type": "text", "text": "second"}]},
            {"type": "paragraph", "content": [{"type": "text", "text": "third"}]}]}
        self.assertEqual(jiracomments.first_line(body), ("@ana the chart", "@ana the chart\nsecond\nthird"))
        self.assertEqual(jiracomments.first_line("\n\nplain\nmore"), ("plain", "\n\nplain\nmore"))

    def test_newest_first_by_the_moment_across_offsets(self):
        kit = self.kit({move.issue("ABC-1") + "/comment": page(
            comment("1", ME, text("later"), "2026-03-29T03:30:00.000+0300"),
            comment("2", ME, text("earlier"), "2026-03-29T03:10:00.000+0200")),
            move.issue("ABC-2") + "/comment": page(), move.issue("ABC-3") + "/comment": page()})
        self.assertEqual([r["id"] for r in self.listed(kit)[1]["rows"]], ["2", "1"], "01:10 UTC is after 00:30 UTC")

    def test_reads_every_page_of_a_long_story(self):
        pages = {0: [comment(str(n), ME, text("c"), "2026-10-16T09:00:00.000+0300") for n in range(100)],
                 100: [comment("100", ME, text("c"), "2026-10-16T09:00:00.000+0300")]}
        kit = self.kit({move.issue("ABC-2") + "/comment": page(), move.issue("ABC-3") + "/comment": page()})

        def call(site, path, body=None, login=None, timeout=0):
            if path == left.ME:
                return ME
            if path.split("?")[0] != move.issue("ABC-1") + "/comment":
                return page()
            start = int(path.split("startAt=")[1].split("&")[0])
            return {"startAt": start, "maxResults": 100, "comments": pages[start]}   # no "total"
        kit.jira.call = call
        self.assertEqual(len(self.listed(kit)[1]["rows"]), 101)

    def test_an_answer_of_another_shape_says_so(self):
        kit = self.kit({move.issue("ABC-1") + "/comment": page(comment("1", ME, text("x"), "not a time"))})
        status, got = self.listed(kit)
        self.assertEqual((status, got["ok"]), (200, False))
        self.assertTrue(got["message"].startswith("Can't read Jira comments: "))

    def test_none_gives_no_rows(self):
        kit = self.kit({move.issue(k) + "/comment": page() for k in ("ABC-1", "ABC-2", "ABC-3")})
        self.assertEqual(self.listed(kit), (200, {"ok": True, "rows": []}))

    def test_a_failed_read_says_why(self):
        kit = self.kit({move.issue("ABC-1") + "/comment": jira.Failed(500, "HTTP 500")})
        self.assertEqual(self.listed(kit), (200, {"ok": False, "message": "Can't read Jira comments: HTTP 500"}))

    def test_no_login_reads_nothing(self):
        kit = self.kit({})
        kit.jira.signed = None
        self.assertEqual(self.listed(kit), (200, {"ok": False, "message": "Can't read Jira comments: no Jira login"}))
        self.assertEqual(self.jira.calls, [])

    def test_a_bad_key_is_refused(self):
        self.assertEqual(self.listed(self.kit({}), "../x")[0], 400)

    def test_the_route_answers_by_key(self):
        kit = self.kit({move.issue(k) + "/comment": page(comment("1", ME, text("hi"), "2026-10-16T09:00:00.000+0300"))
                        for k in ("ABC-1", "ABC-2", "ABC-3")})
        route = api.routes(kit, lambda config: {}, None)["GET", api.COMMENTS]
        status, got = route({"key": ["ABC-2"]}, kit.state_dir)
        self.assertEqual((status, [r["key"] for r in got["rows"]]), (200, ["ABC-2"]))


if __name__ == "__main__":
    unittest.main()
