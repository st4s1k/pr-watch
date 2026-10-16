"""A draft a question names (drafts.py): the card shows it in a fold under the question, by its file name, never its
path; GET /api/tickets/draft gives its text, only inside that ticket's folder. Seen 2026-10-16: the maintainer
answered a question naming tickets/<KEY>/jira-comment-<KEY>.md "can't find the draft". Temporary state folders;
seconds."""
import os
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import api, drafts, work  # noqa: E402

COMMENT = "Hi,\n\nWe added the **chart values** under `helm/`.\n"


class Drafts(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.state = self.folder.name
        files.write_text(os.path.join(work.folder(self.state, "ABC-1"), "jira-comment-ABC-9.md"), COMMENT)
        files.write_text(os.path.join(work.folder(self.state, "ABC-1"), "notes.md"), "my notes")

    def test_a_question_naming_a_draft_shows_its_name_and_a_fold(self):
        asked = "I wrote tickets/ABC-1/jira-comment-ABC-9.md for the other team: post it, ok? See also README.md."
        text, found = drafts.named(self.state, "ABC-1", asked)
        self.assertEqual(text, "I wrote jira-comment-ABC-9.md for the other team: post it, ok? See also README.md.",
                         "no bare path")
        self.assertEqual(found, [{"key": "ABC-1", "name": "jira-comment-ABC-9.md"}], "a repo's README.md is none")
        text, found = drafts.named(self.state, "ABC-1", "Read /Users/x/state/tickets/ABC-1/notes.md and notes.md")
        self.assertEqual((text, found), ("Read notes.md and notes.md", [{"key": "ABC-1", "name": "notes.md"}]),
                         "an absolute path too; each draft once")
        self.assertEqual(drafts.named(self.state, "ABC-12", "Post tickets/ABC-1/jira-comment-ABC-9.md?")[1],
                         [{"key": "ABC-1", "name": "jira-comment-ABC-9.md"}], "a subtask's question: the story's folder")
        self.assertEqual(drafts.named(self.state, "ABC-1", "Post jira-comment-ABC-2.md?")[1],
                         [{"key": "ABC-1", "name": "jira-comment-ABC-2.md"}], "a comment's draft that is gone: named")

    def test_the_card_gives_each_open_question_its_drafts(self):
        card = {"say": "It asks you.", "questions": [
            {"key": "ABC-1", "text": "Post tickets/ABC-1/jira-comment-ABC-9.md?", "answer": None},
            {"key": "ABC-1", "text": "Post tickets/ABC-1/notes.md?", "answer": "Your answer: yes"}]}
        shown = drafts.shown(self.state, card)
        self.assertEqual(shown["questions"][0], {"key": "ABC-1", "text": "Post jira-comment-ABC-9.md?", "answer": None,
                                                 "drafts": [{"key": "ABC-1", "name": "jira-comment-ABC-9.md"}]})
        self.assertEqual(shown["questions"][1], card["questions"][1], "one answered stays as it is")

    def test_the_route_gives_a_drafts_text_as_written(self):
        route = api.routes(None, lambda config: {}, None)["GET", api.DRAFT]
        self.assertEqual(route({"key": ["ABC-1"], "name": ["jira-comment-ABC-9.md"]}, self.state),
                         (200, {"ok": True, "name": "jira-comment-ABC-9.md", "text": COMMENT}))

    def test_a_gone_file_says_so(self):
        self.assertEqual(drafts.read(self.state, "ABC-1", "jira-comment-ABC-2.md"),
                         (404, {"ok": False, "message": "Draft not found: jira-comment-ABC-2.md"}))
        self.assertEqual(drafts.read(self.state, "ABC-7", "notes.md")[0], 404, "no folder")

    def test_a_name_with_dots_or_outside_the_folder_is_refused(self):
        files.write_text(os.path.join(self.state, "tickets", "secret.md"), "no")
        os.symlink(os.path.join(self.state, "tickets", "secret.md"),
                   os.path.join(work.folder(self.state, "ABC-1"), "link.md"))
        for key, name in (("ABC-1", "../secret.md"), ("ABC-1", "..md"), ("ABC-1", "sub/notes.md"),
                          ("ABC-1", "/etc/notes.md"), ("ABC-1", "notes.txt"), ("../ABC-1", "notes.md"),
                          ("ABC-1", ".hidden.md"), ("", "notes.md")):
            with self.subTest(key=key, name=name):
                self.assertEqual(drafts.read(self.state, key, name)[0], 400)
        self.assertEqual(drafts.read(self.state, "ABC-1", "link.md")[0], 404, "a link out of the folder is none")


if __name__ == "__main__":
    unittest.main()
