"""What Auto-push waits for before PR Watch pushes (bin/pushfixes.py): the review's read of your local
work at the head it reviewed, every finding of the PR's private review settled (fixed locally and checked by the
review, or agreed not a problem; none gone to you: bin/settle/) and every teammate's open comment settled by your
session's word (bin/teamcomments/: fixed, or not changed; none your call, none with no word), each comment's fix read
by the review after your session said it, and every change the ticket's session handed the fix session done and read
the same way (bin/handed/). settled() gives the ids the push carries (the findings fixed locally, then the comments
fixed, then the changes done; a staged change with none of these is "staged") or why not."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs.api import findingwords  # noqa: E402
import localreview  # noqa: E402
import selfreview  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from handed import api as handed  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402


STAGED = "staged"                                      # the id of a staged change that no finding, comment or hand names


def waits(names, why):
    return f"{', '.join(names)} wait{'s' if len(names) == 1 else ''} {why}"


def settled(config, repo_name, number, record):
    """(the ids to push, None) when everything is settled and the review read the work at its head, else ([], why
    not)."""
    if not localreview.current(record):
        return [], "the review has not read the local work at the head it reviewed"
    state_dir = config["state_dir"]
    comments = teamcomments.flow(state_dir, repo_name, number, record.get("head"), record["local"].get("at"))
    changes = handed.flow(state_dir, repo_name, number, record.get("head"), record["local"].get("at"))
    calls = settle.calls(record.get("findings") or [], settle.of(state_dir, repo_name, number)) + comments["calls"]
    if calls:
        return [], waits(calls, "for your call on the My PRs card")
    left = [str(item.get("id")) for item in findingwords.open_findings(record)]
    if left:
        return [], f"{', '.join(left)} still open"
    if comments["waiting"]:
        return [], waits(comments["waiting"], "for your session's word")
    if changes["open"]:
        return [], waits(changes["open"], "for the fix session to say it is done")
    unread = comments["unread"] + changes["unread"]
    if unread:
        return [], waits(unread, "for the review to read the fix")
    fixed = [str(item.get("id")) for item in record.get("findings") or []
             if isinstance(item, dict) and item.get("mark") == selfreview.LOCALLY] + comments["fixed"] \
        + changes["fixed"]
    if not fixed and fixpush.of(state_dir, repo_name, number).get("staged"):
        fixed = [STAGED]                                  # a change no id names (another PR's): read as staged, it pushes
    return (fixed, None) if fixed else ([], "nothing fixed locally to push")
