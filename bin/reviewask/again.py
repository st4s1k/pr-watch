"""Ask again after fixes (Settings › Automation, `ask_again.on`, on by default): at each check, a person whose approval
or change request on a PR of yours a push lost is asked to review again, once per push, once their comments on it
are answered. Lost as Merge reads it (automerge's stands()): their review is of an earlier head that the head did
not only rebase, or GitHub dismissed it at an earlier head. A push that only rebased (git range-diff "=") loses
nothing, unless GitHub dismissed the approval. A teammate who only commented is asked too, once a push carried the
fixes of all their comments and each has its reply (commenters.py). Never a draft, never a bot, never you. One GitHub refuses (no
collaborator, an app GitHub knows as a person) counts as asked at that head and the others go on.

A PR's facts, as the top hands them (bin/mergefacts.py asking()): number, head, draft, reviewedBy (reviewed():
each person's latest approval, change request or dismissed review, with its commit), sameAs (the earlier heads
among those the head only rebased), unsure (those the compare could not tell yet: their reviewer waits for the next
check) and openFrom (the logins with a comment on it still open, theirs not answered, not marked) and commentsBehind (the
comments were read before the PR's last update: nobody is asked this check)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from automerge import api as automerge  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from reviewask import commenters, record, request  # noqa: E402

STATES = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")   # a review a push can lose; DISMISSED: GitHub dropped it
HOLDS = ("APPROVED", "CHANGES_REQUESTED")                # one that still holds at the commit it was given


def on(config):
    """Ask again after fixes: on unless config.json says false."""
    return (config.get("ask_again") or {}).get("on") is not False


def reviewed(latest, me):
    """[{"login", "state", "commit"}] of gh's latestReviews: each person's approval, change request or dismissed
    review, with the commit it was given at; yours and bots' left out."""
    return [{"login": review["author"]["login"], "state": review["state"],
             "commit": (review.get("commit") or {}).get("oid")}
            for review in latest or [] if isinstance(review, dict) and review.get("state") in STATES
            and (review.get("author") or {}).get("login") and not teamcomments.bot(review)
            and not teamcomments.same_login(review["author"]["login"], me)]


def lost(pr):
    """The logins whose review the push lost, sorted: dismissed, or given at a head that does not stand (one the
    compare could not tell yet waits; one with no commit in the read shows no push)."""
    unsure, head = set(pr.get("unsure") or []), pr.get("head")
    return sorted({review["login"] for review in pr.get("reviewedBy") or [] if review.get("commit") != head
                   and (review["state"] not in HOLDS
                        or review.get("commit") and not automerge.stands(pr, review["commit"])
                        and review["commit"] not in unsure)})


def to_compare(pr):
    """The commits of the reviews that would still hold, given at an earlier head: the compare tells whether the
    head only rebased them."""
    return sorted({review["commit"] for review in pr.get("reviewedBy") or [] if review["state"] in HOLDS
                   and review.get("commit") and review["commit"] != pr.get("head")})


def due(pr, asked):
    """The logins to ask now: lost, or only commented with a push carrying their fixes; not asked at this head, not
    requested, none of their comments still open. None while the comments read is older than the PR's last update
    (commentsBehind): theirs may not be in openFrom yet."""
    if pr.get("commentsBehind"):
        return []
    skip = {login.lower() for login in (pr.get("openFrom") or []) + (pr.get("requested") or [])}
    return [login for login in sorted(set(lost(pr)) | set(pr.get("commenters") or []))
            if login not in asked and login.lower() not in skip]


def run(host, config, repo, prs):
    """One repo's turn while the switch is on: prs, its open PRs of yours with their facts. Returns the actions.log
    lines it wrote. No answer from GitHub raises: the step's error, and the next check asks again."""
    state_dir, lines = config["state_dir"], []
    numbers = {int(pr["number"]) for pr in prs}
    record.forget(state_dir, repo["name"], numbers)
    automerge.forget_compares(state_dir, repo["name"], numbers)   # the compares Ask again asked for, Merge off too
    for pr in prs:
        key, head = f"{repo['name']}#{pr['number']}", pr.get("head")
        asked = record.asked_at(state_dir, key, head)
        logins = [] if pr.get("draft") or not head else due(pr, asked)
        reached = []
        for login in logins:
            if request.review(host, repo, pr["number"], login):
                reached.append(login)
            asked.append(login)                        # refused too: once per push
            record.asked_again(state_dir, key, head, asked, host.clock().strftime(clock.STAMP))
        if reached:
            lines.append(f"{repo['name']} PR {pr['number']}: asked {', '.join(reached)} to review again: a push "
                         f"since their review")
            host.log(state_dir, lines[-1])
    return lines
