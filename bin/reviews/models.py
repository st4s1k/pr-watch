"""Which Claude model and effort each kind of session PR Watch starts runs with: Settings → Reviews, "Model per
review", auto_review.models.<kind> = {"model", "effort"}. A kind left out, or a value left empty, takes its default:
the old single auto_review.model and auto_review.effort when set (for every kind, as before), else DEFAULTS: Claude
Code's own model and effort for every kind (OWN), so a new install spends what its user's Claude Code would, not Opus
on a plan whose Claude Code runs Sonnet. OWN is Claude Code's own: no --model or --effort, so the session runs with
what Claude Code uses when you open it. A model list offers what Claude Code's /model lists, in its order: Default
(recommended), Opus, Fable, Sonnet, Haiku; the box says the name, the open list adds the version and the line
("Opus 5.5 · Best for everyday, complex tasks", lines()): from a session PR Watch started on it, else Claude Code's
own cache, else TABLE, shipped with each release (claudedefaults.py known()), never a network call. An effort list's
Default says what it is, "Default (Extra high)" (own_name(), claudedefaults.py); the effort is what the row's model
gets, as Claude Code keeps an effort per model (rules()' byModel). Save keeps each kind's value, as every field of
Settings keeps its default once saved: from then on the old keys and DEFAULTS no longer reach it. No field shows the
old keys any more: Save keeps one only while it is one of OLD's choices, and drops one written by hand that is not
(nothing in Settings could fix it).

A session's kind is decided as it starts (kind_of()), from what the start knows: a recheck that self-start turns into
a full review (bin/selfrecheck.py decide()) keeps the recheck's model. The kind, model and effort go into the
session's record and its line in sessions.log (history.py), for its card, the Sessions sheet and Activity.

The short passes (bin/shortpass.py) have a row each: the conflict pass and the failing-check pass. So does PR Watch's
own session on a ticket, two: PLANNING while it reads and plans (Start on My tickets, bin/ticketstart.py), BUILDING
from Build it on (the same conversation goes on, in its window started again when the rows differ). A config saved
before the two (one row "implementing") reads as both rows holding its choice (LEGACY); a row of its own wins.
"""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, Mapping, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

OWN = "default"                                        # Claude Code's own: no flag
ANSWERS = "channel"                                    # the review answering your session: its key from channels
PLANNING = "planning"                                  # PR Watch's own session on a ticket, until Build it
BUILDING = "building"                                  # ... and from Build it on (bin/ticketstart.py)
LEGACY = {PLANNING: "implementing", BUILDING: "implementing"}   # the one row both took before they had their own
KINDS = (                                              # (key, its row in Settings), in Settings' order
    ("full", "Full review of others' PRs"),
    ("recheck", "Recheck of others' PRs"),
    ("mine_first", "Your first private review"),
    ("mine_recheck", "Your private recheck"),
    ("description", "Description-only pass"),
    ("conflict", "Conflict pass"),
    ("checks", "Failing-check pass"),
    (ANSWERS, "Answering your session"),
    (PLANNING, "Planning a ticket"),
    (BUILDING, "Building a ticket"),
)
LABELS = dict(KINDS)
EFFORTS = [["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"]]
OLD = {"model": ["sonnet", "opus"], "effort": [value for value, _ in EFFORTS]}   # the single keys': "" Claude Code's
UNKNOWN = "Claude Code's"                              # OWN's words when PR Watch cannot tell what it is
Choices = Sequence[Sequence[str]]                      # [[value, label]]
RECOMMENDED = "Default (recommended)"                  # OWN's name in a model list, as /model says it
TABLE = (                                              # /model's models, in its order: (value, name, version, line)
    ("opus", "Opus", "Opus 5.5", "Best for everyday, complex tasks"),
    ("fable", "Fable", "Fable 5.1", "Most capable for your hardest and longest-running tasks"),
    ("sonnet", "Sonnet", "Sonnet 5.5", "Efficient for routine tasks"),
    ("haiku", "Haiku", "Haiku 5.5", "Fastest for quick answers"),
)


