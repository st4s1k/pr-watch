"""A git checkout's releases: its upstream branch and the release tags fetched from it, the version of a commit, the
CHANGELOG.md sections a commit has, the release cut (bin/release.sh), and the checkout's own changes.

A release is a tag vX.Y.Z on the upstream branch (bin/release.sh cuts one). The version of a copy: its release tag
when HEAD is one ("v1.2.0"); after a release, that tag and how many commits HEAD is past it ("v1.2.0+3", e.g. a
checkout of main); with no release in its history, the short commit.

CHANGELOG.md: the changes since the last release sit on top under "## Unreleased", one "### <title>" each with its
bullets; bin/release.sh turns that heading into "## vX.Y.Z · YYYY-MM-DD". The sections from before releases,
"## <date> · [<short sha> · ]<title>" with bullets, stay as they are.

The upstream branch is config "update_branch" ("main" = <remote>/main, or "origin/main"); empty means the current
branch's upstream."""
from __future__ import annotations

import fcntl
import os
import re
import subprocess
import sys
from datetime import date
from typing import List, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.installed import REPO_DIR  # noqa: E402
from updates import notes  # noqa: E402

RELEASE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def git(*args: str, timeout: float = 60, check: bool = True, strip: bool = True) -> str:
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_SSH_COMMAND="ssh -o BatchMode=yes -o LogLevel=ERROR")
    result = subprocess.run(["git", "-C", REPO_DIR, *args], capture_output=True, text=True, timeout=timeout, env=env)
    if check and result.returncode != 0:
        raise RuntimeError(f"git {args[0]}: {(result.stderr or result.stdout).strip()[:240]}")
    return result.stdout.strip() if strip else result.stdout


def upstream(config: dict) -> Tuple[str, str, str]:
    """(remote, branch, ref) to update from, e.g. ("origin", "main", "origin/main")."""
    remotes = git("remote").split()
    wanted = (config.get("update_branch") or "").strip()
    if not wanted:
        try:
            wanted = git("rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}")
        except RuntimeError:
            raise RuntimeError("the current branch has no upstream; set update_branch (e.g. main)")
    head, _, rest = wanted.partition("/")
    if rest and head in remotes:
        return head, rest, wanted
    try:
        current = git("rev-parse", "--abbrev-ref", "HEAD")
        remote = git("config", f"branch.{current}.remote", check=False) or "origin"
    except RuntimeError:
        remote = "origin"
    return remote, wanted, f"{remote}/{wanted}"


def fetched_ref(config: dict) -> str:
    """The upstream ref ("origin/main"), once it was fetched; RuntimeError when there is no upstream, or it was never
    fetched (Update from branch in ⚙ Settings names one that is not here yet)."""
    _, _, ref = upstream(config)
    git("rev-parse", "--verify", f"{ref}^{{commit}}")
    return ref


def fetch_tags(config: dict) -> None:
    """Fetches the upstream branch and the release tags (a release tag moved upstream moves here too). An https
    remote falls back to gh as the credential helper. One fetch at a time: two at once (the dashboard's look at
    its start and a click on Check for updates) fail to lock the ref, so a second one waits for the first."""
    remote, branch, _ = upstream(config)
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1":
        url = git("remote", "get-url", remote, check=False)
        if not (url.startswith("/") or url.startswith("file://")):
            raise RuntimeError(f"fetch skipped: {remote} is not a local folder (test sandbox)")
    refs = [f"+refs/heads/{branch}:refs/remotes/{remote}/{branch}", "+refs/tags/v*:refs/tags/v*"]
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], ".fetch.lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            git("fetch", "--quiet", "--no-tags", remote, *refs)
            return
        except (RuntimeError, subprocess.TimeoutExpired) as first:
            url = git("remote", "get-url", remote, check=False)
            if not url.startswith("https://"):
                raise RuntimeError(f"fetch failed: {first}") from None
        git("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential", "fetch", "--quiet",
            "--no-tags", remote, *refs)


