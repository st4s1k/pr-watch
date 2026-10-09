"""Which Claude model and effort each kind of session PR Watch starts runs with: Settings → Reviews, "Model per
review", auto_review.models.<kind> = {"model", "effort"}. A kind left out, or a value left empty, takes its default:
the old single auto_review.model and auto_review.effort when set (for every kind, as before), else DEFAULTS: Opus
everywhere, Sonnet for your private recheck (the trial: a miss there is cheap and visible, the next pass of your PR
reads that code again; Activity's numbers of the week judge it, dashboard/modelweek.py). OWN is Claude Code's own: no
--model or --effort, so the session runs with what Claude Code uses when you open it; Settings says what that is,
"Default (Opus 5.5)", "Default (high)" (own_name(), bin/claudedefaults.py). Save keeps each kind's value,
as every field of Settings keeps its default once saved: from then on the old keys and DEFAULTS no longer reach it,
and the trial ends by its list. No field shows the old keys any more: Save keeps one only while it is one of OLD's
choices, and drops one written by hand that is not (nothing in Settings could fix it).

A session's kind is decided as it starts (kind_of()), from what the start knows: a recheck that self-start turns into
a full review (bin/selfrecheck.py decide()) keeps the recheck's model. The kind, model and effort go into the
session's record and its line in sessions.log (bin/sessionhistory.py), for its card, the Sessions sheet and Activity.

The short passes (bin/shortpass.py) have a row each: the conflict pass and the failing-check pass. So does PR Watch's
own session on a ticket (Start on My tickets, bin/ticketstart.py: IMPLEMENTING), Opus by default.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fullreview  # noqa: E402
from settings.api import one_of  # noqa: E402
import shortpass  # noqa: E402

OWN = "default"                                        # Claude Code's own: no flag
ANSWERS = "channel"                                    # the review answering your session: its key from channels
IMPLEMENTING = "implementing"                          # PR Watch's own session on a ticket (bin/ticketstart.py)
KINDS = (                                              # (key, its row in Settings), in Settings' order
    ("full", "Full review of others' PRs"),
    ("recheck", "Recheck of others' PRs"),
    ("mine_first", "Your first private review"),
    ("mine_recheck", "Your private recheck"),
    ("description", "Description-only pass"),
    ("conflict", "Conflict pass"),
    ("checks", "Failing-check pass"),
    (ANSWERS, "Answering your session"),
    (IMPLEMENTING, "Implementing a ticket"),
)
LABELS = dict(KINDS)
TRIAL = "mine_recheck"                                 # Sonnet by default, the trial (its line in Settings says so)
EFFORTS = [["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"]]
OLD = {"model": ["sonnet", "opus"], "effort": [value for value, _ in EFFORTS]}   # the single keys': "" Claude Code's
UNKNOWN = "Claude Code's"                              # OWN's words when PR Watch cannot tell what it is


def own_name(said=""):
    """OWN's choice in words: "Default (Opus 5.5)", "Default (high)"; "Default (Claude Code's)" when not known."""
    return f"Default ({said or UNKNOWN})"


CHOICES = {"model": [["opus", "Opus"], ["sonnet", "Sonnet"], [OWN, own_name()]],
           "effort": [[OWN, own_name()], *EFFORTS]}
DEFAULTS = {kind: {"model": "sonnet" if kind == TRIAL else "opus", "effort": OWN} for kind, _ in KINDS}
PRIVATE = {"full": "mine_first", "recheck": "mine_recheck", "description": "description"}   # selfrecheck.kind()'s


def known(field, value):
    return any(value == choice for choice, _ in CHOICES[field])


def old(review, field):
    """The old single key's value when it is one of its choices, else "" (none: the defaults)."""
    value = str(review.get(field) or "").strip() if isinstance(review, dict) else ""
    return value if value in OLD[field] else ""


def said(choices):
    """A list's rule in words: "opus, sonnet or default"."""
    values = [value for value, _ in choices]
    return ", ".join(values[:-1]) + " or " + values[-1]