def own_name(said: Optional[str] = "") -> str:
    """OWN's effort choice in words: "Default (Extra high)"; "Default (Claude Code's)" when not known."""
    return f"Default ({said or UNKNOWN})"


CHOICES = {"model": [[OWN, RECOMMENDED], *[[value, name] for value, name, _, _ in TABLE]],
           "effort": [[OWN, own_name()], *EFFORTS]}
NAMED = [value for value, _ in CHOICES["model"] if value != OWN]   # the models a row names: claude's --model
DEFAULTS = {kind: {"model": OWN, "effort": OWN} for kind, _ in KINDS}   # Claude Code's own: no flag
PRIVATE = {"full": "mine_first", "recheck": "mine_recheck", "description": "description"}   # selfrecheck.kind()'s


def known(field: str, value: str) -> bool:
    return any(value == choice for choice, _ in CHOICES[field])


def old(review: Any, field: str) -> str:
    """The old single key's value when it is one of its choices, else "" (none: the defaults)."""
    value = str(review.get(field) or "").strip() if isinstance(review, dict) else ""
    return value if value in OLD[field] else ""


def said(choices: Choices) -> str:
    """A list's rule in words: "default, opus, fable, sonnet or haiku"."""
    values = [value for value, _ in choices]
    return ", ".join(values[:-1]) + " or " + values[-1]


def level_name(level: str) -> str:
    """An effort level as its list says it: "xhigh" → "Extra high"; one of another kind as it is."""
    return dict(EFFORTS).get(level, level)


def owned(choices: Choices, own: Optional[str]) -> List[List[str]]:
    """A list's choices, OWN's saying what it is (`own`, in words): "Default (Extra high)"."""
    return [[value, own_name(own) if value == OWN else name] for value, name in choices]


def lines(own: Mapping[str, Any]) -> Dict[str, str]:
    """Each model choice's line in its open list: "Opus 5.5 · Best for everyday, complex tasks". `own`
    (claudedefaults.py own()) holds what is known for a value in its "models"; else TABLE's; OWN's, none known:
    "Claude Code's"."""
    known: Mapping[str, Any] = own["models"] if isinstance(own.get("models"), dict) else {}
    found = {value: str(known.get(value) or f"{version} · {line}") for value, _, version, line in TABLE}
    return {OWN: str(known.get(OWN) or UNKNOWN), **found}


def rules(match: Callable[[Choices], str], own: Optional[Mapping[str, Any]] = None) -> Dict[str, Dict[str, Any]]:
    """Settings' rules (bin/setup.py RULES) of each kind's two lists; a kind's model rule also carries its row's
    label and the "lines" of its choices (lines()). match(choices): the pattern a list's value matches (Settings' own,
    bin/settings/ one_of()). own: what Claude Code's own is (claudedefaults.py own()): {"models": {a model list's
    value: its version and line}, "effort": {a model list's value: the effort level it runs at}}; an effort list's
    Default says it: "Default (Extra high)". The effort rule's byModel: its choices for each model the row can pick,
    the list the page shows while the row is on it; its choices are Claude Code's own model's."""
    own = own or {}
    levels: Mapping[str, Any] = own["effort"] if isinstance(own.get("effort"), dict) else {}
    by_model = {value: owned(CHOICES["effort"], level_name(str(levels.get(value) or "")))
                for value, _ in CHOICES["model"]}
    lists = {"model": CHOICES["model"], "effort": by_model[OWN]}
    extra = {"model": {"lines": lines(own)}, "effort": {"byModel": by_model}}
    found = {}
    for kind, label in KINDS:
        for field, choices in lists.items():
            found[f"auto_review.models.{kind}.{field}"] = dict(
                {"match": match(choices), "choices": choices, "rule": said(choices)}, **extra[field],
                **({"label": label} if field == "model" else {}))
    return found


def given(review: Any, kind: str) -> Dict[str, str]:
    """What auto_review (`review`) holds for `kind`: {model, effort} as text, "" for one left out; a value the kind's
    own row leaves out is its LEGACY row's."""
    models: Dict[str, Any] = review["models"] if isinstance(review, dict) and isinstance(review.get("models"), dict) \
        else {}
    rows = [models[key] for key in (kind, LEGACY.get(kind, kind)) if isinstance(models.get(key), dict)]
    return {field: next((str(row[field]).strip() for row in rows if row.get(field)), "") for field in CHOICES}


