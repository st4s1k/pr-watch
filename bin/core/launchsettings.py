"""A session's --settings as a file holding its allowed and refused tools, so tmux's command stays short. tmux sends
its whole command to its server as one message and refuses one over about 16 KB ("command too long"); Auto-fix's list
alone came to 15 KB on 2026-10-16 (the build commands of 9 watched repos, each Bash rule twice more behind rtk's
prefixes), and a ticket's session did not start. So --allowedTools and --disallowedTools go into the settings as
`permissions.allow` and `permissions.deny`, the same rules Claude Code reads from either, and --settings names the
file. A file is named by its content, so two sessions on the same settings share one; one unused for KEEP goes."""
from __future__ import annotations

import hashlib
import json
import os
from typing import List, Sequence

FOLDER, KEEP = "launch-settings", 30 * 86400
LISTS = {"--allowedTools": "allow", "--disallowedTools": "deny"}


def args(state_dir: str, settings: str, flags: Sequence[str], where: str = "") -> List[str]:
    """`--settings <file>` for the JSON `settings` with the rules of `flags`' --allowedTools and --disallowedTools in
    it, then `flags`' other flags. A list runs to the next flag (one starting with "--"). where: the session's folder,
    whose .mcp.json is its only servers' file."""
    data, rest, into = json.loads(settings), [], None
    rules = data.setdefault("permissions", {})
    for flag in flags:
        if flag.startswith("--"):
            into = LISTS.get(flag)
            if into:
                rules.setdefault(into, [])
                continue
        if into:
            rules[into].append(flag)
        else:
            rest.append(flag)
    own = os.path.join(where, ".mcp.json") if where else ""
    return ["--settings", write(state_dir, json.dumps(data, sort_keys=True)), "--strict-mcp-config",
            *(["--mcp-config", own] if os.path.isfile(own) else []), *rest]


def write(state_dir: str, text: str) -> str:
    """The file holding `text`, made or touched now; the files untouched for KEEP removed."""
    folder = os.path.join(state_dir, FOLDER)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, hashlib.sha256(text.encode()).hexdigest()[:16] + ".json")
    if os.path.exists(path):
        os.utime(path)
    else:
        with open(path + ".part", "w", encoding="utf-8") as out:
            out.write(text)
        os.replace(path + ".part", path)
    now = os.stat(path).st_mtime                       # made or touched just now: the clock without reading it
    for name in os.listdir(folder):
        old = os.path.join(folder, name)
        try:
            if now - os.stat(old).st_mtime > KEEP:
                os.remove(old)
        except OSError:
            pass
    return path

