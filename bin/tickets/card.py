"""The card of a ticket PR Watch's own session holds: a click on its row opens it under the row
(dashboard/ui/ticketcard/). The one place the owner line is said: SAY by situation.py's name, each (words, yours): the
words lowercase-first after the label "You:" while it waits for you, else "Nothing for you now:" (the row of own.py,
the card and My PRs' story groups all read it). Then the card's named parts. Question: each
question it asks, with your answer box, while its session runs; or the one you answered and your answer, until its
next step; for a story built as itself, each under its ticket's key, the story's and its subtasks' (storywork.py).
In its window: Claude Code's own question dialog open there, its question and each choice a button (dialog.py). Steps:
Read, Plan, Build, Test, PR, done green, the current one amber when it waits for you or blue while it runs. Flow:
the Fully automatic switch (its own, else the one on My tickets), with what it means (automode.py, autoswitch.py). Repo:
the repo, why this one, and what else the ticket needs. Acceptance: each criterion of its plan.md with its status. And
what its buttons may do: Open terminal and Stop while its session runs. Word: the card's one right-hand word on My PRs
("Waits for you" while a message is yours, "PR Watch works" only while its session works now; none when nobody's
move is next or a PR's rows say whose it is); each step's words under its dot (step_words). The page adds the
row's own button (Build it, Resume)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import plan as plans, situation, starts, storywork  # noqa: E402

STEPS = ("Read", "Plan", "Build", "Test", "PR")
AT = {None: 0, "read": 0, "plan": 1, "planned": 2, "build": 2, "test": 3, "pr": 4,
      "finishing": 5, "done": 5}                       # its step: the card's current one
YOURS, ITS = "you", "run"                              # whose move: the tone of the owner's words and the current step
YOU, NOT_YOU = "You:", "Nothing for you now:"          # the owner line's two labels
WORD = {YOURS: "Waits for you"}                      # the head's word on My PRs; none while it works: "Nothing for you now" says it
WORKS = ("starting", "answered", "planning", "building", "finishing")   # situation.py's names where its session works
NOW_WORD = {YOURS: "yours", ITS: "working"}              # under the current step
KEPT = " Its branch, worktree and plan stay."
NO_PLAN, NO_CRITERIA = "No plan yet.", "Its plan lists no criterion yet."


def why(record: dict, none: str) -> str:
    return (record.get("error") or none).rstrip(".")


def criteria(said: dict) -> list:
    return (said.get("plan") or {}).get("criteria") or []


def asks(record: dict, said: dict, pr: dict | None) -> str:
    many = len(storywork.asking(said, record.get("key")))
    if many > 1:
        return f"answer its {many} questions."
    when = "before it plans the build" if said.get("step") in situation.PLANNING else \
        "before the build" if said.get("step") == "planned" else "while it builds"
    return f"answer its question {when}."


def ended(record: dict, said: dict, pr: dict | None) -> str:
    return ("you stopped it." if record.get("byYou") else f"its session ended ({why(record, 'it stopped')}).") + \
        " Resume goes on from its plan."


def building(record: dict, said: dict, pr: dict | None) -> str:
    words = {"planned": "it starts the build.", "build": f"it builds the change{plans.done_of(criteria(said))}.",
             "test": "it runs the repo's tests.", "pr": "it opens the PR."}
    return words.get(said.get("step") or "", "it starts the build.")


def opened(record: dict, said: dict, pr: dict) -> str:
    return f"its draft PR #{pr['number']} is open: the private review runs on My PRs." if pr.get("draft") is True \
        else f"PR #{pr['number']} is open."


def ready(record: dict, said: dict, pr: dict | None) -> str:
    return f"its plan is ready, {plans.criteria(len(criteria(said)))}. Build it starts the build."


SAY = {   # situation.py's names: (the words (record, said, pr) -> str, True while it waits for you)
    "starting": (lambda record, said, pr: f"PR Watch starts its session in {record.get('repo') or 'the repo'}.", False),
    "failed": (lambda record, said, pr: f"it could not start ({why(record, 'it broke')}). Start tries again.", True),
    "ended": (ended, True),
    "left": (lambda record, said, pr: f"it stopped before the push ({said['stopped']}).{KEPT}", True),
    "dialog": (lambda record, said, pr: "pick an answer in its window.", True),
    "asks": (asks, True),
    "answer held": (lambda record, said, pr: "approve your answer in its session.", True),
    "build held": (lambda record, said, pr: "approve Build it in its session.", True),
    "prompt": (lambda record, said, pr: "approve what waits in its session.", True),
    "plan ready": (ready, True),
    "answered": (lambda record, said, pr: "it has your answer and goes on.", False),
    "planning": (lambda record, said, pr: "it writes the plan." if said.get("step") == "plan" else
                 "it reads the ticket and writes the plan.", False),
    "building": (building, False),
    "pr": (opened, False),
    "blocked": (lambda record, said, pr: f"ask the {said['blocking'][0]['role']}: copy the question from Questions "
                "for others, at the top of My tickets.", True),
    "done": (lambda record, said, pr: "the delivery is done.", False),
    "finishing": (lambda record, said, pr: f"#{said['merged']} merged \u00b7 after-merge waits \u00b7 "
                  f"{record.get('name') or 'no session'}", False),   # an ended session says Resume first (situation.py)
}


BUILDS = (lambda record, said, pr: f"its plan is ready, {plans.criteria(len(criteria(said)))}; PR Watch builds it.",
          False)                                       # "plan ready" while Build by itself takes it (buildwait.py)
LATE = (lambda record, said, pr: record["buildWait"]["text"], True)   # ... and it waited too long: yours to look at


def sentence(record: dict, said: dict, pr: dict | None) -> dict:
    """{"say", "owner" (YOU or NOT_YOU), "tone", "name"}: where it is (situation.py) and whose move it is ("" tone when
    it is nobody's: the delivery is done)."""
    name = "done" if record.get("delivered") else situation.of(record, said, pr)   # mergedend.py: its PRs merged
    say, yours = SAY[name]
    waits = record.get("buildWait") if name == "plan ready" else None
    if waits:
        say, yours = LATE if waits["kind"] == "asks" else BUILDS
    return {"say": say(record, said, pr), "owner": YOU if yours else NOT_YOU,
            "tone": YOURS if yours else "" if name == "done" else ITS, "name": name}


def steps(said: dict, pr: dict | None, tone: str) -> list:
    """[{"name", "state": "done", the tone of the current one, or "" for one to come}]."""
    at = len(STEPS) if said.get("step") == "pr" and pr else AT.get(said.get("step"), 0)
    return [{"name": name, "state": "done" if place < at else tone if place == at else ""}
            for place, name in enumerate(STEPS)]


def step_words(listed_steps: list, listed: list) -> list:
    """listed_steps' (steps()) words under each dot: "done" (Plan: "N criteria" when its plan lists some), "yours" or
    "working" for the current one, "" for one to come."""
    def words(one: dict) -> str:
        if one["state"] == "done":
            return plans.criteria(len(listed)) if one["name"] == "Plan" and listed else "done"
        return NOW_WORD.get(one["state"], "")
    return [dict(one, words=words(one)) for one in listed_steps]


def round_of(said: dict) -> list:
    """[{"n", "text", "recommended", "why", "said"}] of a round of questions with your marks so far ("said": "Accepted: x",
    "Your answer: x", or "" while it is open)."""
    marks = said.get("marks") or []
    marks = marks if len(marks) == len(said["questions"]) else [None] * len(said["questions"])
    return [{"n": n, "text": one["question"], "recommended": one.get("recommended") or "", "why": one.get("why") or "",
             "said": f"{'Accepted' if mark['accepted'] else 'Your answer'}: {mark['text']}" if mark else ""}
            for n, (one, mark) in enumerate(zip(said["questions"], marks))]


def answered_round(said: dict) -> list:
    """round_of()'s items for an answered round (work.answered()'s "round"): all said."""
    return [{"n": n, "text": one["question"], "recommended": "", "why": "",
             "said": f"{'Accepted' if one['accepted'] else 'Your answer'}: {one['answer']}"}
            for n, one in enumerate(said["round"])]


def question(said: dict) -> dict | None:
    """{"text", "answer": your answer's line or None (then the box, "unsent": your words back in it when they did not
    reach the session)}, or None when it asks nothing. A round of questions adds "round" (round_of(): each with its
    recommended answer and your mark), "left" (the open ones), "acceptAll" (an open one has a recommended answer);
    once answered, "round" has all said (answered_round()) and "note" says to approve them while they are held."""
    if said.get("question"):
        unsent = said.get("unsent") or {}
        asked = {"text": said["question"], "answer": None,
                 **({"unsent": unsent["text"]} if unsent.get("question") == said["question"] else {})}
        if not said.get("questions"):
            return asked
        listed = round_of(said)
        open_ones = [one for one in listed if not one["said"]]
        return {**asked, "round": listed, "left": len(open_ones),
                "acceptAll": any(one["recommended"] for one in open_ones)}
    if said.get("answer"):
        held = " · approve it in its session" if said.get("answerHeld") else ""
        asked = {"text": said.get("asked") or "", "answer": f"Your answer: {said['answer']}{held}"}
        if not said.get("round"):
            return asked
        return {**asked, "round": answered_round(said),
                **({"note": "Approve your answers in its session."} if said.get("answerHeld") else {})}
    return None


def questions(said: dict, key: str | None) -> list:
    """[{"key", "text", "answer"}]: question() of each ticket that asks or has your answer (storywork.said()'s
    "told"), or of the ticket `key` alone."""
    told = said.get("told")
    found = [(one["key"], question(one)) for one in told] if told is not None else [(key, question(said))]
    return [dict(asked, key=where) for where, asked in found if asked]


def repo(record: dict, plan: dict) -> dict:
    """{"name", "why", "needs"}: the plan's when it wrote them, else what the start picked."""
    needs = f"Also needs: {plan['needs']}" if plan.get("needs") else ""
    return {"name": plan.get("repo") or record.get("repo") or "", "why": plan.get("why") or record.get("why") or "",
            "needs": needs}


def card(record: dict, said: dict, pr: dict | None, parts: list | None = None) -> dict:
    """The card's words. record: starts.py's; said: work.record() or storywork.said(); pr: your PR that names the
    key or None; parts: its sessions in other repos (parts.card(): [{"repo", "state", "why"}])."""
    plan, listed, told = said.get("plan") or {}, criteria(said), sentence(record, said, pr)
    name = told.pop("name")
    finished = name in ("done", "finishing")                 # a story's Plan is then every subtask's, never "none yet"
    if finished and said.get("every"):
        listed = said["every"]
    runs = record.get("state") == "started"              # its session hears an answer, and has a window
    word = WORD[YOURS] if told["tone"] == YOURS else ""
    return {**told, "questions": questions(said, record.get("key")) if runs else [],
            "dialog": record.get("dialog") if runs else None,   # dialog.current(): its question, each choice
            "word": word, "steps": step_words(steps(said, pr, told["tone"]), listed),
            "untested": f"Tests not run here: {plan['untested']}" if plan.get("untested") else "",
            "repo": repo(record, plan), "parts": list(parts or []),
            "prs": {"full": record.get("full") is True},
            "criteria": [{"text": one["text"], "status": "" if one["status"] == "planned" else one["status"]}
                         for one in listed],
            "empty": "" if listed or finished else NO_PLAN if said.get("step") in situation.PLANNING else NO_CRITERIA,
            "term": runs, "stop": record.get("state") in starts.RUNNING}
