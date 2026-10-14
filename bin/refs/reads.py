"""What a pass reads of the reference repos: one file, a folder's names, a git grep and a web link, each at the commit
the last sync recorded (refs.py), never from the folder's own files. A read notes on stderr when the repo was never
fetched here, its last sync failed, or is over an hour old."""
from __future__ import annotations

import re
import sys
import urllib.parse
from datetime import datetime
from typing import TYPE_CHECKING, Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import parse_stamp  # noqa: E402
from core.git import has, text, unattended  # noqa: E402
from refs.refs import OLD, Record, ago, as_of, blank, default_branch, find, folders, readable, saved, tip  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host

LINES = re.compile(r"(\d+)(?:-L?(\d+))?")
# grep options whose value may be the next word (-A 3); -e takes the pattern the same way
VALUED = ("-A", "-B", "-C", "-m", "--after-context", "--before-context", "--context", "--max-count", "--max-depth")


def commit_read(config: Dict[str, Any], path: str, name: str) -> Tuple[Record, str]:
    """(record, commit): the commit the last sync recorded, else what origin/<default branch> has here now. Raises
    when the folder cannot be read."""
    record = {**blank(path, name), **saved(config).get(path, {}), "name": name}
    try:
        readable(path)
    except RuntimeError as failure:
        raise RuntimeError(f"{name}: {failure}") from None
    if record["sha"] and has(path, record["sha"]):
        return record, record["sha"]
    try:
        record["branch"] = default_branch(path, record["branch"])
    except RuntimeError:
        raise RuntimeError(f"{name}: nothing fetched here yet; run refs.py sync") from None
    return record, tip(path, record["branch"])


def note(record: Record, commit: str, now: datetime) -> Optional[str]:
    """A line for stderr when what is read may not be the latest main, else None."""
    reading = f"reading {record['branch']} at {commit[:7]}"
    if record["error"]:
        return f"note: {record['name']}: {record['error']}; {reading} {as_of(record)}"
    if not record["fetchedAt"]:
        return f"note: {record['name']}: never fetched here; {reading} as the folder has it (refs.py sync fetches it)"
    if now - parse_stamp(record["fetchedAt"]) > OLD:
        return f"note: {record['name']}: fetched {ago(record['fetchedAt'], now)}; refs.py sync reads the latest main"
    return None


def reading(host: Host, config: Dict[str, Any], key: str) -> Tuple[str, Record, str]:
    """(folder, record, commit) of one repo, with the note on stderr when it is due."""
    path, name = find(config, key)
    record, commit = commit_read(config, path, name)
    warning = note(record, commit, host.clock())
    if warning:
        print(warning, file=sys.stderr)
    return path, record, commit


def show(host: Host, config: Dict[str, Any], key: str, target: str) -> None:
    path, _, commit = reading(host, config, key)
    sys.stdout.buffer.write(unattended(path, "show", f"{commit}:{target.strip('/')}")[1])


def ls(host: Host, config: Dict[str, Any], key: str, folder: str = "") -> None:
    path, _, commit = reading(host, config, key)
    tree = f"{commit}:{folder.strip('/')}" if folder.strip("/") else commit
    for entry in unattended(path, "ls-tree", "-z", tree)[1].decode(errors="replace").split("\0"):
        if entry:
            info, name = entry.split("\t", 1)
            print(name + ("/" if info.split()[1] == "tree" else ""))


def grep(host: Host, config: Dict[str, Any], args: List[str]) -> bool:
    """git grep at the commit read, in one repo or all. Returns True when something matched."""
    paths: List[str] = []
    if "--" in args:
        args, paths = args[:args.index("--")], args[args.index("--") + 1:]
    options: List[str] = []
    patterns: List[str] = []
    while args and args[0].startswith("-"):
        option = args.pop(0)
        if option in ("-e", *VALUED) and args:
            (patterns if option == "-e" else options).extend([option, args.pop(0)])
        else:
            options.append(option)
    if not patterns and args:
        patterns = ["-e", args.pop(0)]
    if not patterns or len(args) > 1:
        raise RuntimeError("grep [<option>...] <pattern> [<repo>] [-- <path>...]")
    matched = False
    for key in args or list(folders(config)):
        try:
            path, record, commit = reading(host, config, key)
        except RuntimeError as failure:
            if args:
                raise
            print(f"refs.py: {failure}", file=sys.stderr)   # one repo that cannot be read: search the others
            continue
        code, out = unattended(path, "grep", "-n", "-I", *options, *patterns, commit, "--", *paths, codes=(0, 1))
        for line in out.decode(errors="replace").splitlines():   # "<commit>:<path>:<line>:<text>" -> "<repo>:..."
            print(record["name"] + line[len(commit):] if line.startswith(commit + ":") else line)
        matched = matched or code == 0
    return matched


def web_url(remote: str) -> Optional[str]:
    """https://<host>/<owner>/<repo> for a GitHub remote URL (https, ssh or user@host:owner/repo), else None."""
    url = remote.strip()
    found = re.match(r"^(?:https?|ssh|git)://(?:[^@/]+@)?([^/:]+)(?::\d+)?/([^/]+/[^/]+?)(?:\.git)?/?$", url) \
        or re.match(r"^(?:[^@/]+@)?([^/:]+):(?!/)([^/]+/[^/]+?)(?:\.git)?/?$", url)
    return f"https://{found.group(1)}/{found.group(2)}" if found else None


def permalink(host: Host, config: Dict[str, Any], key: str, target: str, lines: Optional[str] = None) -> str:
    """The web link to one file or folder at the commit read (a line or a range of lines on a file)."""
    path, record, commit = reading(host, config, key)
    remote = unattended(path, "config", "--get", "remote.origin.url", codes=(0, 1))[1].decode().strip()   # as written
    base = web_url(remote)
    if not base:
        raise RuntimeError(f"{record['name']}: origin ({remote or 'none'}) is not a GitHub URL")
    target = target.strip("/")
    kind = text(path, "cat-file", "-t", f"{commit}:{target}") if target else "tree"
    url = f"{base}/{'tree' if kind == 'tree' else 'blob'}/{commit}/{urllib.parse.quote(target)}"
    if lines:
        found = LINES.fullmatch(str(lines).lstrip("L"))
        if not found:
            raise RuntimeError(f"not a line or a range of lines: {lines}")
        url += f"#L{found.group(1)}" + (f"-L{found.group(2)}" if found.group(2) else "")
    return url
