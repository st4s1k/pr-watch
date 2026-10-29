"""What a ticket's row says while PR Watch's own session is on it (starts.py's record, the session's steps and plan from
work.py), and the one button the row then has (a session that runs hands the row over to My PRs, handed(): no button, a
link). The row's owner line is card.py's: its label ("You:" amber while it waits for you, "Nothing for you now:") and
its words, by situation.py's name (card.SAY); line() adds the kind and the tone (amber yours, blue while PR Watch's
session works, none otherwise: the dot), a hover and the button. Which button and hover, by situation.py's name
(WORDS): a ticket that could not start says why, with Start; one whose session ended, with Resume (a new session goes
on from the plan; "You stopped it" after Stop on its card, stop.py); "Build it" on a ready plan; the step it is at
("Building · tests, 3 of 4 criteria", or "ABC-12 · Plan" while its newest step is a subtask's) in the hover; a PR is a
link to its card on My PRs. A subtask's Start and Resume show on its story's row instead (view.act_of(),
storystart.py). A story's other subtask you pressed Start on, or one left at its plan with no session (stalled.py): "it waits for ABC-11's PR" or "it waits for ABC-11", dim. The kinds order the rows
of a group (view.ORDER): asks, then running, then a PR. Each ticket a start holds also gets its card's words
(card.py)."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import (automode, buildwait, card, delivery, dialog as dialogs, drafts, parts, plan, prstand, situation,  # noqa: E402
                     questions, read, stalled, starts, states, storywork, work)

PLANNING = {None: "reading the ticket", "read": "reading the ticket", "plan": "writing the plan"}
BUILDING = {"planned": "starting", "build": "the change", "test": "tests", "pr": "opening the PR"}
START, BUILD = "start", "build"                        # the row's acts: POST /api/tickets/start, /api/tickets/build
STOPPED = "Its branch, worktree and plan stay: Resume goes on from its plan"   # the hover of one you stopped
FULL = " \u00b7 fully automatic"                         # the row's words after Start's Fully automatic
PROMPT = "A prompt waits for your approval: Open terminal on its card · its window: "   # the hover of a prompt


def button(label: str, act: str, primary: bool = False) -> dict:
    return {"label": label, "act": act, "primary": primary}


def about(record: dict) -> str:
    """The hover a row has when its situation gives none: where the session is and why, and what it moved."""
    return " · ".join(part for part in (f"In {record.get('repo')}" if record.get("repo") else "", record.get("why"),
                                        record.get("moved")) if part)


def stage(step: str | None) -> str:
    """"Planning" while the plan is written, else "Building": the first word of running()'s hover and of the live line."""
    return "Planning" if step in PLANNING else "Building"


def running(record: dict, said: dict, pr: dict | None) -> dict:
    """The step it is at, in the hover: "Planning · writing the plan", "Building · tests, 3 of 4 criteria"; "ABC-12 ·
    Plan" when the step is a subtask's (storywork.said()'s "on")."""
    step, listed = said.get("step"), (said.get("plan") or {}).get("criteria") or []
    if said.get("on") not in (None, record.get("key")):
        step_text = f"{said['on']} · {card.STEPS[card.AT.get(step, 0)]}"
    elif step in PLANNING:
        step_text = f"{stage(step)} · {PLANNING[step]}"
    else:
        done = plan.done_of(listed) if step in ("build", "test") else ""
        step_text = f"{stage(step)} · {BUILDING.get(step or '', 'starting')}{done}"
    return {"kind": "running", "title": " · ".join(part for part in (step_text, about(record)) if part)}


def opened(record: dict, said: dict, pr: dict) -> dict:
    """Its PR, a link to its card on My PRs."""
    untested = (said.get("plan") or {}).get("untested")
    return {"kind": "pr", "href": f"#my-prs/{pr['repo']}/{pr['number']}",
            **({"title": f"Tests not run here: {untested}"} if untested else {})}


def ended(record: dict, said: dict, pr: dict | None) -> dict:
    mine = record.get("byYou")
    return {"kind": "stopped", "title": STOPPED if mine else record.get("error") or "", "button": button("Resume", START)}


def asks(record: dict, said: dict, pr: dict | None) -> dict:
    """What it asks you: its one question on the ticket itself in the hover; with questions under other keys (a story
    built as itself asks under its subtasks' keys too) each one, with its key."""
    asked = storywork.asking(said, record.get("key"))
    if [one["key"] for one in asked] == [record.get("key")]:
        return {"kind": "asks", "title": asked[0]["question"]}
    return {"kind": "asks", "title": " · ".join(f"{one['key']}: {one['question']}" for one in asked)}


