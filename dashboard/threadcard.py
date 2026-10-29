"""The threads on a My PRs card (bin/thread/): under each finding what your session and the review said about it, each
reply in the parts the page draws so it reads as written (bin/thread/replytext.py); the findings whose last word is
your session's question, waiting for the review's answer, and why when it is late (at once when the review asked in
its own window instead: "the review asks: …"); the findings told to your session that wait for its answer (with the
PR's Auto-fix on: Send does not send them again); and which Claude session pr-watch tells, the PR's ticket's own
(bin/ticketsession.py, bin/tellcard.py), while the PR's Auto-fix is on or something was told, and while its last
message failed (Tell again sends what waits), or a teammate's comment waits for a session; with nobody on the ticket,
or yours gone or silent, the session Auto-fix starts (bin/devstart.py, bin/takeover.py). A finding marked, or gone to
you (bin/settle/), waits for nobody's answer: the card says none. Every open item's owner line, a teammate's comment
told to your session too: bin/owners.py; one held by your session's prompt in its window: bin/promptwait.py."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
from core import messenger  # noqa: E402
import answerclock  # noqa: E402
from myprs import api as myprs  # noqa: E402
from checksession import api as checksession  # noqa: E402
from checksession.api import checktell  # noqa: E402
from devsession.api import devsession  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
from health import api as health  # noqa: E402
import owners  # noqa: E402
import promptwait  # noqa: E402
import prwatch  # noqa: E402
from thread.api import replytext  # noqa: E402
import takeover  # noqa: E402
import tellcard  # noqa: E402
import threadreview  # noqa: E402
import ticketsession  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

LATE = timedelta(minutes=5)                            # a question with no answer by then says why
ASKS = "the review asks: {question} · Open terminal to answer it"
DIFF_WORD = {thread.YOU: replytext.STAGED}             # a diff's first word by who sent it; else replytext.DIFF


def late_why(config, repo_name, number, entry, since, now, listed):
    """Why the review has not answered yet, or "" while it is not late. A review idle with a question in its window,
    which nobody reads, says so at once. listed(): Claude Code's session list."""
    if thread.due(entry, thread.REVIEW)[0]:              # not given yet: an older why is not this one's
        return "it reaches the review once its pass ends" if threadreview.busy(config, repo_name, number) \
            else "on its way to the review"
    if entry.get("nobody"):
        return entry["nobody"]
    state, session = threadreview.answering(config, repo_name, number, listed())
    question = threadreview.asks(session) if state == "idle" else ""
    if question:
        return ASKS.format(question=question)
    if now < prwatch.parse_stamp(since) + LATE:
        return ""
    return f"the review's session runs but did not answer ({state}): Open terminal shows it" if state \
        else "the review's session ended: your session's next message opens it again"


def replies(entry):
    """{finding id: [{"who", "at", "parts"}]}: each finding's replies, oldest first, as the page draws them."""
    def shown(one):
        word = DIFF_WORD.get(one.get("from"), replytext.DIFF)
        return {"who": one["who"], "at": one["at"], "parts": replytext.parts(one["text"], one.get("diff"), word)}
    return {key: [shown(one) for one in said] for key, said in thread.threads(entry).items()}


def waiting(config, repo_name, number, entry, now, listed, quiet=()):
    """{finding id: {"since", "why"}} of the findings waiting for the review's answer (thread.waiting()), but the
    quiet ones (marked, or gone to you)."""
    found = {key: since for key, since in thread.waiting(entry).items() if key not in quiet}
    if not found:
        return {}
    why = late_why(config, repo_name, number, entry, min(found.values()), now, listed)
    return {one: {"since": since, "why": why} for one, since in found.items()}


def of(config, repo_name, number, review, listed, now=None):
    """The card's threads, or None when there is nothing to show: {"threads": replies(), "waiting": {id:
    {since, why}}, "told": {id: when}, "tell": the telling line}. listed(): Claude Code's session list, read once for
    all cards and only when a card needs it."""
    entry, auto = thread.of(config["state_dir"], repo_name, number), myprs.auto_fix_on(config, repo_name, number)
    settled = settle.of(config["state_dir"], repo_name, number)
    quiet = settle.quiet((review or {}).get("findings"), settled)
    unanswered = {key: at for key, at in thread.unanswered(entry).items() if key not in quiet} if auto else {}
    shown = {"threads": replies(entry), "told": unanswered,
             "waiting": waiting(config, repo_name, number, entry, now or prwatch.clock(), listed, quiet)}
    told = devtell.of(config, repo_name, number).get("told") or {}
    labels = takeover.comments(config, repo_name, number) if auto else []   # teammates' comments a session would fix
    if (findingwords.open_findings(review) or labels) and (auto or told) \
            or told.get("status") in messenger.MISSED:    # its Tell again
        branch, found = (review or {}).get("branch"), listed()
        chosen = ticketsession.chosen(config, repo_name, number, review, found)
        ids = [str(item.get("id")) for item in findingwords.open_findings(settle.work(review, settled))]
        near = [{"session": one["session"], "name": health.label(one), "branch": "this ticket"}
                for one in chosen["near"]]                # on the ticket, every one said no to the PR
        # an ended ticket's menu lists the story's live sessions only (chosen["sessions"]), never another story's
        other = [] if chosen["ended"] else near + devsession.elsewhere(config, repo_name, branch, found)
        menu = devsession.switchable(config, repo_name, chosen["sessions"] if chosen["ended"] else found,
                                     chosen["sessions"])
        tell = tellcard.card(config, repo_name, number, branch, chosen["sessions"], other, len(ids + labels),
                             chosen["ticket"], chosen["ended"], chosen["claimed"], menu)
        shown["tell"] = devstart.card(config, repo_name, number, review, tell, ids + labels)
    shown["owners"] = owners.of(repo_name, review, entry, answerclock.of(config, repo_name, number),
                                shown.get("tell"), told.get("name"), quiet,
                                checktell.failing_names(config, repo_name, number),
                                teamcomments.waiting(config["state_dir"], repo_name, number),
                                promptwait.waiting(config, repo_name, number, listed),
                                checksession.owner(config, repo_name, number))
    return shown if any(shown.values()) else None
