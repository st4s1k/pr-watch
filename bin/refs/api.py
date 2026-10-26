"""The reference repos, a plugin (README.md beside it: what it takes, what it gives, the files it owns): the local
git folders a review reads for decisions and contracts (config reference_repos), fetched at their latest main and
read there, never from the folder's own files; Settings' list of them and its Fetch now.

It hooks one point, routes (Settings' GET /api/refs and POST /api/refs/fetch). What it needs of the dashboard, its
settings now, comes in as an argument. Each name is typed where it is defined; tests/typecheck.py checks the
types."""
from __future__ import annotations

import sys
from typing import TYPE_CHECKING

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from refs import ctl, refs, routes  # noqa: E402

if TYPE_CHECKING:
    from typing import Any, Callable, Dict, List

    from core.host import Host

# origin's default branch as a folder has it (the last sync's, else origin/HEAD's, else main, else master): a pass's
# folder starts there when its PR's head cannot be fetched (bin/passfolder.py)
default_branch = refs.default_branch
# the fetch of every repo and what the last one recorded (no network), the files of a list a repo's commit read changed
# since a commit, and the files a review's session read (kept per session; gone with forget_reads)
sync, status, changed = refs.sync, refs.status, refs.changed
# one folder fetched and its record ({sha, branch, error, ...}), for a read of a repo that is not a reference repo
fetch_one = refs.sync_one
reads_of, forget_reads = refs.reads_of, refs.forget_reads


def register(host: Host, settings: routes.Settings) -> None:
    """Hooks Settings' addresses (routes); settings() is config.json as the dashboard has it now."""
    host.on("routes", lambda: routes.table(host, settings))


def run_ctl(host: Host, load: Callable[[], Dict[str, Any]], args: List[str]) -> None:
    """bin/refs.py's command line (sync, status, ls, show, grep, permalink) on `host`; load() reads the config."""
    ctl.run(host, load, args)
