"""Auto-push (bin/fixpush/): PR Watch pushes the fixes a session staged. The fix session stages, answers each finding and
says `fixes-staged` (bin/apppush/staged.py); once every finding of your PR's private review is settled (fixed and checked
by the review on the staged change, or agreed not a problem) and every teammate's open comment too (your session said it
fixed, the review read since, or not changed: bin/pushready.py), and the review read what was staged after the session
said so, PR Watch folds the fixes into the PR's one commit in its own clone and force-pushes it with a lease on the head
reviewed (push_settled(), from the threads' turn: bin/threadcarry.py; bin/apppush/push.py), with Auto-push and the
PR's Auto-fix and Auto-push on. No session is told to push, and none commits or pushes. The push is seen as any push
(bin/pushseen.py). It waits, and the card says why (it needs your call), while your checkout is not on the PR's branch
or its change over the head reviewed is not the one the review read, or, for PR Watch's own session, while your own
checkout has work on the branch not on GitHub (bin/devsession/fixhold.py); once it is clear, the hold goes.
PushTop is apppush's Top (bin/apppush/top.py), FixTop is fixpush's (bin/fixpush/top.py); main() is fixes-staged's command
line (its usage: apppush.USAGE) and net_failed() is net-failed's (its usage: bin/fixpush/netfail.py)."""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
from myprs import api as myprs  # noqa: E402
from devsession.api import devsession  # noqa: E402
from myprs.api import difflines  # noqa: E402
import closedpr  # noqa: E402
import devtell  # noqa: E402
import fixplace  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import pushready  # noqa: E402
import selfreview  # noqa: E402
from apppush import api as apppush  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from fixpush.api import netfail, nopush  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FIX_OFF, PUSH_OFF = "its Auto-fix is off on its My PRs card", "its Auto-push is off on its My PRs card"   # off()


class Held(Exception):
    """Why PR Watch does not push: something in your checkout that only you can clear."""


def active(config, repo_name, number):
    """True when PR Watch pushes the settled fixes: Auto-push on, the PR's Auto-fix, and its
    Auto-push."""
    return off(config, repo_name, number) is None


def off(config, repo_name, number):
    """The switch that keeps PR Watch from pushing the settled fixes, in words that say where it is; None when
    all three are on."""
    if not fixpush.enabled(config):
        return fixpush.ENABLE_OFF
    if not myprs.auto_fix_on(config, repo_name, number):
        return FIX_OFF
    return None if fixpush.on(config["state_dir"], repo_name, number) else PUSH_OFF


def held_now(config, repo_name, number, record):
    """The hold of the work the review read now, at its head, or None."""
    hold, record = fixpush.of(config["state_dir"], repo_name, number).get("held") or {}, record or {}
    local = record.get("local") or {}
    return hold if hold and hold.get("patch") == local.get("patch") and hold.get("head") == record.get("head") \
        else None


def pushable(config, repo_name, number, record):
    """The ids PR Watch may push now: its Auto-push on, every finding settled, no hold of this work; else []."""
    if not active(config, repo_name, number):
        return []
    ids, why = pushready.settled(config, repo_name, number, record or {})
    return [] if why or held_now(config, repo_name, number, record) else ids


def checked(config, repo_name, number, record, now):
    """The ids PR Watch may push, after a look at your checkout: one in the way holds them (hold()); once it is clear,
    the hold goes (with the offer a hold the old push-fixes wrote before v1.109.0 may carry). [] while not everything is
    settled, or held."""
    if not active(config, repo_name, number):
        return []
    ids, why = pushready.settled(config, repo_name, number, record or {})
    if why:
        return []
    try:
        check_tree(record)
        check_your_checkout(config, repo_name, number, record)
    except Held as held:
        hold(config, repo_name, number, record, str(held), now)
        return []
    if held_now(config, repo_name, number, record):
        fixpush.change(config["state_dir"], repo_name, number, {"held": None, "offered": None})
    return ids


def hold(config, repo_name, number, record, why, now):
    """Not pushed: why, under the findings and as a call (notified once); written again only when the
    reason changed."""
    if (held_now(config, repo_name, number, record) or {}).get("why") == why:
        return
    fixpush.change(config["state_dir"], repo_name, number, {"held": {
        "why": why, "needs": True, "patch": record["local"]["patch"], "head": record["head"],
        "at": fixpush.stamp(now)}})
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: PR Watch did not push the review "
                                            f"fixes: {why}")
    needsyou.announce(config, repo_name, number)


