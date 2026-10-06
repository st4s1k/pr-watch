#!/usr/bin/python3
"""The one command both sides of a finding's thread answer with (bin/thread/): the Claude session on your PR's branch,
and the session of its private review.

    threadreply.py <repo> <pr> <finding id>[,<id>…]|all "<text>"
    pr-watch-ctl.sh reply …                       the same, as the messages pr-watch sends to your session say it

Run in a window pr-watch started (PR_WATCH_BACKGROUND: its review sessions), it is the review's answer and goes to
your session; anywhere else it is your session's and goes to the review. Either way it is kept under each finding it
names, shown on the PR's My PRs card, and given at once (bin/threadcarry.py, in a process of its own), not at the
timer's next turn. Its ids: findings of the PR's private review; "all": every open one. Exit 1 and why when the PR
or an id is not known.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import findingwords  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import threadcarry  # noqa: E402
from thread import api as thread  # noqa: E402

GOES = {thread.REVIEW: "sent to {other}: pr-watch brings it to the Claude session on the PR's branch",
        thread.YOU: "sent to the review: pr-watch types it into its window, and brings its answer here"}


def ids_of(review, said):
    """The finding ids `said` names ("f1,f3", or "all": the open ones), or None with an unknown one."""
    known = [str(item.get("id")) for item in (review or {}).get("findings") or [] if isinstance(item, dict)]
    if said == "all":
        return [str(item.get("id")) for item in findingwords.open_findings(review)] or None
    named = [one.strip() for one in said.split(",") if one.strip()]
    return named if named and all(one in known for one in named) else None


def reply(config, repo_name, number, said, text, sender, now=None):
    """Keeps the message and starts its run: (exit code, what to print)."""
    review = selfreview.read(config, repo_name, number)
    ids = ids_of(review, said)
    if not review:
        return 1, f"{repo_name} #{number}: no private review of it is recorded"
    if ids is None:
        known = ", ".join(str(item.get("id")) for item in review.get("findings") or [] if isinstance(item, dict))
        return 1, f"{repo_name} #{number}: no finding {said}; its findings: {known or 'none'}"
    if not text.strip():
        return 1, "say something: the text is empty"
    to = thread.YOU if sender == thread.REVIEW else thread.REVIEW
    who = "review" if sender == thread.REVIEW else devtell.who(config, repo_name, number)
    thread.say(config["state_dir"], repo_name, number, sender, to, ids, text, now or prwatch.clock(), who=who)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {who} on {', '.join(ids)}: "
                                            f"{prwatch.one_line(text, 160)}")
    return 0, GOES[sender].format(other=devtell.who(config, repo_name, number))


def main():
    args = sys.argv[1:]
    if len(args) != 4 or not args[1].isdigit():
        sys.exit(__doc__)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    sender = thread.REVIEW if os.environ.get("PR_WATCH_BACKGROUND") else thread.YOU
    code, said = reply(config, repo["name"], int(args[1]), args[2], args[3], sender)
    print(said)
    if code == 0 and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
