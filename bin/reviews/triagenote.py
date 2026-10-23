"""The triage note's words (bin/watch-prs.py end-pass): the head that marks our notes, the line added when the
approval waits for the branch's update, and what a note says is open.

Asks on the PR's title hold nothing. The pass says them in the note, and only them: its first line then reads "One
ask on the title." (or "Two asks on the title."). With no thread of the reviewer's open, nothing else is: end-pass
refuses a change request (request_refused()) and the pass ends as with nothing outstanding, an approval with Approve
by itself on, else "ready for approval". A PR not into the default branch keeps its change request: it is never
approved. Why: the maintainer, after a pass held a PR for a description that did not name a new migration: "the
reviewer session didn't approve cause of the PR description, it's not that critical should be a blocker".
The description of someone else's PR is not reviewed at all, so start-pass's verdict line (ALONE) names the title
only; a note that still says "on the description" holds nothing either (ON_TEXT). Why: the maintainer, 2026-10-13,
on an ask for an empty description: "since when it's so important that a PR has a description, that we are
reviewing?"."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import reviewbody  # noqa: E402

TRIAGE = reviewbody.NOTE                               # our notes start so: one note per PR, the latest
HEAD = re.compile(r"Triage\W*head\s+`?[0-9a-fA-F]{7,40}`?\s*\.?")   # bold marks off: Triage — head `abc1234`.
TEXT = r"(?:the )?(?:PR(?:'s)? )?(?:description|title)"
ON_TEXT = re.compile(rf"(?:one|two|three|four|five|\d+) asks? on {TEXT}(?: and (?:on )?{TEXT})?(?:\.|:\s.*)?",
                     re.IGNORECASE)
HELD = "Approval after the branch is updated"
ALONE = ("; asks on the title alone hold nothing: as nothing outstanding, the note's first line \"One ask on the "
         "title.\"; the description is not reviewed: never an ask about it")   # start-pass's verdict line ends so


def held(text, head, why):
    """The triage note of a pass whose approval waits for the branch's update: its "Nothing outstanding." says so,
    or the line is added; no note of the pass's own: the line is the note."""
    line = f"Nothing outstanding in the code. {HELD} ({why})."
    if not text.strip():
        return f"**Triage — head `{head[:7]}`.** {line}"
    if "Nothing outstanding." in text:
        return text.replace("Nothing outstanding.", line, 1)
    return text.rstrip() + "\n\n" + line + "\n"


def on_text_only(text):
    """Whether the note's first line, after its head (in the bold or after it), says every ask is on the description
    or the title."""
    text = (text or "").replace("**", "").strip()
    found = HEAD.match(text)
    first = (text[found.end():] if found else text).strip().split("\n", 1)[0]
    return bool(ON_TEXT.fullmatch(first.strip()))


def has_open_items(text):
    """Whether a triage note asks for anything: its first line, after the head, is not "Nothing outstanding" and not
    asks on the title alone (those hold nothing)."""
    text = (text or "").replace("**", "").strip()
    found = HEAD.match(text)
    first = (text[found.end():] if found else text).strip().split("\n", 1)[0].strip()
    return bool(first) and not first.startswith("Nothing outstanding") and not ON_TEXT.fullmatch(first)


def request_refused(verdict, note, open_threads, into_default):
    """Why end-pass refuses --verdict request, or None: every open finding is on the description or the title (the
    note, the file at `note`, says so and open_threads(), the reviewer's open threads counted, is 0) on a PR into the
    repo's default branch (into_default()): a stacked PR is never approved, so its change request stays. A note, the
    threads or the base that cannot be read refuse nothing: the verdict goes up as before."""
    if verdict != "request" or not note:
        return None
    try:
        with open(note) as source:
            if not on_text_only(source.read()) or open_threads() or not into_default():
                return None
    except Exception:
        return None
    return ("every open finding is on the description or the title (the triage note's first line says so, and no "
            "thread of yours is open): they hold nothing. End as with nothing outstanding: --verdict approve where "
            "start-pass's verdict line allows it, else --verdict comment; the note keeps the ask")
