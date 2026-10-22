"""The six steps of a review pass, and what the lock and the reviewing card say of them.

A pass's status file says the step it is on: line 1 "<step number> <what is happening>", line 2, optional, what it
waits for. <status>.skipped.json names the steps the pass skips from its start, each with why, in a few words and in
full: {"2": {"short": "no ticket", "why": "no ticket named in the branch, title or description"}} (begin(), by
start-pass: bin/cards/ticketkey.py; a private review skips Lock, Comments and Verdict: PRIVATE). review-status.py makes the
lock of them (lockbody.py: its line of words and its stepper, headline() and finished_head()), passcard.py the
reviewing card (card_steps(), finished_card())."""
from __future__ import annotations

import json
import sys
from typing import Any, Collection, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from reviews.stepper import stepper  # noqa: E402

Skips = Dict[int, Dict[str, str]]                      # {step: {"short", "why"}}: the steps a pass skips from its start

REVIEW_STEPS = [
    ("Lock", "Holds the merge while the review runs"),
    ("Ticket", "Reads the story and its acceptance criteria"),
    ("Code", "Reads every changed file at the PR head"),
    ("Find", "Looks for problems and tries to disprove each one"),
    ("Comments", "Posts one comment per problem, on its line, with a fix"),
    ("Verdict", "Posts the verdict and takes the lock off"),
]
SKIPPED = ".skipped.json"
NOT_ENTERED = "not entered"                            # why a step the pass never entered is skipped, by default
SKIP_WORDS = {"Ticket": "no ticket read", "Comments": "nothing posted"}   # ... and for these steps
PRIVATE = {name: {"short": "private", "why": why} for name, why in (       # nothing of a private review goes to GitHub
    ("Lock", "a private review: no lock on GitHub"), ("Comments", "a private review: its findings show on My PRs"),
    ("Verdict", "a private review: no verdict on GitHub"))}
WORK = {"Lock": "locking", "Ticket": "reading the ticket", "Code": "reading the code", "Find": "looking for problems",
        "Comments": "posting comments", "Verdict": "posting the verdict"}   # what a step does, as its status says it


def begin(status: str, skips: Mapping[str, Mapping[str, str]]) -> None:
    """The pass's first status after its lock, written whole (its loop and the dashboard read it): the first step it
    does not skip ("2 reading the ticket"), the skipped ones first into <status>.skipped.json. `skips`: {step name:
    {"short", "why"}}."""
    numbers = {name: number for number, (name, _) in enumerate(REVIEW_STEPS, start=1)}
    if skips:
        files.write_json(status + SKIPPED, {str(numbers[name]): words for name, words in skips.items()})
    first = next(number for name, number in numbers.items() if number > 1 and name not in skips)
    files.write_text(status, f"{first} {WORK[REVIEW_STEPS[first - 1][0]]}\n")


def skipped(status: str) -> Skips:
    """{step: {"short", "why"}} of the steps the pass skips from its start; {} without the file, or one that does not
    read."""
    try:
        with open(status + SKIPPED) as source:
            saved = json.load(source)
        return {int(step): {"short": str(words["short"]), "why": str(words["why"])} for step, words in saved.items()
                if str(step).isdigit() and 1 <= int(step) <= len(REVIEW_STEPS)}
    except (OSError, ValueError, AttributeError, KeyError, TypeError):
        return {}


def read(status: str) -> Tuple[Optional[int], str, str]:
    """(step or None, detail, waiting) of a pass's status file; raises OSError without it. A step the pass skips counts
    as the next one it does not: a session that writes "2 …" with its Ticket step skipped is at Code."""
    with open(status) as status_file:
        line = status_file.readline().strip().rstrip(".")
        waiting = status_file.readline().strip()
    number, _, detail = line.partition(" ")
    if not (number.isdigit() and 1 <= int(number) <= len(REVIEW_STEPS)):
        return None, line, waiting
    step, skips = int(number), skipped(status)
    while step in skips and step < len(REVIEW_STEPS):
        step += 1
    return step, detail, waiting


def card(status: str) -> Optional[Dict[str, Any]]:
    """What the reviewing card says of a pass's status file: {step, of, name, detail, waiting}, the steps the pass skips
    first in the detail ("no ticket · reading the code"); None before it says anything. Raises OSError without it."""
    step, detail, waiting = read(status)
    if step is None and not detail:
        return None
    detail = " · ".join([words["short"] for words in skipped(status).values()] + ([detail] if detail else []))
    return {"step": step, "of": len(REVIEW_STEPS), "name": REVIEW_STEPS[step - 1][0] if step else None,
            "detail": detail[:120], "waiting": waiting[:120] or None}


def coloured(text: str, colour: str) -> str:
    """Real coloured text: GitHub strips style/color HTML but renders math, and \\color works in math."""
    return f"$\\color{{{colour}}}{{\\textsf{{{text}}}}}$"


def plural(count: int, word: str) -> str:
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def minutes_words(minutes: int) -> str:
    """"4 min", "under 1 min": how long the pass has run, on the lock's line of words."""
    return f"{minutes} min" if minutes >= 1 else "under 1 min"


