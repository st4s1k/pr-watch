"""Queue grooming (runner/groom.py): one order for every list (Pinned first items on top, other Pinned ones in place,
then the turns over size S S S M M L, an item queued over 3 days ago right after the pinned ones), the place queue-add.py gives a new item from that same order, the daily
session's drops and questions. The inbox (runner/inbox-apply.py): what queue-add.py lets in is what the apply reads,
a removal and an item from the same moment go both or neither, a file applied stays in the inbox (named in its line:
the runner moves it once its change is on main), one refused goes to done at once. The runners' apply that sorts and
logs each move: test_buildloop.py (the feature runner's inbox) and test_toolsrunner.py (the tools' work.md). Everything
runs in temp folders: made-up WORK.md and work.md files, temp git repos, a temp HOME.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import datetime
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

import cleanup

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
    def test_equal_ones_keep_the_order_they_came_in(self):
        blocks = [item(1, "Move-out", "S · bug"), item(2, "L feature", "L · feature"), item(3, "S polish", "S · polish"),
                  item(4, "S bug", "S · bug"), item(5, "S polish two", "S · polish"), item(6, "M bug", "M · bug")]
        blocks[0][0] = "1. **Move-out: a part.** *(S · bug)* Text."
        self.assertEqual(titles(G.groomed(blocks)[0]),
                         ["S bug", "S polish", "S polish two", "M bug", "L feature", "Move-out: a part"])

    def test_turns_from_0_give_s_s_s_m_m_l_s_m_l(self):
        blocks = [item(1, "L1", "L · feature"), item(2, "M1", "M · feature"), item(3, "S1", "S · feature"),
                  item(4, "S2", "S · feature"), item(5, "M2", "M · feature"), item(6, "S3", "S · feature"),
                  item(7, "L2", "L · feature"), item(8, "S4", "S · feature"), item(9, "M3", "M · feature")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["S1", "S2", "S3", "M1", "M2", "L1", "S4", "M3", "L2"])

    def test_the_turn_starts_where_the_list_says(self):
        blocks = [item(1, "S1", "S · feature"), item(2, "M1", "M · feature"), item(3, "L1", "L · feature")]
        self.assertEqual(titles(G.groomed(blocks, 3)[0]), ["M1", "L1", "S1"])
        self.assertEqual(titles(G.groomed(blocks, 5)[0]), ["L1", "S1", "M1"])
        self.assertEqual(titles(G.groomed(blocks, 6)[0]), ["S1", "M1", "L1"])

    def test_an_empty_size_passes_its_turn_to_the_next(self):
        blocks = [item(1, "L1", "L · feature"), item(2, "S1", "S · feature"), item(3, "S2", "S · feature"),
                  item(4, "S3", "S · feature"), item(5, "L2", "L · feature"), item(6, "S4", "S · feature")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["S1", "S2", "S3", "L1", "L2", "S4"])

    def test_xl_takes_ls_turn(self):
        blocks = [item(1, "XL1", "XL · feature"), item(2, "S1", "S · feature"), item(3, "L1", "L · feature"),
                  item(4, "M1", "M · feature")]
        self.assertEqual(titles(G.groomed(blocks, 4)[0]), ["M1", "XL1", "S1", "L1"])    # XL takes the L turn, then S

    def test_in_a_size_the_kind_decides_then_the_oldest(self):
        now = datetime.datetime(2026, 10, 21, 12, 0)
        new, old, older = [f"   Queued: {(now - datetime.timedelta(hours=h)):%Y-%m-%d %H:%M}" for h in (1, 30, 50)]
        blocks = [item(1, "Polish", "S · polish"), item(2, "Feature new", "S · feature") + [new], item(3, "Bug", "S · bug") + [old],
                  item(4, "Feature old", "S · feature") + [older]]
        self.assertEqual(titles(G.groomed(blocks, 0, now)[0]), ["Bug", "Feature old", "Feature new"] + ["Polish"])

    def test_an_item_queued_73_hours_ago_goes_next_71_does_not(self):
        now = datetime.datetime(2026, 10, 21, 12, 0)
        ago = lambda h: [f"   Queued: {(now - datetime.timedelta(hours=h)):%Y-%m-%d %H:%M}"]
        pinned = item(1, "Pinned", "S · polish", "Pinned: first.")
        small = [item(2, "S1", "S · bug"), item(3, "S2", "S · bug")]
        self.assertEqual(titles(G.groomed([*small, item(4, "Big", "L · feature") + ago(73), pinned], 0, now)[0]),
                         ["Pinned", "Big", "S1", "S2"])
        self.assertEqual(titles(G.groomed([*small, item(4, "Big", "L · feature") + ago(71), pinned], 0, now)[0]),
                         ["Pinned", "S1", "S2", "Big"])
        self.assertEqual(titles(G.groomed([item(2, "S1", "S · bug"), item(4, "Big", "L · feature") + ago(80),
                                           item(5, "Bigger", "M · feature") + ago(100)], 0, now)[0]),
                         ["Bigger", "Big", "S1"])                                    # oldest first

    def test_pinned_first_stays_over_the_turns_and_a_3_day_item(self):
        now = datetime.datetime(2026, 10, 21, 12, 0)
        old = [f"   Queued: {(now - datetime.timedelta(hours=100)):%Y-%m-%d %H:%M}"]
        blocks = [item(1, "Old", "L · feature") + old, item(2, "Here", "M · feature", "Pinned: after the foundation.") + old,
                  item(3, "Pin", "XL · feature", "Pinned: first."), item(4, "S1", "S · feature")]
        self.assertEqual(titles(G.groomed(blocks, 0, now)[0]), ["Pin", "Old", "Here", "S1"])

    def test_pinned_first_on_top_other_pins_and_untagged_items_stay_where_they_are(self):
        blocks = [item(1, "S polish", "S · polish"), item(2, "Pinned L", "L · behaviour", "Pinned: first, until it is built."),
                  item(3, "Here", "XL · feature", "Pinned: after the foundation."), item(4, "S behaviour", "S · behaviour"),
                  ["5. **No tag.** Text."], item(6, "M feature", "M · feature")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["Pinned L", "S behaviour", "Here", "S polish", "No tag", "M feature"])

    def test_an_item_pinned_after_another_goes_right_after_it_and_keeps_its_place_when_that_one_is_gone(self):
        blocks = [item(1, "M feature", "M · feature"), item(2, "Follower", "L · behaviour", 'Pinned: right after "M feature".'),
                  item(3, "S behaviour", "S · behaviour"), item(4, "Second", "XL · docs", 'Pinned: after "M feature"'),
                  item(5, "Orphan", "XL · feature", 'Pinned: right after "Not in the list"'), item(6, "S polish", "S · polish")]
        self.assertEqual(titles(G.groomed(blocks)[0]), ["S behaviour", "S polish", "Orphan", "M feature", "Follower", "Second"])
        items = ["**M feature.** *(M · feature)* x", "**S polish.** *(S · polish)* x", "**L feature.** *(L · feature)* x"]
        self.assertEqual(G.place(items, '**New.** *(XL · polish)* x\nPinned: right after "M feature."')[0], 3)   # not at the end

    def test_each_move_is_the_fewest_items_that_moved_and_a_sorted_list_moves_nothing(self):
        blocks = [item(1, "A", "M · feature"), item(2, "B", "M · feature"), item(3, "C", "M · feature"), item(4, "D", "S · behaviour")]
        ordered, moves = G.groomed(blocks)
        self.assertEqual(moves, [("D.", 4, 1)])
        self.assertEqual(G.groomed(ordered)[1], [])

    def test_a_new_item_goes_after_the_pinned_ones_and_after_its_own_size_and_kind(self):
        items = ["**Pinned L.** *(L · behaviour)* Pinned: first.", "**Pinned S.** *(S · polish)* Pinned: first.",
                 "**M feature.** *(M · feature)* x", "**S polish.** *(S · polish)* x", "**S behaviour.** *(S · behaviour)* x"]
        place, ordered = G.place(items, "**New.** *(M · behaviour)* x")
        self.assertEqual(place, 5)                                    # not before the S items (2026-10-07's wrong place)
        self.assertEqual([o.split("**")[1] for o in ordered][3:], ["S polish.", "M feature."])
        self.assertEqual(G.place(items, "**Another.** *(S · polish)* x")[0], 5)


class Sort(unittest.TestCase):
    def setUp(self):
        self.saved = G.TURNS
        G.TURNS = os.path.join(cleanup.temp_folder(self), "queue-turns.json")
        json.dump(G.EMPTY_TURNS, open(G.TURNS, "w"))
        self.addCleanup(setattr, G, "TURNS", self.saved)

    def test_a_files_lists_sorted_in_place_each_move_said_and_a_second_sort_changes_nothing(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "WORK.md")
            open(path, "w").write(WORK)
            moved = G.sort(path, ["queue", "bugs"])
            self.assertEqual(moved, ["3 → 1 A small behaviour.", "turn S", "2 → 1 A small bug.", "turn S"])
            text = open(path).read()
            self.assertIn("1. **A small behaviour.** *(S · behaviour)* Text.\n2. **A polish.**", text)
            self.assertIn("1. **A small bug.** *(S · bug)* Text.\n2. **A big bug.**", text)
            self.assertIn("- **A question.** Should it?\n  More words.\n", text)
            self.assertEqual(G.sort(path, ["queue", "bugs"]), [])
            self.assertEqual(open(path).read(), text)

    def test_an_item_written_as_a_bullet_is_numbered_said_and_sorted_and_a_second_sort_changes_nothing(self):
        work = ("## Waiting for the maintainer\n\n- **A question.** Should it?\n  More words.\n\n## Queue (in order)\n\n"
                "1. **A feature.** *(M · feature)* Text.\n- **A bullet that runs\n  on.** *(S · behaviour)* Text.\n  More.\n"
                "* **A star.** *(L · behaviour)* Text.\n- **No end. Text.\n\n## Done\n")
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "work.md")
            open(path, "w").write(work)
            said = G.sort(path, ["queue"])
            self.assertEqual(said, ["numbered (it was a bullet): A bullet that runs on.",
                                    "numbered (it was a bullet): A star.", "1 → 2 A feature.", "turn S"])
            text = open(path).read()
            self.assertIn("## Queue (in order)\n\n1. **A bullet that runs\n   on.** *(S · behaviour)* Text.\n   More.\n"
                          "2. **A feature.** *(M · feature)* Text.\n3. **A star.** *(L · behaviour)* Text.\n- **No end. Text.\n", text)
            self.assertIn("- **A question.** Should it?\n  More words.\n", text)   # the waiting list's own; no end: left
            self.assertEqual(G.sort(path, ["queue"]), [])
            self.assertEqual(open(path).read(), text)

    def test_an_item_whose_title_never_closes_moves_with_no_crash_and_a_bullet_after_it_is_still_numbered(self):
        work = ("## Queue (in order)\n\n1. **B.** *(M · bug)* x\n2. **C.** *(M · bug)* x\n3. **No end *(S · bug)* x\n"
                "- **D.** *(S · bug)* x\n")
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "work.md")
            open(path, "w").write(work)
            said = G.sort(path, ["queue"])
            self.assertIn("numbered (it was a bullet): D.", said)
            self.assertIn("1. **No end *(S · bug)* x\n2. **D.**", open(path).read())

    def test_items_with_no_queued_line_get_it_from_git_once_one_not_committed_gets_none(self):
        def commit(d, text, when):
            open(os.path.join(d, "WORK.md"), "w").write(text)
            env = dict(os.environ, GIT_COMMITTER_DATE=when, GIT_AUTHOR_DATE=when, GIT_CONFIG_GLOBAL=os.devnull)
            for args in (["add", "WORK.md"], ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]):
                subprocess.run(["git", "-C", d, *args], check=True, env=env, capture_output=True)
        local = lambda iso: f"{datetime.datetime.fromisoformat(iso.replace('Z', '+00:00')).astimezone():%Y-%m-%d %H:%M}"
        head = "## Queue (in order)\n\n"
        old = "1. **An old one.** *(M · feature)* Text.\n   More.\n"
        wraps = "2. **A title that runs\n   on.** *(M · feature)* Text.\n"
        kept = "3. **Stamped already.** *(M · feature)* Text.\n   Queued: 2026-10-20 10:00\n"
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True)
            commit(d, head + old + "\n## Done\n", "2026-10-01T09:30:00+00:00")
            later = head + old.replace("More.", "More words.") + wraps + kept + "\n## Done\n"
            commit(d, later, "2026-10-05T12:00:00+00:00")
            path = os.path.join(d, "WORK.md")
            text = open(path).read().replace("\n## Done", "4. **Not committed.** *(M · feature)* Text.\n\n## Done")
            open(path, "w").write(text)
            said = G.sort(path, ["queue"])
            self.assertEqual(said[:2], ["stamped from git: An old one.", "stamped from git: A title that runs on."])
            text = open(path).read()
            self.assertIn(f"1. **An old one.** *(M · feature)* Text.\n   More words.\n   Queued: "
                          f"{local('2026-10-01T09:30:00+00:00')}\n", text)
            self.assertIn(f"   on.** *(M · feature)* Text.\n   Queued: {local('2026-10-05T12:00:00+00:00')}\n", text)
            self.assertIn("**Stamped already.** *(M · feature)* Text.\n   Queued: 2026-10-20 10:00\n", text)
            self.assertNotIn("**Not committed.** *(M · feature)* Text.\n   Queued", text)
            self.assertEqual(text.count("Queued:"), 3)
            self.assertFalse([s for s in G.sort(path, ["queue"]) if s.startswith("stamped")])   # once
            self.assertEqual(open(path).read().count("Queued:"), 3)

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


class Turns(unittest.TestCase):
    """groom.py as its own process, in a copy of runner/ whose state/ is a temp folder."""
    def setUp(self):
        self.d = cleanup.temp_folder(self)
        self.runner = os.path.join(self.d, "tools", "runner")
        shutil.copytree(os.path.join(TOOLS, "runner"), self.runner, ignore=shutil.ignore_patterns("__pycache__"))
        self.turns = os.path.join(self.d, "tools", "state", "queue-turns.json")
        self.work = os.path.join(self.d, "WORK.md")
        stamp = (datetime.datetime.now() - datetime.timedelta(hours=73)).strftime("%Y-%m-%d %H:%M")
        open(self.work, "w").write("## Queue (in order)\n\n1. **S one.** *(S · feature)* x\n2. **S two.** *(S · feature)* x\n"
                                   "3. **M one.** *(M · feature)* x\n4. **M two.** *(M · feature)* x\n"
                                   f"5. **Old L.** *(L · feature)* x\n   Queued: {stamp}\n"
                                   "6. **Pin.** *(M · feature)* x Pinned: first.\n\n## Done\n")

    def groom(self, *args):
        return subprocess.run([sys.executable, os.path.join(self.runner, "groom.py"), *args], capture_output=True, text=True,
                              env=dict(os.environ, HOME=self.d))

    def saved(self):
        return json.load(open(self.turns))

    def test_the_turn_survives_a_fresh_process(self):
        os.makedirs(os.path.dirname(self.turns), exist_ok=True)
        json.dump({"queue": 3}, open(self.turns, "w"))
        r = self.groom("sort", self.work, "queue")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("turn M", r.stdout)
        self.assertIn("waited 3 days: Old L. goes next", r.stdout)
        blocks = queuefile.read(open(self.work).read(), "queue")[2]
        self.assertEqual(titles(blocks), ["Pin", "Old L", "M one", "M two", "S one", "S two"])
        self.groom("turn", self.work, "queue", "Pin")                       # pinned: no change
        self.groom("turn", self.work, "queue", "Old L")                     # waited 3 days: no change
        self.groom("turn", self.work, "queue", "Not there")
        self.assertEqual(self.saved()["queue"], 3)
        self.groom("turn", self.work, "queue", "M one.")                    # the first of the turns: M, then one on
        self.assertEqual(self.saved()["queue"], 4)
        self.groom("turn", self.work, "queue", "S one")                     # M one, then S one: two on, round the six
        self.assertEqual(self.saved()["queue"], 0)

    def test_a_3_day_item_is_said_once_until_it_leaves(self):
        self.assertIn("waited 3 days: Old L. goes next", self.groom("sort", self.work, "queue").stdout)
        self.assertNotIn("waited 3 days", self.groom("sort", self.work, "queue").stdout)
        self.assertEqual(self.saved()["said"], ["WORK.md/queue: Old L."])
        open(self.work, "w").write(open(self.work).read().replace("Queued:", "Was:"))
        self.groom("sort", self.work, "queue")
        self.assertEqual(self.saved()["said"], [])

    def test_each_list_says_its_3_day_item_once_whichever_list_is_sorted_between(self):
        old = f"   Queued: {(datetime.datetime.now() - datetime.timedelta(hours=80)):%Y-%m-%d %H:%M}"
        open(self.work, "w").write("## Bugs (in order)\n\n1. **Old B.** *(M · bug)* x\n" + old + "\n\n"
                                   "## Queue (in order)\n\n1. **Old Q.** *(M · feature)* x\n" + old + "\n\n## Done\n")
        said = [self.groom("sort", self.work, lane).stdout.count("waited 3 days") for lane in ("queue", "bugs", "queue", "bugs")]
        self.assertEqual(said, [1, 1, 0, 0])
        self.assertEqual(sorted(self.saved()["said"]), ["WORK.md/bugs: Old B.", "WORK.md/queue: Old Q."])

    def test_an_untagged_or_bad_dated_item_is_no_3_day_item_and_breaks_no_sort(self):
        open(self.work, "w").write("## Queue (in order)\n\n1. **No tag.** x\n   Queued: 2026-01-01 00:00\n"
                                   "2. **Bad date.** *(S · feature)* x\n   Queued: 2026-13-40 05:03\n"
                                   "3. **Fine.** *(S · feature)* x\n\n## Done\n")
        r = self.groom("sort", self.work, "queue")
        self.assertEqual((r.returncode, r.stdout), (0, ""), r.stderr)

    def test_the_turn_line_names_the_size_that_goes_next(self):
        open(self.work, "w").write("## Queue (in order)\n\n1. **L one.** *(L · feature)* x\n2. **M one.** *(M · feature)* x\n"
                                   "3. **L two.** *(L · feature)* x\n\n## Done\n")
        self.assertEqual(self.groom("sort", self.work, "queue").stdout, "1 → 2 L one.\nturn M\n")   # slot 0 is S: none

    def test_a_missing_turn_file_starts_at_the_first_s_said_once(self):
        r = self.groom("sort", self.work, "queue")
        self.assertEqual(r.stderr, "queue turns: no state/queue-turns.json, starting at the first S\n")
        self.assertEqual(self.saved()["queue"], 0)
        self.assertEqual(self.groom("sort", self.work, "queue").stderr, "")

    def test_the_tools_work_md_has_its_own_turn(self):
        os.makedirs(os.path.dirname(self.turns), exist_ok=True)
        json.dump({"queue": 3, "tools": 0}, open(self.turns, "w"))
        os.makedirs(os.path.join(self.d, "t"))
        tools = os.path.join(self.d, "t", "work.md")
        shutil.copy(self.work, tools)
        self.groom("turn", tools, "queue", "S one")
        self.assertEqual(self.saved()["queue"], 3)
        self.assertEqual(self.saved()["tools"], 1)

    def test_a_queue_folder_has_its_own_turn_by_its_name_and_its_files_are_the_list(self):
        os.makedirs(os.path.dirname(self.turns), exist_ok=True)
        json.dump({"queue": 3, "tools": 0}, open(self.turns, "w"))
        folder = os.path.join(self.d, "q", "tools")
        os.makedirs(folder)
        for name, text in (("a.item", "**S one** *(S · bug)* x\n"), ("b.item", "**M one** *(M · bug)* x\n")):
            with open(os.path.join(folder, name), "w") as f:
                f.write(text)
        self.groom("turn", folder, "queue", "S one")
        self.assertEqual((self.saved()["queue"], self.saved()["tools"]), (3, 1))
        self.groom("turn", folder, "queue", "M one")                      # S one is still in the folder: its slot, then M one's own
        self.assertEqual(self.saved()["tools"], 3)


class Inbox(unittest.TestCase):
    def setUp(self):
        self.d = cleanup.temp_folder(self)
        self.inbox = os.path.join(self.d, "inbox")
        os.makedirs(self.inbox)
        self.work = os.path.join(self.d, "WORK.md")
        open(self.work, "w").write(WORK)

    def put(self, name, text, ago=0):
        path = os.path.join(self.inbox, name)
        open(path, "wb").write(text if isinstance(text, bytes) else text.encode())
        os.utime(path, (time.time() - ago, time.time() - ago))
        return path

    def apply(self):
        r = subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "inbox-apply.py"), self.work, self.inbox],
                           capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.err = r.stderr                                                     # to queue.log, at the runner's apply
        return r.stdout.splitlines()

    def test_only_an_item_that_begins_with_its_bold_title_reads(self):
        self.assertIsNone(queuefile.unreadable("**A title.** *(S · bug)* x"))
        self.assertIn("starts with a number", queuefile.unreadable("1. **A title.** *(S · bug)* x"))
        self.assertIn("does not begin with its bold title", queuefile.unreadable("A title. *(S · bug)* x"))
        self.assertIn("no closing **", queuefile.unreadable("**A title. *(S · bug)* x"))

    def test_an_item_whose_first_line_begins_as_a_queue_line_is_queued_its_dash_dropped(self):
        self.assertIsNone(queuefile.unreadable("- **A title.** *(S · bug)* x"))   # 2026-10-15 11:07: four refused so
        self.assertIn("does not begin with its bold title", queuefile.unreadable("- A title. *(S · bug)* x"))
        self.put("01-dash.item", "- **A dashed one.** *(S · bug)* Text.\n  Its next line.\n")
        self.assertEqual(self.apply(), ["A dashed one.\t01-dash.item"])
        text = open(self.work).read()
        self.assertRegex(text, r"## Bugs \(in order\)\n\n1\. \*\*A dashed one\.\*\* \*\(S · bug\)\* Text\.\n   Its next line\.\n"
                               r"   Queued: \d{4}-\d\d-\d\d \d\d:\d\d\n2\. \*\*A big bug\.\*\*")
        self.assertNotIn("- **A dashed one.", text)

    def test_inbox_apply_stamps_queued_once_and_keeps_an_existing_stamp(self):
        self.put("01-new.item", "**A new one.** *(S · bug)* Text.\n")
        self.put("02-old.item", "**An old one.** *(S · bug)* Text.\nQueued: 2026-10-01 09:30\n")
        self.apply()
        bugs = open(self.work).read().split("## Bugs (in order)")[1].split("## Queue")[0]
        self.assertRegex(bugs, r"\*\*A new one\.\*\* \*\(S · bug\)\* Text\.\n   Queued: \d{4}-\d\d-\d\d \d\d:\d\d\n")
        self.assertEqual(bugs.count("Queued: "), 2)
        self.assertIn("Text.\n   Queued: 2026-10-01 09:30\n", bugs)

    def test_queue_add_place_matches_the_sort_at_the_same_turn(self):
        items = ["**S one.** *(S · feature)* x", "**S two.** *(S · feature)* x", "**M one.** *(M · feature)* x",
                 "**L one.** *(L · feature)* x"]
        for turn in range(6):
            new = "**New M.** *(M · bug)* x"
            place, rest = G.place(items, new, turn)
            sorted_blocks = G.groomed([i.split("\n") for i in items + [new]], turn)[0]
            names = [G.bold(b).rstrip(".") for b in sorted_blocks]
            self.assertEqual(names[place - 1], "New M", turn)
            self.assertEqual([n for n in names if n != "New M"], [G.bold(r.split("\n")).rstrip(".") for r in rest])

    def test_a_new_item_goes_after_older_ones_with_no_stamp(self):
        hour = (datetime.datetime.now() - datetime.timedelta(hours=1)).strftime("%Y-%m-%d %H:%M")
        items = ["**Old one.** *(S · bug)* x", f"**Old two.** *(S · bug)* x\nQueued: {hour}"]
        place, _ = G.place(items, "**New.** *(S · bug)* x")
        self.assertEqual(place, 3)
        self.assertEqual(G.groomed([i.split("\n") for i in items], 0)[1], [])    # the sort keeps those two as they are

    def test_queue_add_refuses_a_numbered_item_with_why_and_writes_nothing(self):
        tools = os.path.join(self.d, "tools")
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(tools, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        f = os.path.join(self.d, "numbered.item")
        open(f, "w").write("1. **A numbered one.** *(S · bug)* Text.\n")
        r = subprocess.run([sys.executable, os.path.join(tools, "runner", "queue-add.py"), "numbered", f],
                           capture_output=True, text=True, env=dict(os.environ, HOME=self.d))
        self.assertEqual(r.returncode, 1)
        self.assertIn("not queued: its first line starts with a number; begin it with its bold title", r.stderr)
        self.assertFalse(os.path.exists(os.path.join(tools, "inbox")))

    def test_queue_insert_says_why_in_one_line_not_a_traceback(self):
        f = self.put("x.item", "1. **A numbered one.** *(S · bug)* Text.\n")
        r = subprocess.run([sys.executable, os.path.join(TOOLS, "runner", "queue-insert.py"), self.work, "1", f],
                           capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stderr.splitlines()[0][:44]), (1, "not queued: its first line starts with a num"))
        self.assertNotIn("Traceback", r.stderr)
        self.assertEqual(open(self.work).read(), WORK)

    def test_a_removal_and_an_item_from_the_same_moment_go_both_or_neither(self):
        self.put("remove-old.txt", "A feature\n")                               # 2026-10-07: dropped, its rewrite lost
        self.put("02-new.item", "1. **A feature, rewritten.** *(M · feature)* Text.\n")
        self.put("01-fine.item", "**A fine one.** *(S · bug)* Text.\n")         # held with the removal it may replace
        self.put("remove-other.txt", "A polish\n", ago=3600)                    # an hour before: another moment
        self.put("03-later.item", "**A later one.** *(S · polish)* Text.\n", ago=3600)
        self.assertEqual(self.apply(), [
            "not dropped: remove-old.txt: held: 02-new.item from the same moment was not queued",
            "dropped A polish\tremove-other.txt",
            "not queued: 01-fine.item: held: remove-old.txt from the same moment was not dropped",
            "not queued: 02-new.item: its first line starts with a number; begin it with its bold title (**...**): "
            "1. **A feature, rewritten.** *(M · feature)* Text.",
            "A later one.\t03-later.item"])
        text = open(self.work).read()
        self.assertIn("**A feature.**", text)
        self.assertNotIn("**A polish.**", text)
        self.assertNotIn("**A fine one.**", text)
        self.assertIn("**A later one.**", text)
        self.assertEqual(sorted(os.listdir(os.path.join(self.inbox, "done"))), ["01-fine.item.failed", "02-new.item.failed",
                         "remove-old.txt.failed"])
        self.assertEqual(sorted(os.listdir(self.inbox)), ["03-later.item", "done", "remove-other.txt"])   # for the runner
        self.assertEqual(self.err, "warning: queued without a Confirmed: line (the maintainer's yes to its look or "
                                   "behaviour): **A later one.** *(S · polish)* Text.\n")

    def test_a_removal_not_found_holds_its_item_and_that_items_other_removals(self):
        self.put("remove-gone.txt", "Not there\n")
        self.put("remove-polish.txt", "A polish\n")                             # what 01-x rewrites: stays with it
        self.put("01-x.item", "**X.** *(S · polish)* Text.\n")
        self.assertEqual(self.apply(), ["not dropped: remove-gone.txt: not found: Not there",
                                        "not dropped: remove-polish.txt: held: 01-x.item from the same moment was not queued",
                                        "not queued: 01-x.item: held: remove-gone.txt from the same moment was not dropped"])
        self.assertEqual(open(self.work).read(), WORK)

    def test_a_file_that_breaks_the_apply_fails_alone_and_a_start_of_two_items_says_so(self):
        self.put("remove-a.txt", "A small\n", ago=3600)                         # A small bug and A small behaviour
        self.put("remove-b.txt", "A big bug\n", ago=7200)
        self.put("01-binary.item", b"\xff\xfe")                                  # not text: before, the whole apply died
        lines = self.apply()
        self.assertEqual(lines[:2], ["not dropped: remove-a.txt: 2 items start so: A small",
                                     "dropped A big bug\tremove-b.txt"])
        self.assertRegex(lines[2], r"^not queued: 01-binary.item: UnicodeDecodeError: ")
        self.assertNotIn("A big bug", open(self.work).read())

    def test_a_held_removal_keeps_its_old_item_and_its_rewrite_is_already_queued(self):
        self.put("remove-old.txt", "A feature\n")                               # its rewrite, same title, waits on it
        self.put("01-bad.item", "**No closing. *(S · polish)* Text.\n")
        self.put("02-same.item", "**A feature.** *(M · feature)* New text.\n")
        self.assertEqual(self.apply()[2], "not queued: 02-same.item: already queued: A feature.")
        self.assertIn("**A feature.** *(M · feature)* Text.", open(self.work).read())


class Daily(unittest.TestCase):
    def setUp(self):
        self.d = cleanup.temp_folder(self)
        self.saved = (G.RECORD, G.INBOX, G.text_of, G.queuedir.ROOT, G.queuedir.save)
        G.RECORD = os.path.join(self.d, "groom.json")
        G.INBOX = {k: os.path.join(self.d, "inbox", *([k] if k == "bugs" else [])) for k in ("queue", "bugs", "waiting")}
        G.queuedir.ROOT = os.path.join(self.d, "queue")                      # the tools' queue: item files in a folder
        self.tools = os.path.join(G.queuedir.ROOT, "tools")
        os.makedirs(self.tools)
        for name, text in (("shipped-one", "**Shipped one.** *(S · polish)* x\n"), ("kept-one", "**Kept one.** *(M · feature)* x\n")):
            with open(os.path.join(self.tools, name + ".item"), "w") as f:
                f.write(text)
        self.commits = []
        G.queuedir.save = lambda message: self.commits.append(message) or True    # no git here: the message is the check
        G.main(["begin", "queues"])

    def tearDown(self):
        G.RECORD, G.INBOX, G.text_of, G.queuedir.ROOT, G.queuedir.save = self.saved

    def test_a_tools_item_proved_shipped_has_its_file_deleted_and_the_record_says_why(self):
        G.main(["drop", "tools", "Shipped", "in abc1234"])
        self.assertEqual(os.listdir(self.tools), ["kept-one.item"])                           # no inbox, no runner step
        self.assertEqual(self.commits, ["dropped: Shipped one."])
        self.assertEqual(json.load(open(G.RECORD))["dropped"], [{"list": "tools", "title": "Shipped one", "why": "in abc1234"}])
        with self.assertRaises(SystemExit):
            G.main(["drop", "tools", "Shipped", "again"])                                     # gone: nothing to drop

    def test_the_next_groom_clears_the_last_ones_questions(self):
        G.main(["ask", "tools", "Kept", "maybe in abc1234"])
        G.main(["begin", "tools"])
        self.assertEqual([json.load(open(G.RECORD))[k] for k in ("dropped", "asks")], [[], []])

    def test_a_scope_begins_afresh_without_wiping_the_others_and_its_summary_counts_only_its_own(self):
        G.main(["ask", "tools", "Kept", "maybe in abc1234"])
        G.text_of = lambda lane: WORK
        G.main(["drop", "bugs", "A big", "v1.90.1 fixed it"])
        G.main(["begin", "queues"])                                             # the tools' question stays
        self.assertEqual(json.load(open(G.RECORD))["asks"], [{"list": "tools", "title": "Kept one", "why": "maybe in abc1234"}])
        self.assertEqual(json.load(open(G.RECORD))["dropped"], [])
        G.main(["drop", "bugs", "A big", "v1.90.1 fixed it"])
        self.assertEqual(G.summary("tools"), "0 dropped · 1 asked: Kept one (tools: maybe in abc1234)")
        self.assertEqual(G.summary("queues"), "1 dropped: A big bug (bugs: v1.90.1 fixed it) · 0 asked")
        with self.assertRaises(SystemExit):
            G.main(["begin"])

    def test_pr_watch_items_leave_through_the_runners_inboxes_and_questions_are_kept_for_the_maintainer(self):
        G.text_of = lambda lane: WORK
        G.main(["drop", "bugs", "A big", "v1.90.1 fixed it"])
        G.main(["drop", "waiting", "Another", "answered on 10-06"])
        G.main(["ask", "queue", "A polish", "maybe in v1.89.0"])
        self.assertEqual(open(os.path.join(G.INBOX["bugs"], "remove-groom-a-big-bug.txt")).read(), "A big bug\n")
        self.assertEqual(open(os.path.join(G.INBOX["waiting"], "remove-groom-another-question.txt")).read(), "Another question\n")
        self.assertEqual(G.summary("queues"), "2 dropped: A big bug (bugs: v1.90.1 fixed it); Another question (waiting: answered on 10-06)"
                                      " · 1 asked: A polish (queue: maybe in v1.89.0)")
        with self.assertRaises(SystemExit):
            G.main(["drop", "queue", "Not there", "x"])

    def test_two_drops_whose_titles_start_alike_for_40_letters_leave_two_files(self):
        a, b = "merged.test_merged.Merged.test_a_branch_another fails", "merged.test_merged.Merged.test_a_branch_deleted fails"
        G.text_of = lambda lane: WORK.replace("A big bug", a).replace("A small bug", b)    # 2026-10-08: the second wrote over the first
        G.main(["drop", "bugs", a, "fixed"])
        G.main(["drop", "bugs", b, "fixed"])
        G.main(["drop", "bugs", a, "fixed again"])                              # the same title again: no third file
        files = sorted(os.listdir(G.INBOX["bugs"]))
        self.assertEqual(files, ["remove-groom-merged-test-merged-merged-test-a-branch-2.txt",
                                 "remove-groom-merged-test-merged-merged-test-a-branch.txt"])
        self.assertEqual([open(os.path.join(G.INBOX["bugs"], f)).read() for f in files], [b + "\n", a + "\n"])
        os.remove(os.path.join(G.INBOX["bugs"], files[1]))                     # a applied, b still waits at -2
        G.main(["drop", "bugs", b, "fixed again"])                              # b again: kept at -2, not a new file
        self.assertEqual(os.listdir(G.INBOX["bugs"]), [files[0]])


if __name__ == "__main__":
    unittest.main()
