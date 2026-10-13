"""nextline.py: WORK.md's "## In progress" has one line per runner: "Next: <item>" (the feature runner's) and
"Next bug: <item>" (the bug runner's). ship.py --in-progress sets only the line of the runner that ships; the other
line and the rest stay. On 2026-10-08 a bug runner's ship replaced the whole section and the feature runner's line
went with it. Which runner: its build folder, ../pr-watch-work/bugs for the bug runner, any other for the feature runner.
When the two runners' ships meet, workmd-merge.py takes each line from the side that changed it (merge)."""
import os
import re

BUGS = 'bugs'                                       # the bug runner's build folder (pr-watch-work/bugs)
FEATURE, BUG = 'Next:', 'Next bug:'                 # in this order in the section
END = re.compile(r'## |\*\*Live install state')     # what follows the section's lines


def label(wt):
    """The line this build folder's runner owns."""
    return BUG if os.path.basename(os.path.abspath(wt)) == BUGS else FEATURE


def owns(line, own):
    return line == own or line.startswith(own + ' ')


def line_of(text, own):
    """The runner's line in TEXT, None when it has none."""
    return next((line for line in text.split('\n') if owns(line, own)), None)


def set_next(work, wt, text):
    """WORK.md with the runner's own line set to "<label> <text>"; a label already in TEXT is not doubled."""
    own = label(wt)
    item = re.sub(r'^Next( bug)?:\s*', '', ' '.join(text.split()))   # one line
    return put(work, own, f'{own} {item}'.rstrip())


def put(work, own, line):
    """WORK.md with OWN's line in "## In progress" set to LINE. With no such line, it is added in its place: the
    feature line first, the bug line after it. No "## In progress": as it was."""
    lines = work.split('\n')
    if '## In progress' not in lines:
        return work
    start = lines.index('## In progress') + 1
    end = next((i for i in range(start, len(lines)) if END.match(lines[i])), len(lines))
    found = [i for i in range(start, end) if owns(lines[i], own)]
    if found:
        lines[found[0]] = line
        return '\n'.join(lines)
    at = start
    while at < end and not lines[at].strip():        # past the blank line under the heading
        at += 1
    if own == BUG and at < end and owns(lines[at], FEATURE):
        at += 1
    lines.insert(at, line)
    if at + 1 < len(lines) and lines[at + 1].strip() and not owns(lines[at + 1], BUG):
        lines.insert(at + 1, '')                     # a blank line before what follows: the install state, a heading
    if at == start:
        lines.insert(at, '')                         # a blank line under the heading
    return '\n'.join(lines)


def merge(base, ours, theirs):
    """The "## In progress" section both sides changed: each runner's line from the side that changed it, the rest
    from the side that changed it. None when both changed the same line or the rest, or a line went: git merge-file
    settles it then."""
    if None in (base, ours, theirs):
        return None
    rest = [[l for l in s.split('\n') if l.strip() and not owns(l, FEATURE) and not owns(l, BUG)]
            for s in (base, ours, theirs)]
    if rest[1] != rest[2] and rest[0] not in rest[1:]:
        return None
    out = theirs if rest[1] == rest[0] else ours
    for own in (FEATURE, BUG):
        b, o, t = (line_of(s, own) for s in (base, ours, theirs))
        if b != o != t != b:                         # both changed this line
            return None
        pick = o if o != b else t
        if pick is None and line_of(out, own) is None:   # no side has it
            continue
        if pick is None:
            return None
        out = put(out, own, pick)
    return out