def headline(current: Optional[int], detail: str, waiting: str, skips: Skips, minutes: Optional[int] = None) -> str:
    """The lock's first line in plain words, never a heading or a quote (GitHub greys a quote's text): "**Reviewing** ·
    step 3 of 6 · reading the code · 4 min", each skipped step with why in a few words ("· Ticket skipped: no
    ticket"), what it waits for under it; then the stepper, the step it is on blue, amber while it waits for someone,
    a skipped one grey as one to come. `minutes`: since the pass began, None when not known (left out). No stepper
    before the status names a step."""
    words = ["**Reviewing**"] + ([f"step {current} of {len(REVIEW_STEPS)}"] if current else []) \
        + ([detail] if detail else []) + ([minutes_words(minutes)] if minutes is not None else []) \
        + [f"{REVIEW_STEPS[number - 1][0]} skipped: {why['short']}" for number, why in sorted(skips.items())]
    line = " · ".join(words) + (f"  \n⏳ **Waiting for:** {waiting}" if waiting else "")
    if current is None:
        return line
    now = "waits" if waiting else "now"
    states = [(name, "skipped" if number in skips else now if number == current else "done" if number < current
               else "next") for number, (name, _) in enumerate(REVIEW_STEPS, start=1)]
    return f"{line}\n\n{stepper(states)}"


def final_skips(steps: Mapping[int, Any], began: Mapping[int, int], skips: Skips, words: str = "short",
                comments: Optional[int] = None) -> Dict[int, str]:
    """{step: why} of the steps a finished pass skipped: the pass's own reason from its start (`skips`, in a few words,
    or with `words` "why" in full), else what a step never entered means (SKIP_WORDS). `steps`: the steps with actions;
    `began`: {step: where it began in the log}; a step before the first of them ran before the loop started, and one
    before a later step it entered was done inside an earlier one (a status that jumped 2, 4, 6). `comments`: what the
    pass posted, None when not known: Comments is skipped only when it is 0."""
    entered = set(steps) | set(began)
    first_seen = min(began, default=len(REVIEW_STEPS) + 1)
    last_seen = max(entered, default=0)
    gone = {}
    for number, (name, _) in enumerate(REVIEW_STEPS, start=1):
        if number in skips:
            gone[number] = skips[number][words]
        elif number in entered or number < first_seen:
            continue
        elif name == "Comments" and comments:
            continue
        elif number < last_seen and not (name == "Comments" and comments == 0):
            continue
        else:
            gone[number] = SKIP_WORDS.get(name, NOT_ENTERED)
    return gone


def done_words(skipped: int) -> str:
    """"all 6 steps done", "4 steps done, 2 skipped": the finished card's one line."""
    done = len(REVIEW_STEPS) - skipped
    return f"all {done} steps done" if not skipped else f"{plural(done, 'step')} done, {skipped} skipped"


def finished_head(head: Optional[str], comments: Optional[int], gone: Collection[int], finished: str) -> str:
    """The finished lock's first line and its stepper: "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC (12:06
    GMT+3)", "nothing to fix" with no open comment, "· 1 step skipped" before "finished" when one was (`gone`:
    final_skips()). The head or the comments are left out when not known. `finished`: the time in words."""
    words = ["**Reviewed**" + (f" {head[:7]}" if head else "")]
    if comments is not None:
        words.append(plural(comments, "comment") if comments else "nothing to fix")
    if gone:
        words.append(f"{plural(len(gone), 'step')} skipped")
    words.append(f"finished {finished}")
    states = [(name, "skipped" if number in gone else "done") for number, (name, _) in enumerate(REVIEW_STEPS, start=1)]
    return " · ".join(words) + f"\n\n{stepper(states)}"


def card_step(number: int, state: str, counts: Mapping[int, int], why: Optional[str] = None) -> Dict[str, Any]:
    """One step of the reviewing card: {name, what (in a few words), state, why (a skipped step's), actions (a done or
    working step's count, None when not known)}."""
    name, what = REVIEW_STEPS[number - 1]
    return {"name": name, "what": what[:1].lower() + what[1:], "state": state, "why": why,
            "actions": counts.get(number) if state in ("done", "working") else None}


def card_steps(current: Optional[int], counts: Mapping[int, int], skips: Skips) -> List[Dict[str, Any]]:
    """The six steps while a pass runs, as the lock's stepper shows them: "done", "working" (the current one),
    "waiting", or "skipped" with why in full (`skips`: skipped()); `counts`: {step: actions} the lock shows."""
    return [card_step(number, "skipped" if number in skips else "working" if number == current
                      else "done" if current and number < current else "waiting", counts,
                      skips[number]["why"] if number in skips else None)
            for number in range(1, len(REVIEW_STEPS) + 1)]


def finished_card(counts: Mapping[int, int], began: Mapping[int, int], skips: Skips,
                  comments: Optional[int] = None) -> Dict[str, Any]:
    """The six steps of a finished pass for its card, each done (with its count) or skipped with why in full, and the
    one line it folds to: {"steps", "title": done_words()}. `counts`: {step: actions}, the steps the log saw;
    `comments`: final_skips()."""
    gone = final_skips(counts, began, skips, words="why", comments=comments)
    return {"steps": [card_step(number, "skipped" if number in gone else "done", counts, gone.get(number))
                      for number in range(1, len(REVIEW_STEPS) + 1)], "title": done_words(len(gone))}
