"""What pr-watch says by itself in a PR's thread (bin/thread/), for your side: bin/threadcarry.py carries it to the
PR's ticket's session. reviewed(): a private review recorded, its result; marked(): a mark you set on the card. Both
only with the PR's Auto-fix on (bin/myprs/). picked(): your pick on the card for a finding the review and your
session did not agree on: also with it off (a press is yours, and your session asked: it debated)."""
import os
import sys
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from myprs import api as myprs  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel


def reviewed(config, repo_name, number, record, now=None):
    """A private review recorded `record`: with the PR's Auto-fix on, its result goes to your side, as pr-watch → you:
    what is new, fixed and still open, by id (the new ones in its words). With nothing open it is one line that asks no
    answer (thread.CLEAR), and a pass at the same head after one told so, with nothing fixed since, tells nothing
    (told_clear()). Never raises: the review is recorded already, and its pass must end."""
    try:
        if not myprs.auto_fix_on(config, repo_name, number):
            return
        findings = findingwords.open_findings(record)
        new = [item for item in findings if item.get("since") == "new"]
        left = [item for item in findings if item.get("since") != "new"]
        fixed = record.get("fixed") or [] if record.get("previousHead") else []
        head, state_dir = str(record.get("head") or "")[:7], config["state_dir"]
        counts = f"private review at {head}: {len(new)} new, {len(fixed)} fixed, {len(left)} still open"
        if findings:
            parts = [findingwords.by_id(new)] if new else []
            parts += [f"Still open: {ids_of(left)}"] if left else []
            parts += [f"Fixed: {ids_of(fixed)}"] if fixed else []
            thread.say(state_dir, repo_name, number, thread.PR_WATCH, thread.YOU, [str(item.get("id")) for item in new],
                       f"{counts}\n\n" + "\n\n".join(parts), now or prwatch.clock(), kind=thread.RESULT)
        elif not fixed and told_clear(state_dir, repo_name, number, head):
            prwatch.log_action(state_dir, f"{repo_name} PR {number}: private review at {head}: nothing new, nothing "
                                          "fixed, nothing open, as told before: your session is not told again")
        else:
            thread.say(state_dir, repo_name, number, thread.PR_WATCH, thread.YOU, [],
                       f"{counts}." + (f" Fixed: {ids_of(fixed)}." if fixed else "") + f" {CLEAR}",
                       now or prwatch.clock(), kind=thread.CLEAR, head=head)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: the private review's result did not go to your "
                       f"session: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])


CLEAR = "Nothing left open: no answer needed."         # a clean review's line ends so: it asks no ack


def ids_of(items):
    """"f1, f2": the findings' ids, as a result names them."""
    return ", ".join(str(item.get("id")) for item in items)


def told_clear(state_dir, repo_name, number, head):
    """True when the last review result your side was told is a clean one (thread.CLEAR) at this head."""
    results = [one for one in thread.of(state_dir, repo_name, number).get("log") or []
               if one.get("to") == thread.YOU and one.get("kind") in (thread.RESULT, thread.CLEAR)]
    return bool(results) and results[-1].get("kind") == thread.CLEAR and results[-1].get("head") == head


def marked(config, repo_name, number, finding, mark, now=None):
    """A mark you set on the card is final: with the PR's Auto-fix on, your side hears it (the review's command refuses
    to change it)."""
    if not myprs.auto_fix_on(config, repo_name, number):
        return
    text = f"{finding} marked {mark} on the card by the person: final" if mark else \
        f"{finding} open again, set on the card"
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [finding], text,
               now or prwatch.clock(), kind=thread.MARK)


PICKED = ("{finding}: the person picked {whose}: {fix}. That is their say, also with Auto-fix off: build it in this "
          "checkout, run the repo's tests, stage it (git add) and say so to the review with the staged diff (git diff "
          "--cached); {end}")


def picked(config, repo_name, number, finding, side, fix, now=None):
    """Your pick on the card for a finding gone to you (bin/settle/): your side hears it and builds it, also with the
    PR's Auto-fix off (a press is yours, as Send's)."""
    text = PICKED.format(finding=finding, whose="the review's fix" if side == "review" else "your fix", fix=fix,
                         end=findingwords.ENDS[pushfixes.active(config, repo_name, number)])
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [finding], text,
               now or prwatch.clock(), kind=thread.SETTLE)
