"""PR Watch's releases on GitHub: the release list, the quick look whether it changed, an address read (an asset's
download), and which releases an update may take (Beta updates).

Beta updates (config update_beta, ⚙ Settings → Updates; off by default): a release GitHub marks as a pre-release is
a beta. bin/release.sh --prerelease publishes each new version as one, and --promote makes it a full release once
the tests job passed its full suite. Off, an update takes only full releases; on, the betas too. The desktop app reads
the mark in the list it updates from (a draft is not on it). A git checkout reads the same list for its release tags
and, with Beta updates off, takes only a tag the list shows as a published full release: a tag whose release is a
pre-release, still a draft, or not made yet (release.sh pushes the tag first) waits. A list that cannot be read now
keeps the last look's marks; with none ever read (a remote that is no GitHub repo, a host gh cannot read, a list
with no release at all), every tag counts as a full release, as before. Nothing goes back to an older version: an
install on a beta that Beta updates no longer takes waits for a newer full release, and one whose beta is promoted
has nothing new.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import urllib.error
import urllib.request
from typing import Any, Iterable, List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402
from core.log import one_line  # noqa: E402

LOGIN = "gh is not logged in to {host}, where the app's updates are: press Log in next to it on the setup page"
LIST_PATH = "repos/{repo}/releases?per_page=30"


def opened(url: str) -> Any:
    """An https (or file://, in the tests) address, opened to read what it answers."""
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith("file://"):
        raise RuntimeError(f"not read: {url} is not a local file (test sandbox)")
    return urllib.request.urlopen(url, timeout=120)


def read_url(url: str) -> bytes:
    """What an address answers."""
    with opened(url) as answer:
        return answer.read()


def save_url(url: str, target: str) -> None:
    """What an address answers, saved to `target` (an asset's download)."""
    with opened(url) as answer, open(target, "wb") as out:
        shutil.copyfileobj(answer, out)


def listed(host: str, repo: str) -> List[dict]:
    """The release list of host/repo as GitHub's API answers it, its newest 30 (drafts and pre-releases too). When
    they hold no full release (betas piled up), GitHub's Latest goes after them (bin/release.sh --promote sets it):
    the newest full release, which an update with Beta updates off takes."""
    entries = api(host, LIST_PATH.format(repo=repo), os.environ.get("PR_WATCH_RELEASES_API")) or []
    if entries and not any(full_release(entry) for entry in entries):
        try:
            latest = api(host, f"repos/{repo}/releases/latest")
        except Exception:                              # none yet (404), or not read now: the page alone
            latest = None
        entries = entries + ([latest] if full_release(latest) else [])
    return entries


def api(host: str, path: str, address: Optional[str] = None) -> Any:
    """What GitHub's API answers at `path`. gh reads it when it is logged in to the host; github.com also answers
    without a login (a public repo; `address` in its place in the tests), an Enterprise host does not."""
    try:
        return github.gh(host, "api", path, timeout=60)
    except Exception as failure:
        if host != "github.com":
            if isinstance(failure, OSError) or github.failure_kind(failure) == "auth":
                raise RuntimeError(LOGIN.format(host=host)) from None
            repo = "/".join(path.split("/")[1:3])       # repos/<owner>/<name>/…
            raise RuntimeError(f"could not read the releases of {host}/{repo}: {one_line(failure, 200)}") \
                from None
    return json.loads(read_url(address or f"https://api.github.com/{path}"))


def full_release(entry: Optional[dict]) -> bool:
    """True for a published release that is no pre-release."""
    return bool(entry and not entry.get("draft") and not entry.get("prerelease") and entry.get("tag_name"))


def ask(host: str, repo: str, etag: Optional[str]) -> Tuple[Optional[int], Optional[str]]:
    """One conditional request for the release list (If-None-Match): (status, ETag). 304: unchanged since `etag`;
    a tiny answer that does not count against the API limit (with a login; without, github.com counts it). gh when
    it answers; on github.com without a login the address (a file:// one in the tests has no ETag: the list's hash
    stands in). (None, None) when neither answers:
    no tries again, the next quick look is minutes away."""
    path = LIST_PATH.format(repo=repo)
    try:
        result = github.started(host, ["api", "-i", path, *(["-H", f"If-None-Match: {etag}"] if etag else [])],
                                timeout=30)
        answered = github.head(result.stdout)                       # gh exits 1 on a 304, its head printed
        if answered and answered[0] in (200, 304):
            return answered[0], answered[1] or etag
    except (OSError, subprocess.TimeoutExpired):
        pass
    if host != "github.com":
        return None, None
    url = os.environ.get("PR_WATCH_RELEASES_API") or f"https://api.github.com/{path}"
    try:
        if url.startswith("file://"):
            found = "sha256:" + hashlib.sha256(read_url(url)).hexdigest()
            return (304 if found == etag else 200), found
        if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1":
            return None, None
        request = urllib.request.Request(url, headers={"If-None-Match": etag} if etag else {})
        with urllib.request.urlopen(request, timeout=30) as answer:
            return answer.status, answer.headers.get("ETag")
    except urllib.error.HTTPError as answer:
        return (304, etag) if answer.code == 304 else (None, None)
    except Exception:
        return None, None


def marks(entries: Optional[List[dict]]) -> dict:
    """A git checkout's marks from GitHub's release list: {"betas": the tags of its published pre-releases,
    "fullReleases": the tags of its published full releases}; a draft is neither, not released yet. A list with no
    release at all (a fork with tags only): fullReleases None, every tag counts."""
    published = [entry for entry in entries or [] if not entry.get("draft") and entry.get("tag_name")]
    return {"betas": [entry["tag_name"] for entry in published if entry.get("prerelease")],
            "fullReleases": [entry["tag_name"] for entry in published if full_release(entry)] if entries else None}


def tag_marks(place: Optional[Tuple[str, str]]) -> Optional[dict]:
    """marks() of a git checkout's release list: place is (host, "owner/repo"), None for a remote that is no GitHub
    repo. None also when the list cannot be read now: the last look's marks stay."""
    if not place:
        return None
    try:
        return marks(listed(*place))
    except Exception:
        return None


def wanted(version: str, config: dict, betas: Iterable[str] = (), full: Optional[Sequence[str]] = None) -> bool:
    """True when an update may go to `version`: any with Beta updates on; else not one of `betas`, and when the full
    releases are known (`full`, a checkout's marks), one of them."""
    if config.get("update_beta"):
        return True
    return version not in (betas or ()) and (full is None or version in full)
