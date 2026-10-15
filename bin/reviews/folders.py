"""The folder a pass works in: its repo's own (repos[].folder, a folder of yours), else pr-watch's clone of the repo
(<state_dir>/checkouts/<repo>, checkout(): fetched before each start, marked trusted for Claude Code, .claude/ kept
out of git), where each pass gets a worktree of its own (checkouts/.passes/<repo>-<PR>, own_copy()), removed when its
session closes (drop_copy()). The worktree itself is made by the top's make_folder() (bin/passfolder.py)."""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
from typing import Any, Dict, Iterable, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.log import one_line  # noqa: E402
from reviews import records  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from reviews.top import Top  # noqa: E402

COPIES = ".passes"                                     # checkouts/.passes/: each pass's own folder (own_copy())
PRIVATE = ".private"                                   # where a version before COPIES put the private reviews' ones


def clone_of(config: Dict[str, Any], repo: Dict[str, Any]) -> str:
    """pr-watch's own clone of a repo with no folder of yours (repos[].folder): <state_dir>/checkouts/<name>."""
    return git.clone_folder(config["state_dir"], repo["name"])


def checkout(top: Top, config: Dict[str, Any], repo: Dict[str, Any]) -> str:
    """The folder a session for this repo runs in, fetched: its repos[].folder, else <state_dir>/checkouts/<name>, a
    clone pr-watch keeps (core/git.py's own_clone(): without file contents until they are read, git's own tidy-up
    off). The fetch moves only origin's branches, so the pass diffs against today's main; it never touches the files
    or your branches."""
    if repo.get("folder"):
        if not os.path.isdir(repo["folder"]):
            raise RuntimeError(f"folder {repo['folder']} not found")
        where = repo["folder"]
    else:
        where = clone_of(config, repo)
        git.own_clone(top.gh_text, repo, where)
        trust(top, config, where)
        exclude_claude(where)
    git.ask_origin(where, git.fetchable(where), "fetch", "--quiet", "origin")
    return where


def own_copy(top: Top, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any], where: str,
             session: str) -> Optional[str]:
    """A pass's own folder: a worktree of pr-watch's clone `where`, at the PR's head (the top's make_folder()), one
    per PR (<state_dir>/checkouts/.passes/<repo>-<PR>, made again for each pass), so passes on several PRs of one
    repo (side by side: auto_review.at_once) never share a folder, also while their windows stay open for questions.
    While a reopened session works in that folder (Claude Code finds a session by its folder), the new pass gets
    <repo>-<PR>-<first 8 of its session id>. drop_copy() removes it when its session closes. None: the session runs
    in `where` (a folder of yours, repos[].folder: pr-watch adds nothing to your repos, so it takes one pass at a time;
    a clone with no commit yet, or a git that fails: one pass at a time there too)."""
    if repo.get("folder"):
        return None
    path = os.path.join(config["state_dir"], "checkouts", COPIES, f"{repo['name']}-{int(entry['pr'])}")
    if path in records.held_copies(config):
        path += f"-{session[:8]}"
    drop_copy(config, {"repo": repo["name"], "copy": path})   # its last pass's, if left: start() closes that window
    if not top.make_folder(where, repo, entry["pr"], path):
        return None
    trust(top, config, path)
    return path


def sweep_copies(config: Dict[str, Any], sessions: Dict[str, Any]) -> None:
    """Removes the passes' own folders no session record names (one left when its record was lost; an older
    version's in checkouts/.private)."""
    named = {record.get("copy") for record in sessions.values() if isinstance(record, dict)} \
        | records.held_copies(config)
    for kept in (COPIES, PRIVATE):
        folder = os.path.join(config["state_dir"], "checkouts", kept)
        for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
            path = os.path.join(folder, name)
            if path not in named:                         # <repo>-<PR>-<session>, or an older version's <repo>-<PR>
                drop_copy(config, {"repo": re.sub(r"-\d+(?:-[0-9a-f]{8})?$", "", name), "copy": path})


def drop_copy(config: Dict[str, Any], record: Optional[Dict[str, Any]], reopened: bool = False,
              kinds: Iterable[str] = (COPIES, PRIVATE)) -> None:
    """Removes a pass's own folder (own_copy(), record["copy"], in one of the checkouts/ `kinds`) once its session is
    closed; never one a reopened session works in, but by that session's own close (reopened)."""
    path, folders = (record or {}).get("copy"), [os.path.join(config["state_dir"], "checkouts", kind) for kind in kinds]
    if not record or not path or os.path.dirname(path) not in folders:
        return                                            # only a folder own_copy() made
    if not reopened and path in records.held_copies(config):
        return
    clone = os.path.join(config["state_dir"], "checkouts", record["repo"])
    try:
        subprocess.run(["git", "-C", clone, "worktree", "remove", "--force", path], capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        pass
    shutil.rmtree(path, ignore_errors=True)               # also when git could not remove it: prune forgets it then
    try:
        subprocess.run(["git", "-C", clone, "worktree", "prune"], capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        pass


def exclude_claude(where: str) -> None:
    """Puts `.claude/` in the copy's .git/info/exclude, once: what a review session leaves there (Claude Code's own
    folder) can never be staged. Only in pr-watch's own copies; a folder of yours is left as it is."""
    path = os.path.join(where, ".git", "info", "exclude")
    try:
        with open(path) as source:
            text = source.read()
    except FileNotFoundError:
        text = ""
    if ".claude/" in text.split("\n"):
        return
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "a") as out:
        out.write(("\n" if text and not text.endswith("\n") else "") + ".claude/\n")


def trust(top: Top, config: Dict[str, Any], where: str) -> None:
    """Marks one of pr-watch's own copies trusted for Claude Code, so the first review there does not stop at "Is this
    a project you created or one you trust?" and wait for an answer nobody gives. pr-watch made the copy itself from
    a watched repo; a folder of yours (repos[].folder) keeps the question. Claude Code keeps the answer per folder in
    ~/.claude.json (projects[<folder>].hasTrustDialogAccepted): every other key stays, a copy of the file goes to
    <state_dir>/backups/ before the first change, and the file is replaced in one step. One that does not read is
    left alone and reported: the session then asks, as before."""
    path = os.path.join(os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~"), ".claude.json")
    folder = os.path.realpath(where)
    try:
        with open(path) as found:
            data = json.load(found)
    except FileNotFoundError:
        data = None
    except (OSError, ValueError) as failure:
        top.report(top.SOURCE, "warning", f"{folder} not marked trusted for Claude Code: {path} does not read",
                   detail=one_line(failure, 300), state_dir=config["state_dir"],
                   fix_hint="The first review there asks \"Is this a project you trust?\": answer it once "
                            "(Open terminal on its card), or fix the file.")
        return
    if data is not None and not isinstance(data, dict):
        return
    if (((data or {}).get("projects") or {}).get(folder) or {}).get("hasTrustDialogAccepted") is True:
        return
    if data is not None:
        backups = os.path.join(config["state_dir"], "backups")
        os.makedirs(backups, exist_ok=True)
        shutil.copy2(path, os.path.join(backups, f".claude.json.{stamp(top.clock())}"))
    data = data or {}
    data.setdefault("projects", {}).setdefault(folder, {})["hasTrustDialogAccepted"] = True
    with open(path + ".pr-watch.tmp", "w") as out:
        json.dump(data, out, indent=2)
    if os.path.exists(path):
        shutil.copymode(path, path + ".pr-watch.tmp")
    os.replace(path + ".pr-watch.tmp", path)
