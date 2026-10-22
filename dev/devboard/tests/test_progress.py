"""/progress outside the dev board: devboard/progress.mjs runs the board's own read (hooks/reader/) with node and prints
its lines, or with --json what the board draws; it remembers the time of the look unless --peek; board/progress.py
hands its arguments to it, for the progress skill. A temp copy of the tools, a temp HOME, a made-up claude and tmux
first on PATH: nothing real is read or changed.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
NODE = shutil.which("node")
WORK = """# Tools queue

## Queue (in order)

1. **First tool item.** *(S · bug)* Its words.
2. **Second tool item.** *(M · feature)* Its words.

## Waiting for the maintainer

- **A parked one.** *(S · polish)* Why.

## Done
"""
LOG = "2026-10-07 09:00 start: The next item\n2026-10-07 09:20 stopping: the suite failed twice\n"


def write(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)
    os.chmod(path, mode)


@unittest.skipUnless(NODE, "no node on PATH")
class Progress(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.d, True)
        self.t = os.path.join(self.d, "tools")
        shutil.copytree(os.path.join(TOOLS, "devboard", "hooks"), os.path.join(self.t, "devboard", "hooks"))
        shutil.copy(os.path.join(TOOLS, "devboard", "progress.mjs"), os.path.join(self.t, "devboard", "progress.mjs"))
        os.makedirs(os.path.join(self.t, "board"))
        shutil.copy(os.path.join(TOOLS, "board", "progress.py"), os.path.join(self.t, "board", "progress.py"))
        os.makedirs(os.path.join(self.t, "runner"))
        shutil.copy(os.path.join(TOOLS, "runner", "ts.sh"), os.path.join(self.t, "runner", "ts.sh"))   # find_node
        write(os.path.join(self.t, "work.md"), WORK)
        write(os.path.join(self.t, "state", "queue.log"), LOG)
        self.bin = os.path.join(self.d, "bin")
        write(os.path.join(self.bin, "claude"), "#!/bin/bash\necho '[]'\n", 0o755)      # no real claude in a test
        write(os.path.join(self.bin, "tmux"), "#!/bin/bash\nexit 1\n", 0o755)           # no runner's tmux session
        self.env = dict(os.environ, HOME=os.path.join(self.d, "home"), PATH=self.bin + ":" + os.environ.get("PATH", ""))

    def run_(self, *argv):
        r = subprocess.run(list(argv), capture_output=True, text=True, env=self.env, timeout=120)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def mjs(self, *args):
        return self.run_(NODE, "--no-warnings", os.path.join(self.t, "devboard", "progress.mjs"), *args)

    def test_json_is_what_the_board_draws_and_peek_leaves_the_last_look(self):
        data = json.loads(self.mjs("--peek", "--json"))
        self.assertEqual([i["title"] for i in data["tools"]["queue"]["next"]], ["First tool item", "Second tool item"])
        self.assertEqual(data["tools"]["waiting"], ["A parked one"])
        self.assertIn("runner", data)
        self.assertIn("stuck", data)
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".progress-seen")))

    def test_the_queue_follows_the_item_files_of_dev_queue(self):
        for name, text in (("a", "**Big one.** *(L · feature)* Text.\n"), ("b", "**Small one.** *(S · bug)* Text.\n"),
                           ("c", "**Pinned one.** *(M · feature)* Pinned: first.\n")):
            write(os.path.join(self.t, "queue", "app", name + ".item"), text)
        data = json.loads(self.mjs("--peek", "--json"))
        self.assertEqual([i["title"] for i in data["queue"]["next"]],      # the log's "The next item" is being built: first
                         ["The next item", "Pinned one", "Small one", "Big one"])
        self.assertEqual(data["queue"]["count"], 4)

    def test_the_lines_say_it_and_the_look_is_remembered(self):
        lines = self.mjs("--since", "2026-10-07T08:00").splitlines()
        self.assertTrue(lines[0].startswith("PR Watch dev · "), lines[0])
        self.assertEqual([l for l in lines if l.startswith("Released")], [])     # nothing released: no such section
        tools = [l for l in lines if l.startswith("  Tools   ")]                # its state is this Mac's ps: not made up
        self.assertEqual(len(tools), 1)
        self.assertIn('  1. Parked tools item "A parked one": Why.', lines)
        self.assertTrue(os.path.exists(os.path.join(self.t, "state", ".progress-seen")))

    def test_another_log_is_read_when_given(self):
        other = os.path.join(self.d, "other.log")
        write(other, "2026-10-07 10:00   released v9.9.9\n")
        data = json.loads(self.mjs("--peek", "--json", "--log", other, "--since", "2026-10-07T09:00"))
        self.assertEqual([r["tag"] for r in data["released"]], ["v9.9.9"])

    def test_help_or_a_typo_says_how_and_reads_nothing(self):
        for args in (["--help"], ["--peak"], ["stray"]):
            r = subprocess.run([NODE, "--no-warnings", os.path.join(self.t, "devboard", "progress.mjs"), *args],
                               capture_output=True, text=True, env=self.env, timeout=60)
            self.assertEqual((r.returncode, r.stdout), (2, ""))
            self.assertTrue(r.stderr.startswith("usage: node progress.mjs"), r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".progress-seen")))

    def test_progress_py_hands_its_arguments_to_progress_mjs(self):
        args = os.path.join(self.d, "args")
        write(os.path.join(self.bin, "node"), '#!/bin/bash\n[ "$1" = -p ] && { echo strip; exit 0; }\n'   # it runs .ts files
              'printf "%s\\n" "$@" > "' + args + '"\necho said\n', 0o755)
        out = self.run_("/usr/bin/python3", os.path.join(self.t, "board", "progress.py"), "--peek", "--json")
        self.assertEqual(out, "said\n")
        with open(args) as f:
            said = f.read().splitlines()
        self.assertEqual(said,
                         ["--no-warnings", os.path.join(self.t, "devboard", "progress.mjs"), "--peek", "--json"])

    def test_progress_py_with_no_node_says_what_to_do(self):
        write(os.path.join(self.t, "runner", "ts.sh"), "find_node() { return 1; }\n")    # no node that runs .ts files
        r = subprocess.run(["/usr/bin/python3", os.path.join(self.t, "board", "progress.py")],
                           capture_output=True, text=True, env=self.env, timeout=60)
        self.assertEqual((r.returncode, r.stdout), (1, ""))
        self.assertEqual(r.stderr, "progress.py: no node 22.18 or newer found. Install one (brew install node), "
                                   "then run progress.py again.\n")


if __name__ == "__main__":
    unittest.main()
