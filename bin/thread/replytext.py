"""A reply on a finding as its My PRs card shows it (dashboard/threadcard.py): its text cut into parts that read as
written, each drawn by the page (dashboard/ui/thread/): a paragraph keeps its lines, a list its items, a code fence is
a code block, and a diff (a ```diff fence, a fence or a run of lines that starts as a diff does, or the one the reply
command took as a file) is one line, "staged diff · 2 files, +6 −0", that opens to it.

    [{"kind": "text", "text"}, {"kind": "list", "items": [text, …], "start": its first number, or None: bullets},
     {"kind": "code", "text"}, {"kind": "diff", "line", "text"}]"""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

DIFF, STAGED = "diff", "staged diff"                   # a diff's first word: the review's, your session's
FENCE = re.compile(r"\s*(`{3,}|~{3,})\s*([\w+-]*)")   # opens a code block, with its language
ITEM = re.compile(r"\s*(?:[-*+]|(\d+)[.)])\s+(.*)")    # a list item: "- a", "* a", "1. a"
DIFF_START = "diff --git "
HUNK = re.compile(r"@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@")   # a hunk and how many old and new lines it has
HEADER = re.compile(r"(?:diff --git |index |--- |\+\+\+ |new file mode|deleted file mode|similarity index|"
                    r"rename (?:from|to) |old mode|new mode|Binary files|\\)")   # a file's lines between hunks


def parts(text, diff="", label=DIFF):
    """The parts of a reply, in order, then the diff it came with (its own file), if any."""
    lines, found, at = str(text or "").replace("\r\n", "\n").split("\n"), [], 0
    while at < len(lines):
        if not lines[at].strip():
            at += 1
            continue
        read = next((reader for starts, reader in READERS if starts(lines, at)), paragraph)
        part, at = read(lines, at, label)
        found.append(part)
    if str(diff or "").strip():
        found.append(diff_part(str(diff).replace("\r\n", "\n").strip("\n").split("\n"), label))
    return found


def starts_fence(lines, at):
    return bool(FENCE.match(lines[at]))


def starts_diff(lines, at):
    """True for a line a diff starts with: its "diff --git", a hunk's "@@", or a file's "--- " then "+++ "."""
    line = lines[at]
    return line.startswith(DIFF_START) or bool(HUNK.match(line)) or \
        line.startswith("--- ") and at + 1 < len(lines) and lines[at + 1].startswith("+++ ")


def starts_list(lines, at):
    return bool(ITEM.match(lines[at]))


def fenced(lines, at, label):
    """The code block opened at `at` (a diff in it is a diff), to its closing fence or the end, and the line after."""
    mark, language = FENCE.match(lines[at]).groups()                   # type: ignore[union-attr]
    close = re.compile(re.escape(mark) + re.escape(mark[0]) + r"*\s*")
    end = next((one for one in range(at + 1, len(lines)) if close.fullmatch(lines[one].strip())), len(lines))
    body = lines[at + 1:end]
    first = next((one for one, line in enumerate(body) if line.strip()), None)
    is_diff = language == "diff" or first is not None and starts_diff(body, first)
    return (diff_part(body, label) if is_diff else {"kind": "code", "text": "\n".join(body).strip("\n")}), end + 1


def pasted_diff(lines, at, label):
    """A diff pasted with no fence, and the line after it."""
    end = max(walk(lines, at)[0], at + 1)
    return diff_part(lines[at:end], label), end


def listed(lines, at, label):
    """The list that starts at `at` (an item's indented lines go on with it), and the line after it."""
    items, start = [], ITEM.match(lines[at]).group(1)                  # type: ignore[union-attr]
    while at < len(lines):
        item = ITEM.match(lines[at])
        if item:
            items.append(item.group(2))
        elif lines[at].strip() and lines[at][:1].isspace():
            items[-1] += "\n" + lines[at].strip()
        else:
            break
        at += 1
    return {"kind": "list", "items": items, "start": int(start) if start else None}, at


# What starts a part and what reads it, in this order; any other line starts a paragraph.
READERS = ((starts_fence, fenced), (starts_diff, pasted_diff), (starts_list, listed))


def paragraph(lines, at, label):
    """The lines from `at` to a blank one or one that starts another part, and the line after them."""
    end = next((one for one in range(at + 1, len(lines))
                if not lines[one].strip() or any(starts(lines, one) for starts, _ in READERS)), len(lines))
    return {"kind": "text", "text": "\n".join(lines[at:end])}, end


def walk(lines, at=0):
    """The diff that starts at `at`: (the line after it, its files, lines added, lines removed). Each hunk runs as
    long as its @@ header says; between hunks only a file's header lines go on."""
    files = heads = added = removed = old = new = 0
    while at < len(lines):
        line = lines[at]
        if old > 0 or new > 0:                           # in a hunk: a blank line is context that lost its space
            if line.startswith("+"):
                new, added = new - 1, added + 1
            elif line.startswith("-"):
                old, removed = old - 1, removed + 1
            elif not line or line.startswith(" "):
                old, new = old - 1, new - 1
            elif not line.startswith("\\"):
                break
        elif HUNK.match(line):
            old, new = (1 if size is None else int(size) for size in HUNK.match(line).groups())   # type: ignore[union-attr]
        elif HEADER.match(line):
            files, heads = files + line.startswith(DIFF_START), heads + line.startswith("+++ ")
        else:
            break
        at += 1
    return at, files or heads, added, removed


def diff_part(lines, label):
    """The part a diff is: its one line, and its text without the blank lines after it."""
    while lines and not lines[-1].strip():
        lines = lines[:-1]
    return {"kind": "diff", "line": diff_line(lines, label), "text": "\n".join(lines)}


def diff_line(lines, label):
    """"staged diff · 2 files, +6 −0": its files (a "diff --git" line each, else a "+++ " one) and lines, hunk by
    hunk; a diff with no hunk header (bare +/- lines) counts each line by its sign and says only those."""
    files = added = removed = 0
    if any(HUNK.match(line) for line in lines):
        at = 0
        while at < len(lines):                           # what is no diff's between them is skipped
            end, more_files, more_added, more_removed = walk(lines, at)
            files, added, removed = files + more_files, added + more_added, removed + more_removed
            at = max(end, at + 1)
    else:
        added, removed = (sum(line.startswith(sign) for line in lines) for sign in "+-")
    named = f"{files} file{'' if files == 1 else 's'}, " if files else ""
    return f"{label} · {named}+{added} −{removed}"