def rules(own=None):
    """Settings' rules (bin/setup.py RULES) of each kind's two lists; a kind's model rule also carries its row's
    label, and the trial's says so ("trial"). own: {field: what Claude Code's own is, in words}
    (bin/claudedefaults.py own()), shown in OWN's choice: "Default (Opus 5.5)"."""
    found = {}
    for kind, label in KINDS:
        for field, choices in CHOICES.items():
            choices = [[value, own_name((own or {}).get(field)) if value == OWN else name] for value, name in choices]
            found[f"auto_review.models.{kind}.{field}"] = dict(
                {"match": one_of(choices), "choices": choices, "rule": said(choices)},
                **({"label": label} if field == "model" else {}), **({"trial": True} if kind == TRIAL else {}))
    return found


def given(review, kind):
    """What auto_review (`review`) holds for `kind`: {model, effort} as text, "" for one left out."""
    models = review.get("models") if isinstance(review, dict) and isinstance(review.get("models"), dict) else {}
    chosen = models.get(kind) if isinstance(models.get(kind), dict) else {}
    return {field: str(chosen.get(field) or "").strip() for field in CHOICES}


def defaults(review):
    """Each kind's {model, effort} where Settings leaves it empty: the old single keys of auto_review (`review`) when
    set to one of their choices, else DEFAULTS."""
    return {kind: {field: old(review, field) or DEFAULTS[kind][field] for field in CHOICES} for kind, _ in KINDS}


def clean(review, check):
    """auto_review's model keys as Save keeps them: the old single model and effort while one of their choices (else
    dropped: no field shows them), and "models", each kind's two values, an empty one its default; check(key, value):
    Save's rule check."""
    cleaned, fallback = {field: old(review, field) for field in OLD}, defaults(review)
    cleaned["models"] = {kind: {field: text or fallback[kind][field] for field, text in given(review, kind).items()}
                         for kind, _ in KINDS}
    for kind, chosen in cleaned["models"].items():
        for field, value in chosen.items():
            check(f"auto_review.models.{kind}.{field}", value)
    return cleaned


def of(config, kind):
    """{model, effort} a session of `kind` runs with; a value config.json has by hand that is none of the choices
    takes the default (Save refuses it: clean())."""
    review = config.get("auto_review") if isinstance(config.get("auto_review"), dict) else {}
    fallback = defaults(review).get(kind) or DEFAULTS["full"]
    return {field: text if known(field, text) else fallback[field] for field, text in given(review, kind).items()}


def as_read(config):
    """`config` (prwatch.expand()) with auto_review's model keys as sessions read them: "models", each kind's
    {model, effort} (of()), and no old single keys (they reach a session only through of()). Settings' change log
    compares two saves this way: the first Save, which writes each kind's default out, changes nothing."""
    kept = {key: value for key, value in config["auto_review"].items() if key not in OLD}
    return dict(config, auto_review=dict(kept, models={kind: of(config, kind) for kind, _ in KINDS}))


def flags(choice):
    """claude's --model and --effort for a choice (of()); none for Claude Code's own."""
    return [part for field in CHOICES if choice.get(field) and choice[field] != OWN
            for part in (f"--{field}", choice[field])]


def word(record):
    """A session's model in words, for its card and the Sessions sheet: "Sonnet", "Opus · high effort"; "" for a
    record from before it was kept."""
    model, effort = record.get("model"), record.get("effort")
    if not model:
        return ""
    name = "Claude Code's model" if model == OWN else dict(CHOICES["model"]).get(model, model)
    level = dict(CHOICES["effort"]).get(effort, effort)
    return name + (f" · {level.lower()} effort" if effort and effort != OWN else "")


def kind_of(entry, private_kind, earlier):
    """The kind of a pass about to start (entry: its queue entry): a short pass; your private review's
    (private_kind: selfrecheck.kind(), None for someone else's PR); else a review of someone else's PR, a recheck
    when a pass of this Mac read it to its end before (earlier: its latest, background.latest(); one stopped at its
    time limit has no end: its retry is a full review still) and you did not ask for a full one (Review now), else
    a full review."""
    if shortpass.kind(entry):                          # a short pass (bin/shortpass.py): its kind is its row
        return shortpass.kind(entry)
    if private_kind:
        return PRIVATE[private_kind]
    return "recheck" if earlier and earlier.get("passEndedAt") and not fullreview.pressed(entry) else "full"


def chosen(config, kind):
    """What a start passes and keeps: (claude's flags, the record's fields {kind, model, effort})."""
    choice = of(config, kind)
    return flags(choice), dict(choice, kind=kind)
