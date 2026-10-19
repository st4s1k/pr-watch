"""Updates, a plugin (README.md beside it: what it takes, what it gives, the files it owns): the look for a new
release, its install (the Update button, Check for updates, the automatic update), what a release changes and the
running jobs it waits for, and this copy's version and release notes.

It hooks one point, routes (What's new's GET /api/whatsnew); the top calls the rest of what it gives here. A function
that needs the host takes it first; one that needs the top's parts as well (top.py, Top: the app's is
bin/updatetop.py) takes them second. Each name is typed where it is defined; tests/typecheck.py checks the types."""
from __future__ import annotations

import sys
from typing import TYPE_CHECKING

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from updates import appreleases, checkout, hold, jobwords, look, prwbinary, state, swap, whatsnew  # noqa: E402
from updates.apply import apply  # noqa: E402,F401
from updates.auto import auto, retry  # noqa: E402,F401
from updates.top import Top  # noqa: E402,F401  (what the top's parts must be: bin/updatetop.py, a test's own)

if TYPE_CHECKING:
    from core.host import Host

# the look: what is known here, the full look and the quick one between two, whether the full one is due
status, check, quick_check, due = look.status, look.check, look.quick_check, state.due
# update.json as last written, some of its fields changed; while an update installs
read_state, remember, installing_now = state.read_state, state.remember, state.installing_now
# Check for updates: a look now, and with auto-update on whether it installs at once; then apply, auto and retry
look_now = hold.look_now
# what this copy runs (a new one on disk: the code was swapped); a running job in a sentence (the wait's names)
running, job_named = look.running, jobwords.named
# an update's re-apply (bin/update.py reapply): the watcher not loaded again, and the step that says so
unfinished, RELOAD_FAILED = swap.unfinished, swap.RELOAD_FAILED
# a checkout: its version, its changelog, the release cut, the skills of a commit, what differs between two
version, changelog, cut_release, skill_names = checkout.version, checkout.changelog, checkout.cut_release, \
    checkout.skill_names
differs, release_key, RELEASE = checkout.changed, checkout.release_key, checkout.RELEASE
# the upstream ref ("origin/main") once fetched, else RuntimeError (Save checks Update from branch with it)
fetched_ref = checkout.fetched_ref
# the desktop app: its version, where its releases are, its own CHANGELOG.md; a git remote's host and owner/repo
app_version, app_upstream, own_changelog, upstream_of = appreleases.app_version, appreleases.app_upstream, \
    appreleases.own_changelog, appreleases.place
# bin/prw, PR Watch's own commands in Rust: built with cargo, else the release's prebuilt (install.sh)
get_prw = prwbinary.get
# What's new: the release it last showed (the page's, else the one the last update came from)
last_seen = whatsnew.last_seen


def register(host: Host) -> None:
    """Its one address: What's new's sections (routes)."""
    host.on("routes", lambda: {("GET", whatsnew.PATH): whatsnew.route})
