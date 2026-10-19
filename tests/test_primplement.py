"""The pr-implement skill finishes the delivery after the merge (bin/tickets/finish.py tells it): its "After the merge"
part holds both QA outcomes, the subtask and story moves and `step $KEY done`; its status comment is one per story,
edited in place. Reads the skill's file. Milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def part(text, heading):
    """The skill's section under `heading`, its prose on one line."""
    return " ".join(text.split(heading, 1)[1].split("\n## ", 1)[0].split())


class AfterTheMerge(unittest.TestCase):

    def setUp(self):
        with open(os.path.join(REPO, "skills", "pr-implement", "SKILL.md"), encoding="utf-8") as source:
            self.text = source.read()

    def test_skill_holds_after_the_merge(self):
        after = part(self.text, "\n## After the merge")
        for said in ("the PR's own CI run", "No: <why>", "numbered steps", "Ready to Test", "Closed",
                     "once all its PRs merged", "the story moves only from the session whose merge is its last",
                     "$CTL ask", "Also needs:", "`$CTL step $KEY done`", "only with Finish in Jira on"):
            self.assertIn(said, after)

    def test_the_status_comment_is_one_per_story_edited_in_place(self):
        comment = part(self.text, "\n## The status comment")
        for said in ("never a second", "--update", "edit only your PR's row", "read it again just before each edit",
                     "Differs from the ticket", "For QA", "Waiting on", "Not changed"):
            self.assertIn(said, comment)

    def test_the_step_list_and_the_parts_table_know_done(self):
        self.assertIn("`pr`, `done`", self.text)
        self.assertIn("read\\|plan\\|planned\\|build\\|test\\|pr\\|done", self.text)
        self.assertIn("once the PR before it is open", self.text)
        self.assertNotIn("only once the PR before it is merged or closed", self.text)


if __name__ == "__main__":
    unittest.main()
