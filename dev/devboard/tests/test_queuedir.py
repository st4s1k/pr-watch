"""runner/queuedir.py: the queue as a folder of item files on a branch of its own (dev/queue, branch `queue`). The branch is
made empty and pushed, main never moves, two Macs adding at once both land, a finished item moves to done/<lane>/ with its
line. Made-up clones with a bare origin (queuekit.py).

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import sys
import unittest

from queuekit import QueueClone, git, item

ADD = ("import sys; sys.path.insert(0, 'runner'); import queuedir; "
       "queuedir.add('tools', {name!r}, {text!r}); print(queuedir.save('added: {name}'))")


class Folder(QueueClone):
    def add(self, name, text, tools=None):
        """An item added and saved the way queue-add.py does: in that clone's own copy of the runner."""
        tools = tools or self.tools
        env = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
               "GIT_COMMITTER_EMAIL": "t@t", "PR_WATCH_REPO": os.path.dirname(tools)}
        ran = subprocess.run([sys.executable, "-c", ADD.format(name=name, text=text)], cwd=tools, capture_output=True,
                             text=True, env=env)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return ran.stdout.strip()

    def test_ensure_makes_an_empty_branch_pushes_it_and_leaves_main_where_it_was(self):
        before = git(self.clone, "rev-parse", "main")
        ran = self.run_part("queuedir.py", "ensure")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(os.path.exists(os.path.join(self.tools, "queue", ".git")))   # the worktree of branch queue
        self.assertEqual(git(os.path.join(self.tools, "queue"), "rev-parse", "--abbrev-ref", "HEAD"), "queue")
        self.assertEqual(git(self.origin, "rev-parse", "--verify", "queue"), git(self.clone, "rev-parse", "queue"))
        self.assertEqual(git(self.origin, "ls-tree", "-r", "--name-only", "queue"), "")       # nothing in it yet
        self.assertEqual(git(self.clone, "rev-parse", "main"), before)
        self.assertEqual(git(self.origin, "rev-parse", "main"), before)
        self.assertNotIn("queue", git(self.clone, "status", "--porcelain", "dev"))             # main ignores dev/queue
        self.assertEqual(self.run_part("queuedir.py", "ensure").returncode, 0)                 # again: nothing to do

    def test_ensure_takes_origins_branch_when_it_has_one(self):
        self.run_part("queuedir.py", "ensure")
        self.add("first", item("First one."))
        other = self.second_clone()
        self.assertEqual(self.run_part("queuedir.py", "ensure", tools=other).returncode, 0)
        self.assertEqual(self.folder(tools=other), ["first.item"])

    def test_two_adds_from_two_clones_both_land_by_a_rebase_and_main_never_moves(self):
        self.run_part("queuedir.py", "ensure")
        other = self.second_clone()
        self.run_part("queuedir.py", "ensure", tools=other)
        before = git(self.origin, "rev-parse", "main")
        self.add("from-a", item("From A."))
        self.add("from-b", item("From B."), tools=other)      # its branch is behind: the push loses, the rebase goes
        self.assertEqual(self.on_origin(), ["from-a.item", "from-b.item"])
        self.run_part("queuedir.py", "sync")
        self.assertEqual(self.folder(), ["from-a.item", "from-b.item"])   # the first clone has the second's file now
        self.assertEqual(git(self.origin, "rev-parse", "main"), before)

    def test_a_finished_item_moves_to_done_with_its_line_and_one_commit(self):
        self.run_part("queuedir.py", "ensure")
        self.add("one", item("One thing."))
        ran = self.run_part("queuedir.py", "done", "tools", "One thing.", "abc1234")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.folder(), [])
        done = os.path.join(self.tools, "queue", "done", "tools", "one.item")
        self.assertTrue(self.read(done).endswith("Done: abc1234\n"))
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "done: One thing. (abc1234)")
        self.assertEqual(git(self.origin, "ls-tree", "-r", "--name-only", "queue"), "done/tools/one.item")

    def test_remove_and_replace_commit_on_the_branch_with_the_words_given(self):
        self.run_part("queuedir.py", "ensure")
        self.add("one", item("One thing."))
        self.add("two", item("Two things."))
        self.assertEqual(self.run_part("queuedir.py", "remove", "tools", "Two", "parked").returncode, 0)
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "parked: Two things.")
        new = self.write("new.item", item("One thing, new title."))
        self.assertEqual(self.run_part("queuedir.py", "replace", "tools", "one.item", new).returncode, 0)
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "part: One thing.")
        self.assertEqual(self.folder(), ["one.item"])
        self.assertIn("One thing, new title.", self.read(self.tools, "queue", "tools", "one.item"))

    def test_a_file_written_by_hand_is_committed_and_pushed_by_the_next_sync(self):
        self.run_part("queuedir.py", "ensure")
        os.makedirs(os.path.join(self.tools, "queue", "tools"), exist_ok=True)
        with open(os.path.join(self.tools, "queue", "tools", "by-hand.item"), "w") as f:
            f.write(item("By hand."))
        self.assertEqual(self.run_part("queuedir.py", "sync").returncode, 0)
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "queue: added by hand: by-hand.item")
        self.assertEqual(self.on_origin(), ["by-hand.item"])

    def test_a_name_taken_gets_a_number_and_an_unknown_item_is_said(self):
        self.run_part("queuedir.py", "ensure")
        self.add("same", item("Same."))
        self.add("same", item("Same, but another."))
        self.assertEqual(self.folder(), ["same-2.item", "same.item"])
        ran = self.run_part("queuedir.py", "done", "tools", "Not there", "abc1234")
        self.assertNotEqual(ran.returncode, 0)
        self.assertIn("no tools item 'Not there'", ran.stderr)

    def test_find_prefers_the_whole_title_so_a_fold_drops_the_part_and_not_the_merged_item(self):
        self.run_part("queuedir.py", "ensure")
        self.add("docs-sweep", item("Docs sweep: README.md."))
        self.add("docs-sweep", item("Docs sweep: specs/x.md."))
        self.add("docs-sweep", item("Docs sweep: README.md, specs/x.md."))     # docs-sweep-3: sorts before docs-sweep.item
        self.assertEqual(self.run_part("queuedir.py", "remove", "tools", "Docs sweep: README.md.", "dropped").returncode, 0)
        self.assertEqual(self.folder(), ["docs-sweep-2.item", "docs-sweep-3.item"])

    def test_a_finished_item_never_writes_over_an_earlier_record_of_the_same_name(self):
        self.run_part("queuedir.py", "ensure")
        for sha in ("aaa1111", "bbb2222"):
            self.add("docs-sweep", item("Docs sweep."))
            self.assertEqual(self.run_part("queuedir.py", "done", "tools", "docs-sweep", sha).returncode, 0)
        done = sorted(os.listdir(os.path.join(self.tools, "queue", "done", "tools")))
        self.assertEqual(done, ["docs-sweep-2.item", "docs-sweep.item"])
        self.assertIn("Done: aaa1111", self.read(self.tools, "queue", "done", "tools", "docs-sweep.item"))

    def test_with_no_queue_worktree_git_is_never_run_in_the_clone_around_it(self):
        os.makedirs(os.path.join(self.tools, "queue", "tools"))                 # a plain folder where the worktree should be
        with open(os.path.join(self.clone, "dirty.txt"), "w") as f:
            f.write("not for the queue")
        git(self.clone, "add", "dirty.txt")
        before = git(self.clone, "rev-parse", "main")
        code = "import sys; sys.path.insert(0, 'runner'); import queuedir; print(queuedir.save('x'))"
        ran = subprocess.run([sys.executable, "-c", code], cwd=self.tools, capture_output=True, text=True,
                             env={**os.environ, "PR_WATCH_REPO": self.clone})
        self.assertEqual(ran.stdout.strip(), "False")
        self.assertEqual(git(self.clone, "rev-parse", "main"), before)          # nothing committed on main

    def test_an_item_is_written_whole_in_one_step_and_a_half_made_file_is_no_item(self):
        self.run_part("queuedir.py", "ensure")
        self.add("whole", item("Whole."))
        folder = os.path.join(self.tools, "queue", "tools")
        with open(os.path.join(folder, ".half.item.tmp"), "w") as f:
            f.write("**Half")
        self.assertEqual(sorted(os.listdir(folder)), [".half.item.tmp", "whole.item"])
        code = "import sys; sys.path.insert(0, 'runner'); import queuedir; print([n for n, _ in queuedir.items('tools')])"
        ran = subprocess.run([sys.executable, "-c", code], cwd=self.tools, capture_output=True, text=True,
                             env={**os.environ, "PR_WATCH_REPO": self.clone})
        self.assertEqual(ran.stdout.strip(), "['whole']")

    def test_a_push_that_cannot_go_is_said_in_queue_log_three_times_and_the_commit_stays(self):
        self.run_part("queuedir.py", "ensure")
        git(self.clone, "remote", "set-url", "origin", os.path.join(self.tmp, "nowhere.git"))
        self.add("lonely", item("Lonely."))
        log = self.read(self.tools, "state", "queue.log")
        self.assertEqual(log.count("queue folder: pull failed"), 3)
        self.assertEqual(git(os.path.join(self.tools, "queue"), "log", "-1", "--format=%s"), "added: lonely")


if __name__ == "__main__":
    unittest.main()
