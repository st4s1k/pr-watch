"""Where your session's fix is: the folder or the diff its reply names (bin/threadreply.py), checked as the reply is
sent, so the review that reads the fix before the push (bin/localreview.py) reads only that and never guesses.

A reply with --diff carries the fix itself. One with --folder <path> names its folder; one with neither that says fixed
(or staged) names the folder the command runs in. Your session's word that it fixed a teammate's comment
(bin/commentreport.py) names it the same way, the folder it runs in with neither: its word is fixed. That folder must
hold the fix: a clone or worktree of the PR's repo, holding the head the fix is on, with the PR's branch checked out, or
its copy of that branch moved off that head (localreview.check()). Else the reply is refused at once in your session,
with WHERE, and nothing reaches the review: the session that made the fix knows where it is. A reply that names no fix
(a question, a "your call") needs no folder.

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
EMPTY = "the diff is empty: stage the change first, or leave --diff out"
FIXED = re.compile(r"(?<!not )(?<!n't )(?<!never )(?<!yet )(?<!be )\b(fixed|staged)\b", re.I)   # not "isn't fixed"
SENTENCE = re.compile(r"[^.!?\n]+[.!?]*")


def says_fixed(text):
    """True when a sentence of a reply says it fixed something, not asks it ("Can f1 be fixed later?"): its fix needs a
    place."""
    return any(FIXED.search(part) and not part.rstrip().endswith("?") for part in SENTENCE.findall(text or ""))


def place(config, repo_name, review, text, diff=None, folder=None, here=None):
    """(the folder kept with the reply, "" for none; why it is refused, "" when it is not) of your session's reply about
    findings of the PR's private review `review`: fixed()'s, the folder it runs in only for a reply that says fixed."""
    return fixed(config, repo_name, review, diff, folder, here if says_fixed(text) else None)


def fixed(config, repo_name, review, diff=None, folder=None, here=None, head_name=localreview.REVIEWED):
    """(the folder kept with the word, "" for none; why it is refused, "" when it is not) of a fix your session says it
    made. review: {"head", "branch"}, the head the fix is on and the PR's branch (the private review's record), that
    head called head_name in the refusal; diff: the diff it sent (None: none); folder: its --folder (None: none); here:
    the folder the command runs in (None: run from code, not from a folder)."""
    if diff is not None:
        return "", ""                                     # the diff carries the fix
    named = folder if folder is not None else here
    if not named:
        return "", ""
    top, _, why = localreview.check(config, os.path.abspath(os.path.expanduser(named)), repo_name, review, head_name)
    return (top, "") if top else ("", f"{why}. {WHERE}")


def split(args):
    """(the arguments without "--diff <file>" and "--folder <path>", that file, that folder: None for one not given);
    None when both are given or one has no value: a fix has one place."""
    args, diff_file = split_option(args, "--diff")
    args, folder = split_option(args, "--folder")
    return None if "" in (diff_file, folder) or None not in (diff_file, folder) else (args, diff_file, folder)


def split_option(args, name):
    """(the arguments without "<name> <value>", that value: None without one, "" when it is not given)."""
    if name not in args:
        return args, None
    at = args.index(name)
    return args[:at] + args[at + 2:], (args[at + 1:at + 2] or [""])[0]


def diff_named(path):
    """The diff in the file a command's --diff names (None: none named); one that does not read ends the command."""
    if path is None:
        return None
    diff = read_diff(path)
    if diff is None:
        print(f"the diff does not read: {path}")
        sys.exit(1)
    return diff


def empty(diff):
    """True for a diff sent with nothing in it: refused with EMPTY."""
    return diff is not None and not diff.strip()


def read_diff(path):
    """The diff in `path` ("-": stdin), or None when it does not read."""
    try:
        if path == "-":                                  # bytes: a diff of a file in another encoding still reads
            return sys.stdin.buffer.read().decode("utf-8", "replace")
        with open(path, encoding="utf-8", errors="replace") as source:
            return source.read()
    except OSError:
        return None
