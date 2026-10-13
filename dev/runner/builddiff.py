"""What a build adds or changes, not committed yet: ship.py runs just before the item's one commit. Not the branch
since origin/main: an item is built on the one before while that one is tested (buildloop.ts). lookcheck.py asks
which files, handcheck.py which lines."""
import os
import re
import subprocess

HUNK = re.compile(r"@@ -\d+(?:,\d+)? \+(\d+)")             # where a part of the diff starts in the new file


def git(wt, *args):
    """git's output in the worktree, or "" when it fails (no commit yet: no diff)."""
    run = subprocess.run(["git", "--literal-pathspecs", "-c", "core.quotePath=false", "-C", wt, *args],
                         capture_output=True, text=True, errors="replace")   # a name with * or [ is just a name
    return run.stdout if run.returncode == 0 else ""


def names(text):
    return [name for name in text.split("\0") if name]


def new_files(wt, *paths):
    """The files the build adds, not in git yet."""
    return names(git(wt, "ls-files", "-z", "--others", "--exclude-standard", "--", *paths))


def changed(wt):
    """The files the build adds or changes, staged or not."""
    return set(new_files(wt)) | set(names(git(wt, "diff", "-z", "--name-only", "HEAD")))


def lines(text):
    """Split as git counts lines: on a newline only, not on a form feed."""
    return text[:-1].split("\n") if text.endswith("\n") else text.split("\n") if text else []


def text_lines(path):
    """A new file's lines; none for a picture, a font or a file gone since."""
    try:
        with open(path, "rb") as source:
            data = source.read()
    except OSError:
        return []
    return [] if b"\0" in data else lines(data.decode("utf-8", "replace"))


def new_lines(wt, name):
    """The lines a changed file gains, by number. One file at a time, so no header to read: a git setting can change
    its names (diff.noprefix, diff.mnemonicPrefix)."""
    found, number, in_part = [], 0, False
    for line in lines(git(wt, "diff", "-U0", "--no-color", "--no-ext-diff", "--no-renames", "HEAD", "--", name)):
        start = HUNK.match(line)
        if start:
            number, in_part = int(start.group(1)), True
        elif in_part and line.startswith("+"):          # not the header's "+++ b/<name>": it comes before
            found.append((name, number, line[1:]))
            number += 1
    return found


def added(wt, *paths):
    """Each line the build adds under these paths, as (file, line number, text): every line of a new file, the new
    lines of a changed one."""
    found = [(name, number, text) for name in new_files(wt, *paths)
             for number, text in enumerate(text_lines(os.path.join(wt, name)), 1)]
    for name in names(git(wt, "diff", "-z", "--name-only", "--no-renames", "--diff-filter=AM", "HEAD", "--",
                          *paths)):                     # added (staged) or changed; a moved file is added
        found += new_lines(wt, name)
    return found