def blocked(record: dict, said: dict, pr: dict | None) -> dict:
    """A question for someone else blocks it (questions.blocking()): the questions in the hover."""
    return {"kind": "asks", "title": " · ".join(one["parts"]["title"] for one in said["blocking"])}


def held(notice: str, record: dict) -> dict:
    """A message of yours Claude Code holds for your approval in its window."""
    return {"kind": "asks", "title": f"{notice} · its window: {record.get('tmux')}"}


def ready(record: dict, said: dict, pr: dict | None) -> dict:
    """A plan that waits for Build it; while Build by itself takes it (buildwait.py), what that waits for."""
    waits = record.get("buildWait")
    if waits:
        title = " \u00b7 ".join(part for part in (waits["text"], waits.get("title")) if part)
        return {"kind": waits["kind"], "title": title}
    return {"kind": "asks", "button": button("Build it", BUILD, primary=True)}


WORDS = {   # situation.py's names: the row's kind, hover (title) or link (href) and button (record, said, pr) -> dict
    "starting": lambda record, said, pr: {"kind": "running"},
    "failed": lambda record, said, pr: {"kind": "stopped", "title": record.get("error") or "",
                                        "button": button("Start", START)},
    "ended": ended,
    "left": lambda record, said, pr: {"kind": "stopped", "title": "Its branch, worktree and plan stay"},
    "dialog": lambda record, said, pr: {"kind": "asks", "title": record["dialog"]["text"]},
    "asks": asks,
    "answer held": lambda record, said, pr: held(situation.held_answer(said), record),
    "build held": lambda record, said, pr: held(record["held"], record),
    "prompt": lambda record, said, pr: {"kind": "asks", "title": PROMPT + (record.get("tmux") or "")},
    "plan ready": ready,
    "blocked": blocked,
    "answered": running, "planning": running, "building": running,
    "pr": opened,
    "done": lambda record, said, pr: {"kind": "waits", "delivered": True},
    "finishing": lambda record, said, pr: {"kind": "running"},
}


def words(record: dict, said: dict, pr: dict | None) -> dict:
    found = WORDS[situation.of(record, said, pr)](record, said, pr)
    return found if "title" in found or "href" in found else dict(found, title=about(record))


def line(record: dict, said: dict, pr: dict | None, stand: dict | None = None) -> dict:
    """{kind, tone, label, text, title (a hover) or href (a link), button ({label, act, primary}) or none}: the row's
    owner line while PR Watch's session holds the ticket. label and text: card.sentence()'s, "You:" and its words, or
    "Nothing for you now:" and its words; tone: "you" while it waits for you, "run" while PR Watch's session works,
    none otherwise. record: starts.py's; said: work.record(); pr: your PR that names the key ({repo, number, draft})
    or None; stand: prstand.line() of a story at step "pr", which replaces "opening the PR" once a PR exists, and, for
    a story whose PRs all merged (mergedend.py), goes in the hover under "the delivery is done"."""
    told = card.sentence(record, said, pr)
    tone = card.YOURS if told["owner"] == card.YOU else card.ITS if told["name"] in card.WORKS else ""
    if record.get("delivered") and stand:                  # a story whose PRs all merged: what stands, no button
        return {"kind": "waits", "delivered": True, "tone": tone, "label": told["owner"], "text": told["say"],
                "title": stand["text"]}
    found, text = words(record, said, pr), told["say"]
    if stand and found["kind"] == "running" and said.get("step") == "pr":
        found, text = dict(found, kind=stand["kind"]), stand["text"]
    if record.get("full") and record.get("state") in starts.RUNNING:   # Start's dialog: Fully automatic
        text = text.rstrip(".") + FULL + "."
    return dict(found, tone=tone, label=told["owner"], text=text)


def waiting(record: dict) -> dict:
    """{key: its row's words} of the story's other subtasks that wait for the record's ticket."""
    first = record["key"]
    return {key: {"kind": "waits", "tone": "", "label": card.NOT_YOU, "text": f"it waits for {first}'s PR.",
                  "title": f"PR Watch's session takes it once {first}'s PR is merged or closed"}
            for key in record.get("waiting") or []}


