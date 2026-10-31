"""The check session's two words, through PR Watch (bin/pr-watch-ctl.sh, then bin/devhands.py check_words()):

    pr-watch-ctl.sh check-staged <repo> <pr> [--note <file>]
    pr-watch-ctl.sh check-call <repo> <pr> "<why>"

check-staged: the fix for the check is staged in the session's folder (`git add`). PR Watch keeps it as the PR's staged
fixes, the review reads it, and once it did and all is settled PR Watch folds it into the PR's one commit and pushes
with a lease (bin/apppush/, as fixes-staged does); --note is the PR comment to post with the push.
check-call: the check is not the session's to fix (the runner, a secret, another repo): the maintainer is asked, with
the session's reason.
Only the session PR Watch started for the PR's check may run them. Exit 1 and why for any other.

Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes" and "Yes, the rule is for PR Watch's sessions"."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from apppush.api import stage  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from checksession import record  # noqa: E402
from core.clock import STAMP, clock  # noqa: E402
from core.log import log_action  # noqa: E402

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
    record.change(config["state_dir"], repo_name, number, {"state": state, "why": why, "at": now.strftime(STAMP)})


def staged(top, config, repo, number, session, note, now=None):
    """The session staged its fix: (exit code, what to print). PR Watch pushes once the review read it."""
    now = now or clock()
    kept = of_session(config["state_dir"], repo["name"], number, session)
    if not kept:
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    code, said = stage(top.push, config, repo["name"], number, note, now, folder=kept["where"], by=kept["name"],
                       job=JOB)
    if code == 0:
        finish(config, repo["name"], number, "staged", "fix staged", now)
        log_action(config["state_dir"], f"{repo['name']} #{number}: the check session staged the fix of "
                                        f"{kept['check']}")
        return 0, f"{said}; {DONE}"
    return code, said


def give_up(config, repo, number, session, why, now=None):
    """The session cannot fix the check: (exit code, what to print). A call is kept, the branch given back."""
    now = now or clock()
    if not of_session(config["state_dir"], repo["name"], number, session):
        return 1, NOT_YOURS.format(repo=repo["name"], pr=number)
    finish(config, repo["name"], number, "call", why.strip() or "the check session gave it back", now)
    branchhold.give(config["state_dir"], repo["name"], number, JOB)
    log_action(config["state_dir"], f"{repo['name']} #{number}: the check session gave the check back: "
                                    f"{why.strip()}")
    return 0, CALLED

