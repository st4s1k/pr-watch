#!/usr/bin/python3
"""Applies a queue item's docs at push time, in a worktree:
    ship.py <worktree> [--changelog FILE] [--remove "Item title."] [--in-progress TEXT]
--changelog  inserts FILE's section at the top of CHANGELOG.md (after the intro); refuses, writing nothing, when the
             section or CHANGELOG.md's release sections have a line that is not a tagged bullet (ReleaseNotes test),
             or the section has a sentence over 25 words (writingcheck.py)
--remove     drops the item whose bold title is exactly that, from the Bugs, the Queue or Waiting for the maintainer,
             and renumbers that list (queuefile.remove; on 2026-10-08 a bug runner's item was in the Bugs, not read
             here); a title in the tests runner's queue, dev/tests-work.md, is taken from there, else from WORK.md;
             refuses, writing nothing, when no item has that title in either, or when the item names a mockup and the
             build has no side-by-side picture in tests/looks/, unless the item says "Nothing visible yet"
             (lookcheck.py)
--in-progress sets only this runner's own line of "## In progress" to TEXT: "Next bug: TEXT" from ../pr-watch-work/bugs (the
             bug runner's build folder), "Next: TEXT" from any other; the other line and the rest stay (nextline.py)
Each run refuses, writing nothing, a build that adds `cursor: pointer` under dashboard/ (dashboard/vendor/ aside), and
names its lines: a plain control has the arrow, as in a Mac app (handcheck.py); and a build whose tests/looks/ picture
shows a real word (a team's ticket key, a listed word, a login or name from PR Watch's authors.json), naming the word
and its half (namecheck.py)"""
import os
import re
import sys

import handcheck
import lookcheck
import namecheck
import nextline
import queuefile
import writingcheck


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
    refused = [handcheck.refusal(wt), namecheck.refusal(wt)]   # the hand cursor, copied from a mockup; real names
    work = open(f'{wt}/WORK.md').read() if '--remove' in opts or '--in-progress' in opts else None
    tests, tests_path = None, f'{wt}/dev/tests-work.md'   # the tests runner's queue: its items are not in WORK.md
    if '--remove' in opts:
        title = opts['--remove']
        if os.path.exists(tests_path) and queuefile.find(open(tests_path).read(), title, exact=True):
            tests = open(tests_path).read()      # the tests runner's own file first: a copy left in the Bugs goes by removal
        item = queuefile.find(work if tests is None else tests, title, exact=True)
        refused.append(lookcheck.refusal(wt, item))     # a look item without its side-by-side picture
        try:
            if tests is None:
                work = queuefile.remove(work, [title], exact=True)
            else:
                tests = queuefile.remove(tests, [title], exact=True)
        except queuefile.NotApplied as e:               # no item, or more than one, has that title
            refused.append(f'ship.py --remove: {e} (in WORK.md\'s Bugs, Queue and Waiting, or dev/tests-work.md\'s Queue); '
                           'nothing was written')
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
    if tests is not None:
        open(tests_path, 'w').write(tests)
    if work is not None:
        if '--in-progress' in opts:
            work = nextline.set_next(work, wt, opts['--in-progress'])
        open(f'{wt}/WORK.md', 'w').write(work)


main()
