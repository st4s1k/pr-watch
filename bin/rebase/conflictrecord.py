"""The conflict check's record (conflicts.py), <state_dir>/conflicts/<repo>.json: {"_default": the default branch,
"_seen": its first look is done, "<pr>": {main, head, base, files, after, lines, at, author, done (the "<head>
<files>" a pass was queued for), comment (the posted comment's id, files, head), suggested (yours: text, files, head,
main, after, at)}}; what your PR's card shows of it (card()). And its one suggestion comment on a PR: MARKER finds it
again (earlier()), delete() takes it off."""
from __future__ import annotations

import os
import sys
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.host import Host  # noqa: E402

FOLDER = "conflicts"
MARKER = "<!-- pr-watch:conflicts -->"                 # finds its own comment again


def path(config, repo_name):
    return os.path.join(config["state_dir"], FOLDER, f"{repo_name}.json")


def load(host, config, repo_name):
    return files.read_own(path(config, repo_name), host.report, state_dir=config["state_dir"])


def save(config, repo_name, data):
    os.makedirs(os.path.dirname(path(config, repo_name)), exist_ok=True)
    files.write_json(path(config, repo_name), data)


def of(host: Host, config: Dict[str, Any], repo_name: str, number: int) -> Dict[str, Any]:
    """One PR's record ({} for none)."""
    return load(host, config, repo_name).get(str(number)) or {}


def update(host, config, repo_name, number, **changes):
    data = load(host, config, repo_name)
    data[str(number)] = dict(data.get(str(number)) or {}, **changes)
    save(config, repo_name, data)


def card(host: Host, config: Dict[str, Any], repo_name: str, number: int, head: str) -> Optional[Dict[str, Any]]:
    """Your PR's card: {branch, files, after, main, at, suggestions (text or None), suggestedAt} while it conflicts
    at this head."""
    data = load(host, config, repo_name)
    now = data.get(str(number)) or {}
    if not now.get("files") or now.get("head") != head:
        return None
    kept = now.get("suggested") or {}
    same = kept.get("head") == head and sorted(kept.get("files") or []) == sorted(now["files"])
    return {"branch": data.get("_default") or "main", "files": now["files"], "after": now.get("after") or [],
            "main": (now.get("main") or "")[:7], "at": now.get("at"), "suggestions": kept.get("text") if same else None,
            "suggestedAt": kept.get("at") if same else None}


def delete(host, repo, comment_id):
    host.github.gh(repo["host"], "api", "-X", "DELETE", f"repos/{repo['repo']}/issues/comments/{int(comment_id)}")


def earlier(host, repo, number, known=None) -> List[Any]:
    """The ids of the suggestion comments of yours already on the PR (MARKER), also one whose id was lost (a PR that
    was a draft for a while); with the one the record names."""
    found = host.github.gh(repo["host"], "api",
                           f"repos/{repo['repo']}/issues/{int(number)}/comments?per_page=100") or []
    ids = [c.get("id") for c in found if isinstance(c, dict) and str(c.get("body") or "").startswith(MARKER)
           and (c.get("user") or {}).get("login") == repo["me"] and c.get("id")]
    return list(dict.fromkeys(([known] if known else []) + ids))