def handed(found: dict, story: str) -> dict:
    """The row of a ticket whose session runs: no button and no second link, and "onPrs", the link to its card on My
    PRs (the question, the plan with Build it, the steps and Stop are there, not here)."""
    shown = {key: value for key, value in found.items() if key != "button"}
    return dict(shown, onPrs=f"#my-prs/ticket/{story}")


def lines(state_dir: str, found: dict, prompted: Callable[[dict], bool] = lambda record: False,
          dialog: Callable[[dict], dict | None] = lambda record: None,
          builds: Callable[[dict], bool] = lambda record: False, now: datetime | None = None,
          live: Callable[[str, dict, str], dict | None] = lambda state_dir, record, stage: None,
          wait: Callable[[dict], str | None] = lambda pr: None, full: bool = False) -> dict:
    """{key: line()} of each ticket a start of PR Watch's holds, with its "card" (card.py), and of those that wait for
    it while it holds its story (starts.holds()); a session that runs hands over to My PRs (handed()); found:
    who.facts() (your PR of the key); prompted(record): True while a prompt in its session's window waits for you
    (start.Acts' prompted), asked only of a session that runs; dialog(record): Claude Code's own question dialog open
    in its window (start.Acts' dialog), asked only of a session that runs; builds(record): Build by itself takes its
    plan (buildwait.taken()), so a ready one says it waits, as of `now`; live(state_dir, record, stage): the {text, title}
    line of a session that runs, under the row (start.Acts' live; bin/sessionlive.py); wait(pr): what an open PR of a
    story waits for (prstand.py). A story built as itself says its subtasks' steps and questions too
    (storywork.said()). full: the Fully automatic switch, the choice of each record with none of its own."""
    shown, steps, kept = {}, states.steps(state_dir), read.kept(state_dir)
    for story, record in starts.kept(state_dir).items():
        if not isinstance(record, dict) or not record.get("key"):
            continue
        record = automode.resolved(record, full)
        if record.get("state") == "started":
            record = with_waits(state_dir, record, prompted, dialog)
        said = storywork.said(state_dir, story, record, steps)
        on = said["on"]                                   # the ticket whose step the card shows
        its_own = said if on == record["key"] else work.record(state_dir, record["key"])
        pr = (found.get(on) or {}).get("pr")              # its PR
        said = dict(said, **delivery.facts(state_dir, on, said.get("step")),   # the merge
                    blocking=[one for key in dict.fromkeys((on, record["key"]))
                               for one in questions.blocking(state_dir, key)])   # questions for others that stop it
        if now and builds(record) and situation.plan_waits(record, said):
            record = dict(record, buildWait=buildwait.line(record, said, now))
        holding = starts.holds(record, its_own)
        if holding:
            shown.update(waiting(record))
        shown.update(stalled.lines(state_dir, kept, story, record, holding))
        # a draft a question names: its fold; its sessions in other repos: their lines
        words = drafts.shown(state_dir, card.card(record, said, pr, parts.card(state_dir, story, on)))
        own_subtasks = list(record.get("subtasks") or [])
        if record["key"] == story:                        # the card's count of merged PRs (ticketgroups.js)
            words = dict(words, merged=prstand.counts(state_dir, story, own_subtasks, found)[1])
        if said.get("merged") and not own_subtasks:       # its PR merged: nothing of it stays on My PRs (ticketgroups.js)
            words = dict(words, over=True)
        stand = prstand.line(state_dir, story, own_subtasks, found, wait) \
            if record["key"] == story and (said.get("step") in ("pr", *states.FINISHED) or record.get("delivered")) else None
        mine = dict(line(record, said, pr, stand), card=words,
                    **({"live": found_live} if record.get("state") == "started"
                       and (found_live := live(state_dir, record, stage(said.get("step")))) else {}))
        shown[record["key"]] = handed(mine, story) if record.get("state") == "started" and not words.get("over") else mine
    return shown


def with_waits(state_dir: str, record: dict, prompted: Callable[[dict], bool],
               dialog: Callable[[dict], dict | None]) -> dict:
    """The running session's record with what waits for you in its window: Claude Code's question dialog ("dialog":
    dialog.current()), else any other prompt ("prompt")."""
    opened = dialogs.current(state_dir, record["key"], dialog(record))
    if opened:
        return dict(record, dialog=opened)
    return dict(record, prompt=True) if prompted(record) else record
