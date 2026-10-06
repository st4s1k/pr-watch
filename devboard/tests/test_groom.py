"""Queue grooming (runner/groom.py, run-queue.sh apply_inbox, the tools runner's groom_tools): one order for every list (Pinned first
items on top, other Pinned ones in place, then size, then kind, move-outs last), the place queue-add.py gives a new
item from that same order, the weekly session's drops and questions, and the runner's apply that sorts and logs each
move. Everything runs in temp folders: made-up WORK.md and work.md files, temp git repos, a temp HOME.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "runner"))
import groom as G  # noqa: E402
import queuefile  # noqa: E402

item = lambda n, title, tag, more="": [f"{n}. **{title}.** *({tag})* Text." + (f" {more}" if more else ""), "   More."]
titles = lambda blocks: [queuefile.title(b).rstrip(".") for b in blocks]

WORK = """# Work

## Waiting for the maintainer

- **A question.** Should it?
  More words.
- **Another question.** Or not?

## Bugs (in order)

1. **A big bug.** *(M · bug)* Text.
2. **A small bug.** *(S · bug)* Text.

## Queue (in order)

1. **A polish.** *(S · polish)* Text.
2. **A feature.** *(M · feature)* Text.
3. **A small behaviour.** *(S · behaviour)* Text.

## Later
"""


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, check=True).stdout.strip()


def repo(folder, files):
    os.makedirs(folder, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(folder, name), "w") as f:
            f.write(text)
    git(folder, "init", "-q", "-b", "main")
    git(folder, "-c", "user.name=t", "-c", "user.email=t@t", "add", "-A")
    git(folder, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "start")
    return git(folder, "rev-parse", "HEAD")


class Order(unittest.TestCase):
    def test_size_then_kind_move_outs_last_equal_ones_as_they_came(self):
        blocks = [item(1, "Move-out", "S · bug"), item(2, "L feature", "L · feature"), item(3, "S polish", "S · polish"),
                  item(4, "S bug", "S · bug"), item(5, "S polish two", "S · polish"), item(6, "M bug", "M · bug")]
        blocks[0][0] = "1. **Move-out: a part.** *(S · bug)* Text."
        self.assertEqual(titles(G.groomed(blocks)[0]),
                         ["S bug", "S polish", "S polish two", "M bug", "L feature", "Move-out: a part"])

    def test_pinned_first_on_top_other_pins_and_untagged_items_stay_where_they_are(self):
        blocks = [item(1, "S polish", "S · polish"), item(2, "Pinned L", "L · behaviour", "Pinned: first, until it is built."),
                  item(3, "Here", "XL · feature", "Pinned: after the foundation."), item(4, "S bug", "S · bug"),
                  ["5. **No tag.** Text."], item(6, "M feature", "M · feature")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["Pinned L", "S bug", "Here", "S polish", "No tag", "M feature"])

    def test_an_item_pinned_after_another_goes_right_after_it_and_keeps_its_place_when_that_one_is_gone(self):
        blocks = [item(1, "M feature", "M · feature"), item(2, "Follower", "L · behaviour", 'Pinned: right after "M feature".'),
                  item(3, "S bug", "S · bug"), item(4, "Second", "XL · docs", 'Pinned: after "M feature"'),
                  item(5, "Orphan", "XL · feature", 'Pinned: right after "Not in the list"'), item(6, "S polish", "S · polish")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["S bug", "S polish", "Orphan", "M feature", "Follower", "Second"])
        items = ["**M feature.** *(M · feature)* x", "**S bug.** *(S · bug)* x", "**L feature.** *(L · feature)* x"]
        self.assertEqual(G.place(items, '**New.** *(XL · polish)* x\nPinned: right after "M feature."')[0], 3)   # not at the end

    def test_each_move_is_the_fewest_items_that_moved_and_a_sorted_list_moves_nothing(self):
        blocks = [item(1, "A", "M · feature"), item(2, "B", "M · feature"), item(3, "C", "M · feature"), item(4, "D", "S · bug")]
        ordered, moves = G.groomed(blocks)
        self.assertEqual(moves, [("D.", 4, 1)])
        self.assertEqual(G.groomed(ordered)[1], [])

    def test_a_new_item_goes_after_the_pinned_ones_and_after_its_own_size_and_kind(self):
        items = ["**Pinned L.** *(L · behaviour)* Pinned: first.", "**Pinned S.** *(S · polish)* Pinned: first.",
                 "**M feature.** *(M · feature)* x", "**S polish.** *(S · polish)* x", "**S bug.** *(S · bug)* x"]
        place, ordered = G.place(items, "**New.** *(M · behaviour)* x")
        self.assertEqual(place, 5)                                    # not before the S items (2026-10-07's wrong place)
        self.assertEqual([o.split("**")[1] for o in ordered][3:], ["S polish.", "M feature."])
        self.assertEqual(G.place(items, "**Another.** *(S · polish)* x")[0], 5)


class Sort(unittest.TestCase):
    def test_a_files_lists_sorted_in_place_each_move_said_and_a_second_sort_changes_nothing(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "WORK.md")
            open(path, "w").write(WORK)
            moved = G.sort(path, ["queue", "bugs"])
            self.assertEqual(moved, [(3, 1, "A small behaviour."), (2, 1, "A small bug.")])
            text = open(path).read()
            self.assertIn("1. **A small behaviour.** *(S · behaviour)* Text.\n2. **A polish.**", text)
            self.assertIn("1. **A small bug.** *(S · bug)* Text.\n2. **A big bug.**", text)
            self.assertIn("- **A question.** Should it?\n  More words.\n", text)
            self.assertEqual(G.sort(path, ["queue", "bugs"]), [])
            self.assertEqual(open(path).read(), text)

    def test_a_bug_whose_long_title_puts_its_tag_on_the_second_line_goes_to_the_bugs(self):
        text = "**A bug with a title so long that it wraps onto the next line of its item.**\n*(S · bug)* Text.\n"
        self.assertEqual(queuefile.lane_of(text), "bugs")
        with tempfile.TemporaryDirectory() as d:
            path, f = os.path.join(d, "WORK.md"), os.path.join(d, "x.item")
            open(path, "w").write(WORK)
            open(f, "w").write(text)
            subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "queue-insert.py"), path, "1", f], check=True,
                           capture_output=True)
            bugs = open(path).read().split("## Bugs (in order)")[1].split("## Queue")[0]
            self.assertIn("1. **A bug with a title so long", bugs)

    def test_a_bold_title_that_runs_onto_the_next_line_is_read_whole_and_queued(self):
        text = "**A push of locally read work is carried over only when the read settled every open finding; else it is read\n   again.** *(S · bug)* Text.\n"
        with tempfile.TemporaryDirectory() as d:
            path, f = os.path.join(d, "WORK.md"), os.path.join(d, "x.item")
            open(path, "w").write(WORK)
            open(f, "w").write(text)
            r = subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "queue-insert.py"), path, "1", f],
                               capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr)
            bugs = open(path).read().split("## Bugs (in order)")[1].split("## Queue")[0]
            self.assertIn("1. **A push of locally read work", bugs)
            head, intro, items, tail = queuefile.read(open(path).read(), "bugs")
            self.assertTrue(queuefile.title(items[0]).endswith("else it is read again."))

    def test_queue_remove_drops_a_waiting_item_too(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "WORK.md")
            open(path, "w").write(WORK)
            subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "queue-remove.py"), path, "A question"], check=True)
            text = open(path).read()
            self.assertNotIn("A question", text)
            self.assertIn("## Waiting for the maintainer\n\n- **Another question.** Or not?\n\n## Bugs", text)


class Weekly(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.saved = (G.WORK_MD, G.RECORD, G.INBOX, G.text_of)
        G.RECORD = os.path.join(self.d, "groom.json")
        G.INBOX = {k: os.path.join(self.d, "inbox", *(["bugs"] if k == "bugs" else [])) for k in ("queue", "bugs", "waiting")}
        tools = os.path.join(self.d, "tools")
        repo(tools, {"work.md": "# Tools queue\n\n## Queue (in order)\n\n1. **Shipped one.** *(S · polish)* x\n"
                                "2. **Kept one.** *(M · feature)* x\n"})
        G.WORK_MD = os.path.join(tools, "work.md")
        G.main(["begin"])

    def tearDown(self):
        G.WORK_MD, G.RECORD, G.INBOX, G.text_of = self.saved
        shutil.rmtree(self.d)

    def test_a_tools_item_proved_shipped_leaves_work_md_and_the_record_says_why(self):
        G.main(["drop", "tools", "Shipped", "in abc1234"])
        self.assertEqual(open(G.WORK_MD).read(), "# Tools queue\n\n## Queue (in order)\n\n1. **Kept one.** *(M · feature)* x\n")
        self.assertEqual(json.load(open(G.RECORD))["dropped"], [{"list": "tools", "title": "Shipped one", "why": "in abc1234"}])

    def test_while_work_md_is_being_edited_a_drop_is_asked_instead(self):
        with open(G.WORK_MD, "a") as f:
            f.write("3. **Being written.** *(S · bug)* x\n")
        G.main(["drop", "tools", "Shipped", "in abc1234"])
        self.assertIn("Shipped one", open(G.WORK_MD).read())
        self.assertEqual([a["title"] for a in json.load(open(G.RECORD))["asks"]], ["Shipped one"])

    def test_pr_watch_items_leave_through_the_runners_inboxes_and_questions_are_kept_for_the_maintainer(self):
        G.text_of = lambda lane: WORK
        G.main(["drop", "bugs", "A big", "v1.90.1 fixed it"])
        G.main(["drop", "waiting", "Another", "answered on 10-06"])
        G.main(["ask", "queue", "A polish", "maybe in v1.89.0"])
        self.assertEqual(open(os.path.join(G.INBOX["bugs"], "remove-groom-a-big-bug.txt")).read(), "A big bug\n")
        self.assertEqual(open(os.path.join(G.INBOX["waiting"], "remove-groom-another-question.txt")).read(), "Another question\n")
        self.assertEqual(G.summary(), "2 dropped: A big bug (bugs: v1.90.1 fixed it); Another question (waiting: answered on 10-06)"
                                      " · 1 asked: A polish (queue: maybe in v1.89.0)")
        with self.assertRaises(SystemExit):
            G.main(["drop", "queue", "Not there", "x"])


class Runner(unittest.TestCase):
    """run-queue.sh's own functions, sourced without its commands, with HOME a temp folder."""

    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.tools = os.path.join(self.home, "tools")
        os.makedirs(os.path.join(self.tools, "inbox"))
        shutil.copy(os.path.join(TOOLS, "run-queue.sh"), self.tools)
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.tools, "runner"),
                        ignore=shutil.ignore_patterns("__pycache__"))
        self.base = repo(os.path.join(self.home, "Workspace", "pr-watch"), {"WORK.md": WORK})

    def tearDown(self):
        shutil.rmtree(self.home)

    def bash(self, call, script="run-queue.sh"):
        script_text = f'eval "$(sed \'/^case "${{1:-}}" in/,$d\' {script})"; {call}'   # bash 3.2 cannot source <(…)
        env = dict(os.environ, HOME=self.home, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t",
                   GIT_COMMITTER_EMAIL="t@t")
        return subprocess.run(["/bin/bash", "-c", script_text, "./" + script], cwd=self.tools, env=env, capture_output=True, text=True)   # $0: its T

    def test_every_apply_sorts_the_list_in_one_commit_with_the_inbox_and_logs_each_move(self):
        with open(os.path.join(self.tools, "inbox", "01-new.item"), "w") as f:
            f.write("**A new bug-free polish.** *(S · polish)* Text.\n")
        r = self.bash(f"apply_inbox {self.base}")
        sha = r.stdout.strip().splitlines()[-1]
        qwt = os.path.join(self.home, "Workspace", "pr-watch-queue")
        self.assertEqual(git(qwt, "log", "-1", "--format=%s", sha),
                         "WORK.md: queued A new bug-free polish.; groomed: 1 moved by the queue rule")
        queue = git(qwt, "show", f"{sha}:WORK.md").split("## Queue (in order)")[1]
        self.assertEqual([l.split("**")[1] for l in queue.splitlines() if l[:1].isdigit()],
                         ["A small behaviour.", "A new bug-free polish.", "A polish.", "A feature."])
        log = open(os.path.join(self.tools, "state", "queue.log")).read()
        self.assertIn("  groomed: 4 → 1 A small behaviour.", log)
        self.assertEqual(self.bash(f"apply_inbox {sha}").stdout.strip(), sha)    # in order, nothing new: no commit

    def test_the_tools_queue_is_sorted_and_committed_never_over_an_edit_in_progress(self):
        repo(self.tools, {"work.md": "## Queue (in order)\n\n1. **Big.** *(M · feature)* x\n2. **Small.** *(S · bug)* x\n"})
        with open(os.path.join(self.tools, "work.md"), "a") as f:
            f.write("3. **Being written.** *(S · polish)* x\n")
        self.bash("groom_tools", "runner/tools-runner.sh")                         # the tools runner's, before each item
        self.assertEqual(git(self.tools, "log", "--format=%s"), "start")         # an edit in progress: left alone
        git(self.tools, "checkout", "-q", "--", "work.md")
        self.bash("groom_tools", "runner/tools-runner.sh")
        self.assertEqual(git(self.tools, "log", "-1", "--format=%s"), "work.md: groomed by the runner (the queue rule)")
        self.assertIn("1. **Small.**", open(os.path.join(self.tools, "work.md")).read())
        self.assertEqual(git(self.tools, "status", "--porcelain", "--", "work.md"), "")
        self.assertIn("[tools]   groomed the tools' queue: 2 → 1 Small.", open(os.path.join(self.tools, "state", "queue.log")).read())
        self.assertNotEqual(self.bash("groom_tools").returncode, 0)              # the feature runner no longer has it


if __name__ == "__main__":
    unittest.main()
