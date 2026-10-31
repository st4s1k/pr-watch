#!/usr/bin/python3
"""The check session's two words, through PR Watch (bin/pr-watch-ctl.sh):

    pr-watch-ctl.sh check-staged <repo> <pr> [--note <file>]
    pr-watch-ctl.sh check-call <repo> <pr> "<why>"

check-staged: the fix for the check is staged in the session's folder (`git add`). PR Watch keeps it as the PR's staged
fixes, the review reads it, and once it did and all is settled PR Watch folds it into the PR's one commit and pushes
with a lease (bin/apppush/, as fixes-staged does); --note is the PR comment to post with the push.
check-call: the check is not the session's to fix (the runner, a secret, another repo): the maintainer is asked, with
the session's reason.
Only the session PR Watch started for the PR's check may run them. Exit 1 and why for any other.

Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes" and "Yes, the rule is for PR Watch's sessions"."""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from checksession import record  # noqa: E402
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import closedpr  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import threadcarry  # noqa: E402
from apppush.api import stage  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixplace import split_option  # noqa: E402
from thread import api as thread  # noqa: E402

JOB = "check"
NOT_YOURS = "{repo} #{pr}: no check session of yours is on this PR"
CALLED = "the maintainer is asked: your job is done"
DONE = "fix staged: your job is done"


def of_session(state_dir, repo_name, number, session):
    """The PR's record while `session` is the check session on it, else None."""
    kept = record.of(state_dir, repo_name, number)
    started = kept.get("state") == "started"          # word: this feature's own record, written by its start and its words
    return kept if started and session and kept.get("session") == session else None


def finish(config, repo_name, number, state, why, now):
    """The record set to its end."""
    record.change(config["state_dir"], repo_name, number, {"state": state, "why": why, "at": now.strftime(prwatch.STAMP)})


def staged(config, repo, number, session, note, now=None):
    """The session staged its fix: (exit code, what to print). PR Watch pushes once the review read it."""
    now = now or prwatch.clock()
    kept = of_session(config["state_dir"], repo["name"], number, session)
    if not kept:
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    code, said = stage(pushfixes.PUSH_TOP, config, repo["name"], number, note, now, folder=kept["where"], by=kept["name"], job=JOB)
    if code == 0:
        finish(config, repo["name"], number, "staged", "fix staged", now)
        prwatch.log_action(config["state_dir"], f"{repo['name']} #{number}: the check session staged the fix of "
                                                f"{kept['check']}")
        return 0, f"{said}; {DONE}"
    return code, said


def give_up(config, repo, number, session, why, now=None):
    """The session cannot fix the check: (exit code, what to print). A call is kept, the branch given back."""
    now = now or prwatch.clock()
    if not of_session(config["state_dir"], repo["name"], number, session):
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    finish(config, repo["name"], number, "call", why.strip() or "the check session gave it back", now)
    branchhold.give(config["state_dir"], repo["name"], number, JOB)
    prwatch.log_action(config["state_dir"], f"{repo['name']} #{number}: the check session gave the check back: "
                                            f"{why.strip()}")
    return 0, CALLED


def main():
    args, note_file = split_option(sys.argv[2:], "--note")
    word = sys.argv[1] if len(sys.argv) > 1 else ""
    if word not in ("staged", "call") or len(args) < 2 or not args[1].isdigit() or note_file == "" \
            or (word == "call") != (len(args) == 3) or (word == "call" and note_file):
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: the check words are the check session's, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    closedpr.refuse(config, repo, int(args[1]))
    session = (caller.who(health) or {}).get("session")
    if word == "call":
        code, said = give_up(config, repo, int(args[1]), session, args[2])
    else:
        note = ""
        if note_file:
            with open(note_file, encoding="utf-8", errors="replace") as source:
                note = source.read()
        code, said = staged(config, repo, int(args[1]), session, note)
        if code == 0 and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
            threadcarry.spawn(repo["name"], int(args[1]))   # given to the review now; one run already on it: the next turn does
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
