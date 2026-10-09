"""Is Claude Code logged in? `claude auth status` answers in JSON ({"loggedIn": true, ...}), and on a busy Mac it takes
about 24 s even when it is (measured 2026-10-06), so a slow answer is not a logged-out one. check(): logged out only on
`"loggedIn": false`, or a non-zero exit with no JSON; a check that does not answer in time (or cannot run) is neither:
its own words, not the login fix. ready(): check() before a background review starts (bin/background.py), a good
answer kept 10 min in <state_dir>/background/claude-login.json, so each start does not wait for the command again.
setup_line(): the setup page's Claude Code line (bin/setup.py), asked each time. PR_WATCH_LOGIN_SECONDS replaces the
30 s the check may take (the tests: a check that hangs)."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.files import write_json  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from health import probe  # noqa: E402

SECONDS = float(os.environ.get("PR_WATCH_LOGIN_SECONDS") or 30)   # the longest the check may take
KEPT = timedelta(minutes=10)                           # how long a good answer is believed
LOGGED_OUT = "Claude Code is not logged in (claude auth login)"
SLOW = "{name} did not answer its login check in {seconds:g} s"
UNRUN = "{name} could not run its login check: {error}"

Answer = Tuple[Optional[bool], str]                    # (True, "") logged in; (False, why) out; (None, why) no answer


def check(claude: str, name: str = "Claude Code") -> Answer:
    """(True, "") logged in; (False, LOGGED_OUT) logged out: `"loggedIn": false`, or a non-zero exit with no
    "loggedIn" in its JSON; (None, why) no answer: too slow, or it could not run (`name` says who in `why`)."""
    try:
        done = subprocess.run([claude, "auth", "status"], capture_output=True, text=True, timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return None, SLOW.format(name=name, seconds=SECONDS)
    except OSError as failure:
        return None, UNRUN.format(name=name, error=one_line(failure, 200))
    said = answer(done.stdout).get("loggedIn")
    logged_in = said if isinstance(said, bool) else done.returncode == 0
    return (True, "") if logged_in else (False, LOGGED_OUT)


def setup_line(claude: str, version: str) -> Tuple[str, str, Optional[str]]:
    """(state, text, fix) of the setup page's Claude Code line (bin/setup.py checks()): logged in; not checked, too slow
    (no login fix); or not logged in (a background review would wait at its login screen)."""
    named = f"Claude Code {version}"
    logged_in, why = check(claude, named)
    if logged_in:
        return "ok", f"{named}, logged in", None
    if logged_in is None:
        return "skipped", f"{why} (automatic reviews)", None
    return "missing", f"{named} is not logged in (automatic reviews)", "claude auth login"


def answer(text: Optional[str]) -> Dict[str, Any]:
    """The JSON `claude auth status` printed, {} when it printed none."""
    try:
        found = json.loads(text or "")
    except ValueError:
        return {}
    return found if isinstance(found, dict) else {}


def ready(host: Host, config: Dict[str, Any], claude: str, now: datetime) -> Answer:
    """check() for a background start at `now`: (True, "") without running it while a good answer is less than KEPT
    old; a new good answer is kept from `now`. A no, or no answer, while Claude's servers do not answer either is the
    network: PR Watch pauses (probe.claude_gone()), and `why` says so."""
    path = os.path.join(config["state_dir"], "background", "claude-login.json")
    if kept(path, now):
        return True, ""
    logged_in, why = check(claude)
    if logged_in:
        write_json(path, {"at": now.strftime(clock.STAMP)})
    elif probe.claude_gone(host, config, why):
        why = probe.CLAUDE_UNREACHABLE
    return logged_in, why


def kept(path: str, now: datetime) -> bool:
    """A good answer kept in `path` less than KEPT before `now` (never one stamped after it: a clock set back)."""
    try:
        with open(path) as source:
            age = now - clock.parse_stamp(json.load(source)["at"])
    except (OSError, ValueError, TypeError, KeyError):
        return False
    return timedelta(0) <= age < KEPT
