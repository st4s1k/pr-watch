#!/usr/bin/python3
"""The conflict session's two words, through PR Watch (bin/pr-watch-ctl.sh):

    pr-watch-ctl.sh conflicts-solved <repo> <pr>
    pr-watch-ctl.sh conflicts-call <repo> <pr> "<why>"

conflicts-solved: every conflicted file is solved and staged (`git add`). PR Watch continues the rebase in the session's
worktree and pushes with a lease (bin/rebase/conflictrebase.py). The next commit of the PR conflicts again: exit 1 and
the files, the session solves and stages them and runs it again. Pushed: it prints that the session's job is done. A push
refused (the branch moved on GitHub, a check failed) is a call for the maintainer, never an overwrite.
conflicts-call: the conflict is not the session's to settle (the code and the PR's description do not say which side
wins): the rebase is abandoned and the maintainer is asked, with the session's reason.
Only the session PR Watch started for the PR's conflict may run them. Exit 1 and why for any other.

Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes" and "A conflict session replaces both"."""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from conflictsession import record  # noqa: E402
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import closedpr  # noqa: E402
import prwatch  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from rebase import api as rebase  # noqa: E402

JOB = "conflict"
NOT_YOURS = "{repo} #{pr}: no conflict session of yours is on this PR"
AGAIN = "the next commit conflicts in {files}: solve and stage them, then run conflicts-solved again"
DONE = "pushed {sha}: your job is done"
CALLED = "the maintainer is asked: your job is done"


def of_session(state_dir, repo_name, number, session):
    """The PR's record while `session` is the conflict session on it, else None."""
    kept = record.of(state_dir, repo_name, number)
    started = kept.get("state") == "started"          # word: this feature's own record, written by its start and its words
    return kept if started and session and kept.get("session") == session else None


def finish(config, repo_name, number, state, why, now):
    """The record set to its end, the branch given back."""
    record.change(config["state_dir"], repo_name, number, {"state": state, "why": why, "at": now.strftime(prwatch.STAMP)})
    branchhold.give(config["state_dir"], repo_name, number, JOB)


def solved(config, repo, number, session, now=None):
    """The session staged every file: (exit code, what to print). Continues the rebase and pushes."""
    now, state_dir = now or prwatch.clock(), config["state_dir"]
    kept = of_session(state_dir, repo["name"], number, session)
    if not kept:
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    main, head = kept["key"].split("@")
    pr = {"number": int(number), "head": head, "branch": kept["branch"]}
    files, result = rebase.conflict_solved(prwatch.HOST, config, repo, pr, rebase.default_branch(prwatch.HOST, repo),
                                           selfcarry.review_after_rebase)
    if result is None:
        return 1, AGAIN.format(files=", ".join(files))
    if result["state"] == "rebased":
        sha = result["newHead"][:7]
        finish(config, repo["name"], number, "solved", f"pushed {sha}", now)
        prwatch.log_action(state_dir, f"{repo['name']} #{number}: the conflict session solved the conflict with main "
                                      f"{main}: pushed {head[:7]} -> {sha}")
        return 0, DONE.format(sha=sha)
    finish(config, repo["name"], number, "call", result["text"], now)
    prwatch.log_action(state_dir, f"{repo['name']} #{number}: the conflict session's resolution was not pushed: "
                                  f"{result['text']}")
    return 0, f"not pushed: {result['text']}. {CALLED}"


def give_up(config, repo, number, session, why, now=None):
    """The session cannot settle the conflict: (exit code, what to print). The rebase is abandoned, a call is kept."""
    now = now or prwatch.clock()
    if not of_session(config["state_dir"], repo["name"], number, session):
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    rebase.conflict_drop(config, repo["name"], number)
    finish(config, repo["name"], number, "call", why.strip() or "the conflict session gave it back", now)
    prwatch.log_action(config["state_dir"], f"{repo['name']} #{number}: the conflict session gave the conflict back: "
                                            f"{why.strip()}")
    return 0, CALLED


def main():
    args = sys.argv[1:]
    if len(args) < 3 or args[0] not in ("solved", "call") or not args[2].isdigit() \
            or (args[0] == "call") != (len(args) == 4):
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: the conflict words are the conflict session's, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[1])
    closedpr.refuse(config, repo, int(args[2]))
    session = (caller.who(health) or {}).get("session")
    code, said = solved(config, repo, int(args[2]), session) if args[0] == "solved" else \
        give_up(config, repo, int(args[2]), session, args[3])
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
