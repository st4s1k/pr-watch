"""Whether review sessions may start (active()): automatic review and background sessions on, tmux, Claude Code and
the pr-review skill installed. While the sessions are wanted, one of them missing is in errors.log (the Errors panel)
at each check, marked recovered once it is there or the sessions are off (lacking()). Also a pass's minutes of
auto_review (minutes()) and a moment as the records write it (stamp())."""
from __future__ import annotations

import os
import sys
from datetime import datetime
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import tools  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.log import one_line  # noqa: E402
from errors import api as errors  # noqa: E402
from reviews.top import Top  # noqa: E402
from settings import api as settings  # noqa: E402

MISSING = {                                            # why active() is off -> the fix, while the sessions are wanted
    "tmux is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to tmux (brew install tmux). Or "
                             "turn off Review in the background in ⚙ Settings: a session you open follows the events.",
    "Claude Code is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to Claude Code. Or turn "
                                    "Automatic review off.",
    "the pr-review skill is not installed": "Install it: ⚙ Settings → Re-run setup → Extras, Install the review skills. "
                                            "Without it a pass would have no rules to follow.",
}


def skill_file(name: str = "pr-review") -> str:
    """The skill a session PR Watch starts follows (pr-review; Auto-fix's own: pr-fix): install.sh --skills."""
    return os.path.join(os.path.expanduser("~"), ".claude", "skills", name, "SKILL.md")


def active(config: Dict[str, Any], asked: bool = False) -> Tuple[bool, Optional[str]]:
    """(True, None) while review sessions may start (asked: a Review now, Only when you ask lets it), else (False, why)."""
    if not asked and not settings.anyone_on(config):     # the switch off and no rule turns a PR back on
        return False, "automatic review is off"
    if not config["auto_review"].get("background", True):
        return False, "background sessions are off"
    for name, what in (("tmux", "tmux"), ("claude", "Claude Code")):
        if not tools.find(name):
            return False, f"{what} is not installed"
    if not os.path.isfile(skill_file()):                 # without it the pass would have no rules to follow
        return False, "the pr-review skill is not installed"
    return True, None


def minutes(config: Dict[str, Any], key: str) -> int:
    """A pass's minutes of auto_review (`key`: "session_minutes", "stay_open_minutes"), its default when unset."""
    try:
        return max(0, int(config["auto_review"].get(key)))
    except (TypeError, ValueError):
        return settings.AUTO_DEFAULTS[key]


def stamp(moment: datetime) -> str:
    """A moment as the records write it."""
    return moment.strftime(STAMP)


def lacking(top: Top, config: Dict[str, Any]) -> None:
    """While automatic review and background sessions are on: tmux, Claude Code or the pr-review skill missing is in
    errors.log (the Errors panel), at each cycle; marked recovered once it is there, or the sessions are off."""
    wanted = settings.anyone_on(config) and config["auto_review"].get("background", True)
    why = active(config)[1]
    for missing, hint in MISSING.items():
        message = f"Background reviews cannot start: {missing}"
        if wanted and why == missing:
            top.report(top.SOURCE, "warning", message, fix_hint=hint, state_dir=config["state_dir"], recovers=True)
        else:
            mended(top, config, message)


def mended(top: Top, config: Dict[str, Any], message: str, repo: Optional[str] = None) -> None:
    """`message` of the review sessions' source (about `repo`) works again: its record in errors.log marked recovered,
    when it is open (so a cycle in which everything works writes nothing there)."""
    key = errors.error_key(top.SOURCE, one_line(errors.redact(str(message))), repo)
    if any(record.get("key") == key and not record.get("recoveredAt")
           for record in errors.read_errors(config["state_dir"])):
        top.recovered(top.SOURCE, message, state_dir=config["state_dir"], repo=repo)
