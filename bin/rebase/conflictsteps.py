"""The conflict pass's two steps (the session's commands `watch-prs.py conflict-start` and `conflict-end`, which the
top runs: bin/conflictpass.py's command()). start_info(): what the session needs, printed: per conflicting file the
PR's change, main's change since the PR's base and the merge's conflict hunks (conflicthunks.py), read in pr-watch's
own clone.
end(): the session's suggestions file (FILE_NAME, one "## <path>" per conflicting file) posted as ONE PR comment, the
earlier one deleted; or, on your own PR, kept for the My PRs card (nothing on GitHub). No lock, approval, change
request or triage note."""
from __future__ import annotations

import os
import sys
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git, github  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import conflictrecord  # noqa: E402
from rebase.conflicthunks import cut, hunks  # noqa: E402

FILE_NAME = "conflicts.md"                             # the suggestions file, in the session's own folder


def start_info(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, own: str) -> int:
    """conflict-start: what the session needs, printed. 0, or 3 when nothing is in conflict any more."""
    now = conflictrecord.of(host, config, repo["name"], number)
    files, main, head = now.get("files") or [], now.get("main"), now.get("head")
    if not files or not main or not head:
        print(f"PR {number} has no conflict with main now: stop with conflict-end --none.")
        return 3
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    git.use(where, repo)
    base = now.get("base") or git.run(where, "merge-base", main, head)[1]
    code, out, _ = git.run(where, "merge-tree", "--write-tree", "--no-messages", main, head, timeout=120)
    tree = out.splitlines()[0] if out else ""
    print(f"PR {number} of {repo['repo']}: head {head[:12]}, main {main[:12]}, the PR's base on main {base[:12]}.")
    print(f"In conflict: {', '.join(files)}." + (f" Merged into main since: {', '.join(now['after'])}."
                                                    if now.get("after") else ""))
    try:                                              # an older pass's file is never posted again
        os.remove(os.path.join(own, FILE_NAME))
    except OSError:
        pass
    print(f"Write the suggestions to: {os.path.join(own, FILE_NAME)}\n")
    for name in files:
        print(f"=== {name}\n--- the PR's change (git diff {base[:7]}..{head[:7]})")
        print(cut(git.run(where, "diff", "--no-color", f"{base}..{head}", "--", name, timeout=60)[1]) or "(none)")
        print(f"--- main's change since the PR's base (git diff {base[:7]}..{main[:7]})")
        print(cut(git.run(where, "diff", "--no-color", f"{base}..{main}", "--", name, timeout=60)[1]) or "(none)")
        merged = git.run(where, "show", f"{tree}:{name}", timeout=60)[1] if tree and code in (0, 1) else ""
        print("--- the merge's conflict hunks (line numbers of the merged file)")
        print(cut(hunks(merged)) or "(the file itself conflicts: deleted on one side, or added on both)")
        print()
    return 0


def read_file(own: str, files: Any) -> Tuple[Optional[str], Optional[str]]:
    """(text, problem): the session's suggestions file, checked: one "## <path>" per conflicting file."""
    try:
        with open(os.path.join(own, FILE_NAME)) as source:
            text = source.read().strip()
    except OSError:
        return None, f"no file {os.path.join(own, FILE_NAME)}: write it first"
    if not text:
        return None, "the suggestions file is empty"
    named = {line[3:].strip().strip("`") for line in text.splitlines() if line.startswith("## ")}
    missing = [name for name in files if name not in named]
    if missing:
        return None, f"no \"## <path>\" section for {', '.join(missing)}"
    return text, None


def comment_body(text, now):
    after = f" after {', '.join(now['after'])} merged" if now.get("after") else ""
    return "\n".join([conflictrecord.MARKER, f"**Conflicts with main**{after}: suggestions to resolve them; the author "
                      "decides.", "", text])      # no footer naming the app (the maintainer, 2026-10-09)


def end(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, own: str, private: bool,
        none: bool = False) -> Tuple[int, str]:
    """conflict-end: (exit code, message). Your PR: the suggestions kept for the card; else one comment posted (its
    link in the message), the earlier one deleted. --none: nothing kept or posted."""
    if none:
        return 0, "conflict pass ended; nothing posted"
    now = conflictrecord.of(host, config, repo["name"], number)
    files = now.get("files") or []
    if not files:
        return 0, "no conflict with main any more: nothing posted"
    text, problem = read_file(own, files)
    if problem or text is None:
        return 1, problem or ""
    stamp = host.clock().strftime(STAMP)
    if private:
        conflictrecord.update(host, config, repo["name"], number, suggested={
            "text": text, "files": files, "head": now["head"], "main": now["main"], "after": now.get("after") or [],
            "at": stamp})
        host.log(config["state_dir"], f"{repo['name']} PR {number}: conflict suggestions kept on its card")
        return 0, "suggestions kept on the My PRs card, the whole file; nothing went to GitHub"
    problem = github.login_problem(repo["host"], repo["me"])
    if problem:
        return 1, problem
    old = conflictrecord.earlier(host, repo, number, (now.get("comment") or {}).get("id"))
    posted = host.github.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
                            "-f", f"body={comment_body(text, now)}") or {}
    conflictrecord.update(host, config, repo["name"], number, comment={"id": posted.get("id"), "files": files,
                                                                 "head": now["head"], "at": stamp})
    deleted = []
    for comment_id in old:
        try:
            conflictrecord.delete(host, repo, comment_id)
            deleted.append(comment_id)
        except Exception as failure:
            host.log(config["state_dir"], f"{repo['name']} PR {number}: older suggestion comment not deleted: "
                                          f"{one_line(failure, 160)}")
    host.log(config["state_dir"], f"{repo['name']} PR {number}: conflict suggestions posted"
                                  + (" (replacing the earlier comment)" if deleted else ""))
    link = f": {posted['html_url']}" if posted.get("html_url") else ""   # the session has no gh read of it
    return 0, (f"suggestions posted as one PR comment{link}, the whole file"
               + (", the earlier one deleted" if deleted else ""))
