"""A ticket's checkout (<state_dir>/checkouts/.dev/<repo>-<KEY>, bin/devhands.py: made for its session) goes once every PR
of the ticket in that repo is merged or closed, no session runs in it and nothing in it is uncommitted, as a PR's
worktree does with its card (devstart.drop()). git removes the worktree and prunes; its branch stays. One line in
actions.log per folder removed; one that stays for a reason PR Watch can act on says why, once.

Why: the maintainer (2026-10-28), after the Mac froze with 13 of 15 folders in checkouts/.dev tickets' that were done for
days: "worktrees should be removed when PR is merged"."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cards.api import ticketkey  # noqa: E402
from core import github  # noqa: E402
from health import api as health  # noqa: E402
from tickets.api import branches  # noqa: E402
import devhands  # noqa: E402
import prwatch  # noqa: E402

told = set()                                           # the folders whose staying was said, once per process


def ticket_of(config, folder):
    """(the watched repo, the ticket's key) of a folder named <repo>-<KEY> in checkouts/.dev, else (None, None). A PR's
    folder (<repo>-<number>) is none."""
    for repo in sorted(config.get("repos") or [], key=lambda one: -len(one["name"])):
        key = folder[len(repo["name"]) + 1:] if folder.startswith(repo["name"] + "-") else ""
        if key and ticketkey.keys("title", key) == [key]:
            return repo, key
    return None, None


def open_on_cards(repos, name, key):
    """True when an open PR of the repo's cards (yours or a teammate's) names the key in its branch or title."""
    card = next((one for one in repos if one["name"] == name), {})
    return any(key in ticketkey.keys("branch", pr.get("branch")) + ticketkey.keys("title", pr.get("title"))
               for pr in (card.get("mine") or []) + (card.get("prs") or []))


def merged_or_closed(repo, key, ask=github.gh):
    """True when GitHub lists a PR of yours whose branch names the key and none of them is open; False with none, one
    open, or GitHub not answering."""
    try:
        listed = ask(repo["host"], "pr", "list", "-R", repo["repo"], "--author", "@me", "--state", "all", "--search", key,
                     "--json", "number,state,headRefName", "--limit", "20") or []
    except Exception:                                     # the next check asks again
        return False
    mine = [pr for pr in listed if branches.naming(key, [pr.get("headRefName") or ""])]
    return bool(mine) and all(str(pr.get("state")).upper() != "OPEN" for pr in mine)


def stays(why, where):
    """Said once per folder: why it stays."""
    if where in told:
        return []
    told.add(where)
    return [f"{os.path.basename(where)}: all its PRs are merged or closed, its checkout stays: {why}"]


def remove(config, repo, where):
    """git removes the worktree (never with force) and prunes; True when it went."""
    clone = os.path.join(config["state_dir"], "checkouts", repo["name"])
    gone = devhands.git(clone, "worktree", "remove", where).returncode == 0
    devhands.git(clone, "worktree", "prune")
    return gone


def drop_done(config, repos, ask=github.gh):
    """Each ticket's checkout whose PRs are all merged or closed and that nothing uses goes. repos: the last read's cards
    (a repo not read well keeps its folders). Returns what to log."""
    base = os.path.join(config["state_dir"], "checkouts", devhands.DEV)
    try:
        folders = sorted(os.listdir(base))
    except OSError:
        return []
    well = [repo for repo in repos if not repo.get("error") and not repo.get("stale") and not repo.get("waiting")
            and "mine" in repo]
    said, running = [], None
    for folder in folders:
        repo, key = ticket_of(config, folder)
        where = os.path.join(base, folder)
        if not repo or open_on_cards(well, repo["name"], key) or repo["name"] not in {one["name"] for one in well}:
            continue
        running = health.sessions() if running is None else running
        if running is None or any(one["cwd"] == where or one["cwd"].startswith(where + os.sep) for one in running):
            said += stays("a session runs in it", where) if running is not None else []
            continue
        if devhands.git(where, "status", "--porcelain").stdout.strip():
            said += stays("it holds uncommitted work", where)
        elif merged_or_closed(repo, key, ask) and remove(config, repo, where):
            said.append(f"{folder}: all its PRs are merged or closed, its checkout removed")
    return said
