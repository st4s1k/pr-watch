"""Claude Code's own model and effort, the ones a session runs with when PR Watch passes no --model or --effort, in
words for Settings' "Default" choices of Model per review: "Default (Opus 5.5)", "Default (high)" (bin/reviewmodels.py
own_name(); "Default (Claude Code's)" when PR Watch cannot tell). Read only, never written: Claude Code keeps them.

Each as Claude Code picks it: its env variable first (settings.json's "env", then this process's), then settings.json.
The model: ANTHROPIC_MODEL, else `model`, else the one a background session of PR Watch ran with (sessions.log,
bin/sessionhistory.py; the "model" of its transcript's answers, bin/health/ transcript()), the latest of TOLD_BY's
first kind that has one, trying LATEST of each: a session on Claude Code's own model ran on the default itself; one on
Opus, PR Watch's choice for every kind but the trial, runs the Opus this Claude Code has; one on Sonnet, the trial's,
says nothing of it. The effort: CLAUDE_CODE_EFFORT_LEVEL, else `effortLevel`. Only text counts.

GET /api/config reads them (dashboard/settingsread.py), so a change in Claude Code's settings shows at the next open
of Settings.
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from health import api as health  # noqa: E402
import reviewmodels  # noqa: E402
import sessionhistory  # noqa: E402

TOLD_BY = (reviewmodels.OWN, "opus")                   # the sessions whose model says the default, the best first
LATEST = 3                                             # the transcripts tried of each: an old one may be gone
MODEL_ID = re.compile(r"(?:[\w.-]+\.)?claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(?:-v\d+(?::\d+)?)?")
# claude-opus-5-5, claude-haiku-4-5-20251001, us.anthropic.claude-opus-5-5-v1:0 (Bedrock's)


def settings():
    """Claude Code's settings.json; {} when it is missing, not JSON or not an object."""
    try:
        with open(os.path.join(health.claude_dir(), "settings.json")) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def chosen(kept, variable, key):
    """What Claude Code's settings (`kept`) choose: the env `variable`, else settings.json's `key`; "" for none."""
    block = kept.get("env") if isinstance(kept.get("env"), dict) else {}
    for value in (block.get(variable), os.environ.get(variable), kept.get(key)):
        if isinstance(value, str) and value.strip():
            return value.strip()
    return ""


def name(model):
    """A model in words: "claude-opus-5-5" → "Opus 5.5", "opus" → "Opus"; the context's size ("[1m]") left out; one
    of another shape as it is; "" for none."""
    text = re.sub(r"\[\w+\]$", "", str(model or "").strip())
    found = MODEL_ID.fullmatch(text)
    if not found:
        return text.capitalize() if text.isalpha() else text
    family, major, minor = found.groups()
    return f"{family.title()} {major}" + (f".{minor}" if minor else "")


def ran_with(session):
    """The model of a session's first answer in its transcript; "" when there is none to read."""
    path = health.transcript(session) if session else None
    try:
        with open(path or "", errors="replace") as log:
            for line in log:
                if '"assistant"' not in line:          # most lines: no need to read them as JSON
                    continue
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                if not isinstance(entry, dict) or entry.get("type") != "assistant":
                    continue
                message = entry.get("message")
                model = message.get("model") if isinstance(message, dict) else None
                if isinstance(model, str) and model and not model.startswith("<"):
                    return model                       # not "<synthetic>": Claude Code's own words, no model's
    except OSError:
        pass
    return ""


def model(config, picked):
    """The model a session runs with when given no --model: the one Claude Code's settings pick (`picked`), else a
    background session's (TOLD_BY); "" when neither tells."""
    if picked and picked != reviewmodels.OWN:
        return picked
    starts = [line for line in sessionhistory.lines(config) if line.get("event") == "start" and line.get("session")]
    for told in TOLD_BY:
        for line in [line for line in reversed(starts) if line.get("model") == told][:LATEST]:   # the latest first
            found = ran_with(line["session"])
            if found:
                return found
    return ""


def own(config):
    """{"model": "Opus 5.5", "effort": "high"}: what Claude Code's own is, each "" when PR Watch cannot tell."""
    kept = settings()
    return {"model": name(model(config, chosen(kept, "ANTHROPIC_MODEL", "model"))),
            "effort": chosen(kept, "CLAUDE_CODE_EFFORT_LEVEL", "effortLevel")}
