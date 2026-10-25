"""The guard on PR Watch's own sessions (README.md beside it: what it takes, what it gives). The limits are a hook, not
words in a prompt: whatever a ticket's text or a comment says, the session cannot merge a PR, push anywhere but its
own branch, overwrite without --force-with-lease, write outside its own folders (and its Claude Code memory
folder), write to Jira (a ticket's session:
but comment on and move its ticket's family), or run PR Watch's own
command with a word not its own.
limits() names what a session may; settings() is the --settings its launch gets (a PreToolUse hook,
bin/sessionguard.py, with those limits); check() is the hook's answer for one tool call, read by its tool (READERS:
a shell command, a file's path, an MCP server's tool name)."""
from __future__ import annotations

import json
import os
import shlex
import sys
import tempfile
from typing import Callable, Dict, List, Mapping, Optional, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import claudesettings, home  # noqa: E402
from guard import bashcall, github, gitreads, jira, lent, memory, paths, searchreads  # noqa: E402

HOOK = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "sessionguard.py")
NOW_HOOK = os.path.join(os.path.dirname(HOOK), "nowhook.py")
MATCHER = "Bash|Monitor|Edit|Write|MultiEdit|NotebookEdit|mcp__.*"   # the tools that can change something
GUARD = paths.GUARD
NOW = "now"                                            # the `more` file's entry of what the session holds now
BASES = "bases"                                        # its entry of {branch: the commit PR Watch rebased it onto}
GRANTS = "devgrants"                                   # the state folder's folder of the `more` files (bin/devhands.py)
ALLOW = lent.ALLOW                                     # its entry of {PR: {folder, commands}} PR Watch handed it


def limits(folders: Sequence[str], branches: Sequence[str] = (), keys: Sequence[str] = (),
           jira_site: str = "", more: str = "", ctl_words: Sequence[str] = (), jira_keys: Sequence[str] = ()) -> Dict:
    """What a session may: write in `folders`, the temp folders and the memory folder Claude Code gives the first
    folder, the one it starts in (guard/memory.py), and nowhere else under Claude Code's config folder; push to `branches` or a branch with one of
    `keys` in its name; `jira_site` (Settings › Jira) is where it never writes. `more`: the file of
    what PR Watch gives it after its launch (grown()). `ctl_words`: the only words of pr-watch-ctl.sh it may run
    (ctlcall.py); none: every word. `jira_keys`: the ticket's family a ticket's session comments on and moves
    (guard/jira.py); none: no Jira write at all."""
    temp = [tempfile.gettempdir(), "/tmp"]
    own = [memory.folder(folders[0])] if folders and memory.folder(folders[0]) else []
    return {"folders": list(dict.fromkeys([*folders, *own, *temp])), "branches": list(branches), "keys": list(keys),
            "jira": _host(jira_site), **({"more": more} if more else {}),
            **({"ctl_words": list(ctl_words)} if ctl_words else {}),
            **({"jira_keys": list(jira_keys)} if jira_keys else {})}


def grown(limits: Dict) -> Dict:
    """`limits` with what PR Watch gave the session after its launch, read at each call from its `more` file: the folder
    and branch of each entry ({key: {"folder", "branch"}}: a PR of the session's ticket PR Watch made a worktree of
    for it, bin/devcheckouts.py), and the words and Jira keys its entry NOW names ({"ctl_words", "jira_keys"}: what
    the session holds under the running PR Watch, bin/sessiongrants.py), so a session started before an update gets
    the update's. New words only for a session given words at its launch (none: it runs every word). The commits a branch
    PR Watch rebased sits on (BASES, bin/fixmove.py) are read by pushes.py. As they are when there is none or it does
    not read. A session launched before the move to ~/.pr-watch (core/home.py) has a `more` path that is gone: its
    folders under the old state folder are read under the new one, and the file at the new one."""
    try:
        with open(str(limits.get("more") or "")) as source:
            given = json.load(source)
    except OSError:
        limits, more = _moved(limits)
        try:
            with open(more) as source:
                given = json.load(source)
        except (OSError, ValueError):
            return limits
    except ValueError:
        return limits
    given = given if isinstance(given, dict) else {}
    entries = [one for key, one in given.items() if key not in (NOW, BASES, ALLOW) and isinstance(one, dict)]
    grown: Dict = dict(limits, folders=_joined(limits.get("folders"), [one.get("folder") for one in entries]),
                 branches=_joined(limits.get("branches"), [one.get("branch") for one in entries]))
    now = given[NOW] if isinstance(given.get(NOW), dict) else {}
    if limits.get("ctl_words") and isinstance(now.get("ctl_words"), list):
        grown["ctl_words"] = _joined(limits["ctl_words"], now["ctl_words"])
    if isinstance(now.get("jira_keys"), list) and now["jira_keys"]:
        grown["jira_keys"] = _joined(limits.get("jira_keys"), now["jira_keys"])
    if lent.commands(given.get(ALLOW)):
        grown[lent.LENT] = lent.commands(given.get(ALLOW))
    if isinstance(given.get(BASES), dict):
        grown[BASES] = {str(branch): str(commit) for branch, commit in given[BASES].items()}
    return grown


