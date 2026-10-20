"""The card's Fully automatic switch ("Its PRs"): the story's choice flips (automode.flip()) and its open PRs seen so
far get Auto-fix and Auto-push the same way (`acts.automatic`: bin/ticketstart.py). PRs first seen later follow the
record's choice (bin/threadcarry.py, automode.adopt_prs())."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import automode, read, start, starts  # noqa: E402


def flip(host: Host, state_dir: str, acts: start.Acts, key: str, on: bool) -> tuple:
    """Fully automatic on ticket `key`'s story set to `on`: (200, {"ok": True}), else (409, {"ok": False, "message"})
    when no PR Watch session works on it."""
    story = read.story_of(state_dir, key) or key
    if not starts.kept(state_dir).get(story):
        return 409, start.no(f"no PR Watch session on {key}")
    if starts.kept(state_dir)[story].get("state") == "starting":   # its start settles the record once: not under it
        return 409, start.no(f"PR Watch's session on {key} is still starting: try again in a moment")
    pulls = automode.flip(state_dir, story, on)
    if pulls:
        acts.automatic(start.config_of(host, state_dir), pulls, on)
    host.log(state_dir, f"{key}: Fully automatic {'on' if on else 'off'} on My tickets: its open PRs follow")
    return 200, {"ok": True}
