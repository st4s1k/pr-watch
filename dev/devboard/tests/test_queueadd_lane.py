"""queue-add.py --lane tests: a failing test's item goes to the tests runner's queue (inbox/tests/, its list in
dev/tests-work.md) and nowhere else, at the place that list gives it, and said as "tests place N of M" (the
maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner"). --lane tools: a file in dev/queue/tools/ (the queue folder, branch `queue`) and nowhere else; a lane that is none
of app, bugs, tools, tests is refused. Run from a copy of the runner folder in a made-up clone (lanekit.py, queuekit.py):
nothing real is read or written.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import unittest

from lanekit import MadeUpClone, git
from queuekit import QueueClone, item

ITEM = "**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n"
OTHER = "**tests.test_b.B.test_two fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n"


class Lane(MadeUpClone):
    def add(self, name, text, *flags):
        src = os.path.join(self.tmp, "item.txt")
        with open(src, "w") as f:
            f.write(text)
        return self.run_part("queue-add.py", name, src, *flags)

    def test_the_item_goes_to_inbox_tests_alone_and_says_tests_place(self):
        ran = self.add("bug-a", ITEM, "--lane", "tests")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("tests place 1 of 1", ran.stdout)
        self.assertEqual(self.files("tests"), ["01-bug-a.item"])
        self.assertEqual(self.files("bugs") + self.files(), [])

    def test_the_second_item_counts_the_first_waiting_in_the_inbox(self):
        self.add("bug-a", ITEM, "--lane", "tests")
        ran = self.add("bug-b", OTHER, "--force", "--lane", "tests")
        self.assertIn("tests place 2 of 2", ran.stdout)
        self.assertEqual(self.files("tests"), ["01-bug-a.item", "02-bug-b.item"])

    def test_with_no_lane_a_bug_goes_to_inbox_bugs_as_before(self):
        ran = self.add("bug-a", ITEM)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual((self.files("bugs"), self.files("tests")), (["01-bug-a.item"], []))

    def test_a_queue_with_no_tests_file_is_empty(self):
        git(self.clone, "rm", "-q", "dev/tests-work.md")
        git(self.clone, "commit", "-qm", "gone")
        git(os.path.join(self.work, "dev"), "pull", "-q")
        ran = self.add("bug-a", ITEM, "--lane", "tests")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("tests place 1 of 1", ran.stdout)


class ToolsLane(QueueClone):
    def add(self, name, text, *flags):
        return self.run_part("queue-add.py", name, self.write("item.txt", text), *flags)

    def test_a_tools_item_is_one_file_in_the_queue_folder_with_a_queued_line_and_nothing_in_the_inbox(self):
        ran = self.add("first", item("First one.", "S", "bug"), "--lane", "tools")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("tools place 1 of 1", ran.stdout)
        self.assertIn("wrote dev/queue/tools/first.item", ran.stdout)
        self.assertEqual(self.folder(), ["first.item"])
        text = self.read(self.tools, "queue", "tools", "first.item")
        self.assertRegex(text, r"^\*\*First one\.\*\* \*\(S · bug\)\* Words of First one\.\.\nQueued: \d{4}-\d\d-\d\d \d\d:\d\d\n$")
        self.assertFalse(os.path.exists(os.path.join(self.tools, "inbox")))
        self.assertEqual(self.on_origin(), ["first.item"])                      # committed and pushed on `queue`

    def test_the_place_follows_the_queue_rule_over_the_files_there(self):
        self.add("big", item("A big one.", "L", "feature", "Confirmed: the maintainer, 2026-10-22: \"yes\".\n"), "--lane", "tools")
        ran = self.add("small", item("A small one.", "S", "bug"), "--lane", "tools")
        self.assertIn("tools place 1 of 2: after '(top)', before 'A big one.'", ran.stdout)

    def test_a_lane_that_is_none_of_the_four_is_refused_naming_them_and_nothing_is_written(self):
        ran = self.add("x", item("X."), "--lane", "nonsense")
        self.assertEqual(ran.returncode, 2)
        for lane in ("app", "bugs", "tools", "tests"):
            self.assertIn(lane, ran.stderr)
        self.assertEqual(self.folder(), [])

    def test_the_same_title_twice_is_refused_as_already_queued(self):
        self.add("a", item("Twice."), "--lane", "tools")
        ran = self.add("b", item("Twice."), "--lane", "tools")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("not queued: already queued as a.item", ran.stderr)
        self.assertEqual(self.folder(), ["a.item"])

    def test_an_item_with_no_size_tag_is_refused_and_dry_run_writes_nothing(self):
        ran = self.add("x", "**No tag.** Words.\n", "--lane", "tools")
        self.assertNotEqual(ran.returncode, 0)
        self.assertIn("no *(size · kind)* tag", ran.stderr)
        ran = self.add("y", item("Dry."), "--lane", "tools", "--dry-run")
        self.assertIn("tools place 1 of 1", ran.stdout)
        self.assertEqual(self.folder(), [])

    def test_an_item_whose_first_line_begins_with_a_dash_is_queued_the_dash_dropped(self):
        ran = self.add("dashed", "- " + item("Dashed one."), "--lane", "tools")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(self.read(self.tools, "queue", "tools", "dashed.item").startswith("**Dashed one.**"))

    def test_a_file_written_by_hand_before_the_worktree_was_there_is_kept_and_committed_with_the_next_add(self):
        os.makedirs(os.path.join(self.tools, "queue", "tools"))                 # a plain folder where the worktree goes
        with open(os.path.join(self.tools, "queue", "tools", "early.item"), "w") as f:
            f.write(item("Early."))
        ran = self.add("a", item("One."), "--lane", "tools")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.folder(), ["a.item", "early.item"])
        self.assertEqual(self.on_origin(), ["a.item", "early.item"])

    def test_when_the_queue_folder_cannot_be_made_nothing_is_added_and_the_clone_is_left_alone(self):
        git(self.clone, "branch", "queue")                                      # the branch exists ...
        git(self.clone, "worktree", "add", "-q", os.path.join(self.tmp, "elsewhere"), "queue")   # ... checked out elsewhere
        ran = self.add("a", item("One."), "--lane", "tools")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("the queue folder dev/queue is not there", ran.stderr)
        self.assertEqual(self.folder(), [])

    def test_main_does_not_move(self):
        before = self.on_main()
        self.add("a", item("One."), "--lane", "tools")
        self.assertEqual(self.on_main(), before)

    def on_main(self):
        from queuekit import git
        return git(self.origin, "rev-parse", "main")


if __name__ == "__main__":
    unittest.main()
