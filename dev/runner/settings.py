#!/usr/bin/python3
"""settings.py [lane] [--stage plan|build] [--size S|M|L|XL] | [lane] --cloud | testfix --load: the session settings the dev board set
for a runner's sessions (state/sessions.json, written by the board's runner lines; the maintainer, 2026-10-06: "it's the model and
effort for the spawned sessions for build test and so on"): prints "<model> <effort> <workflows>" for the runner's
session, which reads it as each session starts (a session already running keeps its own). The lane: "" (the feature
runner: its builds, fixes, rebases, the watchdog's doctors and the errors loop's triage), bugs (the bug runner),
testfix (the tests runner) or tools (the tools runner, work.md).

Each lane has two stages (the maintainer, 2026-10-15: "those lower models can be good with a good plan, and faster
and cheaper"; specs/plan-build-split.md): "plan" (the plan session, the doctors, the triage, the groom) and "build"
(the build, fix, rebase and docs sweep sessions). No --stage: build.

  model      Claude Code's own name for it, from its /config list ("default": Claude Code's default, no --model)
  effort     default, by-size, low, medium, high, xhigh or max (claude --effort; "default": none, Claude Code's own);
             by-size: medium for an S item, high for a larger one (and when --size is not said)
  workflows  on or off: on, the build prompt allows one workflow, for its review step only

  cloud      on or off (--cloud prints it alone): on, the runner's builds run in a cloud session, this Mac checks,
             merges and releases them (the maintainer, 2026-10-16: "yes" to building in the cloud until the included
             cloud credit ends; runner/ts/cloud.ts)

  load       testfix --load prints the load average the tests runner waits under before it starts an item, a whole
             number from 1 to 200 (the maintainer, 2026-10-21: over 20 on this 10-core Mac; default 20)

Missing, unreadable or not one of those: the stage's default, plan opus by-size, build sonnet by-size, workflows off,
cloud off. state/sessions.json: {"": LANE, "bugs": LANE, "testfix": LANE, "tools": LANE}, LANE = {"plan": {"model", "effort"},
"build": {"model", "effort"}, "workflows": true|false, "cloud": true|false}; the testfix lane also {"load": N}. A lane from before the split, {"model", "effort",
"workflows"}, reads as plan {opus, by-size} and build {its model, sonnet for "default"; by-size}."""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

FILE = paths.state("sessions.json")
EFFORTS = ("default", "by-size", "low", "medium", "high", "xhigh", "max")
STAGES = ("plan", "build")
DEFAULT = {"plan": {"model": "opus", "effort": "by-size"}, "build": {"model": "sonnet", "effort": "by-size"},
           "workflows": False, "cloud": False}
LANES = ("", "bugs", "testfix", "tools")
LOAD = 20                                              # the load average the tests runner waits under, as set or this
MODEL = re.compile(r"^[A-Za-z0-9._\[\]-]{1,40}$")      # a /config name: no space, nothing a shell would read


def stage(got, name):
    """One stage's model and effort, each part checked; what is not right is the stage's default."""
    got = got if isinstance(got, dict) else {}
    model = got.get("model")
    return {"model": model if isinstance(model, str) and MODEL.match(model) else DEFAULT[name]["model"],
            "effort": got.get("effort") if got.get("effort") in EFFORTS else DEFAULT[name]["effort"]}


def lane(settings, name):
    """One lane's settings, each part checked; a lane from before the split read in the new shape."""
    got = settings.get(name) if isinstance(settings, dict) else None
    got = got if isinstance(got, dict) else {}
    if "plan" not in got and "build" not in got and ("model" in got or "effort" in got):   # one model for both
        model = got.get("model")
        build = {"model": "sonnet" if model in (None, "default") else model, "effort": "by-size"}
        return {"plan": dict(DEFAULT["plan"]), "build": stage(build, "build"), "workflows": got.get("workflows") is True,
                "cloud": got.get("cloud") is True}
    return {"plan": stage(got.get("plan"), "plan"), "build": stage(got.get("build"), "build"),
            "workflows": got.get("workflows") is True, "cloud": got.get("cloud") is True}


def read(path=FILE):
    """{"": the feature runner's, "bugs": the bug runner's, "testfix": the tests runner's, "tools": the tools runner's}."""
    try:
        with open(path) as f:
            settings = json.load(f)
    except (OSError, ValueError):
        settings = {}
    return {name: lane(settings, name) for name in LANES}


def load_limit(path=FILE):
    """The tests runner's load limit: its "load" when a whole number from 1 to 200, else LOAD."""
    try:
        with open(path) as f:
            got = json.load(f)["testfix"]["load"]
    except (OSError, ValueError, KeyError, TypeError):
        return LOAD
    return got if type(got) is int and 1 <= got <= 200 else LOAD


def resolved(effort, size):
    """by-size as the effort claude takes: medium for an S item, high otherwise."""
    return ("medium" if size == "S" else "high") if effort == "by-size" else effort


def option(args, flag, allowed, default):
    """The value after <flag> in the command line when it is one of <allowed>, else <default>."""
    got = args[args.index(flag) + 1] if flag in args and args.index(flag) + 1 < len(args) else ""
    return got if got in allowed else default


if __name__ == "__main__":
    args = sys.argv[1:]
    s = read()[next((a for a in args if a in LANES), "")]
    if "--load" in args:
        sys.exit(print(load_limit()))
    if "--cloud" in args:
        sys.exit(print("on" if s["cloud"] else "off"))
    part = s[option(args, "--stage", STAGES, "build")]
    effort = resolved(part["effort"], option(args, "--size", ("S", "M", "L", "XL"), ""))
    if effort == "default" and "--says-default" not in args:        # a runner loop started before 2026-10-07 passes
        effort = "xhigh"                                            # what it reads as --effort, and claude takes no
    print(part["model"], effort, "on" if s["workflows"] else "off")  # "default": its old default, till its restart
