"""The card of a ticket PR Watch's own session holds: a click on its row opens it under the row
(dashboard/ui/ticketcard/). Its words, as the card structure asks: the state sentence first and whose move it is
("Yours to answer." amber, "Its move." blue), by situation.py's name (SAY), then its named parts. Question: each
question it asks, with your answer box, while its session runs; or the one you answered and your answer, until its
next step; for a story built as itself, each under its ticket's key, the story's and its subtasks' (storywork.py).
In its window: Claude Code's own question dialog open there, its question and each choice a button (dialog.py). Steps:
Read, Plan, Build, Test, PR, done green, the current one amber when it waits for you or blue while it runs. Its PRs:
the Fully automatic switch Start's dialog set, with what off means (automode.py, autoswitch.py). Repo:
the repo, why this one, and what else the ticket needs. Acceptance: each criterion of its plan.md with its status. And
what its buttons may do: Open terminal and Stop while its session runs. Word: the card's one right-hand word on My PRs
("Waits for you" while a message is yours, "PR Watch works" only while its session works now; none when nobody's
move is next or a PR's rows say whose it is); each step's words under its dot (step_words). The page adds Open in Jira, and
the row's own button (Build it, Resume)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import plan as plans, situation, starts, storywork  # noqa: E402

STEPS = ("Read", "Plan", "Build", "Test", "PR")
AT = {None: 0, "read": 0, "plan": 1, "planned": 2, "build": 2, "test": 3, "pr": 4,
      "done": 5}                                       # its step: the card's current one
YOURS, ITS = "you", "run"                              # whose move: the tone of the owner's words and the current step
ITS_MOVE = "Its move."
WORD = {YOURS: "Waits for you", ITS: "PR Watch works"}   # the head's word by tone, on My PRs
WORKS = ("starting", "answered", "planning", "building", "finishing")   # situation.py's names where its session works
NOW_WORD = {YOURS: "yours", ITS: "working"}              # under the current step
KEPT = " Its branch, worktree and plan stay."
HELD = "waits for your approval in its session."         # a message of yours Claude Code holds
NO_PLAN, NO_CRITERIA = "No plan yet.", "Its plan lists no criterion yet."
PRS_LINE = "From the dialog at Start. Off: its PRs wait for you in My PRs."   # under the Fully automatic switch


def why(record: dict, none: str) -> str:
    return (record.get("error") or none).rstrip(".")


def criteria(said: dict) -> list:
    return (said.get("plan") or {}).get("criteria") or []


def asks(record: dict, said: dict, pr: dict | None) -> str:
    many = len(storywork.asking(said, record.get("key")))
    if many > 1:
        return f"It asks you {many} questions."
    when = "before it plans the build" if said.get("step") in situation.PLANNING else \
        "before the build" if said.get("step") == "planned" else "while it builds"
    return f"It asks you one question {when}."


def ended(record: dict, said: dict, pr: dict | None) -> str:
    return ("You stopped it." if record.get("byYou") else f"Its session ended: {why(record, 'it stopped')}.") + KEPT


def building(record: dict, said: dict, pr: dict | None) -> str:
    words = {"planned": "It starts the build.", "build": f"It builds the change{plans.done_of(criteria(said))}.",
             "test": "It runs the repo's tests.", "pr": "It opens the PR."}
    return words.get(said.get("step") or "", "It starts the build.")


def opened(record: dict, said: dict, pr: dict) -> str:
    return f"Its draft PR #{pr['number']} is open: the private review runs on My PRs." if pr.get("draft") is True \
        else f"PR #{pr['number']} is open, on My PRs."


SAY = {   # situation.py's names: (the sentence (record, said, pr) -> str, whose move: yours in words, "" for its own, None for nobody's)
    "starting": (lambda record, said, pr: f"PR Watch starts its session in {record.get('repo') or 'the repo'}.", ""),
    "failed": (lambda record, said, pr: f"It could not start: {why(record, 'it broke')}.", "Yours to start again."),
    "ended": (ended, "Yours to resume."),
    "left": (lambda record, said, pr: f"It stopped before the push: {said['stopped']}.{KEPT}", "Yours to decide."),
    "dialog": (lambda record, said, pr: "It asks you in its window: pick an answer.", "Yours to answer."),
    "asks": (asks, "Yours to answer."),
    "decision": (lambda record, said, pr: f"It waits for a decision of the {said['decisions'][0]['role']}: copy the "
                 "question from Questions for others, at the top of My tickets.", "Yours to ask them."),
    "answer held": (lambda record, said, pr: f"Your answer {HELD}", "Yours to approve."),
    "build held": (lambda record, said, pr: f"Build it {HELD}", "Yours to approve."),
    "prompt": (lambda record, said, pr: f"It {HELD}", "Yours to approve."),
    "plan ready": (lambda record, said, pr: f"Its plan is ready: {plans.criteria(len(criteria(said)))}. "
                   "Build it starts the build.", "Yours to decide."),
    "answered": (lambda record, said, pr: "It has your answer and goes on.", ""),
    "planning": (lambda record, said, pr: "It writes the plan." if said.get("step") == "plan" else
                 "It reads the ticket and writes the plan.", ""),
    "building": (building, ""),
    "pr": (opened, ""),
    "done": (lambda record, said, pr: "The delivery is done.", None),
    "finishing": (lambda record, said, pr: f"PR #{said['merged']} merged: its session finishes the delivery in Jira.",
                  ""),
}


BUILDS = (lambda record, said, pr: f"Its plan is ready: {plans.criteria(len(criteria(said)))}. PR Watch builds it by "
          "itself.", "")                               # "plan ready" while Build by itself takes it (buildwait.py)


def sentence(record: dict, said: dict, pr: dict | None) -> dict:
    """{"say", "owner", "tone", "name"}: where it is (situation.py) and whose move it is ("" owner and tone when it is
    nobody's)."""
    name = "done" if record.get("delivered") else situation.of(record, said, pr)   # mergedend.py: its PRs merged
    say, owner = BUILDS if name == "plan ready" and record.get("buildWait") else SAY[name]
    nobody = {"owner": "", "tone": ""} if owner is None else {"owner": owner or ITS_MOVE, "tone": YOURS if owner else ITS}
    return {"say": say(record, said, pr), **nobody, "name": name}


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


def question(said: dict) -> dict | None:
    """{"text", "answer": your answer's line or None (then the box, "unsent": your words back in it when they did not
    reach the session)}, or None when it asks nothing."""
    if said.get("question"):
        unsent = said.get("unsent") or {}
        return {"text": said["question"], "answer": None,
                **({"unsent": unsent["text"]} if unsent.get("question") == said["question"] else {})}
    if said.get("answer"):
        held = " · approve it in its session" if said.get("answerHeld") else ""
        return {"text": said.get("asked") or "", "answer": f"Your answer: {said['answer']}{held}"}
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
    word = WORD[YOURS] if told["tone"] == YOURS else WORD[ITS] if name in WORKS else ""
    return {**told, "questions": questions(said, record.get("key")) if runs else [],
            "dialog": record.get("dialog") if runs else None,   # dialog.current(): its question, each choice
            "word": word, "steps": step_words(steps(said, pr, told["tone"]), listed),
            "untested": f"Tests not run here: {plan['untested']}" if plan.get("untested") else "",
            "repo": repo(record, plan), "parts": list(parts or []),
            "prs": {"full": record.get("full") is True, "line": PRS_LINE},
            "criteria": [{"text": one["text"], "status": "" if one["status"] == "planned" else one["status"]}
                         for one in listed],
            "empty": "" if listed or finished else NO_PLAN if said.get("step") in situation.PLANNING else NO_CRITERIA,
            "term": runs, "stop": record.get("state") in starts.RUNNING}
