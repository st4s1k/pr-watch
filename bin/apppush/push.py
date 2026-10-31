"""PR Watch's push of the fixes a session staged (bin/apppush/staged.py): once the review read them and everything is
settled (bin/pushfixes.py push_settled()), in PR Watch's own clone (never your checkout), at <state_dir>/checkouts/.push/
<repo>-<PR>, removed after:
  1. the branch is taken for the push job (bin/branchhold/): another job holds it, the card says "waits: the <job> job
     holds the branch" and the next turn tries again;
  2. the change the review read is read again (the staged folder, or the diff sent) and must be that change (its patch id);
  3. a worktree at the head reviewed, the change applied, folded into the PR's one commit (git commit --amend);
  4. pushed with a lease on the head reviewed (bin/rebase/steps.py push()): a push made meanwhile is never overwritten, the
     PR goes back to In review and the review reads the new head;
  5. the session's note posted as one PR comment, the private review moved to the new head (localreview.landed(): the
     replies the session wrote are posted there, bin/pushseen.py), the staged worktree of PR Watch's own session moved to
     it (git reset --soft), your own branch moved only when it sits clean (bin/rebase/localbranch.py).
Each push or refusal is one line in actions.log; a failure is one warning in Errors and the next turn tries again."""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import git, github  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from rebase import api as rebase  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
COPIES = ".push"                                       # <state_dir>/checkouts/.push/<repo>-<PR>: one push's worktree
LEASE = "pushed meanwhile: the review reads the new head"
NOT_READ = "the change staged is not the one the review read: let the review read it again"


def change_read(config, repo_name, number, record, staged):
    """(the diff of the change the review read, "") or ("", why not): the staged folder's change over the head
    reviewed, or the diff sent, and its patch id is the one the review kept."""
    local, pr = record["local"], f"{repo_name} #{number}"
    if local.get("folder") == localreview.SENT and not staged.get("diff"):
        return "", NOT_READ
    message = {"diff": staged["diff"]} if local.get("folder") == localreview.SENT else {"folder": local["folder"]}
    place, why = localreview.in_place(config, repo_name, pr, record, message)
    if not place:
        return "", why
    folder, diff = place[0], place[1]
    same = localreview.patch_id(localreview.HERE if folder == localreview.SENT else folder, diff) == local["patch"]
    return (diff, "") if same else ("", NOT_READ)


def refused(config, repo_name, number, record, why, now, needs=True):
    """The push not made, the staged work given up. A push made meanwhile (needs off) sends the PR back to In review;
    anything else only your user can clear, so it is a call on the card (bin/needsyou.py)."""
    state_dir = config["state_dir"]
    fixpush.change(state_dir, repo_name, number, {"staged": None, "offered": None, "held": {
        "why": why, "needs": needs, "patch": record["local"]["patch"], "head": record["head"],
        "at": fixpush.stamp(now)}})
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: PR Watch did not push the staged fixes: {why}")
    if needs:
        needsyou.announce(config, repo_name, number)


def moved(config, repo, record, new):
    """After the push: the staged worktree of PR Watch's own session moved onto the new commit (its staged work is in
    it), your own branch moved when it sits clean."""
    folder = os.path.realpath(record["local"].get("folder") or "/nonexistent")
    if folder.startswith(os.path.realpath(os.path.join(config["state_dir"], "checkouts")) + os.sep):
        if git.run(folder, "rev-parse", "HEAD")[1] == record["head"]:
            git.run(folder, "reset", "--quiet", "--soft", new)
    elif record.get("branch"):
        rebase.localbranch.follow(repo, record["branch"], record["head"], new)


def note(host, repo, number, staged):
    """The session's note as one PR comment, first line the mark of PR Watch's own."""
    if staged.get("note"):
        host.github.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments", "-f",
                       f"body={fixpush.PUSH_NOTE}\n{staged['note']}")


