"""runner/queue-migrate.py tools: the tools' queue moves out of work.md and the tools' inbox into dev/queue/tools/, once:
one file per item, its words unchanged but the number, its Pinned and Queued lines kept, a removal applied, an inbox item
stamped when it has no Queued line; the counts said in queue.log; a count that differs removes what it wrote. Made-up
clones with a bare origin (queuekit.py).

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import sys
import unittest

from queuekit import IDENTITY, QueueClone, git, item

WORK_MD = """# Tools queue

Intro words.

## Queue (in order)

1. **First item.** *(S · bug)* First words.
   More of the first.
   Queued: 2026-10-20 09:30
2. **Pinned item.** *(M · feature)* Pinned words.
   Pinned: first
3. **Third item, to be removed.** *(S · polish)* Gone.
4. **Fourth item.** *(L · behaviour)* Fourth words.

## Waiting for the maintainer

- **Waiting.** Not in the queue.

## Done

- **Old.** *(S · bug)* abc1234: before.
"""


class Migrate(QueueClone):
    work_md = WORK_MD

    def setUp(self):
        super().setUp()
        inbox = os.path.join(self.tools, "inbox", "tools")
        os.makedirs(inbox)
        with open(os.path.join(inbox, "01-from-inbox.item"), "w") as f:
            f.write(item("From the inbox.", "S", "docs"))
        with open(os.path.join(inbox, "remove-third.txt"), "w") as f:
            f.write("Third item, to be removed\n")

    def test_every_item_becomes_a_file_with_its_words_and_pins_the_removed_one_gone_the_counts_said(self):
        ran = self.run_part("queue-migrate.py", "tools")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(ran.stdout.strip(), "moved 4")
        self.assertEqual(self.folder(), ["first-item.item", "fourth-item.item", "from-the-inbox.item", "pinned-item.item"])
        first = self.read(self.tools, "queue", "tools", "first-item.item")
        self.assertEqual(first, "**First item.** *(S · bug)* First words.\n   More of the first.\n   Queued: 2026-10-20 09:30\n")
        self.assertIn("Pinned: first", self.read(self.tools, "queue", "tools", "pinned-item.item"))
        stamped = self.read(self.tools, "queue", "tools", "from-the-inbox.item")
        self.assertRegex(stamped, r"\nQueued: \d{4}-\d\d-\d\d \d\d:\d\d\n$")             # the inbox item had none
        self.assertIn("migration of the tools' queue: 4 planned, 4 written", self.read(self.tools, "state", "queue.log"))
        self.assertEqual(self.on_origin(), self.folder())                                   # pushed on `queue`
        inbox = os.path.join(self.tools, "inbox", "tools")
        self.assertEqual(sorted(os.listdir(inbox)), ["done"])                                # the inbox files used
        self.assertEqual(sorted(os.listdir(os.path.join(inbox, "done"))), ["01-from-inbox.item", "remove-third.txt"])

    def test_run_again_it_writes_nothing_twice_and_says_already_moved_once_work_md_has_no_queue(self):
        self.run_part("queue-migrate.py", "tools")
        before = self.on_origin()
        ran = self.run_part("queue-migrate.py", "tools")                 # the Queue is still in work.md: moved 0, to take out
        self.assertEqual((ran.returncode, ran.stdout.strip()), (0, "moved 0"))
        self.assertEqual(self.on_origin(), before)
        self.run_part("tools-work.py", "unqueue", os.path.join(self.tools, "work.md"))
        git(self.clone, "commit", "-qam", "the Queue moved")
        git(self.clone, "push", "-q", "origin", "main")
        ran = self.run_part("queue-migrate.py", "tools")
        self.assertEqual((ran.returncode, ran.stdout.strip()), (0, "already moved"))
        self.assertEqual(self.on_origin(), before)

    def test_a_file_added_before_the_move_does_not_stop_it_the_others_still_move(self):
        ran = self.run_part("queue-add.py", "early", self.write("early.txt", item("Added early.")), "--lane", "tools")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        ran = self.run_part("queue-migrate.py", "tools")
        self.assertEqual((ran.returncode, ran.stdout.strip()), (0, "moved 4"), ran.stderr)
        self.assertEqual(len(self.folder()), 5)

    def test_a_count_that_differs_removes_what_was_written_and_leaves_work_md_and_the_inbox_alone(self):
        code = ("import importlib.util, os, sys; sys.path.insert(0, 'runner'); "
                "spec = importlib.util.spec_from_file_location('m', 'runner/queue-migrate.py'); "
                "m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); m.queuedir.ensure(); "
                "real = m.queuedir.add; "
                "m.queuedir.add = lambda lane, name, text: (real(lane, name, text), os.remove(m.queuedir.path_of(lane, name)))[0]; "
                f"print(m.migrate({WORK_MD!r}))")        # one file lost on the way: the folder has 3 of 4
        ran = subprocess.run([sys.executable, "-c", code], cwd=self.tools, capture_output=True, text=True,
                             env={**os.environ, **IDENTITY, "PR_WATCH_REPO": self.clone})
        self.assertEqual((ran.returncode, ran.stdout.strip()), (0, "([], 4)"), ran.stderr)
        self.assertEqual(self.folder(), [])
        self.assertIn("the counts differ: nothing moved", self.read(self.tools, "state", "queue.log"))
        self.assertEqual(self.read(self.tools, "work.md"), WORK_MD)
        self.assertEqual(sorted(os.listdir(os.path.join(self.tools, "inbox", "tools"))), ["01-from-inbox.item", "remove-third.txt"])


class Bullets(QueueClone):
    work_md = "## Queue (in order)\n\n- **First bullet.** *(S · bug)* x\n  more.\n- **Second bullet.** *(S · bug)* y\n\n## Done\n"

    def test_items_written_as_bullets_are_moved_too_with_the_dash_gone(self):
        ran = self.run_part("queue-migrate.py", "tools")
        self.assertEqual((ran.returncode, ran.stdout.strip()), (0, "moved 2"), ran.stderr)
        self.assertEqual(self.folder(), ["first-bullet.item", "second-bullet.item"])
        self.assertEqual(self.read(self.tools, "queue", "tools", "first-bullet.item"), "**First bullet.** *(S · bug)* x\n   more.\n")


if __name__ == "__main__":
    unittest.main()
