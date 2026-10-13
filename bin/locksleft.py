"""The reviewing locks an end-pass could not take off a PR, kept in <state_dir>/locks-left.json, and the one more
try of each at a check of its repo (bin/watch-prs.py check), RETRY_AFTER later. Once that try takes the lock off, the
approval of ours it took out of the count goes back (bin/passapproval.py), unless the pass's findings stood: then
the PR's mark says it stays gone, and the card offers Approve again.

Why: from the error audit, a failed dismissal only printed in the session's window, and its lock held the merge with
nothing in Errors. The review of the build that made end-pass put the approval back (2026-10-12): the one more try
took the lock off and put nothing back, so the PR asked for a review again."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cardread  # noqa: E402
from core import files  # noqa: E402
from core.files import locked  # noqa: E402
import passapproval  # noqa: E402
import prwatch  # noqa: E402

PASSES = "review passes"                              # in the Errors panel
LOCK_OFF = "Lock off: this review no longer holds the merge."
RETRY_AFTER = timedelta(minutes=2)                     # a lock left on: its one more try, once a blip is likely over
LOCK_LEFT_HINT = ("It may block the merge. A check from 2 min on tries once more to take it off (in Manual: Check "
                  "now); if it stays, dismiss that review on the PR (the link), as {me}.")


def locks_left_path(config):
    """<state_dir>/locks-left.json: {"<repo>#<pr>": {"review": the lock's id or None, "at": when, "back": whether
    the approval it dropped goes back once it is off}}."""
    return os.path.join(config["state_dir"], "locks-left.json")


def lock_group(repo, number, step):
    """One record per PR and step of end-pass (error_key drops numbers: two PRs' locks would be one record)."""
    return f"end-pass:{repo['name']}#{int(number)}:{step}"


def keep(config, repo, number, review, back):
    """Keeps a lock end-pass left on a PR (its id, or None when never read) for its one more try. back: our approval
    from before the pass goes back once it is off (not when the pass's findings stood)."""
    path = locks_left_path(config)
    with locked(path):
        left = files.read_json(path)
        left[f"{repo['name']}#{int(number)}"] = {"review": review, "at": prwatch.clock().strftime(prwatch.STAMP),
                                                 "back": back}
        files.write_json(path, left)


def forget(config, repo, number, only):
    """Forgets the lock left on a PR, only when its id is `only`: a later pass's clean end must not forget an older
    lock still on (one whose id was never read: retry() looks for it). Returns True when it forgot one."""
    path, key = locks_left_path(config), f"{repo['name']}#{int(number)}"
    with locked(path):
        left = files.read_json(path)
        if not only or not isinstance(left.get(key), dict) or left[key].get("review") != only:
            return False
        del left[key]
        files.write_json(path, left)
        return True


def due(config, repo):
    """{number: its entry} of the locks left on this repo's PRs whose one more try is due, taken off the list (once
    only). A lock whose id end-pass never read waits while a pass of this Mac holds the PR (the lock on it is that
    pass's). An entry that is not one of ours is dropped, never a broken check."""
    path, now, found = locks_left_path(config), prwatch.clock(), {}
    with locked(path):
        left = files.read_json(path)
        size = len(left)
        for key, entry in list(left.items()):
            name, _, number = key.rpartition("#")
            if name != repo["name"]:
                continue
            if not (isinstance(entry, dict) and number.isdigit()):
                del left[key]
                continue
            try:
                waited = now - prwatch.parse_stamp(entry.get("at"))
            except Exception:
                waited = RETRY_AFTER
            if waited < RETRY_AFTER or not entry.get("review") and \
                    prwatch.live_claims(config).get((repo["name"], int(number))):
                continue
            found[int(number)] = entry
            del left[key]
        if len(left) != size:
            files.write_json(path, left)
    return found


def retry(config, repo):
    """The one more try of each lock end-pass left on this repo's PRs, RETRY_AFTER after it (a try that cannot reach
    GitHub is not one): dismissed if it still holds the merge of an open PR, then our approval it dropped put back
    (also when it was found off: an end-pass whose dismissal landed but whose answer was lost).
    Prints nothing (the check's output is its events); says what it did in actions.log and the Errors panel. Never
    raises."""
    try:
        tries = due(config, repo)
    except Exception:
        return
    for number, entry in tries.items():
        review, what, group = entry.get("review"), f"{repo['name']} PR {number}", lock_group(repo, number, "lock")
        try:
            problem = prwatch.login_problem(repo["host"], repo["me"], "dismissed")
            if problem:
                raise RuntimeError(problem)
            pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "state,headRefOid",
                            timeout=60) or {}
            taken = None                                  # the lock off now, or found off (its answer lost)
            if pr.get("state") != "OPEN":
                locks = []                                # merged or closed: it blocks nothing
            elif review:
                found = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews/{review}",
                                   timeout=60) or {}
                locks = [found] if found.get("state") == "CHANGES_REQUESTED" else []
                taken = review if found.get("state") in ("CHANGES_REQUESTED", "DISMISSED") else None
            else:
                locks = [found for found in cardread.reviews_of(repo, number) if found["user"]["login"] == repo["me"]
                         and found["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(found)]
                taken = locks[-1]["id"] if locks else None
            failures = prwatch.dismiss_reviews(repo, number, locks, LOCK_OFF)
            if failures:
                raise RuntimeError(failures[0])
        except Exception as failure:
            if prwatch.out_of_reach(failure):            # the Mac is offline: not a try (the network's record says it)
                keep(config, repo, number, review, bool(entry.get("back")))
                continue
            prwatch.report(PASSES, "critical", f"{what}: reviewing lock still on after one more try: "
                           f"{prwatch.one_line(failure, 160)}",
                           fix_hint=f"It blocks the merge: dismiss that review on the PR (the link), as {repo['me']}.",
                           link=prwatch.pr_url(repo, number), state_dir=config["state_dir"], group=group)
            prwatch.log_action(config["state_dir"], f"{what}: the lock end-pass left is still on after one more try")
            continue
        prwatch.recovered(PASSES, "", state_dir=config["state_dir"], group=group)
        if entry.get("back"):                             # the findings did not stand: ours goes back
            back = passapproval.after_lock_off(config, repo, number, taken, PASSES, lock_group(repo, number, "approval"), pr)
        else:                                             # they stood: it stays gone, the card offers Approve again
            back = passapproval.lock_off_later(config, repo, number, taken, pr)
        prwatch.log_action(config["state_dir"], (f"{what}: the lock end-pass left was taken off at a later check"
                                                 if locks else f"{what}: the lock end-pass left holds nothing any more")
                           + (f"; {back}" if back else ""))
