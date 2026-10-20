"""When this Mac last started: the one place that reads it, so tests can swap it. A restart ends every tmux window."""
from __future__ import annotations

import re
import subprocess
from datetime import datetime, timezone


def since() -> datetime | None:
    """The time the Mac last booted (sysctl kern.boottime), or None when it cannot be read."""
    try:
        said = subprocess.run(["sysctl", "-n", "kern.boottime"], capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    found = re.search(r"sec\s*=\s*(\d+)", said)
    return datetime.fromtimestamp(int(found.group(1)), timezone.utc) if found else None


def between(stamped: datetime) -> bool:
    """True when the Mac booted after `stamped` (the last time a record was written): a window gone since then ended
    with the restart."""
    booted = since()
    return bool(booted and booted > stamped)
