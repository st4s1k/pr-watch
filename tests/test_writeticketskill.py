"""The write-ticket skill ships with PR Watch, made general: it points at the other shipped skills, opens nothing and
names no chat tool. Reads the skill's files. Milliseconds."""
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKILL = os.path.join(REPO, "skills", "write-ticket")


def read(*parts):
    with open(os.path.join(SKILL, *parts), encoding="utf-8") as source:
        return source.read()


class WriteTicketSkill(unittest.TestCase):

    def test_it_points_at_writing_std_check_reference_and_jira_ticket(self):
        text = " ".join(read("SKILL.md").split())
        for word in ("writing-std", "check-reference", "jira-ticket/jira-create.py", "jira-description.py",
                     "config.sh jira_team"):
            with self.subTest(word=word):
                self.assertIn(word, text)

    def test_it_opens_nothing_and_names_no_chat_tool(self):
        for rel in ("SKILL.md", os.path.join("references", "example.md")):
            text = read(rel)
            with self.subTest(file=rel):
                self.assertNotRegex(text, r"(?m)(^|`)open [^q]")        # the command, not the words "open questions"
                self.assertNotIn("allowed-tools", text)
                self.assertNotIn("slack", text.lower())

    def test_the_example_keeps_the_criteria_line_breaks(self):
        breaks = [line for line in read("references", "example.md").split("\n") if re.search(r"\S  $", line)]
        self.assertGreaterEqual(len(breaks), 3)


if __name__ == "__main__":
    unittest.main()