def allowed(call: Mapping, limits: Dict) -> bool:
    """True when the shell command of `call` is one PR Watch lent the session after its launch (a rebase or a
    cherry-pick it handed, a word of pr-watch-ctl.sh a release gave), which its launch's permission list lacks: the
    hook says so (bin/sessionguard.py) and Claude Code runs it. `limits` are grown(); call it after check() passed."""
    given = call.get("tool_input")
    command = str(given.get("command") or "") if isinstance(given, dict) else ""
    return call.get("tool_name") == "Bash" and lent.allows(command, str(call.get("cwd") or ""), limits)


def _moved(limits: Dict) -> tuple:
    """(`limits` with its folders under the old state folder mapped to the new one, the `more` file at the new one):
    the old folder is the one above the launched `more` file's own (<state>/devgrants/<id>.json). Unchanged when
    `more` names none, sits outside a devgrants folder or the state did not move."""
    more = str(limits.get("more") or "")
    old, new = os.path.dirname(os.path.dirname(more)), home.state_dir()
    if not more or os.path.basename(os.path.dirname(more)) != GRANTS or old == new:
        return limits, more

    def now(folder: str) -> str:
        return os.path.join(new, os.path.relpath(folder, old)) if folder.startswith(old + os.sep) else folder
    return (dict(limits, folders=[now(folder) for folder in limits.get("folders", [])]),
            os.path.join(new, GRANTS, os.path.basename(more)))


def _joined(launched: Optional[Sequence[str]], given: Sequence[object]) -> list:
    """`launched`, then each of `given` not in it yet, each once; an empty one left out."""
    return list(dict.fromkeys([*(launched or []), *(str(one) for one in given if one)]))


def settings(limits: Dict, state_dir: str = "") -> str:
    """--settings for a session's launch: the guard as its PreToolUse hook, with `limits`, and Claude Code's attribution
    off (core/claudesettings.py). With `state_dir`, a Stop hook too: a turn that ends with background runs going and no
    `now` line set is sent back once (bin/devsession/nowhook.py)."""
    hook = {"type": "command", "command": f"{shlex.quote(HOOK)} {shlex.quote(json.dumps(limits))}"}
    hooks: Dict = {"PreToolUse": [{"matcher": MATCHER, "hooks": [hook]}]}
    if state_dir:
        hooks["Stop"] = [{"hooks": [{"type": "command", "command": f"{shlex.quote(NOW_HOOK)} {shlex.quote(state_dir)}"}]}]
    return claudesettings.dumps(hooks)


def git_reads() -> List[str]:
    """git's reading commands, for the allowed list of a session that reads in its folder (gitreads.py)."""
    return gitreads.allowed()


def git_reads_refused() -> List[str]:
    """git's options that run a command or write a file, for the same session's --disallowedTools."""
    return gitreads.denied()


def searches() -> List[str]:
    """grep, rg and find in Bash, for the allowed list of every session PR Watch starts with a fixed list
    (searchreads.py)."""
    return searchreads.allowed()


def searches_refused() -> List[str]:
    """Their options that run a command, write a file or read another config, for its --disallowedTools."""
    return searchreads.denied()


def check(call: Mapping, limits: Dict, env: Optional[Mapping[str, str]] = None) -> str:
    """Why the tool call `call` (Claude Code's hook input) may not run, in the session's words; "" when it may.
    `env`: the session's environment (HOME, TMPDIR for paths), os.environ by default."""
    tool, given = str(call.get("tool_name") or ""), call.get("tool_input")
    given = given if isinstance(given, dict) else {}
    cwd = str(call.get("cwd") or "") or None
    names = {key: str(value) for key, value in (os.environ if env is None else env).items()}
    reader = READERS.get(tool) or (_server_tool if tool.startswith("mcp__") else None)
    return reader(tool, given, cwd, names, limits) if reader else ""


def _command(tool, given, cwd, names, limits):
    return bashcall.refusal(str(given.get("command") or ""), cwd, names, limits)


def _edit(field):
    return lambda tool, given, cwd, names, limits: paths.refusal(str(given.get(field) or ""), cwd, names,
                                                                 limits.get("folders", []))


def _server_tool(tool, given, cwd, names, limits):
    return github.tool_refusal(tool) or jira.tool_refusal(tool)


READERS: Dict[str, Callable[[str, Dict, Optional[str], Dict[str, str], Dict], str]] = {
    "Bash": _command, "Monitor": _command,             # a shell command: what it runs
    "Edit": _edit("file_path"), "Write": _edit("file_path"), "MultiEdit": _edit("file_path"),
    "NotebookEdit": _edit("notebook_path"),            # a file: where it is
}


def _host(site: str) -> str:
    """The Jira site's host: "https://acme.atlassian.net/" → "acme.atlassian.net"."""
    site = site.strip().split("://", 1)[-1]
    return site.split("/", 1)[0]

# ---------- the modules moved in whole (core/moved.py): `from guard.api import buildcommands` ----------
from core import moved  # noqa: E402
MODULES = ("buildcommands", "buildprocs", "ghbrowser", "macwait")
__getattr__ = moved.reach(__name__, MODULES)
