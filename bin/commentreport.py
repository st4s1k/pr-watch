#!/usr/bin/python3
"""Your session's word on a teammate's comment on your PR (bin/teamcomments/), one per comment, as pr-watch's message
about the comment asks:

    commentreport.py <repo> <pr> <c-id> fixed|"your call"|"not changed" "<why, one line>" [--reply "<the reply>"]
    pr-watch-ctl.sh comment …                    the same, as the messages pr-watch sends to your session say it

fixed: changed in your checkout and staged, not committed or pushed yet; your call: only your user can decide it, say
why; not changed: say why. --reply (optional): your reply to the teammate, shown under the comment until a reply of
yours is on GitHub: your user's Post on the My PRs card posts it there, or, for a fix with the PR's Auto-push on, your
session once its push is seen (bin/postreplies.py). The word shows under the comment on its card, and "your call" needs
your user's call (bin/needsyou.py: the card, Needs you, the menu bar, one notification). A fix goes to the review as
"fixed locally" (bin/teamcarry.py ask_review(): now, or once the review is at the PR's head), so it reads your local
work again: your session is told to push it with the findings' fixes once everything is settled (bin/pushready.py). Run
in a window pr-watch started (a review's), it refuses: the word is your session's. Exit 1 and why for a PR, a comment or
a word it does not know, and for a session while one Auto-fix started has the PR (bin/takeover.py: it is taken).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import caller  # noqa: E402
import cardread  # noqa: E402
import devtell  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import teamcarry  # noqa: E402
import threadcarry  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SAID = {teamcomments.FIXED: "{label}: fixed, staged · on its My PRs card; the review reads your local work again",
        teamcomments.CALL: "{label}: your user's call · on its My PRs card, as needs your call",
        teamcomments.UNCHANGED: "{label}: not changed · on its My PRs card"}
DRAFT = {False: "; your reply waits there for your user's Post",   # True: a fix, with the PR's Auto-push on
         True: "; pr-watch tells you to post your reply once your push is seen"}


def pr_head(config, repo_name, number):
    """The PR's head as the last check read it (bin/cardread.py): the fix is staged on it; None when not read."""
    mine = (cardread.load(config)["repos"].get(repo_name) or {}).get("mine") or []
    return next((pr.get("head") for pr in mine if pr.get("number") == int(number)), None)


def report(config, repo_name, number, name, state, why, reply="", now=None, session=None):
    """Keeps your session's word on one comment; a fix told to the review, a call announced: (exit code, what to
    print). session: the id of the Claude session that ran the command, None from a terminal."""
    state_dir, now = config["state_dir"], now or prwatch.clock()
    taken = session and takeover.refusal(config, repo_name, number, session)
    if taken:
        return 1, taken
    if state not in teamcomments.STATES:
        return 1, f"say {', '.join(repr(one) for one in teamcomments.STATES)}, not {state!r}"
    if not why.strip():
        return 1, "say why, in one line"
    key = thread.key_of(repo_name, number)
    record = teamcomments.found(state_dir).get(key)
    found = teamcomments.named(record, name)
    if not found:
        return 1, f"{repo_name} #{number}: no teammate's comment {name}; its comments: " \
            f"{teamcomments.labels(record) or 'none'}"
    label, review, who = teamcomments.label(found), selfreview.read(config, repo_name, number), \
        devtell.who(config, repo_name, number)
    teamcomments.say(state_dir, key, found["id"], state, " ".join(why.split()), reply.strip(),
                     now.strftime(prwatch.STAMP), head=pr_head(config, repo_name, number) or (review or {}).get("head"),
                     seen=teamcomments.newest(found))
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: {who} on {found.get('by')}'s comment {label}: {state}: "
                                  f"{prwatch.one_line(why, 160)}")
    if state == teamcomments.FIXED:                   # the review reads it before your session pushes it
        teamcarry.ask_review(config, repo_name, number, now)
    if state == teamcomments.CALL:
        needsyou.announce(config, repo_name, number)
    after_push = state == teamcomments.FIXED and pushfixes.active(config, repo_name, number)
    return 0, SAID[state].format(label=label) + (DRAFT[after_push] if reply.strip() else "")


def split_reply(args):
    """(the arguments without "--reply <text>", that text: "" without one, None when it is not given)."""
    if "--reply" not in args:
        return args, ""
    at = args.index("--reply")
    return args[:at] + args[at + 2:], (args[at + 1:at + 2] or [None])[0]


def main():
    args, reply = split_reply(sys.argv[1:])
    if len(args) != 5 or not args[1].isdigit() or reply is None:
        sys.exit(__doc__)
    if os.environ.get("PR_WATCH_BACKGROUND"):
        sys.exit("pr-watch: the word on a teammate's comment is the session's on the PR's branch, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    code, said = report(config, repo["name"], int(args[1]), args[2], args[3], args[4], reply,
                        session=(caller.who() or {}).get("session"))
    print(said)
    told = code == 0 and args[3] == teamcomments.FIXED
    if told and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))   # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
