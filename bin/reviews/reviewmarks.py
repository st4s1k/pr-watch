"""The PRs' marks, a repo's review state file <state_dir>/review/<repo>.json: {PR number: {"head", "at", "ready",
"dropped", ...}}, as bin/watch-prs.py mark writes them at a pass's end. Read here for the cards, and changed here at
one head under the lock watch-prs.py marks with: after your Approve (dashboard/approvepress.py), and when a lock an
end-pass left on comes off later (bin/passapproval.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core.files import locked, read_json, write_json  # noqa: E402


def path(state_dir, name):
    return os.path.join(state_dir, "review", f"{name}.json")


def read(state_dir, name):
    """{PR number (str): its mark}; {} while the file does not read."""
    return {number: mark for number, mark in read_json(path(state_dir, name)).items() if isinstance(mark, dict)}


def change_at(state_dir, name, number, head, change):
    """Calls change(mark) on the PR's mark and saves it, while that mark is still at `head`: True when it did. A mark
    made again meanwhile at another head, or none, is left as it is, and so is a file that cannot be written (a full
    disk): what was done on GitHub stands, the card shows the mark as it was."""
    file = path(state_dir, name)
    if not os.path.isfile(file):
        return False
    try:
        with locked(file):
            marks = read_json(file)
            mark = marks.get(str(number))
            if not isinstance(mark, dict) or mark.get("head") != head:
                return False
            change(mark)
            write_json(file, marks)
            return True
    except OSError:
        return False
