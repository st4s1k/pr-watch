"""code: git grep, or one file, in a watched repo at origin's main: fetched first (only origin's main moves), read from
the commit, never from the work tree. The folder is the repo's own (repos[].folder), else the clone pr-watch keeps."""
import os
import sys
from typing import Any, List, Mapping, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chatreads.repos import repo_of  # noqa: E402
from core import git  # noqa: E402
from refs import api as refs  # noqa: E402

LINES = 300                                            # lines of a search printed: a hard limit, said when it cuts
FILE = 1 << 20                                         # bytes of a file printed
WIDTH = 500                                            # letters of a line of a search printed
SLOW = 120                                             # seconds a read may take: PR Watch's own clone fetches each file it reads


def folder_of(config: Mapping[str, Any], repo: Mapping[str, Any]) -> str:
    """The git folder to read the repo from: its own folder, else pr-watch's clone. Raises ValueError, with why."""
    own = os.path.expanduser(repo.get("folder") or "")
    clone = git.clone_folder(config["state_dir"], repo["name"])
    for folder in (own, clone):
        if folder and os.path.isdir(folder):
            return folder
    raise ValueError(f"{repo['name']} has no folder here to read: set one in Settings › Repos & rules")


def checked_path(path: str) -> str:
    """`path` when it is a plain path inside the repo (it may hold a glob), else ValueError."""
    parts = path.split("/")
    if not path or path[0] in "-:/" or ".." in parts or "\0" in path or "\n" in path:
        raise ValueError(f"{path!r} is not a path inside the repo")
    return path


def main_of(host: Any, repo: Mapping[str, Any], folder: str) -> str:
    """The commit of origin's main after a fetch. A fetch that failed is said on stderr and the last good commit read;
    none at all raises RuntimeError."""
    record = refs.fetch_one(host, folder, repo["name"], {})
    if record["error"]:
        print(f"note: {repo['name']}: {record['error']}; reading {record['branch'] or 'main'} as it was fetched last", file=sys.stderr)
    if not record["sha"]:
        raise RuntimeError(f"{repo['name']}: nothing fetched from origin yet")
    return record["sha"]


def split(rest: List[str]) -> Tuple[str, List[str]]:
    """(pattern, paths) of `<pattern> [-- <path>...]`."""
    if "--" in rest:
        rest, paths = rest[:rest.index("--")], rest[rest.index("--") + 1:]
    else:
        paths = []
    if len(rest) != 1 or not rest[0] or "\0" in rest[0] or "\n" in rest[0]:
        raise ValueError("code takes one pattern: code <repo> <pattern> [-- <path>...] | code <repo> show <path>")
    return rest[0], [checked_path(path) for path in paths]


def show(folder: str, commit: str, path: str) -> int:
    """One file at the commit, up to FILE bytes."""
    data = git.unattended(folder, "show", f"{commit}:{checked_path(path)}", timeout=SLOW)[1]
    if b"\0" in data[:8000]:
        raise RuntimeError(f"{path} is a binary file: not shown")
    sys.stdout.write(data[:FILE].decode(errors="replace"))
    if len(data) > FILE:
        print(f"\ncut at {FILE} of {len(data)} bytes")
    return 0


def grep(repo: Mapping[str, Any], folder: str, commit: str, pattern: str, paths: List[str]) -> int:
    """git grep at the commit; exit 1 for no match."""
    found, out = git.unattended(folder, "grep", "-n", "-I", "-e", pattern, commit, "--", *paths, timeout=SLOW,
                              codes=(0, 1))
    lines = out.decode(errors="replace").splitlines()
    for line in lines[:LINES]:                          # "<commit>:<path>:<line>:<text>" -> "<repo>:<path>:..."
        print((repo["name"] + line[len(commit):] if line.startswith(commit + ":") else line)[:WIDTH])
    if len(lines) > LINES:
        print(f"cut at {LINES} of {len(lines)} lines: narrow it with -- <path>")
    return 0 if found == 0 else 1


def run(host: Any, config: Mapping[str, Any], rest: List[str], reads: Any) -> int:
    if len(rest) < 2:
        raise ValueError("code <repo> <pattern> [-- <path>...] | code <repo> show <path>")
    repo = repo_of(config, rest[0])
    if rest[1] == "show":
        if len(rest) != 3:
            raise ValueError("code <repo> show <path>")
        checked_path(rest[2])
        arguments = (rest[2],)
    else:
        arguments = split(rest[1:])
    folder = folder_of(config, repo)
    commit = main_of(host, repo, folder)
    return show(folder, commit, *arguments) if rest[1] == "show" else grep(repo, folder, commit, *arguments)
