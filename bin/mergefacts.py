"""What Merge (bin/automerge/) needs of a PR of yours besides what the check read on GitHub: its private review's
open findings and the fixes only in your checkout (of its head, also after an edit of its title or description), or
whether a review of an earlier head left some open; what waits for your call, its teammates' open comments and who
has yet to read your "not changed" reply to theirs, whether its private review runs or waits in line, whether
Auto-rebase pushed it at this check, how many of main's commits its head lacks (the check's compare, kept with the
card), who its story waits for outside GitHub (bin/waitmark.py), and the PR of its ticket it merges after
(bin/waits/after.py). of() for the dashboard's card
(dashboard/mine.py: it has them read already), read() for the watcher's step (bin/minesteps.py): the same facts
either way. asking(): Ask again's (bin/reviewask/), the same way."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from myprs.api import findingwords  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import waitmark  # noqa: E402
from automerge import api as automerge  # noqa: E402
from rebase import api as rebase  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from waits import api as waits  # noqa: E402


def reviewing(sessions, key):
    """True while the PR's private review runs or waits in line (background.listing(): "sessions" and "queue")."""
    running = (sessions.get("sessions") or {}).get(key)
    return bool(isinstance(running, dict) and running.get("phase") == "reviewing" or (sessions.get("queue") or {}).get(key))


def rebased(result, head):
    """True when Auto-rebase pushed this head over at this check: the cards still have the head it read."""
    return isinstance(result, dict) and result.get("state") == "rebased" and result.get("head") == head


def behind(pr):
    """How many of its base's commits the head lacks (main's, for a PR into main), from the compare the check kept
    with the card (myprs.compared(): {"tip", "behind", "base"}); None when the check has no compare of it."""
    count = (pr.get("compared") or {}).get("behind")
    return count if isinstance(count, int) else None


def open_threads(team):
    """A card's teammates' threads still open: not answered, not marked."""
    return [thread for thread in (team or {}).get("threads") or []
            if not thread.get("mark") and not thread.get("answered")]


def readers(team):
    """The logins Merge waits for to read your "not changed" reply (bin/teamcomments/readback.py), sorted; a thread
    you marked on the card waits for nobody."""
    return sorted({thread["unread"] for thread in (team or {}).get("threads") or []
                   if thread.get("unread") and not thread.get("mark")})


def of(pr, record, calls, team, busy, pushed, waiting=None, same_as=(), after=None):
    """The card's facts for automerge's rules: pr as the check read it, with the counts of what is open on it.
    waiting: who its story waits for (waitmark.who()), or None; same_as: the earlier heads a person approved that
    this head only rebased (automerge's compare); after: the PR it merges after (waits.after_of()), or None."""
    found, local = findingwords.open_findings(record), [f for f in (record or {}).get("findings") or []
                                                        if isinstance(f, dict) and f.get("mark") == selfreview.LOCALLY]
    of_head = bool(record) and selfreview.current(record, pr.get("head") or "")   # an edit since keeps them
    comments = open_threads(team)
    return dict(pr, findings=len(found) if of_head else 0, local=len(local) if of_head else 0,
                stale=bool(found or local) and not of_head, calls=len(calls or []), comments=len(comments),
                readers=readers(team),
                reviewing=busy, rebased=pushed, behind=behind(pr), waitsFor=waiting, sameAs=list(same_as),
                after=after)


def same_as(config, repo, pr, commits=None):
    """The earlier heads that the head only rebased: compared in pr-watch's clone (git range-diff, bin/rebase/), once
    per head. commits: those asked about; by default the ones a person approved, only while GitHub says approved."""
    if commits is None and pr.get("reviewDecision") != "APPROVED":
        return []
    head = pr.get("head") or ""
    return automerge.compare_approvals(
        config["state_dir"], f"{repo['name']}#{pr['number']}", pr,
        lambda old: bool(rebase.same_patches(prwatch.HOST, config, repo, pr["number"], old, None, head)), commits)


def open_from(config, repo, pr):
    """The logins with a comment in a thread of the PR still open (not answered, not marked), as the card counts
    them: whoever opened it or added to it."""
    team = teamcomments.card(config["state_dir"], repo["name"], pr["number"])
    return sorted({one.get("by") for thread in open_threads(team) for one in [thread] + (thread.get("comments") or [])}
                  - {None})


def commenters(config, repo, pr):
    """The teammates who only commented, to ask again (bin/reviewask/commenters.py)."""
    return reviewask.commenters(teamcomments.card(config["state_dir"], repo["name"], pr["number"]), pr.get("head"),
                                repo["me"])


def comments_behind(config, repo, pr):
    """True when the teammates' comments were read before the PR's last update (a PR never read is left to the feature being off): a review that came in since may have
    comments not read yet, so openFrom cannot be trusted this check."""
    read = teamcomments.read.read(config["state_dir"]).get(f"{repo['name']}#{pr['number']}")
    return bool(read and pr.get("updatedAt") and read.get("updatedAt") != pr.get("updatedAt"))


def asking(config, repo, pr):
    """Ask again's facts (bin/reviewask/): the card's, with sameAs over each reviewer's commit (a compare only when
    one is of an earlier head), unsure (those the compare could not tell yet), openFrom and commenters."""
    if pr.get("draft") or not pr.get("head"):
        return dict(pr, sameAs=[], unsure=[], openFrom=[])   # Ask again passes it: nothing to compare
    commits = reviewask.to_compare(pr)
    same = same_as(config, repo, pr, commits) if commits else []
    unsure = automerge.not_compared(config["state_dir"], f"{repo['name']}#{pr['number']}", pr.get("head"), commits)
    return dict(pr, sameAs=same, unsure=unsure, openFrom=open_from(config, repo, pr),
                commenters=commenters(config, repo, pr), commentsBehind=comments_behind(config, repo, pr))


def read(config, repo, pr, sessions):
    """of() for the watcher: each part read from the state folder, as the card reads it; and "reviewed", True when
    its private review read this head and this title and description (My tickets' Ready, bin/tickets/ticketflow.py)."""
    name, number, head = repo["name"], pr["number"], pr.get("head") or ""
    review = selfreview.read(config, name, number)
    record = localreview.record_at(config, repo, number, head, review)
    current = selfreview.up_to_date(record, head)
    return dict(of(pr, record, needsyou.of(config, name, number, record, head, current),
                   teamcomments.card(config["state_dir"], name, number), reviewing(sessions, f"{name}#{number}"),
                   rebased(rebase.results(prwatch.HOST, config, name).get(int(number)), head),
                   waitmark.who(config, name, number, review or pr), same_as(config, repo, pr),
                   waits.after_of(config["state_dir"], f"{name}#{number}")), reviewed=current)
