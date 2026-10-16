"""Merge's turn in one repo, at each check while Merge is on, and the line each card of yours shows.

A PR of yours into the repo's main branch with nothing to wait for (rules.py) is merged with `gh pr merge
--<method> --match-head-commit <the head it read>`: a push made since is never merged unread. Never --admin and never
GitHub's own auto-merge: the repo's branch rules still decide. A merge GitHub refuses is kept with its answer (the
card says it) and tried again at the next check, once; a new head starts again. A failure that is not GitHub's
answer (the network, GitHub down, the rate limit, the login) counts no try: it goes up as the step's error and the
next check tries again. A merge is one line in actions.log (Activity: "merged #73 · squash") and one notification.
One merge per repo at a check: main moved, so the others wait for the next check, which compares them with it."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, github, pagelink  # noqa: E402
from automerge import approval, record, rules  # noqa: E402

DEFAULTS = {"on": False, "method": "squash"}           # config.json's auto_merge: the switch, off by default
METHODS = (("squash", "Squash"), ("merge", "Merge commit"), ("rebase", "Rebase"))
TRIES = 2                                              # a refused merge: tried again at the next check, once
SAID = "gh pr merge: "                                 # core/github.py's start of gh's error
UNANSWERED = github.UNANSWERED                         # github.failure_kind()s that are no refusal of GitHub's


def on(config):
    """Merge on: the switch at the end of My PRs' flow, for every repo."""
    return (config.get("auto_merge") or {}).get("on") is True


def method(config):
    """How it merges (Settings → My PRs), squash unless set."""
    chosen = (config.get("auto_merge") or {}).get("method")
    return chosen if chosen in dict(METHODS) else DEFAULTS["method"]


def refusal(failure):
    """GitHub's answer to a refused merge, on one line, without gh's own start."""
    text = " ".join(str(failure).split())
    return text[len(SAID):] if text.startswith(SAID) else text


def line(config, records, repo_name, pr, main):
    """A card's line while Merge is on: {"kind": ready | waits | checks | held | blocked | base | refused | merged,
    "text"} (checks: it waits only for the required checks that run, rules.only_checks(); held: its story waits for
    someone, bin/waitmark.py; blocked: GitHub holds it, nothing on its card does); None while it is off. Merged:
    until the next check reads it so."""
    if not on(config):
        return None
    tried = record.at_head(records, f"{repo_name}#{pr['number']}", pr.get("head"))
    if tried.get("merged"):
        return {"kind": "merged", "text": f"merged · {tried.get('method')}"}
    kind, text = rules.waits(pr, main)
    if kind == "ready" and tried.get("refused"):
        again = " · tried again at the next check" if tried.get("tries", 0) < TRIES else " · tried again after a push"
        return {"kind": "refused", "text": f"not merged: {tried['refused']}{again}"}
    return {"kind": kind, "text": text}


def run(host, config, repo, prs, main):
    """One repo's turn: prs, its open PRs of yours with their facts (rules.py) and url; main, its default branch.
    The records of PRs no longer open go. Returns the actions.log lines it wrote."""
    state_dir, how, lines = config["state_dir"], method(config), []
    record.forget(state_dir, repo["name"], {int(pr["number"]) for pr in prs})
    approval.forget(state_dir, repo["name"], {int(pr["number"]) for pr in prs})
    records = record.of(state_dir)
    for pr in prs:
        key, head = f"{repo['name']}#{pr['number']}", pr.get("head")
        tried = record.at_head(records, key, head)
        if rules.waits(pr, main)[0] != "ready" or tried.get("merged") or tried.get("tries", 0) >= TRIES:
            continue
        at = host.clock().strftime(clock.STAMP)
        try:
            host.github.gh_text(repo["host"], "pr", "merge", str(pr["number"]), "-R", repo["repo"], f"--{how}",
                                "--match-head-commit", head, timeout=120)
        except RuntimeError as failure:
            if github.failure_kind(str(failure)) in UNANSWERED:
                raise
            why = refusal(failure)
            record.put(state_dir, key, {"head": head, "tries": tried.get("tries", 0) + 1, "refused": why, "at": at})
            lines.append(f"{repo['name']} PR {pr['number']}: not merged: {why}")
            host.log(state_dir, lines[-1])
            continue
        record.put(state_dir, key, {"head": head, "merged": at, "method": how, "at": at})
        lines.append(f"{repo['name']} PR {pr['number']}: merged #{pr['number']} · {how}")
        host.log(state_dir, lines[-1])
        host.notify(config, f"{repo['name']}: merged #{pr['number']} · {how}", url=pr.get("url"),
                    group=f"pr-watch-merge {key}", subtitle=pr.get("title"),
                    card=pagelink.card(repo["name"], pr["number"], mine=True))   # its Merged card on My PRs
        break                                          # main moved: the others are compared with it at the next check
    return lines