def staged_before_the_read(config, repo_name, number, record):
    """True when the fix session said `fixes-staged` and the review read after that (the read is of what was staged)."""
    said = fixpush.of(config["state_dir"], repo_name, number).get("staged") or {}
    return bool(said) and str(record["local"].get("at") or "") >= said.get("at", "~")


def push_settled(config, repo_name, number, now):
    """The threads' turn: once every finding of the PR is settled and the review read what the fix session staged
    (`fixes-staged`, said before the read), PR Watch pushes it (bin/apppush/push.py); a fix that changes no file of the
    repo is done instead and needs no push (bin/fixpush/nopush.py). True when it pushed or settled now; never raises
    (the turn goes on)."""
    try:
        record = selfreview.read(config, repo_name, number) or {}
        if not localreview.current(record):
            return False
        if nopush.settle(FIX_TOP, config, repo_name, number, record, now, active(config, repo_name, number)):
            return True                                   # a fix with no file of the repo: nothing to push
        if not staged_before_the_read(config, repo_name, number, record) \
                or not checked(config, repo_name, number, record, now):
            return False
        repo = next((one for one in config["repos"] if one["name"] == repo_name), None)
        if not repo:
            return False                                  # a repo left the config, its state not yet
        branchhold.give(config["state_dir"], repo_name, number, "fixes")   # all settled: the fix session's job is over
        return apppush.run(prwatch.HOST, PUSH_TOP, config, repo, number, record, now)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: the settled fixes were not pushed: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo_name)
        return False


def card(config, repo_name, number, record, head):
    """The My PRs card's part: {"on": the PR's Auto-push (None while Auto-push is off: no switch; the card
    greys it while the PR's Auto-fix is off), "ready": PR Watch may push them now (pushable()), "line":
    fixpush.shown() (pushed, or why not)}."""
    on = fixpush.on(config["state_dir"], repo_name, number) if fixpush.enabled(config) else None
    return {"on": on, "ready": bool(pushable(config, repo_name, number, record or {})),
            "line": fixpush.shown(fixpush.of(config["state_dir"], repo_name, number), record, head)}


def top(debates, push, open_items=0):
    """The card's debates (settle's card()) with its first line saying PR Watch pushes them while it may
    (push: card()'s), not "ready to push", which asks your push. While something else is open on the card
    (open_items: teammates' comments, handed changes, a conflict) neither is said: it is not all agreed."""
    if open_items:
        return dict(debates, top="")
    return dict(debates, top=fixpush.READY) if push["ready"] else debates


def patch_of(folder, *args):
    """The patch id of `git diff <args>` in the checkout, as the review's read takes it ("" for no change)."""
    code, diff = localreview.git(folder, *localreview.DIFF, *args)
    return "" if code else localreview.patch_id(folder, diff)


def in_the_way(folder, head, local):
    """Held, naming the files whose change is not the one the review read."""
    code, diff = localreview.git(folder, *localreview.DIFF, head)
    found = {} if code else difflines.changed(diff)
    read = local.get("lines") or {}
    names = sorted(name for name in set(found) | set(read) if found.get(name) != read.get(name))
    return Held("changes the review did not read are in " + (", ".join(names) if names else folder)
                + ": put them away, or let the review read them")


def check_your_checkout(config, repo_name, number, record):
    """While PR Watch's own session has the PR (bin/takeover.py: fixing()), your own checkout with work on the PR's
    branch not on GitHub holds its push (bin/devsession/fixhold.py). Raises Held."""
    from devsession.api import fixhold  # here: only a push PR Watch's own session makes needs it
    import takeover
    why = takeover.fixing(config, repo_name, number) and fixhold.problem(config, repo_name, record)
    if why:
        raise Held(fixhold.PUSH.format(why=why))


def check_tree(record):
    """The checkout on the PR's branch, its change over the head reviewed the one the review read (committed or not:
    the commit is your session's). Raises Held. The diff your session sent with its reply has no checkout pr-watch
    knows: nothing to look at."""
    local, head, branch = record["local"], record["head"], record.get("branch") or ""
    folder = local.get("folder") or ""
    if folder == localreview.SENT:
        return
    if devsession.branch_of(folder) != branch:
        raise Held(f"{folder} is not on the PR's branch {branch} any more")
    if patch_of(folder, head) != local["patch"]:
        raise in_the_way(folder, head, local)


