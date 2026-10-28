"""Auto-push's push, seen (bin/fixpush/): your session pushed the settled fixes in the PR's one commit, and the watcher
or the card's read found the PR at a head whose change over the head reviewed is the work the review read (bin/
localreview.py landed(): the review moved there with no new pass, a new commit on top or one folded and force-pushed
alike). When PR Watch pushed the staged fixes (bin/apppush/push.py; "offered" is its mark), the card says "pushed
4a1b2c3 · fixed “Rename the amount field”", each teammate's comment it fixed says "fixed, pushed 4a1b2c3", and the replies
the session drafted to them are posted now (bin/postreplies.py), then your session is told once, as a fact, to settle
the threads by its own rules (fixpush.THREADS). Each of those threads is read again on GitHub first: one your session
already replied to is not named, and the card shows it answered. A "not changed" reply is in it with Post every reply
on, once no other push is due (bin/postreplies.py); off, it goes out only on your Post. A push PR Watch did not make
(Auto-push off, or before everything was settled) or one made after a switch of it went off moves the review alone,
as before. A push made for PR Watch's own session is kept as its (its session id: "own"): a session of yours that opens
on the branch later is told to pull it (bin/pullnote.py), the session ends once its replies are posted (bin/devend.py),
and the PRs of yours built on it follow it at the next check as after pr-watch's own rebase (rebase.fix_pushed():
bin/rebase/stack.py)."""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from handed import api as handed  # noqa: E402
from rebase import api as rebase  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel


def seen(config, repo_name, number, record, head, done, now=None, host=None, read=False):
    """A push of `head`: record, the review before it moved (its "local": the work read, at its "head"); done, the
    findings the push made done. read: the review read that push (localreview.landed()): then it is also one PR Watch
    did not make, and a comment said fixed on any earlier head of the PR is carried by it. True when it was a push of
    the work offered or read; never raises (the watcher and the card go on)."""
    import postreplies                                    # here: it imports localreview, which calls this
    import pushfixes
    import takeover
    host, state_dir, local = host or prwatch.HOST, config["state_dir"], record.get("local") or {}
    try:
        if not pushfixes.active(config, repo_name, number) \
                or not (read or fixpush.of(state_dir, repo_name, number).get("offered")):
            return False                                  # not PR Watch's push, nor one the review read: it moves the review alone
        now = now or prwatch.clock()
        comments = teamcomments.flow(state_dir, repo_name, number, record.get("head"), local.get("at"), anyhead=read)
        changes = handed.flow(state_dir, repo_name, number, record.get("head"), local.get("at"))
        labels = comments["fixed"] + [one for one in changes["fixed"] if one not in changes["unread"]]   # the push carries a comment's fix, read or not
        ids, own = [*done, *labels], takeover.fixing(config, repo_name, number)
        others = fixpush.of(state_dir, repo_name, number).get("others") or []
        fixpush.change(state_dir, repo_name, number, {"pushed": {"sha": head, "ids": ids, "others": others,
                                                                 "from": record["head"], "at": fixpush.stamp(now),
                                                                 **({"own": own["session"]} if own else {})},
                                                      "held": None, "others": None})
        teamcomments.pushed(state_dir, repo_name, number, labels, head)
        handed.pushed(state_dir, repo_name, number, labels, head, fixpush.stamp(now))
        waiting = teamcomments.replies(state_dir, repo_name, number,
                                       postreplies.unchanged_too(config, repo_name, number))
        still = teamcomments.unanswered(host, state_dir, config, thread.key_of(repo_name, number), waiting)
        drafted = [teamcomments.label(one) for one in still]
        if drafted:
            if postreplies.run(config, repo_name, number, host)[0] == 0:   # else the drafts stay for Post on the card
                thread.say(state_dir, repo_name, number, thread.PR_WATCH, thread.YOU, drafted,
                           fixpush.replies(head, ids, drafted), now, kind=thread.PUSH)
        there = [teamcomments.label(one) for one in waiting if one not in still]
        posts = (f"; its replies to {', '.join(drafted)} are posted" if drafted else "") \
            + (f"; nothing to post to {', '.join(there)}, as GitHub has them now" if there else "")
        who = "for PR Watch's own session" if own else "for your session"
        prwatch.log_action(state_dir, f"{repo_name} PR {number}: PR Watch pushed {head[:7]} {who}: "
                                      f"fixes {', '.join(ids) or 'none named'}{posts}")
        if own:
            rebase.fix_pushed(host, config, repo_name, number, record["head"], head)
        return True
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: the push {head[:7]} of the settled fixes was not "
                       f"noted on the card: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=state_dir, repo=repo_name)
        return False
