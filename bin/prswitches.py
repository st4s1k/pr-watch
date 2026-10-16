#!/usr/bin/python3
"""One PR's switches, for a session or a script, and My PRs' line of pr-watch-ctl.sh status. Read-only.

    pr-watch-ctl.sh switches <repo> <pr> [--json]    one line per switch, or one object (--json) for a script
    prswitches.py status                             My PRs' Enable switches on one line, for status

Each switch in plain words, the PR's own value where there is one (Auto-fix, Auto-push: the card's) and the Enable
switch behind it: "Auto-push on, but Enable Auto-push is off" while that one holds it. The others are one switch for
every PR of yours: Auto-review (My PRs' Auto review), Auto-merge (with its method), Auto-rebase (with the working
hours). A PR that is not yours, not open or not read from GitHub: one line why, exit 1; an unknown repo too.
--json keeps a stable shape: a field is added, never renamed or removed.

Why: a ticket-workflow session (2026-10-13) had to check whether PR Watch rebases, pushes and merges a PR
before it acts on its own, and read config.json for it; the maintainer: "yes, queue both".
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from automerge import api as automerge  # noqa: E402
from core import github  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase  # noqa: E402
from thread.api import key_of  # noqa: E402
import minereview  # noqa: E402
import prwatch  # noqa: E402

ENABLE_FIX, ENABLE_PUSH = "Enable Auto-fix", "Enable Auto-push"


def own_fix(config, repo_name, number):
    return myprs.auto_fixes(config).get(key_of(repo_name, number)) is True    # a PR not seen yet: off


def own_push(config, repo_name, number):
    return fixpush.on(config["state_dir"], repo_name, number)


def everywhere(on):
    return lambda config, repo_name, number: on(config)


def no_more(config, now, on):
    return {}, ""


def merge_more(config, now, on):
    method = automerge.method(config)
    return {"method": method}, f" ({method})" if on else ""


def rebase_more(config, now, on):
    hours = prwatch.working_hours(config, now)
    window = hours["window"]
    when = window if window in ("always", "all day") else f"{window}, {'inside' if hours['active'] else 'outside'} now"
    return {"hours": {"window": window, "inside": hours["active"]}}, " (all repos)" + (f" · {when}" if on else "")


# key: (name, its value (config, repo name, number), the Enable switches that hold it, in order: (name, on(config)),
#       its more fields and words (config, now, on) -> (fields, words))
SWITCHES = {"auto_review": ("Auto-review", everywhere(minereview.on), (), no_more),
            "auto_fix": ("Auto-fix", own_fix, ((ENABLE_FIX, myprs.auto_fix_enabled),), no_more),
            "auto_push": ("Auto-push", own_push, ((ENABLE_PUSH, fixpush.enabled), (ENABLE_FIX, myprs.auto_fix_enabled)),
                          no_more),
            "auto_merge": ("Auto-merge", everywhere(automerge.on), (), merge_more),
            "auto_rebase": ("Auto-rebase", everywhere(rebase.on), (), rebase_more)}


def switch(config, key, repo_name, number, now):
    name, value, holders, more = SWITCHES[key]
    on = value(config, repo_name, number)
    held = next((holder for holder, enabled in holders if not enabled(config)), None) if on else None
    fields, more_words = more(config, now, on)
    words = f"{name} {'on' if on else 'off'}{more_words}" + (f", but {held} is off" if held else "")
    return {"on": on, "held_by": held, "active": on and not held, "words": words, **fields}


def read(config, repo_name, number, now=None):
    """{"repo", "pr", and per switch {"on", "held_by", "active", "words", …}}; now: local time (default: the clock)."""
    now = now or prwatch.clock().astimezone()
    return {"repo": repo_name, "pr": int(number),
            **{key: switch(config, key, repo_name, number, now) for key in SWITCHES}}


def lines(shown):
    return [shown[key]["words"] for key in SWITCHES]


def status_line(config):
    """My PRs' Enable switches, for pr-watch-ctl.sh status."""
    said = [("Auto-fix", myprs.auto_fix_enabled), ("Auto-push", fixpush.enabled), ("Auto-merge", automerge.on),
            ("Auto-rebase", rebase.on)]
    return "My PRs: " + " · ".join(f"{name} {'on' if on(config) else 'off'}" for name, on in said)


def refusal(repo, number, read_pr):
    """Why the PR has no switches of yours (one line), or None: open and yours."""
    what = f"{repo['name']} #{number}"
    try:
        pr = read_pr(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "state,author")
    except Exception as failure:                       # offline, gh gone
        return f"{what} not read: {prwatch.one_line(failure)}"
    if pr.get("state") != "OPEN":
        return f"{what} is {str(pr.get('state')).lower()}: My PRs' switches are on open PRs only"
    login = (pr.get("author") or {}).get("login")
    if login != repo.get("me"):
        return f"{what} is not yours (by {login}): My PRs' switches are on your own PRs only"
    return None


def main(args, config=None, read_pr=github.once, now=None):
    """The command; returns its exit code."""
    as_json = "--json" in args
    args = [arg for arg in args if arg != "--json"]
    if len(args) != 2 or not args[1].isdigit():
        sys.exit(__doc__)
    config = config or prwatch.load()
    repo, number = prwatch.find_repo(config, args[0]), int(args[1])
    why = refusal(repo, number, read_pr)
    if why:
        print(why)
        return 1
    shown = read(config, repo["name"], number, now)
    print(json.dumps(shown, ensure_ascii=False, indent=1) if as_json else "\n".join(lines(shown)))
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["status"]:
        print(status_line(prwatch.load()))
    else:
        sys.exit(main(sys.argv[1:]))
