"""Ask for reviewers (flow.asks(), on by default), after each check inside the working hours: at the check after PR
Watch's session's PR on a ticket is first seen, a PR GitHub requested nobody on (no code owners) gets one recent
reviewer of its repo (bin/reviewask/), once. The PR is the one of yours that names the key, in the repo the session
works in, opened ready for review: an old draft is never asked. Never on a ticket you claimed, or whose session you
stopped. The start keeps "prSeen" (when the PR was first seen: GitHub requests its code owners by the next check) and
"reviewersAsked" (the logins, [] for nobody). One GitHub refuses goes to the Errors panel and is tried again."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from tickets import claims, failures, flow, pick, read, start, starts, work  # noqa: E402

NOT_ASKED = "{key}: PR Watch could not ask a reviewer on its PR"   # in the Errors panel, followed by why


def theirs(state_dir: str, record: dict) -> bool:
    """True while the ticket is PR Watch's session's: not stopped by you, not claimed by you (nor its story)."""
    return not record.get("byYou") and not claims.claimed(state_dir, record["key"],
                                                          read.story_of(state_dir, record["key"]))


def seen(record: dict, pr: dict) -> bool:
    """True for a PR of yours in the session's repo, opened ready for review (an old draft is never asked)."""
    return not pr.get("draft") and pr.get("repo") == record.get("repo")


def asking(record: dict) -> bool:
    """True once the PR was seen at an earlier check and nobody was asked yet."""
    return "prSeen" in record and "reviewersAsked" not in record


def ask(host: Host, config: dict, state_dir: str, story: str, record: dict, pr: dict) -> None:
    """One recent reviewer requested when GitHub requested nobody; kept in the start once it worked, one line in
    actions.log for whoever it asked."""
    repo, key = pick.watched(config, pr["repo"]), record["key"]
    if not repo:
        return
    try:
        logins = reviewask.first(host, config, repo, pr["number"])
    except Exception as failure:                          # GitHub refused, or did not answer: the next check again
        failures.failed(host, state_dir, NOT_ASKED.format(key=key), failure)
        return
    failures.worked(host, state_dir, NOT_ASKED.format(key=key))
    starts.settle(state_dir, story, record, dict(record, reviewersAsked=logins))
    if logins:
        host.log(state_dir, f"{key}: PR Watch asked {', '.join(logins)} to review PR #{pr['number']} in {pr['repo']}: "
                            f"GitHub requested nobody")


def ask_all(host: Host, state_dir: str, on: Callable[[dict], dict], working: bool) -> None:
    """Ask for reviewers' turn after a check. on(config): who is on each ticket from the dashboard's side (its "pr":
    your PR that names the key, {repo, number, draft}), asked once and only when a session is at its PR. working:
    inside the working hours."""
    config = start.config_of(host, state_dir)
    if not working or not flow.asks(config):
        return
    found = None
    for story, record in starts.kept(state_dir).items():
        key = record.get("key")
        if not key or work.record(state_dir, key).get("step") != work.PUSH or not theirs(state_dir, record):
            continue
        found = on(config) if found is None else found
        pr = (found.get(key) or {}).get("pr")
        if not pr or not seen(record, pr):                # none of yours names the key, or an old draft
            continue
        if "prSeen" not in record:                        # first seen: GitHub requests its code owners by the next
            starts.settle(state_dir, story, record, dict(record, prSeen=host.clock().strftime(clock.STAMP)))
        elif asking(record):
            ask(host, config, state_dir, story, record, pr)
