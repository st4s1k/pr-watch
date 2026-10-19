"""Claude Code's own model and effort, the ones a session runs with when PR Watch passes no --model or --effort, for
Settings' "Default" choices of Model per review: the model list's line "Opus 5.5 · Best for everyday, complex tasks",
the effort list's "Default (Extra high)" (models.py rules(); "Claude Code's" when PR Watch cannot tell). Read only,
never written: Claude Code keeps them.

Each as Claude Code picks it: its env variable first (settings.json's "env", then this process's), then settings.json.
The model: ANTHROPIC_MODEL, else `model`, else the one a background session of PR Watch ran with (sessions.log,
history.py; the "model" of its transcript's answers, bin/health/ transcript()), the latest of TOLD_BY's
first kind that has one, trying LATEST of each: a session on Claude Code's own model ran on the default itself; one on
Opus, where Settings names it for a kind, runs the Opus this Claude Code has; one on Sonnet says nothing of it. The
effort, for each model a row of Settings can pick: CLAUDE_CODE_EFFORT_LEVEL, else that model's
own `modelSettings.<its id>.effortLevel` (Claude Code keeps an effort per model, and it wins for that model), else
`effortLevel`. The id of Claude Code's own model is the one above, for an alias ("opus", as /model writes it) the one
a session on it ran as (as_id()); of Opus and Sonnet, the one the latest session PR Watch started on it ran with, else
Claude Code's own model's when it is of that family (a new install: no session yet). An id with a date or a context's
size ("[1m]") matches its plain key too. Only text counts.

Each model of Settings' list also has its version and line ("Opus 5.5 · Best for everyday, complex tasks", own()'s
"models"): the version from the id above, else Claude Code's own cache (`additionalModelOptionsCache` in its
.claude.json: a value and a description "Fable 5.1 · Most capable …"), else models.TABLE, shipped with each release.
Never a network call.

GET /api/config reads them (dashboard/settingsread.py), so a change in Claude Code's settings shows at the next open
of Settings.
"""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from health import api as health  # noqa: E402
from reviews import history, models  # noqa: E402

TOLD_BY = (models.OWN, "opus")                         # the sessions whose model says the default, the best first
LATEST = 3                                             # the transcripts tried of each: an old one may be gone
MODEL_ID = re.compile(r"(?:[\w.-]+\.)?claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(?:-v\d+(?::\d+)?)?")
# claude-opus-5-5, claude-haiku-4-5-20251001, us.anthropic.claude-opus-5-5-v1:0 (Bedrock's)


def settings() -> Dict[str, Any]:
    """Claude Code's settings.json; {} when it is missing, not JSON or not an object."""
    try:
        with open(os.path.join(health.claude_dir(), "settings.json")) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def chosen(kept: Mapping[str, Any], variable: str, key: str, entry: Optional[Mapping[str, Any]] = None) -> str:
    """What Claude Code's settings (`kept`) choose: the env `variable`, else a model's own `key` (`entry`, its
    modelSettings: of()), else settings.json's `key`; "" for none."""
    block: Dict[str, Any] = kept["env"] if isinstance(kept.get("env"), dict) else {}
    for value in (block.get(variable), os.environ.get(variable), (entry or {}).get(key), kept.get(key)):
        if isinstance(value, str) and value.strip():
            return value.strip()
    return ""


def of(kept: Mapping[str, Any], model: str) -> Dict[str, Any]:
    """A model's own settings in Claude Code's (`kept`): `modelSettings.<its id>`, else its plain id's (plain());
    {} for none, or for a modelSettings or an entry that is not an object."""
    each: Dict[str, Any] = kept["modelSettings"] if isinstance(kept.get("modelSettings"), dict) else {}
    for key in (model, plain(model)):
        if key and isinstance(each.get(key), dict):
            return each[key]
    return {}


def bare(model: Any) -> str:
    """A model as text, the context's size ("[1m]") left out."""
    return re.sub(r"\[\w+\]$", "", str(model or "").strip())


def parts(model: Any) -> Optional[Tuple[Any, ...]]:
    """A model's (family, major, minor) from its id (bare()); None for another shape."""
    found = MODEL_ID.fullmatch(bare(model))
    return found.groups() if found else None


def family(model: Any) -> str:
    """A model's family: "claude-opus-5-5" → "opus", "opus[1m]" → "opus"; "" for none."""
    found = parts(model)
    return found[0] if found else bare(model).lower()