def work(host, config, repo, number, record, staged, now):
    """The push itself, the branch taken: True when pushed; False when refused (card and log say why). Raises on a
    failure the next turn tries again."""
    name, state_dir, head = repo["name"], config["state_dir"], record["head"]
    diff, why = change_read(config, name, number, record, staged)
    if why:
        refused(config, name, number, record, why, now)
        return False
    where = rebase.clone_holding(host, config, repo, head)
    if not where:
        raise RuntimeError(f"PR Watch's clone does not have {head[:7]}, the head reviewed")
    copy = os.path.join(state_dir, "checkouts", COPIES, f"{name}-{int(number)}")
    rebase.steps.drop(where, copy)
    os.makedirs(os.path.dirname(copy), exist_ok=True)
    try:
        git.must(where, "worktree", "add", "--quiet", "--detach", copy, head)
        with open(copy + ".diff", "w") as out:
            out.write(diff if diff.endswith("\n") else diff + "\n")
        code, out, err = git.run(copy, "apply", "--index", copy + ".diff")
        if code:
            refused(config, name, number, record, f"the change did not apply ({prwatch.one_line(err or out, 160)})", now)
            return False
        git.must(copy, "commit", "--quiet", "--amend", "--no-edit", env=rebase.steps.committer(copy, repo))
        new = git.must(copy, "rev-parse", "HEAD")
        fixpush.change(state_dir, name, number, {"offered": record["local"]["patch"]})   # before: the push may be seen first
        ok, why = rebase.steps.push(copy, record.get("branch") or "", head, repo)
        if not ok:
            if why == "lease":
                refused(config, name, number, record, LEASE, now, needs=False)
            elif github.failure_kind(why) in github.UNANSWERED:
                fixpush.change(state_dir, name, number, {"offered": None})
                raise RuntimeError(f"the push failed: {why}")         # the network: the next turn tries again
            else:
                refused(config, name, number, record, f"GitHub refused the push ({why})", now)
            return False
        fixpush.change(state_dir, name, number, {"staged": None, "waits": None, "held": None, "foreign": None})
        prwatch.log_action(state_dir, f"{name} PR {number}: PR Watch pushed {new[:7]} over {head[:7]}, folded into the "
                                      "PR's one commit, with a lease on the head reviewed")
        try:
            note(host, repo, number, staged)
        except Exception as failure:                      # pushed: the note is only a note
            prwatch.report(SOURCE, "warning", f"{name} #{number}: pushed {new[:7]}, but the note was not posted: "
                           f"{prwatch.one_line(failure, 200)}", state_dir=state_dir, repo=name)
        localreview.landed(config, repo, number, new, where=copy)   # the review moves with it; the replies go up there
        moved(config, repo, record, new)
        return True
    finally:
        rebase.steps.drop(where, copy)
        if os.path.exists(copy + ".diff"):
            os.remove(copy + ".diff")


def run(host, config, repo, number, record, now):
    """The staged fixes pushed, when the branch is free: True when pushed. Never raises (the turn goes on)."""
    state_dir, name = config["state_dir"], repo["name"]
    staged = fixpush.of(state_dir, name, number).get("staged")
    if not staged:
        return False
    other = branchhold.take(state_dir, name, number, "push", now)
    if other:
        fixpush.change(state_dir, name, number, {"waits": other})
        return False
    if not fixpush.claim_staged(state_dir, name, number, now):
        return False                                      # a push of it runs already
    try:
        fixpush.change(state_dir, name, number, {"waits": None})
        return work(host, config, repo, number, record, staged, now)
    except Exception as failure:
        fixpush.change(state_dir, name, number, {"staged": staged})   # not pushing any more: the next turn tries again
        prwatch.report(SOURCE, "warning", f"{name} #{number}: the staged fixes were not pushed, tried again at the next "
                       f"turn: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(), state_dir=state_dir,
                       repo=name)
        return False
    finally:
        branchhold.give(state_dir, name, number, "push")
