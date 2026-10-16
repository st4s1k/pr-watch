"""Whether a person's approval covers a PR's head: Merge merges only code a person saw. GitHub's review decision can
stay "approved" after a push in a repo that keeps approvals, and PR Watch's own approval on a teammate's side is no
person's look. So an approval counts when a person gave it (core/reviewbody.py: not PR Watch's own) at the head, or
at an earlier head whose patches the head keeps: every push since only rebased it (git range-diff "=", as Auto-rebase
compares, bin/rebase/samepatches.py). The answer of that compare is kept per head in
<state_dir>/automerge/rebased.json:

    {"<repo name>#<number>": {"head": the head compared, "same": [earlier heads only rebased since],
                              "changed": [earlier heads with other patches]}}

so the compare runs once per push, and the dashboard's card says what the watcher's check found. A compare that
fails (GitHub, the fetch, git) keeps nothing: the next check compares again, and the PR waits meanwhile."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, reviewbody  # noqa: E402

FILE = "rebased.json"


def path(state_dir):
    return os.path.join(state_dir, "automerge", FILE)


def people(reviews):
    """The commits a person approved, from GitHub's latest review of each reviewer (gh's latestReviews: state, body,
    commit {oid}): PR Watch's own approvals are left out."""
    return sorted({(review.get("commit") or {}).get("oid") for review in reviews or []
                   if isinstance(review, dict) and review.get("state") == "APPROVED" and not reviewbody.is_own(review)}
                  - {None, ""})


def earlier(pr):
    """The commits a person approved before the head was pushed."""
    return [commit for commit in pr.get("approvedAt") or [] if commit != pr.get("head")]


def stands(pr, commit):
    """True when a review given at `commit` still holds for the head: given at it, or at an earlier head the head
    only rebased (the facts' sameAs). False: a push since lost it (bin/reviewask/ asks its reviewer again)."""
    return bool(commit) and (commit == pr.get("head") or commit in (pr.get("sameAs") or []))


def covered(pr):
    """True when a person's approval covers the head: one that stands()."""
    return any(stands(pr, commit) for commit in pr.get("approvedAt") or [])


def kept(state_dir):
    """{"<repo>#<number>": its compare}, for same_as()."""
    return files.read_tables(path(state_dir))


def same_as(table, key, head):
    """The earlier heads the compare kept for this head found only rebased; [] after a new push."""
    found = table.get(key) or {}
    return list(found.get("same") or []) if found.get("head") == head else []


def compare(state_dir, key, pr, same, commits=None):
    """The watcher's check: the earlier heads the head only rebased, comparing each one not compared at this head
    yet. commits: the earlier heads asked about (bin/reviewask/: each reviewer's); by default those a person
    approved, none once a person approved the head. same(old): True when the head keeps old's patches (raises when
    it cannot tell)."""
    found = kept(state_dir).get(key) or {}
    compared = found if found.get("head") == pr.get("head") else {"head": pr.get("head"), "same": [], "changed": []}
    if commits is None:
        commits = [] if pr.get("head") in (pr.get("approvedAt") or []) else earlier(pr)
    asked = [old for old in dict.fromkeys(commits) if old and old != pr.get("head")
             and old not in compared["same"] + compared["changed"]]
    if not asked:
        return list(compared["same"])
    for old in asked:
        try:
            kind = "same" if same(old) else "changed"
        except Exception:                              # GitHub, the fetch or git failed: compared again next time
            continue
        compared[kind] = sorted(compared[kind] + [old])
    files.put_key(path(state_dir), key, compared)     # its lock makes the folder
    return list(compared["same"])


def not_compared(state_dir, key, head, commits):
    """Of `commits`, those the compare could not tell yet at this head (GitHub, the fetch or git failed)."""
    found = kept(state_dir).get(key) or {}
    told = set(found.get("same") or []) | set(found.get("changed") or []) if found.get("head") == head else set()
    return [commit for commit in commits if commit != head and commit not in told]


def forget(state_dir, repo_name, open_numbers):
    """The compares of that repo's PRs no longer open go."""
    files.drop_closed(path(state_dir), repo_name, open_numbers)
