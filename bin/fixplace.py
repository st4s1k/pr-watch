"""Where your session's fix is: the folder or the diff its reply names (bin/threadreply.py), checked as the reply is
sent, so the review that reads the fix before the push (bin/localreview.py) reads only that and never guesses.

A reply with --diff carries the fix itself. One with --folder <path> names its folder; one with neither that says
fixed (or staged) names the folder the command runs in. That folder must hold the fix: a clone or worktree of the PR's
repo, holding the head reviewed, with the PR's branch checked out, or its copy of that branch moved off that head
(localreview.check()). Else the reply is refused at once in your session, with WHERE, and nothing reaches the review:
the session that made the fix knows where it is. A reply that names no fix (a question, a "your call") needs no folder.

Why: "The review cannot find your session's local fix" came 6 times from 2026-10-08 to 2026-10-12, each time from a
new place the review's guesses did not reach: another branch, a scratch clone, a worktree the session made, a diff
only. The maintainer asked for "the real cause and a real fix"."""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import localreview  # noqa: E402

WHERE = "Say where the fix is: --folder <your worktree> or --diff <file>"
FIXED = re.compile(r"(?<!not )(?<!n't )(?<!never )(?<!yet )(?<!be )\b(fixed|staged)\b", re.I)   # not "isn't fixed"
SENTENCE = re.compile(r"[^.!?\n]+[.!?]*")


def says_fixed(text):
    """True when a sentence of a reply says it fixed something, not asks it ("Can f1 be fixed later?"): its fix needs a
    place."""
    return any(FIXED.search(part) and not part.rstrip().endswith("?") for part in SENTENCE.findall(text or ""))


def place(config, repo_name, review, text, diff=None, folder=None, here=None):
    """(the folder kept with the reply, "" for none; why it is refused, "" when it is not) of your session's reply about
    findings of the PR's private review `review`. diff: the diff it sent (None: none); folder: its --folder (None:
    none); here: the folder the command runs in (None: run from code, not from a folder)."""
    if diff is not None:
        return "", ""                                     # the diff carries the fix
    named = folder if folder is not None else (here if says_fixed(text) else None)
    if not named:
        return "", ""
    top, _, why = localreview.check(config, os.path.abspath(os.path.expanduser(named)), repo_name, review)
    return (top, "") if top else ("", f"{why}. {WHERE}")
