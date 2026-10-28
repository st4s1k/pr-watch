#!/usr/bin/python3
"""A PR Watch session says what it does and what it waits for, as one line kept for its card:

    pr-watch-ctl.sh now <KEY or repo pr> "<doing>" [--waits "<what>" --on "<who>"]   the session's line
    pr-watch-ctl.sh now <KEY or repo pr> --clear                                      the line goes

The key is the ticket (ABC-12) or the PR (its repo and number). One line per ticket or PR: a new one replaces the old,
with its time. A wait names what and who together. Set it whenever a turn ends with work still going or waiting on
something: another session, a run, a push, an answer, a lock. The Stop hook of the session's launch (bin/devsession/nowhook.py)
sends a turn back once that ends with background runs going and no line set. Prints what was kept; a wait with only
one of --waits and --on, or no words: exit 2 and why.

Why: the maintainer, 2026-10-19, on a session whose own window said "waits for Fixing #108's build to finish" and the
page said nothing: "this isn't obvious in UI", then "should be a generalized fix".
"""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from devsession.api import nowlines  # noqa: E402
from core import caller, clock, home  # noqa: E402
from health import api as health  # noqa: E402

FLAGS = ("--waits", "--on", "--clear")


def parse(args):
    """(key, doing, waits, on, clear) of the words after `now`, or None when they are not a line."""
    words, options, rest = [], {}, list(args)
    while rest:
        word = rest.pop(0)
        if word == "--clear":
            options[word] = True
        elif word in FLAGS:
            if not rest:
                return None
            options[word] = rest.pop(0).strip()
        else:
            words.append(word)
    clear, waits, who = options.get("--clear"), options.get("--waits", ""), options.get("--on", "")
    number = len(words) > 1 and words[1].isdigit()
    key = f"{words[0]}#{words[1]}" if number else (words[0] if words else "")
    doing = " ".join(words[2 if number else 1:]).strip()
    if not key or bool(waits) != bool(who) or (clear and (doing or waits)) or (not clear and not doing):
        return None
    return key, doing, waits, who, bool(clear)


def run(state_dir, args, session, at):
    """(exit code, what to print) for the words after `now`. session: the Claude session that runs it, or None."""
    found = parse(args)
    if not found:
        return 2, __doc__
    key, doing, waits, who, clear = found
    if clear:
        nowlines.drop(state_dir, key)
        return 0, f"{key}: line cleared"
    nowlines.keep(state_dir, key, {"doing": doing, "waits": waits, "on": who, "at": at, "session": session})
    return 0, f"{key}: {doing}" + (f"; waits for {waits} ({who})" if waits else "")


def main():
    clearing = "--clear" in sys.argv[1:]                   # a clear needs no session: its lookup (ps, session list) is slow under load
    code, text = run(home.state_dir(), sys.argv[1:], None if clearing else caller.session_id(health), clock.now())
    print(text)
    sys.exit(code)


if __name__ == "__main__":
    main()
