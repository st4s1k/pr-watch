"""Ready by itself, the last step of My tickets' flow (flow.READY): after each check, inside the working hours, the
draft PR of PR Watch's session on a ticket is marked ready for review (`gh pr ready`) once every criterion of its
plan is done, it is into the repo's default branch with its checks run and passed, and no test waits for someone
(readywait.py: what the row says it waits for), and My PRs' private review has read its head and leaves nothing open
(Facts.waits_for()). The PR is the one of yours that names the key, in the repo the session works in. Never on a
ticket you claimed, or whose session you stopped: then it is yours. Marked once: the start keeps "ready" (when), and
your PR's card then says it is no draft. One GitHub refuses goes to the Errors panel and is tried again at the next
check. At the check after, by then with the code owners GitHub requested, Ask for reviewers (flow.asks(), on by
default) asks one recent reviewer of the repo when GitHub requested nobody (bin/reviewask/), once: the start keeps
"reviewersAsked" (the logins, [] for nobody)."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
from tickets import claims, failures, flow, pick, read, readywait, start, starts, work  # noqa: E402

FAILED = "{key}: PR Watch could not mark its draft PR ready"   # in the Errors panel, followed by why
NOT_ASKED = "{key}: PR Watch could not ask a reviewer on its PR"   # the same, for Ask for reviewers


def tested(said: dict) -> bool:
    """True when every criterion of the session's plan is done."""
    listed = (said.get("plan") or {}).get("criteria") or []
    return bool(listed) and all(one["status"] == "done" for one in listed)


def theirs(state_dir: str, record: dict) -> bool:
    """True while the ticket is PR Watch's session's: not stopped by you, not claimed by you (nor its story)."""
    return not record.get("byYou") and not claims.claimed(state_dir, record["key"],
                                                          read.story_of(state_dir, record["key"]))


def due(said: dict, record: dict, pr: dict | None) -> bool:
    """True for a draft PR of the session's ticket, in its repo, opened at step "pr", every criterion done, nothing
    of its own holding it (readywait.py), not marked before."""
    return (said.get("step") == work.PUSH and not said.get("stopped") and tested(said) and not record.get("ready")
            and bool(pr) and bool(pr.get("draft")) and pr.get("repo") == record.get("repo")
            and not readywait.words(said, pr))


def asking(config: dict, record: dict, pr: dict | None) -> bool:
    """True for the PR Ready marked, open and no draft, while Ask for reviewers is on and has not asked yet."""
    return (flow.asks(config) and bool(record.get("ready")) and "reviewersAsked" not in record and bool(pr)
            and not pr.get("draft") and pr.get("repo") == record.get("repo"))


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
        host.log(state_dir, f"{key}: Ready asked {', '.join(logins)} to review PR #{pr['number']} in {pr['repo']}: "
                            f"GitHub requested nobody")


def mark(host: Host, config: dict, state_dir: str, story: str, record: dict, pr: dict) -> None:
    """`gh pr ready` on the PR; kept in the start once it worked, one line in actions.log."""
    repo, key = pick.watched(config, pr["repo"]), record["key"]
    if not repo:
        return                                            # a repo no longer watched: nothing to mark there
    try:
        host.github.gh_text(repo["host"], "pr", "ready", str(pr["number"]), "-R", repo["repo"])
    except Exception as failure:                          # GitHub refused, or did not answer: the next check again
        failures.failed(host, state_dir, FAILED.format(key=key), failure)
        return
    failures.worked(host, state_dir, FAILED.format(key=key))
    starts.settle(state_dir, story, record, dict(record, ready=host.clock().strftime(clock.STAMP)))
    host.log(state_dir, f"{key}: Ready by itself on My tickets: PR #{pr['number']} in {pr['repo']} is ready for "
                        f"review; it is into {pr['main']}, its checks passed and its private review left nothing open")


def ready(host: Host, state_dir: str, on: Callable[[dict], dict], facts: flow.Facts, working: bool) -> None:
    """Ready's turn after a check. on(config): who is on each ticket from the dashboard's side (its "pr": your PR
    that names the key, {repo, number, draft, base, main, checks}), asked once and only when a session is at its
    draft PR. working: inside the working hours."""
    config = start.config_of(host, state_dir)
    if not working or not flow.on(config, flow.READY):
        return
    found = None
    for story, record in starts.kept(state_dir).items():
        key = record.get("key")
        said = work.record(state_dir, key) if key else {}
        if said.get("step") != work.PUSH or not theirs(state_dir, record):
            continue
        found = on(config) if found is None else found
        pr = (found.get(key) or {}).get("pr")
        if not pr:                                        # no PR of yours names the key: nothing to ask or mark
            continue
        if asking(config, record, pr):
            ask(host, config, state_dir, story, record, pr)
        elif due(said, record, pr) and not facts.waits_for(config, pr):
            mark(host, config, state_dir, story, record, pr)
