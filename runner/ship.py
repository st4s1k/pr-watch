"""Applies a queue item's docs at push time, in a worktree:
    ship.py <worktree> [--changelog FILE] [--remove "Item title."] [--in-progress TEXT]
--changelog  inserts FILE's section at the top of CHANGELOG.md (after the intro); refuses, writing nothing, when the
             section or CHANGELOG.md's release sections have a line that is not a tagged bullet (ReleaseNotes test),
             or the section has a sentence over 25 words (writingcheck.py)
--remove     drops the queue item whose bold title is exactly that, and renumbers the queue; refuses, writing nothing,
             when the item names a mockup and the build has no side-by-side picture in tests/looks/ (lookcheck.py)
--in-progress replaces the body of "## In progress" with TEXT"""
import re
import sys

import lookcheck
import writingcheck


def queue_items(work):
    start = work.index('## Queue (in order)')
    end = work.index('## Later (parked, not in the queue)')
    sec = work[start:end]
    first = re.search(r'^\d+\. ', sec, re.M).start()
    head, body = sec[:first], sec[first:].rstrip('\n')
    items, cur, col = [], None, 3
    for line in body.split('\n'):
        m = re.match(r'^(\d+)\. (.*)$', line)
        if m:
            col = len(m.group(1)) + 2
            cur = [m.group(2)]
            items.append(cur)
        else:
            lead = len(line) - len(line.lstrip(' '))
            cur.append(line[min(col, lead):])
    return start, end, head, items


def item_text(work, title):
    """The queue item whose bold title is exactly that, its lines as one text ('' when it is not there)."""
    items = queue_items(work)[3]
    return next(('\n'.join(i) for i in items if i[0].startswith(f'**{title}**')), '')


def render(items):
    out = []
    for n, blk in enumerate(items, 1):
        ind = ' ' * (len(str(n)) + 2)
        out.append(f'{n}. {blk[0]}')
        out += [ind + l if l else l for l in blk[1:]]
    return '\n'.join(out) + '\n\n'


TAGGED = re.compile(r'[-*] \*\*(Added|Changed|Fixed)\*\* ')
FORMAT = """ship.py: under its "### <title>" a changelog section has only bullets that start with a tag, and their
wrapped lines indented (the rule of tests/test_update.py ReleaseNotes; What's new shows the tag, release.sh bumps a
minor on Added). For example:

### The review line, in one place
- **Added** A "Review line" panel above Repos: the review running now, then the PRs in the order they
  start, each with why it is there.
- **Fixed** A PR in line kept no way to move up.

Not allowed: a plain paragraph, a bullet without a tag, a "#### " heading. These lines break it:
  """


def untagged(text, everywhere=True):
    """The lines that break the rule: in a bare section (everywhere), or under "## Unreleased" and "## vX.Y.Z"."""
    found, release = [], everywhere
    for line in text.splitlines():
        if line.startswith('## '):
            release = everywhere or bool(re.match(r'## (Unreleased|v\d+\.\d+\.\d+)\b', line))
        elif release and line.strip() and not line[:1].isspace() and not line.startswith('### ') \
                and not TAGGED.match(line):
            found.append(line)
    return found


def main():
    wt, args = sys.argv[1], sys.argv[2:]
    opts = dict(zip(args[::2], args[1::2]))
    refused = []
    if '--remove' in opts:                              # a look item without its side-by-side picture
        refused.append(lookcheck.refusal(wt, item_text(open(f'{wt}/WORK.md').read(), opts['--remove'])))
    if '--changelog' in opts:
        section = open(opts['--changelog']).read().strip()
        bad = untagged(section)
        refused.append(FORMAT + '\n  '.join(bad) if bad else None)
        refused.append(writingcheck.refusal(wt, opts['--changelog']))   # a sentence over 25 words (writing-std)
    refused = [r for r in refused if r]
    if refused:                                         # all at once, so one fix and one rerun
        sys.exit('\n\n'.join(refused))
    if '--changelog' in opts:
        path = f'{wt}/CHANGELOG.md'
        text = open(path).read()
        at = text.index('\n## ') + 1
        if '--dated' in opts:                           # before releases: one "## <date> · <title>" per change
            text = text[:at] + section + '\n\n' + text[at:]
        else:                                          # releases: "### <title>" under "## Unreleased"
            section = re.sub(r'^## Unreleased\s*\n+', '', section)
            section = re.sub(r'^## (?:\d{4}-\d\d-\d\d · )?', '### ', section, count=1)
            if not text[at:].startswith('## Unreleased\n'):
                text = text[:at] + '## Unreleased\n\n' + text[at:]
            at = text.index('## Unreleased\n', at) + len('## Unreleased\n\n')
            text = text[:at] + section + '\n\n' + text[at:]
        bad = untagged(text, everywhere=False)              # also lines written into CHANGELOG.md by hand
        if bad:
            sys.exit(FORMAT + '\n  '.join(bad) + '\n(already in CHANGELOG.md: fix them there; nothing was written)')
        open(path, 'w').write(text)
    if '--remove' in opts or '--in-progress' in opts:
        path = f'{wt}/WORK.md'
        work = open(path).read()
        if '--remove' in opts:
            start, end, head, items = queue_items(work)
            keep = [i for i in items if not i[0].startswith(f"**{opts['--remove']}**")]
            assert len(keep) == len(items) - 1, f"item not found: {opts['--remove']}"
            work = work[:start] + head + render(keep) + work[end:]
        if '--in-progress' in opts:
            work = re.sub(r'(## In progress\n\n).*?(\n\*\*Live install state|\n## )',
                          lambda m: m.group(1) + opts['--in-progress'].strip() + '\n' + m.group(2), work, count=1, flags=re.S)
        open(path, 'w').write(work)


main()
