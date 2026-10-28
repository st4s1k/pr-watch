"""The pr-review skill tells a background session to put text arguments in single quotes: a `$`, a backtick or `!`
from the code inside double quotes is read by Bash as an expansion and the don't-ask mode refuses the call (record
f1788571a255: an answer with `${GIFT_NOTE_ENABLED:false}`). Reads the skill's file. Milliseconds."""
import os
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class TextArgumentsInSingleQuotes(unittest.TestCase):

    def setUp(self):
        with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md"), encoding="utf-8") as source:
            self.text = " ".join(source.read().split())

    def test_the_one_command_rule_says_text_goes_in_single_quotes(self):
        self.assertIn("Text arguments go in single quotes", self.text)

    def test_the_answer_block_writes_its_text_in_single_quotes(self):
        self.assertIn("answer <status-file> <n> yes '<answer>'", self.text)
        self.assertIn("answer <status-file> <n> no '<answer>' <comment-link>", self.text)
        self.assertIn("limit <status-file> '<not-checked>'", self.text)


if __name__ == "__main__":
    unittest.main()
