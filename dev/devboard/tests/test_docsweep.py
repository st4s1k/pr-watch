"""The daily docs sweep's items (runner/docsweep.py): a release that renamed a button queues one S · docs item for the
page that still names it, through the real queue-add.py; the pictures of that page listed for re-shooting at their
size; one item per page, its drifts bundled; a page of the tools (dev/) through their inbox; a page whose sweep item
still waits is left; nothing queued when nothing drifted; begin starts from the release the last sweep saw. The session
around it: test_docsday.py and runner/ts/tests/docsweep.test.mjs. Everything in temp folders (a copy of runner/, a
made-up clone and build folder), never the live inbox, state/ or WORK.md.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import glob
import json
import os
import shutil
import struct
import subprocess
import tempfile
import unittest
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))

WORK = """# Work

## Waiting for the maintainer

What waits.

{waiting}
## Bugs (in order)

1. **A bug.** *(S · bug)* Text.

## Queue (in order)

1. **A polish.** *(S · polish)* Text.
2. **A feature.** *(M · feature)* Text.
{more}
## Later
"""
CARDS = ("# Cards\n\nPress **Check** to look again.\n\n![The cards](cards.png)\n\n<img src=\"cards-open.png\" width=\"400\">\n"
         "\n![Gone](gone.png) and `![a ticket's file](attachment/content/123)`\n")
CARDS_PAGE = "docs/using/cards/README.md"


def png(width, height):
    """A real PNG of that size, one grey pixel row after row."""
    chunk = lambda kind, data: (struct.pack(">I", len(data)) + kind + data
                                + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff))
    rows = b"".join(b"\x00" + b"\x80" * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def put(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb" if isinstance(data, bytes) else "w") as f:
        f.write(data)


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, "-c", "user.name=t", "-c", "user.email=t@t", *args], capture_output=True,
                          text=True, check=True).stdout.strip()


def repo(folder, files):
    for name, data in files.items():
        put(os.path.join(folder, name), data)
    git(folder, "init", "-q", "-b", "main")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "-m", "start")


class Sweep(unittest.TestCase):
    def setUp(self):
        self.d = os.path.realpath(tempfile.mkdtemp())
        self.t = os.path.join(self.d, "tools")
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.t, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        put(os.path.join(self.t, "work.md"), "# Tools queue\n\n## Queue (in order)\n\n1. **A tools item.** *(S · bug)* x\n")
        put(os.path.join(self.t, "state", "queue.log"), "")
        self.repo = os.path.join(self.d, "pr-watch")
        repo(self.repo, {"README.md": "# PR Watch\n\n![The dashboard](docs/using/dashboard.png)\n",
                         CARDS_PAGE: CARDS, "docs/using/cards/cards.png": png(40, 20),
                         "docs/using/cards/cards-open.png": png(30, 12), "docs/using/dashboard.png": png(64, 32),
                         "dev/devboard/README.md": "# The dev board\n\n![The board](board.png)\n",
                         "dev/devboard/board.png": png(20, 10)})
        git(self.repo, "tag", "v1.3.1")
        self.work = os.path.join(self.d, "pr-watch-work")
        self.queued_in_work("")
        self.env = dict(os.environ, HOME=self.d, PR_WATCH_REPO=self.repo, PR_WATCH_WORK=self.work)

    def tearDown(self):
        shutil.rmtree(self.d)

    def queued_in_work(self, more, waiting=""):        # the build folder's WORK.md, as queue-add.py reads it
        dev = os.path.join(self.work, "dev")
        shutil.rmtree(dev, ignore_errors=True)
        repo(dev, {"WORK.md": WORK.format(more=more, waiting=waiting)})

    def sweep(self, *args):
        r = subprocess.run(["/usr/bin/python3", os.path.join(self.t, "runner", "docsweep.py"), *args], env=self.env,
                           capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout.strip()

    def items(self, folder="inbox"):
        found = {}
        for path in sorted(glob.glob(os.path.join(self.t, folder, "*.item"))):
            with open(path) as f:
                found[os.path.basename(path)] = f.read()
        return found

    def record(self):
        with open(os.path.join(self.t, "state", "docsweep.json")) as f:
            return json.load(f)

    def test_a_release_that_renamed_a_button_queues_one_item_for_the_page_that_names_it(self):
        self.sweep("begin")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.assertEqual(self.sweep("queue"), f"1 queued: {CARDS_PAGE}")
        [(name, text)] = self.items().items()
        self.assertEqual(name, "03-docs-sweep.item")                                   # after the polish and the feature, by the rule
        self.assertTrue(text.startswith(f"**Docs sweep: {CARDS_PAGE}.** *(S · docs)*\n"), text)
        self.assertIn(f"\n- {CARDS_PAGE}\n  - It still says Press Check; it is Check now since v1.3.1.\n", text)
        self.assertIn('Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically', text)
        self.assertEqual(self.record()["queued"], [CARDS_PAGE])
        self.assertEqual(git(self.repo, "status", "--short"), "")                      # no page changed

    def test_a_picture_of_a_changed_page_is_listed_for_re_shooting_at_its_size(self):
        self.sweep("begin")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.sweep("queue")
        [text] = self.items().values()
        self.assertIn("- Re-shoot docs/using/cards/cards.png: with docs/development/make-screenshots.sh (themes.png: "
                      "make-theme-preview.sh), at its size (40 × 20 px), never by hand.\n", text)
        self.assertIn("- Re-shoot docs/using/cards/cards-open.png: with docs/development/make-screenshots.sh "
                      "(themes.png: make-theme-preview.sh), at its size (30 × 12 px), never by hand.\n", text)
        self.assertNotIn("dashboard.png", text)                                        # another page's
        self.assertNotIn("gone.png", text)                                             # no such file
        self.assertNotIn("attachment", text)                                           # no picture: a link in code

    def test_one_item_per_lane_one_bullet_per_page_its_drifts_bundled_and_a_picture_named_by_the_session_kept(self):
        self.sweep("begin")
        self.sweep("drift", "README.md", "Check", "Check now", "v1.3.1")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.sweep("drift", "README.md", "five tabs", "six tabs", "v1.3.0")
        self.assertEqual(self.sweep("queue"), f"2 queued: README.md, {CARDS_PAGE}")
        [text] = self.items().values()
        self.assertTrue(text.startswith(f"**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"), text)
        self.assertIn("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n"
                      "  - It still says five tabs; it is six tabs since v1.3.0.\n  - Re-shoot docs/using/dashboard.png: with", text)
        self.assertIn(f"\n- {CARDS_PAGE}\n  - It still says Press Check;", text)
        self.assertEqual(text.count("Confirmed: the maintainer, 2026-10-13"), 1)

    def test_a_picture_alone_queues_its_page_with_the_release_its_look_changed_in(self):
        self.sweep("begin")
        self.sweep("picture", "README.md", "docs/using/dashboard.png", "v1.3.1")
        self.sweep("queue")
        [text] = self.items().values()
        self.assertTrue(text.startswith("**Docs sweep: README.md.** *(S · docs)*\n"))
        self.assertIn("  - Re-shoot docs/using/dashboard.png, its look changed in v1.3.1: with", text)

    def test_over_four_pages_the_item_is_an_m(self):
        self.sweep("begin")
        for n in range(5):
            self.sweep("drift", f"docs/p{n}.md", "old", "new", "v1.3.1")
        self.sweep("queue")
        [text] = self.items().values()
        self.assertTrue(text.startswith("**Docs sweep: docs/p0.md, docs/p1.md, docs/p2.md, docs/p3.md, docs/p4.md.** "
                                        "*(M · docs)*\n"), text)

    def test_new_pages_fold_into_the_sweep_item_that_waits_in_the_queue(self):
        old = ("**Docs sweep: README.md.** *(S · docs)*\nThe docs sweep of 2026-10-19 found these pages no longer match "
               "the app.\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n"
               "Change only what drifted; the page's other words stay.\nConfirmed: the maintainer, 2026-10-13: \"dont forget a docs sweep periodically to keep \"\n"
               "Confirmed: the maintainer, 2026-10-20: \"fold them\"\n")
        self.queued_in_work("3. " + old.replace("\n", "\n   ", old.count("\n") - 1))
        self.sweep("begin")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.sweep("drift", "README.md", "other", "new", "v1.3.1")                    # waits already: left
        self.assertEqual(self.sweep("queue"), f"1 queued: {CARDS_PAGE} · 1 already queued: README.md")
        names = sorted(self.items())
        [removal] = glob.glob(os.path.join(self.t, "inbox", "remove-*.txt"))
        with open(removal) as f:
            self.assertEqual(f.read(), "Docs sweep: README.md\n")
        [text] = self.items().values()
        self.assertTrue(text.startswith(f"**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"), text)
        self.assertIn("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n", text)
        self.assertNotIn("it is new since", text)
        self.assertIn(f"\n- {CARDS_PAGE}\n  - It still says Press Check;", text)
        self.assertIn('"fold them"', text)                                             # a maintainer line stays
        self.assertEqual(text.count("Confirmed: the maintainer, 2026-10-13"), 1)

    def test_new_pages_fold_into_a_sweep_item_that_waits_in_the_inbox_and_its_file_goes(self):
        self.sweep("begin")
        self.sweep("drift", "README.md", "Check", "Check now", "v1.3.1")
        self.sweep("queue")
        [first] = self.items()
        self.sweep("begin")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.assertEqual(self.sweep("queue"), f"1 queued: {CARDS_PAGE}")
        self.assertEqual(glob.glob(os.path.join(self.t, "inbox", "remove-*.txt")), [])
        [text] = self.items().values()
        self.assertTrue(text.startswith(f"**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"), text)
        self.assertIn("\n- README.md\n  - It still says Check;", text)

    def test_a_pending_old_style_item_folds_too(self):
        put(os.path.join(self.t, "inbox", "02-docs-readme-md.item"),
            "**README.md still says Check; it is Check now since v1.3.1.** *(S · docs)*\nThe docs sweep of 2026-10-19 "
            "found README.md no longer matches the app.\n- It still says Check; it is Check now since v1.3.1.\n"
            "Change only what drifted; the page's other words stay.\nConfirmed: the maintainer, 2026-10-13: \"x\"\n")
        self.sweep("begin")
        self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
        self.sweep("queue")
        [text] = self.items().values()
        self.assertTrue(text.startswith(f"**Docs sweep: README.md, {CARDS_PAGE}.**"), text)
        self.assertIn("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n", text)

    def test_the_tools_sweep_item_in_work_md_folds_through_the_tools_inbox(self):
        put(os.path.join(self.t, "work.md"), "# Tools queue\n\n## Queue (in order)\n\n1. **Docs sweep: dev/devboard/README.md."
            "** *(S · docs)*\n   - dev/devboard/README.md\n     - It still says the Gate box; it is the Gate room since v1.3.1.\n")
        self.sweep("begin")
        self.sweep("drift", "dev/runner/README.md", "a", "b", "v1.3.1")
        self.sweep("queue")
        [removal] = glob.glob(os.path.join(self.t, "inbox", "tools", "remove-*.txt"))
        with open(removal) as f:
            self.assertEqual(f.read(), "Docs sweep: dev/devboard/README.md\n")
        [(name, text)] = self.items(os.path.join("inbox", "tools")).items()
        self.assertEqual(name, "99-docs-sweep.item")
        self.assertTrue(text.startswith("**Docs sweep: dev/devboard/README.md, dev/runner/README.md.**"), text)
        self.assertIn("the Gate room", text)

    def test_a_page_of_the_tools_goes_to_their_inbox(self):
        self.sweep("begin")
        self.sweep("drift", "dev/devboard/README.md", "the Gate box", "the Gate room", "v1.3.1")
        self.sweep("queue")
        self.assertEqual(self.items(), {})
        [(name, text)] = self.items(os.path.join("inbox", "tools")).items()
        self.assertEqual(name, "99-docs-sweep.item")
        self.assertTrue(text.startswith("**Docs sweep: dev/devboard/README.md.** *(S · docs)*\n"))
        self.assertIn("- Re-shoot dev/devboard/board.png: with dev/pictures/shoot.py, at its size (20 × 10 px), never "
                      "by hand.\n", text)

    def test_a_page_whose_sweep_item_still_waits_is_left(self):
        queued = f"**{CARDS_PAGE} still says Press Check; it is Check now since v1.3.1.** *(S · docs)* x\n"
        for where in ("queue", "waiting", "inbox"):
            self.queued_in_work(f"3. {queued}" if where == "queue" else "", f"- {queued}" if where == "waiting" else "")
            if where == "inbox":
                put(os.path.join(self.t, "inbox", "02-docs-cards.item"), queued)
            self.sweep("begin")
            self.sweep("drift", CARDS_PAGE, "Press Check", "Check now", "v1.3.1")
            self.assertEqual(self.sweep("queue"), f"0 queued · 1 already queued: {CARDS_PAGE}", where)
            self.assertEqual(list(self.items()), ["02-docs-cards.item"] if where == "inbox" else [], where)

    def test_a_tools_page_whose_sweep_item_waits_in_work_md_is_left(self):
        put(os.path.join(self.t, "work.md"), "# Tools queue\n\n## Queue (in order)\n\n1. **dev/devboard/README.md "
            "still says the Gate box; it is the Gate room since v1.3.1.** *(S · docs)* x\n")
        self.sweep("begin")
        self.sweep("drift", "dev/devboard/README.md", "the Gate box", "the Gate room", "v1.3.1")
        self.assertEqual(self.sweep("queue"), "0 queued · 1 already queued: dev/devboard/README.md")

    def test_paths_written_from_here_or_in_full_are_tidied(self):
        self.sweep("begin")
        self.sweep("drift", "./dev/devboard/README.md", "the Gate box", "the Gate room", "v1.3.1")
        self.sweep("picture", f"{self.repo}/README.md", "./docs/using/dashboard.png", "v1.3.1")
        self.sweep("drift", "README.md", "Check", "Check now", "v1.3.1")
        self.assertEqual(self.sweep("queue"), "2 queued: dev/devboard/README.md, README.md")
        self.assertEqual(list(self.items(os.path.join("inbox", "tools"))), ["99-docs-sweep.item"])
        [readme] = self.items().values()
        self.assertEqual(readme.count("Re-shoot docs/using/dashboard.png"), 1)

    def test_notes_written_at_once_are_all_kept(self):
        self.sweep("begin")
        runs = [subprocess.Popen(["/usr/bin/python3", os.path.join(self.t, "runner", "docsweep.py"), "drift", f"docs/p{n}.md",
                                  "old", "new", "v1.3.1"], env=self.env, stdout=subprocess.DEVNULL) for n in range(8)]
        self.assertEqual([r.wait() for r in runs], [0] * 8)
        self.assertEqual(sorted(d["page"] for d in self.record()["drifts"]), [f"docs/p{n}.md" for n in range(8)])

    def test_nothing_queued_when_nothing_drifted(self):
        self.sweep("begin")
        self.assertEqual(self.sweep("queue"), "nothing drifted")
        self.assertEqual(self.items(), {})
        self.assertEqual(self.record()["queued"], [])

    def test_begin_starts_from_the_release_the_last_sweep_saw(self):
        self.assertEqual(json.loads(self.sweep("begin")), {"from": "", "upto": "v1.3.1"})
        self.sweep("queue")
        put(os.path.join(self.repo, "CHANGELOG.md"), "## v1.4.0\n")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "v1.4.0")
        git(self.repo, "tag", "v1.4.0")
        self.assertEqual(json.loads(self.sweep("begin")), {"from": "v1.3.1", "upto": "v1.4.0"})
        self.assertEqual(self.record()["drifts"], [])                                 # afresh

    def test_after_a_sweep_that_did_not_finish_the_next_starts_from_the_same_release(self):
        self.sweep("begin")
        self.sweep("queue")
        git(self.repo, "commit", "-q", "--allow-empty", "-m", "v1.4.0")
        git(self.repo, "tag", "v1.4.0")
        self.assertEqual(json.loads(self.sweep("begin")), {"from": "v1.3.1", "upto": "v1.4.0"})
        self.sweep("queue", "--unfinished")                                            # cut by the usage limit
        git(self.repo, "commit", "-q", "--allow-empty", "-m", "v1.4.1")
        git(self.repo, "tag", "v1.4.1")
        self.assertEqual(json.loads(self.sweep("begin")), {"from": "v1.3.1", "upto": "v1.4.1"})
        self.sweep("queue")
        self.assertEqual(json.loads(self.sweep("begin"))["from"], "v1.4.1")


if __name__ == "__main__":
    unittest.main()
