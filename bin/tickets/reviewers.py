"""Ask for reviewers (flow.asks(), on by default), after each check inside the working hours: at the check after PR
Watch's session's PR on a ticket is first seen, a PR GitHub requested nobody on (no code owners) gets one recent
reviewer of its repo (bin/reviewask/), once. The PR is the one of yours that names the key, in a watched repo. A draft
of it is marked ready (`gh pr ready`) at the check, whatever Ask for reviewers says, and asked at a later one. Never on
a ticket you claimed, or whose session you stopped. The ticket's session.json keeps "prSeen" (when the PR was first
seen: GitHub requests its code owners by the next check) and "reviewersAsked" (the logins, [] for nobody), so a story
whose session moved on to its next subtask changes nothing. One GitHub refuses goes to the Errors panel and is tried
again."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from tickets import claims, failures, flow, pick, read, start, starts, work  # noqa: E402

NOT_ASKED = "{key}: PR Watch could not ask a reviewer on its PR"   # in the Errors panel, followed by why
NOT_READY = "{key}: PR Watch could not mark its draft PR ready"   # the same, for a draft


def theirs(state_dir: str, key: str, said: dict) -> bool:
    """True while the ticket is PR Watch's session's: not stopped by you (its start, or said: work.record()), not
    claimed by you (nor its story)."""
    story = read.story_of(state_dir, key)
    return not said.get("stopped") and not (starts.of(state_dir, key, story)[1] or {}).get("byYou") \
        and not claims.claimed(state_dir, key, story)


def asking(said: dict) -> bool:
    """True once the PR was seen at an earlier check and nobody was asked yet."""
    return "prSeen" in said and "reviewersAsked" not in said


def ask(host: Host, config: dict, state_dir: str, key: str, pr: dict) -> None:
    """One recent reviewer requested when GitHub requested nobody; kept on the ticket once it worked, one line in
    actions.log for whoever it asked."""
    repo = pick.watched(config, pr["repo"])
    if not repo:
        return
    try:
        logins = reviewask.first(host, config, repo, pr["number"])
    except Exception as failure:                          # GitHub refused, or did not answer: the next check again
        failures.failed(host, state_dir, NOT_ASKED.format(key=key), failure)
        return
    failures.worked(host, state_dir, NOT_ASKED.format(key=key))
    work.mark(state_dir, key, reviewersAsked=logins)
    if logins:
        host.log(state_dir, f"{key}: PR Watch asked {', '.join(logins)} to review PR #{pr['number']} in {pr['repo']}: "
                            f"GitHub requested nobody")


def ready(host: Host, config: dict, state_dir: str, key: str, pr: dict) -> None:
    """`gh pr ready` on the session's draft PR, one line in actions.log. The next check sees it ready."""
    repo = pick.watched(config, pr["repo"])
    if not repo:
        return
    try:
        host.github.gh_text(repo["host"], "pr", "ready", str(pr["number"]), "-R", repo["repo"])
    except Exception as failure:                          # GitHub refused, or did not answer: the next check again
        failures.failed(host, state_dir, NOT_READY.format(key=key), failure)
        return
    failures.worked(host, state_dir, NOT_READY.format(key=key))
    host.log(state_dir, f"{key}: PR Watch marked PR #{pr['number']} in {pr['repo']} ready for review: its session "
                        f"opened it as a draft")


def ask_all(host: Host, state_dir: str, on: Callable[[dict], dict], working: bool) -> None:
    """Ask for reviewers' turn after a check. on(config): who is on each ticket from the dashboard's side (its "pr":
    your PR that names the key, {repo, number, draft}), a draft marked ready, a reviewer asked once; only when a
    session is at its PR. working: inside the working hours."""
    config = start.config_of(host, state_dir)
    if not working:
        return
    found = None
    for key in sorted(work.worked(state_dir)):
        said = work.record(state_dir, key)
        if said.get("step") != work.PUSH or not theirs(state_dir, key, said):
            continue
        found = on(config) if found is None else found
        pr = (found.get(key) or {}).get("pr")
        if not pr or not pick.watched(config, pr["repo"]):   # none of yours names the key, or one of a repo not watched
            continue
        if pr.get("draft"):
            ready(host, config, state_dir, key, pr)
        elif not flow.asks(config):
            continue
        elif "prSeen" not in said:                        # first seen: GitHub requests its code owners by the next
            work.mark(state_dir, key, prSeen=host.clock().strftime(clock.STAMP))
        elif asking(said):
            ask(host, config, state_dir, key, pr)