def changelog(commit: str = "HEAD") -> List[dict]:
    """The CHANGELOG.md sections of a commit, newest first: [{version, date, sha, title, lines, parts}]. A release
    ("## v1.2.0 · 2026-10-01") has its version as title and its changes in parts, [{title, lines}] from each
    "### <title>"; "## Unreleased" the same, with no version or date. A section from before releases has its
    date, sha (or None) and title, and its bullets in lines."""
    return notes.sections(git("show", f"{commit}:CHANGELOG.md", check=False))


def release_key(tag: str) -> Tuple[int, ...]:
    """A release tag's numbers, to sort by: "v1.10.0" -> (1, 10, 0). ValueError for a tag that is no release."""
    found = RELEASE.match(tag)
    if not found:
        raise ValueError(f"{tag} is no release (vX.Y.Z)")
    return tuple(int(number) for number in found.groups())


def releases(commit: Optional[str] = None) -> List[str]:
    """The release tags (vX.Y.Z) in a commit's history (None: all of them here), newest first."""
    listed = git("tag", "--list", "v*", *(["--merged", commit] if commit else []))
    return sorted((tag for tag in listed.split() if RELEASE.match(tag)), key=release_key, reverse=True)


def version(commit: str = "HEAD") -> Tuple[str, Optional[str]]:
    """(the version shown for a commit, the release it is or comes after): ("v1.2.0", "v1.2.0"), three commits
    later ("v1.2.0+3", "v1.2.0"), with no release in its history ("1a2b3c4", None)."""
    tags = releases(commit)
    if not tags:
        return git("rev-parse", commit)[:7], None
    after = int(git("rev-list", "--count", f"{tags[0]}..{commit}"))
    return (f"{tags[0]}+{after}" if after else tags[0]), tags[0]


def new_entries(release: str, since: Optional[str]) -> List[dict]:
    """The release sections an update to `release` brings: those in its CHANGELOG.md after the release `since`
    (None: every one), up to and with `release`."""
    low, high = release_key(since) if since else (), release_key(release)
    return [entry for entry in changelog(release) if entry["version"] and low < release_key(entry["version"]) <= high]


def new_release(release: str) -> Optional[str]:
    """Why `release` cannot be the next release (not vX.Y.Z, a tag already, not newer than every release tag
    here), or None."""
    if not RELEASE.match(release):
        return f"{release or 'no version'}: a release is named like v1.2.0"
    tags = releases()
    if release in tags:
        return f"{release} exists already"
    if tags and release_key(release) <= release_key(tags[0]):
        return f"{release} is not newer than {tags[0]}, the newest release"
    return None


def cut_release(release: str, write: bool = True) -> str:
    """bin/release.sh's changelog step (also where no config.json is): checks that `release` is newer than every
    release tag here and that CHANGELOG.md starts with a "## Unreleased" section that says something, turns that
    heading into "## vX.Y.Z · <today>" (not with write False: --dry-run) and returns the section: the release notes.
    ValueError says why not."""
    problem = new_release(release)
    if problem:
        raise ValueError(problem)
    path = os.path.join(REPO_DIR, "CHANGELOG.md")
    with open(path) as source:
        text = source.read()
    text, release_notes = notes.cut(text, release, date.today().isoformat())
    if write:
        with open(path, "w") as out:
            out.write(text)
    return release_notes


def changed(old: str, new: str, *paths: str) -> bool:
    """True when something under `paths` differs between two commits."""
    return bool(git("diff", "--name-only", old, new, "--", *paths))


def skill_names(commit: str) -> Set[str]:
    """The skills a commit ships (its skills/ folder's folders)."""
    listing = git("ls-tree", "--name-only", f"{commit}:skills", check=False)
    return set(listing.split()) if listing else set()


def changed_files(*paths: str) -> List[str]:
    """The tracked files of this checkout with local changes (under `paths`, when given)."""
    listing = git("status", "--porcelain", "--untracked-files=no", *(["--", *paths] if paths else []), strip=False)
    return [path for line in listing.splitlines() if line.strip() for path in line[3:].split(" -> ")]  # a rename: both
