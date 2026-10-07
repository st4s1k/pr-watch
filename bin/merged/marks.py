"""What you did to a merged PR's card, <state_dir>/merged/marks.json, so a restart keeps it:

    {"<repo name>#<number>": {"mergedAt": when it merged (the mark goes with it),
                              "removed": when × took it off the page,
                              "deleted": when Delete remote branch deleted its branch,
                              "refused": what GitHub answered when it refused to}}

Written by the dashboard, one writer at a time; the watcher's check drops the marks of PRs merged long ago."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from merged import read  # noqa: E402

KEPT_AT_LEAST = 30 * 86400                             # a mark outlives a shorter merged_keep: one made longer later
                                                       # does not bring back what × removed


def path(state_dir):
    return os.path.join(state_dir, read.FOLDER, "marks.json")


def of(state_dir):
    """{"<repo>#<number>": its marks}."""
    return files.read_tables(path(state_dir))


def mark(state_dir, key, merged_at, **changes):
    """One PR's marks changed (a value None: that mark goes), under the file's lock. Returns them."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        marks = {name: value for name, value in dict(data.get(key) or {}, mergedAt=merged_at, **changes).items()
                 if value is not None}
        data[key] = marks
        files.write_json(where, data)
    return marks


def remove(state_dir, key, merged_at, at):
    """× on its card: off the page from now on, also after a restart."""
    return mark(state_dir, key, merged_at, removed=at)


def prune(state_dir, now, seconds):
    """The marks of PRs merged before what any page could still show go (the check's turn). Returns their keys."""
    edge = now - timedelta(seconds=max(seconds, KEPT_AT_LEAST))
    old = [key for key, marks in of(state_dir).items() if not read.merged_at(marks) or read.merged_at(marks) < edge]
    return files.drop_keys(path(state_dir), old)
