"""Release notes are written to the writing-std skill. The maintainer, 2026-10-08: "release notes should use
writing-std skill". ship.py runs the build's own skills/writing-std/check.py on the section a build session wrote. It
refuses the section while a sentence is over 25 words. Past sections are not checked."""
import os
import subprocess
import sys

CHECK = 'skills/writing-std/check.py'                   # in the build's folder, so the build's own rules
RULES = """ship.py: write the changelog section to the writing-std skill (skills/writing-std/SKILL.md). Its first
bullet says what changes for the user, or "Nothing changes for you" for a test-only or internal fix. Keep one idea
per sentence, at most 25 words. Write commands, settings, files and versions exactly, in backticks. For example:

### Fixed a failing test of approving again after the lock
- **Fixed** Nothing changes for you, only a test. `test_an_approval_the_lock_dropped_…` failed since v1.92.0
  because it mistook the lock's removal (`DISMISS`) for the approval. It now tells them apart.

"""


def refusal(wt, section_file):
    """What ship.py says when the section breaks the writing-std check, or None when it passes."""
    check = os.path.join(wt, CHECK)
    if not os.path.isfile(check):
        return RULES + f'{check} is missing, so the section cannot be checked. Build on origin/main, which has it.'
    run = subprocess.run([sys.executable, check, section_file], capture_output=True, text=True)
    if run.returncode == 0:
        return None
    long = run.returncode == 1 and not run.stderr           # a crash exits 1 too, but writes to stderr
    said = 'Split these sentences:' if long else f'{CHECK} failed (exit {run.returncode}):'
    return RULES + said + '\n  ' + '\n  '.join((run.stdout + run.stderr).strip().splitlines())
