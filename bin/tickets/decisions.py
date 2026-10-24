"""A story's decisions: each answer to a question for others (questions.py), and each agreement you add with its link
that answers no question (a thread pasted as it is). The private review reads them as it reads the ticket
(bin/selfstart.py: lines()), and keeps their print with the ticket's (print_of()): a new one marks the review out of
date and queues a recheck (bin/selfticket.py). Its verdict on each, in its findings file's "decisions", decides
ready (bin/myprs/ready.py): the newest of the ticket, the architecture and a decision wins. An architecture change
newer than a decision and against it becomes a question for the architect (architectask.py); its answer settles that
decision ("settles"), which the review then reads no more.

Kept: <story folder>/decisions.json, {"decisions": [{id "d1"…, text, link, at, question ("<KEY>/<question id>"),
settles (the decision it replaces)}]}, and each one's whole text in decision-<id>.md beside it, for the review.
My tickets' side column lists them (mark()), newest first.
Why: the maintainer, 2026-10-19: "merge Decisions into item 10", and the rule settled then for the ticket, Jira, the
architecture and the decisions: "the newest wins"."""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from tickets import read as jiraread, work  # noqa: E402

FILE = "decisions.json"                                # in the story's folder
TEXT = "decision-{id}.md"                              # each one's whole text, beside it
HEAD = ("the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's "
        "\"decisions\": agree, doc lag or against (pr-review's \"Decisions\")")
LINE = "decision {id} of {date} ({link}): {first}; the full text: {path}"
LONGEST = 20000                                        # characters: a pasted Slack or Jira thread fits (answer.py's)
LINK = re.compile(r"https?://\S+")                    # where it was decided: a decision is cited by its link
NO_LINK = "Add the link to where it was decided: a decision is cited by its link"


def story(state_dir: str, key: str) -> str:
    """The story a ticket's decisions belong to: its own key for a ticket that is no subtask."""
    return jiraread.story_of(state_dir, key) or key


def path(state_dir: str, key: str) -> str:
    return os.path.join(work.folder(state_dir, story(state_dir, key)), FILE)


def listed(state_dir: str, key: str) -> list:
    """The decisions of ticket `key`'s story, oldest first; [] for none or a key that is none."""
    return _read(state_dir, story(state_dir, key))


def _read(state_dir: str, story_key: str) -> list:
    """The decisions kept on story `story_key`, oldest first; [] for none or a key that is none."""
    try:
        found = files.read_json(os.path.join(work.folder(state_dir, story_key), FILE)).get("decisions") or []
    except ValueError:
        return []
    return [one for one in found if isinstance(one, dict)]


def add(state_dir: str, key: str, text: str, link: str, at: datetime, question: str | None = None,
        settles: str | None = None) -> dict:
    """A decision kept on ticket `key`'s story: the one kept. question: the "<KEY>/<id>" it answers (an answer again
    replaces that one's decision, its id kept); settles: the decision it replaces. ValueError for no text, a text too
    long or no http(s) link: a decision is cited by its link."""
    text, link = (text or "").strip(), (link or "").strip()
    if not text or len(text) > LONGEST:
        raise ValueError(f"a decision is 1 to {LONGEST} characters")
    if not LINK.fullmatch(link):
        raise ValueError(NO_LINK)
    where = path(state_dir, key)
    with files.locked(where):
        found = listed(state_dir, key)
        again = next((one for one in found if question and one.get("question") == question), None)
        kept = {"id": again["id"] if again else f"d{len(found) + 1}", "text": text, "link": link,
                "at": at.strftime(clock.STAMP), **({"question": question} if question else {}),
                **({"settles": settles} if settles else {})}
        files.write_text(os.path.join(os.path.dirname(where), TEXT.format(id=kept["id"])), text)
        files.write_json(where, {"decisions": [kept if one is again else one for one in found] + [kept] * (not again)})
    return kept


def press(host, state_dir: str, key: str, text: str, link: str) -> tuple:
    """Add a decision on My tickets: an agreement that answers no question, with its link. (200, {"ok": True}), or
    (400, {"ok": False, "message": why})."""
    try:
        kept = add(state_dir, key, text, link, host.clock())
    except ValueError as wrong:
        return 400, {"ok": False, "message": str(wrong)}
    host.log(state_dir, f"{key}: you added decision {kept['id']} to {story(state_dir, key)}")
    return 200, {"ok": True}


def standing(state_dir: str, key: str) -> list:
    """The decisions the review reads: those no later one settles."""
    return _standing(listed(state_dir, key))


def _standing(found: list) -> list:
    settled = {one.get("settles") for one in found}
    return [one for one in found if one["id"] not in settled]


def first(text: str, words: int = 20) -> str:
    """The first line of a text, cut at its first sentence and at `words` words, its end stop gone."""
    line = next((one.strip() for one in text.splitlines() if one.strip()), "")
    line = re.split(r"(?<=[.!?])\s", line)[0]
    return " ".join(line.split()[:words]).rstrip(".!?")


def lines(state_dir: str, key: str) -> list:
    """The private review's start lines: HEAD, then one per decision of the ticket's story, oldest first; [] with
    none."""
    found = standing(state_dir, key) if key else []
    folder = os.path.dirname(path(state_dir, key)) if found else ""
    return [HEAD] * bool(found) + [LINE.format(id=one["id"], date=str(one.get("at"))[:10], link=one["link"], first=first(one["text"]) + ".",
                        path=os.path.join(folder, TEXT.format(id=one["id"])))
            for one in found]


def print_of(state_dir: str, key: str) -> str:
    """A short hash of the story's decisions as they are, "" with none: the review keeps it with the ticket's print."""
    found = [[one.get("id"), one.get("link"), one.get("text")] for one in standing(state_dir, key)]
    return hashlib.sha1(json.dumps(found).encode()).hexdigest()[:12] if found else ""


def shown(state_dir: str, story_key: str) -> list:
    """The standing decisions of story `story_key`, newest first, as the side column draws them: {id, at, says (the
    first sentence), link}."""
    return [{"id": one["id"], "at": one.get("at"), "says": first(one["text"]) + ".", "link": one["link"]}
            for one in reversed(_standing(_read(state_dir, story_key)))]


def mark(answer: dict, state_dir: str) -> dict:
    """My tickets' `answer` with "decisions" set in the "side" of each row and subtask that has one: its story's
    decisions, newest first, for the side column."""
    stories = jiraread.stories(state_dir)
    for group in answer.get("groups") or []:
        for row in group.get("rows") or []:
            for line in [row, *(row.get("subtasks") or [])]:
                if "side" in line:
                    line["side"]["decisions"] = shown(state_dir, stories.get(line["key"], line["key"]))
    return answer
