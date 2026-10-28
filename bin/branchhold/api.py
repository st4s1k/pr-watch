"""One job holds a PR's branch at a time, in order: conflict, rebase, fixes, check, push (README.md beside it: what it
takes, what it gives, the file it owns). It hooks nothing: the jobs call it (bin/rebase/auto.py, bin/threadcarry.py,
bin/apppush/)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from branchhold import record  # noqa: E402

ORDER, LIMIT, ASKED = record.ORDER, record.LIMIT, record.ASKED


def take(state_dir, repo_name, number, job, now):
    """"" when `job` holds the PR's branch now, else the job that goes first (the one that holds it, or an earlier one
    that asked in the last ASKED minutes)."""
    return record.take(state_dir, repo_name, number, job, now)


def give(state_dir, repo_name, number, job):
    """The branch given back, when `job` holds it."""
    record.give(state_dir, repo_name, number, job)


def holder(state_dir, repo_name, number, now):
    """The job that holds the PR's branch now, "" for none."""
    return record.holding(record.of(state_dir, repo_name, number), now)


def drop(state_dir, keys):
    """The holds of these PRs ("<repo>#<PR>": merged or closed) go."""
    return record.drop(state_dir, keys)
