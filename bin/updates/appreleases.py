"""The desktop app's releases: the app (this copy sits in PR Watch.app/Contents/Resources/pr-watch, with no git)
follows the same releases on GitHub instead of tags: its VERSION file is its version, its UPSTREAM file
(host/owner/repo) where they are. A look reads the releases with gh (github.com also answers without a login). A
release is an update only once its DMG and the DMG's .sha256 are attached."""
from __future__ import annotations

import os
import re
import sys
from typing import List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from core.installed import REPO_DIR  # noqa: E402
from updates import notes, releases, state  # noqa: E402
from updates.checkout import RELEASE, release_key  # noqa: E402

NO_UPSTREAM = "this app does not say where its releases are (no UPSTREAM file in it)"


def read_file(path: str) -> str:
    try:
        with open(path) as source:
            return source.read().strip()
    except OSError:
        return ""


def own_changelog() -> List[dict]:
    """The sections of this copy's own CHANGELOG.md (the app has no git; after a swap, the new one's)."""
    return notes.sections(read_file(os.path.join(REPO_DIR, "CHANGELOG.md")))


def place(url: str) -> Optional[Tuple[str, str]]:
    """(host, "owner/repo") of a git remote's address: git@host:owner/repo.git, https://host/owner/repo(.git) or
    ssh://git@host[:port]/owner/repo.git. None for a local folder, or anything else (bin/release.sh and
    bin/build-app.sh write it into the app as its UPSTREAM)."""
    found = re.match(r"^[a-z+]+://(?:[^@/]+@)?([^/:]+)(?::\d+)?/(.+)$", url or "") \
        or re.match(r"^(?:[^@/]+@)?([^/:]+):(?!/)(.+)$", url or "")
    if not found:
        return None
    host, repo = found.group(1), re.sub(r"\.git$", "", found.group(2).strip("/"))
    return (host, repo) if repo.count("/") == 1 else None


def app_version() -> str:
    """The desktop app's version: its VERSION file, which bin/build-app.sh wrote."""
    return read_file(os.path.join(REPO_DIR, "VERSION")) or "unknown"


def app_upstream() -> Optional[Tuple[str, str]]:
    """(host, "owner/repo") of the app's releases, from the UPSTREAM file bin/build-app.sh wrote, or None."""
    host, _, repo = read_file(os.path.join(REPO_DIR, "UPSTREAM")).partition("/")
    return (host, repo) if host and repo.count("/") == 1 else None


def app_releases() -> List[dict]:
    """The app's releases (vX.Y.Z; no draft) that have their DMG and its .sha256 attached, newest first: [{version,
    date, notes, url, dmg, sha, beta}], dmg and sha those assets {name, url}, beta a pre-release (an update takes it
    only with Beta updates on: releases.py). A release without both is no update yet: released with
    bin/release.sh --no-dmg until the workflow attaches them, or while it replaces them."""
    found = app_upstream()
    if not found:
        raise RuntimeError(NO_UPSTREAM)
    listed = []
    for entry in releases.listed(*found):
        tag = entry.get("tag_name") or ""
        if entry.get("draft") or not RELEASE.match(tag):
            continue
        assets = {asset["name"]: {"name": asset["name"], "url": asset.get("browser_download_url")}
                  for asset in entry.get("assets") or []}
        dmg = next((asset for name, asset in sorted(assets.items()) if name.endswith(".dmg")), None)
        sha = dmg and assets.get(dmg["name"] + ".sha256")
        if not sha:
            continue
        listed.append({"version": tag, "date": (entry.get("published_at") or "")[:10], "notes": entry.get("body") or "",
                       "url": entry.get("html_url"), "dmg": dmg, "sha": sha, "beta": bool(entry.get("prerelease"))})
    return sorted(listed, key=lambda release: release_key(release["version"]), reverse=True)


def app_state(host: Host, config: dict, found: Optional[List[dict]] = None) -> dict:
    """look.local_state of the desktop app: its version is the VERSION file, the releases are this look's (`found`)
    or the last look's, all of them kept; `betas` those that are pre-releases. `behind` counts the releases newer than
    this one that an update may take (releases.wanted); `changes` are their notes. `betasOnly`: releases there, but
    none an update may take."""
    here = app_version()
    release = here if RELEASE.match(here) else None
    entries = own_changelog()
    current = next((entry for entry in entries if entry["version"] == here), entries[0] if entries else None)
    listed = found if found is not None else state.read_state(host, config).get("releases") or []
    betas = [entry["version"] for entry in listed if entry.get("beta")]
    offered = [entry["version"] for entry in listed if releases.wanted(entry["version"], config, betas)]
    newer = [entry for entry in listed if entry["version"] in offered
             and (not release or release_key(entry["version"]) > release_key(release))]
    where = app_upstream()
    return {"app": True, "local": here, "localShort": here, "version": here, "release": release,
            "localDate": current and current["date"], "dirty": [], "current": current,
            "ref": "/".join(where) if where else None, "releases": listed, "betas": betas,
            "betasOnly": bool(listed) and not offered,
            "newVersion": offered[0] if offered else None, "remote": offered[0] if offered else None,
            "behind": len(newer), "ahead": 0, "commits": [],
            "changes": [notes.sections(f"## {entry['version']} · {entry['date'] or '0000-00-00'}\n{entry['notes']}")[0]
                        for entry in newer],
            "releaseUrl": newer[0]["url"] if newer else None,
            "error": None if where else NO_UPSTREAM}
