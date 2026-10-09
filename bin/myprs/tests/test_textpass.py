"""The short pass on a PR's title and description alone (bin/myprs/textpass.py): it needs the head reviewed, and a
pass refused puts the review of the code in line in its place, through the queue the top gives (background.queue()),
never an import of the top. Plain functions. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api  # noqa: E402

PR = {"headRefOid": "b" * 40, "additions": 30, "deletions": 12, "title": "Retry", "body": "Retries three times."}


class Refused(unittest.TestCase):

    def test_a_pass_on_the_text_needs_the_head_reviewed(self):
        self.assertIsNone(api.text_refusal({"head": "b" * 7}, PR), "the head reviewed, as a short sha")
        self.assertIn("the head moved from aaaaaaa to bbbbbbb", api.text_refusal({"head": "a" * 40}, PR))
        self.assertIn("never reviewed in private", api.text_refusal(None, PR))

    def test_a_refused_pass_puts_the_review_of_the_code_in_line_through_the_queue_it_is_given(self):
        queued = []

        def queue(*args, **kw):
            queued.append((args, kw))
            return "queued"
        config, repo = {"state_dir": "/state"}, {"name": "api"}
        self.assertEqual(api.text_instead(queue, config, repo, 5, PR, "hash"), "queued")
        self.assertEqual(queued, [((config, repo, 5, 42, "auto"),
                                   {"private": True, "pushed": True, "head": "b" * 40, "text": "hash"})],
                         "its size, after the same wait as a push, not counted again")


class Lines(unittest.TestCase):

    def test_the_code_s_findings_stay_as_they_are_and_only_the_text_s_are_read(self):
        code = {"id": "f1", "file": "src/retry.py", "problem": "No log line."}
        text = {"id": "f2", "where": "description", "problem": "It says every AC is met."}
        lines = api.text_lines({"head": "b" * 40, "findings": [code, text]}, PR, lambda item: f"  {item['id']}")
        self.assertEqual(lines, ["title: Retry", "description:\nRetries three times.",
                                 "the code, reviewed at bbbbbbb: its findings stay as they are (pr-watch keeps them; "
                                 "for reference, never name them):", "  f1"])
        self.assertEqual(api.kept_code({"f1": code, "f2": text}), [dict(code, since="earlier")])
        self.assertEqual([api.is_text(item) for item in (code, text, None)], [False, True, False])


if __name__ == "__main__":
    unittest.main()
