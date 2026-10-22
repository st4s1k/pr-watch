#!/usr/bin/python3
"""A story's session sees its PRs' state (bin/storystatus.py's prs-status.txt) with every message it gets, added by
code, so it never answers from an old picture and is never asked to check. A message PR Watch sends it
(bin/reviews/storyfooter.py) carries the lines under it; a prompt the maintainer types there gets them from a
UserPromptSubmit hook in its launch settings (devhands.with_status()): `storyfooter.py <file>` prints them as the
hook's added context. No extra turn. A session of no story, or a story with no file, gets nothing added.

Why: the maintainer, 2026-10-19, after typing "check the review sessions again" into a story's session to learn its
PRs' state: "I want the impl session to get notified if something meaningful, important to it changes in My PRs".
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews.api import story_footer as footer  # noqa: E402

if __name__ == "__main__":
    print(footer(sys.argv[1]) if len(sys.argv) > 1 else "")
