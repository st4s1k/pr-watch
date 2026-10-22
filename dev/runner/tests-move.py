#!/usr/bin/python3
"""tests-move.py [<WORK.md>]: the tests job's items in WORK.md's Bugs move to the tests runner's queue, once (the
maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner"). WORK.md is origin/main's unless a file is named.

Its items are "<test> fails on vX" with "Found by the tests job" in them, and "<test> passes every time." with "Flaky:":
each is added as it is (its Queued line too) with queue-add.py --lane tests, then dropped from the Bugs by a removal in
inbox/bugs/ that the bug runner applies at its next look (remove + add, not a copy). A real bug stays. Prints
"moved N test items from Bugs"; one queue-add.py refused stays in the Bugs, said on its own line."""
import os
import re
import subprocess
import sys
import tempfile

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(T, "runner"))
import groom  # noqa: E402
import paths  # noqa: E402
import queuefile  # noqa: E402
import records  # noqa: E402


def is_test_item(text):
    title = queuefile.title(queuefile.block_of(text))
    return ((" fails on v" in title and "Found by the tests job" in text)
            or (title.endswith("passes every time.") and "Flaky:" in text))


def tests_items(work):
    """The text of each tests job item in the Bugs, its number off."""
    if queuefile.MARK["bugs"] not in work:
        return []
    texts = (re.sub(r"^\d+\. ", "", "\n".join(b).strip()) for b in queuefile.read(work, "bugs")[2])
    return [t for t in texts if is_test_item(" ".join(t.split()))]


def main():
    work = open(sys.argv[1]).read() if sys.argv[1:] else subprocess.run(
        ["git", "-C", paths.REPO, "show", "origin/main:WORK.md"], capture_output=True, text=True, check=True).stdout
    moved = 0
    with tempfile.TemporaryDirectory() as tmp:
        for text in tests_items(work):
            title = queuefile.title(queuefile.block_of(text))
            name = "moved-" + records.slug(title)           # no "flaky-" start: queue-add.py would park it
            src = os.path.join(tmp, name + ".item")
            with open(src, "w") as f:
                f.write(text + "\n")
            ran = subprocess.run([sys.executable, os.path.join(T, "runner", "queue-add.py"), name, src, "--lane", "tests",
                                  "--force"], capture_output=True, text=True)
            if ran.returncode != 0:
                print(f"not moved: {title}: {(ran.stderr or ran.stdout).strip().splitlines()[-1:]}")
                continue
            groom.removal(groom.INBOX["bugs"], title)
            moved += 1
    print(f"moved {moved} test items from Bugs")


if __name__ == "__main__":
    main()