def defaults(review: Any) -> Dict[str, Dict[str, str]]:
    """Each kind's {model, effort} where Settings leaves it empty: the old single keys of auto_review (`review`) when
    set to one of their choices, else DEFAULTS."""
    return {kind: {field: old(review, field) or DEFAULTS[kind][field] for field in CHOICES} for kind, _ in KINDS}


def clean(review: Any, check: Callable[[str, str], Any]) -> Dict[str, Any]:
    """auto_review's model keys as Save keeps them: the old single model and effort while one of their choices (else
    dropped: no field shows them), and "models", each kind's two values, an empty one its default; check(key, value):
    Save's rule check."""
    cleaned: Dict[str, Any] = {field: old(review, field) for field in OLD}
    fallback = defaults(review)
    cleaned["models"] = {kind: {field: text or fallback[kind][field] for field, text in given(review, kind).items()}
                         for kind, _ in KINDS}
    for kind, chosen in cleaned["models"].items():
        for field, value in chosen.items():
            check(f"auto_review.models.{kind}.{field}", value)
    return cleaned


def of(config: Mapping[str, Any], kind: str) -> Dict[str, str]:
    """{model, effort} a session of `kind` runs with; a value config.json has by hand that is none of the choices
    takes the default (Save refuses it: clean())."""
    review = config.get("auto_review") if isinstance(config.get("auto_review"), dict) else {}
    fallback = defaults(review).get(kind) or DEFAULTS["full"]
    return {field: text if known(field, text) else fallback[field] for field, text in given(review, kind).items()}


def as_read(config: Mapping[str, Any]) -> Dict[str, Any]:
    """`config` (prwatch.expand()) with auto_review's model keys as sessions read them: "models", each kind's
    {model, effort} (of()), and no old single keys (they reach a session only through of()). Settings' change log
    compares two saves this way: the first Save, which writes each kind's default out, changes nothing."""
    kept = {key: value for key, value in config["auto_review"].items() if key not in OLD}
    return dict(config, auto_review=dict(kept, models={kind: of(config, kind) for kind, _ in KINDS}))


def flags(choice: Mapping[str, str]) -> List[str]:
    """claude's --model and --effort for a choice (of()); none for Claude Code's own."""
    return [part for field in CHOICES if choice.get(field) and choice[field] != OWN
            for part in (f"--{field}", choice[field])]


def word(record: Mapping[str, Any]) -> str:
    """A session's model in words, for its card and the Sessions sheet: "Sonnet", "Opus · high effort"; "" for a
    record from before it was kept."""
    model: Any = record.get("model")
    effort: Any = record.get("effort")
    if not model:
        return ""
    names: Dict[Any, Any] = dict(CHOICES["model"])
    name = "Claude Code's model" if model == OWN else names.get(model, model)
    return name + (f" · {level_name(str(effort)).lower()} effort" if effort and effort != OWN else "")


def kind_of(short: Optional[str], private_kind: Optional[str], earlier: Any, pressed: bool) -> str:
    """The kind of a pass about to start: a short pass's (short: bin/shortpass.py kind() of its queue entry, None for
    a review); your private review's (private_kind: selfrecheck.kind(), None for someone else's PR); else a review of
    someone else's PR, a recheck when a pass of this Mac read it to its end before (earlier: its latest, latest(); one
    stopped at its time limit has no end: its retry is a full review still) and you did not ask for a full one
    (pressed: Review now, bin/reviews/fullreview.py pressed()), else a full review."""
    if short:                                          # a short pass: its kind is its row
        return short
    if private_kind:
        return PRIVATE[private_kind]
    return "recheck" if earlier and earlier.get("passEndedAt") and not pressed else "full"


def chosen(config: Mapping[str, Any], kind: str) -> Tuple[List[str], Dict[str, str]]:
    """What a start passes and keeps: (claude's flags, the record's fields {kind, model, effort})."""
    choice = of(config, kind)
    return flags(choice), dict(choice, kind=kind)
