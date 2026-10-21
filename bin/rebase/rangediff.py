"""What git range-diff says about a rebase: whether the PR's own patches stayed the same, and in which files they
changed. compare() runs it with the caller's git, merges() asks it of a range it skips; read() only reads its
output."""
from __future__ import annotations

import re
from typing import Callable, List, Optional, Tuple

Git = Callable[..., Tuple[int, str, str]]              # (code, output, error) of one git command: git(where, *args)
ROW = re.compile(r"^ {0,3}(\d+|-):\s+(\S+)\s+([=!<>])\s")  # "1:  acb08b9 ! 1:  0e95312 subject": one commit's pair
SECTION = re.compile(r"^ ## (.+) ##$")                    # a patch's file inside a pair: " ## app.txt ##"
PAIRED = "--creation-factor=100"                       # each commit paired with its old self, however much it changed


def compare(git: Git, where: str, old_base: str, old_head: str, new_base: str,
            new_head: str) -> Tuple[Optional[bool], List[str]]:
    """(same, files) of a rebase from old_base..old_head to new_base..new_head, `git` being (code, out, err) of one
    git command in `where`. A rebase keeps its commits: each one is paired with its old self (PAIRED), however much
    its patch moved."""
    code, out, _ = git(where, "range-diff", "--no-color", PAIRED, f"{old_base}..{old_head}",
                       f"{new_base}..{new_head}")
    if code:
        return None, []
    # a commit of the old range that the new base already holds (itself, or merged under another sha) is no change
    cherry = git(where, "cherry", new_base, old_head, old_base)
    kept = [line[2:] for line in cherry[1].splitlines() if line.startswith("+ ")] if not cherry[0] else None
    touched = set()
    for base, head in ((old_base, old_head), (new_base, new_head)):
        listed = git(where, "diff", "--name-only", "--no-renames", base, head)
        touched.update(listed[1].splitlines() if not listed[0] else ())
    return read(out, touched, kept)


def merges(git: Git, where: str, base: str, head: str) -> Optional[bool]:
    """True when base..head holds a merge commit (it can hold any edit, and range-diff skips it), None when git
    cannot tell."""
    code, out, _ = git(where, "rev-list", "--merges", f"{base}..{head}")
    return None if code else bool(out.strip())


def path(section, touched):
    """The PR's file a section or a hunk names, or None: "a.txt (new)" is a.txt, "old.txt => new.txt" is new.txt,
    "a.txt: <a line of its code>" (range-diff's hunk) is a.txt; a name the PR does not touch is none of its files
    (a line of code that looks like a section)."""
    name = re.sub(r" \((new|deleted|mode change [^)]*)\)$", "", section).split(" => ")[-1]
    if name in touched:
        return name
    return next((file for file in sorted(touched, key=len, reverse=True) if name.startswith(file + ": ")), None)


def read(out, touched, kept=None):
    """(same, files): same is True when every commit's patch is unchanged, False when one changed, None when the
    output has no commit to compare; files are the files of `touched` (the PR's own) whose patches changed, in order.
    `kept`: shas of the old commits the new base does not hold (None: not known); one only the old side lists (`<`)
    that is not among them is not a change."""
    rows, files, changed, current = [], [], False, None
    for line in out.splitlines():
        row = ROW.match(line)
        if row:
            skipped = row.group(3) == "<" and kept is not None and \
                not any(sha.startswith(row.group(2)) for sha in kept)
            if not skipped:
                rows.append(row.group(3))
            changed, current = row.group(3) == "!", None
            continue
        if not changed or not line.startswith("    "):
            continue
        body = line[4:]
        if body.startswith("@@"):                        # range-diff's own hunk: it names where it starts
            current = path(body[2:].strip(), touched) if body[2:].strip() else current
            continue
        marker, inner = body[:1], body[1:]
        section = SECTION.match(inner)
        if section:                                      # a line of code that looks like one keeps the file it is in
            current = path(section.group(1), touched) or current
        if marker in "+-" and current and current not in files:
            files.append(current)
    if not rows:
        return None, []
    return all(mark == "=" for mark in rows), files
