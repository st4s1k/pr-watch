"""A push to a PR of yours that only rebased it (your own rebase by hand, or anyone's): when git range-diff finds its
patches unchanged against the head its private review read (bin/selfreview.py), the review moves to the new head as
after pr-watch's own Auto-rebase (selfcarry.carry(): findings and marks kept, their lines moved, "carried over" on the
card, one actions.log line) and the watcher queues no pass (localreview.news()). Changed patches, a merge commit in
either range, or anything it cannot read: a push as always.

Compared in pr-watch's own clone (rebase.prepare(), never your checkout): the review's commits are those from where its
head left the base it read ("baseHead", kept by self-start: a PR built on another one whose branch was pushed over
since), else from where it leaves the PR's base branch now; the push's, from where it leaves that branch. A push that
only adds commits is no rebase: no range-diff."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import rangediff  # noqa: E402
import rebase  # noqa: E402
import refs  # noqa: E402
import selfcarry  # noqa: E402
import selfreview  # noqa: E402


def due(record, head):
    """True when `head` is a push the review has not met: not its head, not one the watcher put in line already, not
    the one Auto-rebase pushed with the patches changed (it compared them: the pass reads only what changed)."""
    old = str(record.get("head") or "")
    return bool(old) and not head.startswith(old) and record.get("pushSeen") != head \
        and (record.get("rebase") or {}).get("to") != head


def carried(config, repo, number, head):
    """True when the push of `head` changed no patch of the PR and its private review moved there: no pass. GitHub
    and git are read before the record's lock is taken; carry() moves only a record still at the head compared."""
    record = selfreview.read(config, repo["name"], number) or {}
    if not due(record, head):
        return False                                   # the usual case: no GitHub, no git
    old = record["head"]
    try:
        rebased = same_patches(config, repo, number, old, record.get("baseHead"), head)
    except Exception:                                  # GitHub, the fetch or git failed: a push as always
        return False
    if not rebased:
        return False
    clone, base, new_base = rebased
    return selfcarry.carry(config, repo, number, old, head, new_base, base,
                           lambda path, line: rebase.line_map(clone, old, head, path, line))


def same_patches(config, repo, number, old, read_base, head):
    """(pr-watch's clone, the PR's base branch, the commit of it `head` sits on) when the PR's commits at `head` have
    the patches they had at `old` (`read_base`: the base's commit the review read, or None), else None."""
    base = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "baseRefName",
                      timeout=60)["baseRefName"]
    clone, tip = rebase.prepare(config, repo, base)
    if not fetched(clone, old, head) or not rebase.git(clone, "merge-base", "--is-ancestor", old, head)[0]:
        return None                                    # gone, or a push that only adds commits: no rebase
    new_base = rebase.must(clone, "merge-base", head, tip)
    old_base = rebase.must(clone, "merge-base", old, read_base if read_base and fetched(clone, read_base)
                           else new_base)
    if rangediff.merges(rebase.git, clone, old_base, old) is not False or \
            rangediff.merges(rebase.git, clone, new_base, head) is not False:
        return None
    same, _ = rangediff.compare(rebase.git, clone, old_base, old, new_base, head)
    return (clone, base, new_base) if same else None


def fetched(clone, *shas):
    """True when the clone has these commits, those it lacked fetched by their sha as refs.py fetches (one pushed
    over since the clone's last fetch); False when origin no longer gives one."""
    if not all(refs.has(clone, sha) for sha in shas):
        try:
            refs.ask_origin(clone, refs.fetchable(clone), *refs.FETCH, *shas)
        except RuntimeError:
            return False
    return all(refs.has(clone, sha) for sha in shas)
