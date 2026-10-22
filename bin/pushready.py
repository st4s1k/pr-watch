"""What Auto-push waits for before your session is told to push (bin/pushfixes.py): the review's read of your local
work at the head it reviewed, every finding of the PR's private review settled (fixed locally and checked by the
review, or agreed not a problem; none gone to you: bin/settle/) and every teammate's open comment settled by your
session's word (bin/teamcomments/: fixed, or not changed; none your call, none with no word), each comment's fix read
by the review after your session said it, and every change the ticket's session handed the fix session done and read
the same way (bin/handed/). settled() gives the ids the push carries (the findings fixed locally, then the comments
fixed, then the changes done) or why not; fixes() gives each its few words for that message."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs.api import findingwords  # noqa: E402
import localreview  # noqa: E402
import selfreview  # noqa: E402
from handed import api as handed  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402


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
    return (fixed, None) if fixed else ([], "nothing fixed locally to push")


def fixes(config, repo_name, number, record, ids):
    """[(id, its few words)] for the message to your session: a finding's agreed fix (else its problem), a comment's
    who, where and why, a handed change's who and what."""
    state_dir = config["state_dir"]
    entries = settle.of(state_dir, repo_name, number)
    said = dict(teamcomments.fixes(state_dir, repo_name, number), **handed.fixes(state_dir, repo_name, number))
    problems = {str(item.get("id")): item.get("problem") for item in record.get("findings") or []
                if isinstance(item, dict)}
    return [(one, said.get(one) or (entries.get(one) or {}).get("fix") or problems.get(one)) for one in ids]
