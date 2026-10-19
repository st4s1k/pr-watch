"""Your Claude plan's use, as /usage shows it: read with Claude Code's own login on this Mac (the keychain entry
"Claude Code-credentials"), from the address Claude Code itself calls (not a published one: it may change with an
update). The token stays in a local of read(): never written, never refreshed, never sent anywhere else. Only the
planusage feature calls it, and only after the person turned the read on."""
from __future__ import annotations

import http.client
import json
import subprocess
import sys
import urllib.error
import urllib.request
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

ENTRY = "Claude Code-credentials"                      # the keychain entry of Claude Code's login
ADDRESS = "https://api.anthropic.com/api/oauth/usage"
TIMEOUT = 15


class Unread(Exception):
    """The plan could not be read; `why` says so in a few words: "not logged in to Claude Code", "HTTP 401",
    "HTTP 429", "the answer changed" or "no network"."""

    def __init__(self, why: str) -> None:
        super().__init__(why)
        self.why = why


def token() -> str:
    """Claude Code's access token from the keychain; Unread without one."""
    try:
        raw = subprocess.run(["security", "find-generic-password", "-s", ENTRY, "-w"], capture_output=True, text=True,
                             timeout=10).stdout.strip()
        found = (json.loads(raw).get("claudeAiOauth") or {}).get("accessToken") if raw.startswith("{") else raw
    except (OSError, ValueError, AttributeError, subprocess.SubprocessError):
        found = None
    if not found:
        raise Unread("not logged in to Claude Code")
    return str(found)


def read() -> Dict[str, Any]:
    """{"week": %, "week_reset": ISO time, "window": %, "window_reset": ISO time or None (no window running)} of the
    plan now; Unread when not (a week with no reset time is a changed answer)."""
    request = urllib.request.Request(ADDRESS, headers={"Authorization": f"Bearer {token()}",
                                                        "anthropic-beta": "oauth-2025-04-20",
                                                        "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT) as answer:
            data = json.load(answer)
    except urllib.error.HTTPError as failed:
        raise Unread(f"HTTP {failed.code}") from None
    except (OSError, ValueError, http.client.HTTPException):
        raise Unread("no network") from None
    try:
        window, week = data["five_hour"], data["seven_day"]
        if not week["resets_at"]:
            raise ValueError("a week has a reset")
        return {"week": float(week["utilization"] or 0), "week_reset": str(week["resets_at"]),
                "window": float(window["utilization"] or 0),
                "window_reset": str(window["resets_at"]) if window["resets_at"] else None}
    except (KeyError, TypeError, ValueError):
        raise Unread("the answer changed") from None
