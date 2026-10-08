#!/usr/bin/python3
"""The one command both sides of a finding's thread answer with (bin/thread/): the Claude session on your PR's branch,
and the session of its private review.

    threadreply.py <repo> <pr> <finding id>[,<id>…]|all "<text>" [--diff <file>]
    pr-watch-ctl.sh reply …                       the same, as the messages pr-watch sends to your session say it

A diff goes as a file (--diff -: from stdin, as in `git diff --staged | … --diff -`), never in the text: it is kept
beside the text, given to the other side with it, and its card shows it as one line, "staged diff · 2 files, +6 −0",
that opens to it.

Run in a window pr-watch started (PR_WATCH_BACKGROUND: its review sessions), it is the review's answer and goes to
your session; anywhere else it is your session's and goes to the review, named on the card by the session that ran
it (bin/caller.py), never by the one PR Watch told, and the review's answer goes back to that session
(bin/threadsender.py). Either way it is kept under each finding it names, shown on the PR's My PRs card, and given at
once (bin/threadcarry.py, in a process of its own), not at the timer's next turn. Its ids: findings of the PR's
private review, also one a pass has since recorded fixed (its answer about it still goes); "all": every open one. Exit
1 and why when the PR or an id is not known, or the diff does not read or is empty.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import caller  # noqa: E402
import devtell  # noqa: E402
import findingwords  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import threadcarry  # noqa: E402
from thread import api as thread  # noqa: E402

GOES = {thread.REVIEW: "sent to {other}: pr-watch brings it to the Claude session on the PR's branch",
        thread.YOU: "sent to the review: pr-watch types it into its window, and brings its answer here"}


def ids_in(review, part):
    """The ids of a private review's "findings" or of its "fixed" (the earlier ones a pass recorded fixed)."""
    return [str(item.get("id")) for item in (review or {}).get(part) or [] if isinstance(item, dict)]


def ids_of(review, said):
    """The finding ids `said` names ("f1,f3", or "all": the open ones), or None with an unknown one. A fixed one is
    known: a pass may record it fixed before the review answers your session's message about it."""
    known = ids_in(review, "findings") + ids_in(review, "fixed")
    if said == "all":
        return [str(item.get("id")) for item in findingwords.open_findings(review)] or None
    named = [one.strip() for one in said.split(",") if one.strip()]
    return named if named and all(one in known for one in named) else None


def split_diff(args):
    """(the arguments without "--diff <file>", that file: None without one, "" when it is not named)."""
    if "--diff" not in args:
        return args, None
    at = args.index("--diff")
    return args[:at] + args[at + 2:], (args[at + 1:at + 2] or [""])[0]


def read_diff(path):
    """The diff in `path` ("-": stdin), or None when it does not read."""
    try:
        if path == "-":                                  # bytes: a diff of a file in another encoding still reads
            return sys.stdin.buffer.read().decode("utf-8", "replace")
        with open(path, encoding="utf-8", errors="replace") as source:
            return source.read()
    except OSError:
        return None


def named(config, repo_name, number, session):
    """Your side's name under its reply: the session it came from, else the one pr-watch tells about the PR."""
    if session:
        return session.get("name") or devtell.UNNAMED
    return devtell.who(config, repo_name, number)


def reply(config, repo_name, number, said, text, sender, now=None, diff=None, session=None):
    """Keeps the message, with its diff (None: none came), and starts its run: (exit code, what to print). session:
    the Claude session that ran the command ({"session", "name", …}: caller.who()), None from a terminal: the session
    pr-watch tells about the PR is named for it. The review's answer keeps the session of the reply it answers
    (thread.asker()): it goes back there."""
    review = selfreview.read(config, repo_name, number)
    ids = ids_of(review, said)
    if not review:
        return 1, f"{repo_name} #{number}: no private review of it is recorded"
    if ids is None:
        known, fixed = ", ".join(ids_in(review, "findings")), ", ".join(ids_in(review, "fixed"))
        return 1, (f"{repo_name} #{number}: no finding {said}; its findings: {known or 'none'}"
                   + (f"; fixed: {fixed}" if fixed else ""))
    if not text.strip():
        return 1, "say something: the text is empty"
    if diff is not None and not diff.strip():
        return 1, "the diff is empty: stage the change first, or leave --diff out"
    to = thread.YOU if sender == thread.REVIEW else thread.REVIEW
    asker = thread.asker(thread.of(config["state_dir"], repo_name, number), ids) if sender == thread.REVIEW else None
    who = "review" if sender == thread.REVIEW else named(config, repo_name, number, session)
    thread.say(config["state_dir"], repo_name, number, sender, to, ids, text, now or prwatch.clock(), who=who,
               diff=diff or "", session=(session or {}).get("session") or "", goes_to=asker or "")
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {who} on {', '.join(ids)}: "
                                            f"{prwatch.one_line(text, 160)}")
    other = presence.named(asker) if asker else ""        # the session the answer goes back to, by its name now
    return 0, GOES[sender].format(other=other or devtell.who(config, repo_name, number))


def main():
    args, diff_file = split_diff(sys.argv[1:])
    if len(args) != 4 or not args[1].isdigit() or diff_file == "":
        sys.exit(__doc__)
    diff = None if diff_file is None else read_diff(diff_file)
    if diff_file is not None and diff is None:
        print(f"the diff does not read: {diff_file}")
        sys.exit(1)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    sender = thread.REVIEW if os.environ.get("PR_WATCH_BACKGROUND") else thread.YOU
    session = caller.who() if sender == thread.YOU else None
    code, said = reply(config, repo["name"], int(args[1]), args[2], args[3], sender, diff=diff, session=session)
    print(said)
    if code == 0 and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