def plain(model: Any) -> str:
    """A model's id without its date, its context's size or Bedrock's parts: "claude-opus-5-5"; "" for another
    shape."""
    found = parts(model)
    if not found:
        return ""
    family, major, minor = found
    return f"claude-{family}-{major}" + (f"-{minor}" if minor else "")


def name(model: Any) -> str:
    """A model in words: "claude-opus-5-5" → "Opus 5.5", "opus" → "Opus"; the context's size ("[1m]") left out; one
    of another shape as it is; "" for none."""
    found = parts(model)
    if not found:
        text = bare(model)
        return text.capitalize() if text.isalpha() else text
    family, major, minor = found
    return f"{family.title()} {major}" + (f".{minor}" if minor else "")


def ran_with(session: str) -> str:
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


def ran_on(starts: List[Dict[str, Any]], told: str) -> str:
    """The model the latest session PR Watch started on `told` ran with (LATEST tried, the latest first); "" when
    none tells. starts: sessions.log's start lines."""
    for line in [line for line in reversed(starts) if line.get("model") == told][:LATEST]:
        found = ran_with(line["session"])
        if found:
            return found
    return ""


def model(picked: str, ran: Mapping[str, str]) -> str:
    """The model a session runs with when given no --model: the one Claude Code's settings pick (`picked`), else a
    background session's (TOLD_BY; ran: {what PR Watch started a session on: the model it ran with}); "" when neither
    tells."""
    if picked and picked != models.OWN:
        return picked
    return next((ran[told] for told in TOLD_BY if ran[told]), "")


def as_id(picked: str, ran: Mapping[str, str]) -> str:
    """Claude Code's own model (model()) as an id: `picked` when it is one, else (an alias) the id the latest session
    PR Watch started on that alias, or on Claude Code's own model, ran as (ran: model()'s); the alias when none
    tells."""
    if parts(picked):
        return picked
    told = (ran.get(family(picked)), ran[models.OWN])
    return next((found for found in told if found and family(found) == family(picked)), picked)


def cache() -> List[Dict[str, str]]:
    """The models Claude Code keeps in its .claude.json (`additionalModelOptionsCache`), those with a text value and
    description; [] when the file is missing, not JSON, or holds no list."""
    path = os.path.join(os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~"), ".claude.json")
    try:
        with open(path) as source:
            found = json.load(source).get("additionalModelOptionsCache")
    except (OSError, ValueError, AttributeError):
        return []
    return [entry for entry in found if isinstance(entry, dict) and isinstance(entry.get("value"), str)
            and isinstance(entry.get("description"), str)] if isinstance(found, list) else []


def known(found: str, cached: List[Dict[str, str]]) -> str:
    """One model's version and line in words, "Opus 5.5 · Best for everyday, complex tasks": the version from its id
    (`found`, an id or an alias), else the cache's entry of its family (`cached`: cache()), else models.TABLE's; the
    line from the cache, else the table; "" for a model of no family either knows."""
    kind = family(found)
    entry = next((item["description"] for item in cached if family(item["value"]) == kind), "")
    version, _, line = entry.partition(" · ") if " · " in entry else ("", "", entry)
    row = next((row for row in models.TABLE if row[0] == kind), ("", "", "", ""))
    return " · ".join(part for part in (name(found) if parts(found) else version or row[2], line or row[3]) if part)


def own(config: Mapping[str, Any]) -> Dict[str, Any]:
    """{"model": "Opus 5.5", "effort": {"default": "xhigh", "opus": "xhigh", "sonnet": "high"}}: Claude Code's own
    model in words, and the effort each model a row of Settings can pick runs at (models.OWN: Claude Code's own model);
    each "" when PR Watch cannot tell; "models": {each of those models' value: its version and line (known())}."""
    kept = settings()
    starts = [line for line in history.lines(config) if line.get("event") == "start" and line.get("session")]
    ran = {told: ran_on(starts, told) for told in dict.fromkeys((*TOLD_BY, *models.NAMED))}
    default = model(chosen(kept, "ANTHROPIC_MODEL", "model"), ran)
    own_id = as_id(default, ran)
    ids = {models.OWN: own_id, **{named: ran[named] or (own_id if family(own_id) == named else "")
                                 for named in models.NAMED}}
    cached = cache()
    return {"model": name(default),
            "models": {row: known(found if row == models.OWN or family(found) == row else row, cached)
                       for row, found in ids.items()},   # a session that answered as another family says nothing of it
            "effort": {row: chosen(kept, "CLAUDE_CODE_EFFORT_LEVEL", "effortLevel", of(kept, found))
                       for row, found in ids.items()}}