class PushTop:
    """What the push of the staged fixes takes from the top (bin/apppush/top.py): each part goes through its module at
    call time, so a test's patch reaches it."""
    SENT = localreview.SENT

    def current(self, record):
        return localreview.current(record)

    def in_place(self, config, repo_name, pr, record, message):
        return localreview.in_place(config, repo_name, pr, record, message)

    def landed(self, config, repo, number, head, where):
        return localreview.landed(config, repo, number, head, where=where)

    def announce(self, config, repo_name, number):
        return needsyou.announce(config, repo_name, number)

    def who(self, config, repo_name, number):
        return devtell.who(config, repo_name, number)

    def refusal(self, config, repo_name, number, session):
        import takeover                                   # here: it imports this module
        return takeover.refusal(config, repo_name, number, session)

    def empty(self, diff):
        return fixplace.EMPTY if fixplace.empty(diff) else ""

    def card_pr(self, config, repo_name, number):
        import commentreport                              # here: it imports this module
        return commentreport.card_pr(config, repo_name, number)

    def fix_place(self, config, repo_name, head, review, branch, diff, folder, here):
        import commentreport                              # here: it imports this module
        return commentreport.fix_place(config, repo_name, head, review, branch, diff, folder, here)

    def off(self, config, repo_name, number):
        return off(config, repo_name, number)


PUSH_TOP = PushTop()


class FixTop:
    """What Auto-push's network step and its fix with no file of the repo take from the top (bin/fixpush/top.py): each
    part goes through its module at call time, so a test's patch reaches it."""
    SENT = localreview.SENT
    LOCALLY = selfreview.LOCALLY

    def ctl(self, command, repo_name, number):
        return devtell.ctl(command, repo_name, number)

    def network_failure(self, failure, host, repo_name, state_dir, at):
        return prwatch.network_failure(failure, host, repo_name, state_dir=state_dir, at=at)

    def clear_wait(self, config, repo_name, number, by):
        """The wait mark on your user that the failure left (a session's "Check the VPN, then tell the session to
        post") goes; a wait for anyone else stays."""
        import waitmark                                   # here: it loads the cards' parts
        from waits import api as waits
        review = waitmark.facts_of(config, repo_name, number, {})
        shown = waitmark.card(config, waits.read(config["state_dir"]), repo_name, number, review)["mark"]
        if shown and shown.get("yours"):
            waitmark.unwait(config, repo_name, number, review, by)

    def settled(self, config, repo_name, number, record):
        return pushready.settled(config, repo_name, number, record)

    def unanswered(self, config, repo_name, number, record):
        return localreview.unanswered(config, repo_name, number, record)

    def mark_done(self, findings):
        return localreview.mark_done(findings)

    def record_path(self, config, repo_name, number):
        return selfreview.record_path(config, repo_name, number)

    def read(self, config, repo_name, number):
        return selfreview.read(config, repo_name, number)


FIX_TOP = FixTop()


def main():
    """`fixes-staged <repo> <pr> [--note <file>] [--folder <path> | --diff <file>|-]`: the fix session's word that it
    staged every fix (apppush.USAGE says it whole)."""
    import threadcarry                                    # here: it imports this module
    args, diff_file, folder = fixplace.split(sys.argv[1:]) or (None, None, None)
    args, note_file = fixplace.split_option(args or [], "--note")
    if len(args) != 2 or not args[1].isdigit() or note_file == "":
        sys.exit(apppush.USAGE)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: staged fixes are the fix session's word, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    closedpr.refuse(config, repo, int(args[1]))
    note = ""
    if note_file:
        with open(note_file, encoding="utf-8", errors="replace") as source:
            note = source.read()
    caller_session = caller.who(health) or {}
    code, said = apppush.stage(PUSH_TOP, config, repo["name"], int(args[1]), note,
                               session=caller_session.get("session"), diff=fixplace.diff_named(diff_file),
                               folder=folder, here=os.getcwd(), by=caller_session.get("name"))
    print(said)
    if code == 0 and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given to the review now; one run already on it: the next turn does
    sys.exit(code)


def net_failed():
    """`net-failed <repo> <pr> replies|description "<the error>"`: a fix session's GitHub step failed on the network
    (its usage: bin/fixpush/netfail.py)."""
    args = sys.argv[2:]
    if len(args) != 4 or not args[1].isdigit():
        sys.exit(netfail.__doc__)
    config = prwatch.load()
    code, said = netfail.report(FIX_TOP, config, prwatch.find_repo(config, args[0])["name"], int(args[1]), args[2],
                                args[3])
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    if sys.argv[1:2] == ["net-failed"]:
        net_failed()
    else:
        main()
