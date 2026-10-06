#!/usr/bin/python3
"""settings.py [lane]: the session settings the dev board set for a runner's sessions (state/sessions.json, written by
the board's runner lines; the maintainer, 2026-10-06: "it's the model and effort for the spawned sessions for build
test and so on"): prints "<model> <effort> <workflows>" for run-queue.sh's session(), which reads it as each session
starts (a session already running keeps its own). The lane: "" (the feature runner: its builds, fixes, rebases, the
watchdog's doctors and the errors loop's triage), bugs (the bug runner) or tools (the tools runner, work.md).

  model      Claude Code's own name for it, from its /config list ("default": Claude Code's default, no --model)
  effort     default, low, medium, high, xhigh or max (claude --effort; "default": none, Claude Code's own)
  workflows  on or off: on, the build prompt allows one workflow, for its review step only

Missing, unreadable or not one of those: the default, default default off. state/sessions.json:
{"": {"model", "effort", "workflows": true|false}, "bugs": {...}, "tools": {...}}."""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

FILE = paths.state("sessions.json")
EFFORTS = ("default", "low", "medium", "high", "xhigh", "max")
DEFAULT = {"model": "default", "effort": "default", "workflows": False}
LANES = ("", "bugs", "tools")
MODEL = re.compile(r"^[A-Za-z0-9._\[\]-]{1,40}$")      # a /config name: no space, nothing a shell would read


def lane(settings, name):
    """One lane's settings, each part checked; what is not right is the default."""
    got = settings.get(name) if isinstance(settings, dict) else None
    got = got if isinstance(got, dict) else {}
    model = got.get("model")
    return {"model": model if isinstance(model, str) and MODEL.match(model) else DEFAULT["model"],
            "effort": got.get("effort") if got.get("effort") in EFFORTS else DEFAULT["effort"],
            "workflows": got.get("workflows") is True}


def read(path=FILE):
    """{"": the feature runner's, "bugs": the bug runner's, "tools": the tools runner's}."""
    try:
        with open(path) as f:
            settings = json.load(f)
    except (OSError, ValueError):
        settings = {}
    return {name: lane(settings, name) for name in LANES}


if __name__ == "__main__":
    s = read()[next((a for a in sys.argv[1:] if a in LANES), "")]
    effort = s["effort"]
    if effort == "default" and "--says-default" not in sys.argv:   # a runner loop started before 2026-10-07 passes
        effort = "xhigh"                                            # what it reads as --effort, and claude takes no
    print(s["model"], effort, "on" if s["workflows"] else "off")    # "default": its old default, till its restart
