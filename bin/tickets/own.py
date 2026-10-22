"""What a ticket's row says while PR Watch's own session is on it (starts.py's record, the session's steps and plan from
work.py), and the one button the row then has (a session that runs hands the row over to My PRs, handed(): no button, a
link). Its words, in the order the session goes: "Starting its session";
"Planning · reading the ticket"; "Asks you: …" ("Approve your answer in its session" while Claude Code holds your
answer for your approval); "Waits for a decision · architect" while a question for someone else blocks it
(questions.py); "Waits for you · 2" while it asks under its subtasks' keys too (a story built as itself:
storywork.py), and "Waits for you" while Claude Code's own question dialog is open in its window (dialog.py); "Plan
ready · 4 criteria" with Build it ("Approve Build it in its session", the same); "Approve in its session" while any
other prompt in its window waits for you (its auto mode fell back to asking); "Building · tests, 3 of 4 criteria", or
"ABC-12 · Plan" while its newest step is a subtask's; "PR #201 · on My PRs", a link to its card ("Draft PR #201 · private
review" for a draft opened before the update); "Stopped
before the push: reassigned to Ana" for a ticket that left you (left.py). One that could not start says why, with Start;
one whose session ended, with Resume (a new session goes on from the plan); "You stopped it", with Resume, after Stop on
its card (stop.py). A subtask's Start and Resume show on its story's row instead (view.act_of(), storystart.py). A
story's other subtask you pressed Start on: "Waits for ABC-11's PR", dim. The kinds order the rows of a group
(view.ORDER): asks, then running, then a PR; their tone colours the dot (amber yours, blue running, none for one that
waits). Which words: WORDS, by situation.py's name. Each ticket a start holds also gets its card's words (card.py)."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import (buildwait, card, delivery, dialog as dialogs, drafts, parts, plan, prstand, situation,  # noqa: E402
                     questions, starts, storywork, work)

PLANNING = {None: "reading the ticket", "read": "reading the ticket", "plan": "writing the plan"}
BUILDING = {"planned": "starting", "build": "the change", "test": "tests", "pr": "opening the PR"}
START, BUILD = "start", "build"                        # the row's acts: POST /api/tickets/start, /api/tickets/build
TONES = {"asks": "you", "stopped": "you", "running": "run", "pr": "run", "waits": ""}   # amber yours, blue running
STOPPED = "Its branch, worktree and plan stay: Resume goes on from its plan"   # the hover of one you stopped
ON_PRS = " \u00b7 on My PRs"                             # a PR's words once it is ready, a link to its card
FULL = " \u00b7 fully automatic"                         # the row's words after Start's Fully automatic
PROMPT = "A prompt waits for your approval: Open terminal on its card · its window: "   # the hover of a prompt


def button(label: str, act: str, primary: bool = False) -> dict:
    return {"label": label, "act": act, "primary": primary}


def running(record: dict, said: dict, pr: dict | None) -> dict:
    """"Planning · writing the plan", "Building · tests, 3 of 4 criteria": its step, while nothing waits for you;
    "ABC-12 · Plan" when the step is a subtask's (storywork.said()'s "on")."""
    step, listed = said.get("step"), (said.get("plan") or {}).get("criteria") or []
    if said.get("on") not in (None, record.get("key")):
        return {"kind": "running", "text": f"{said['on']} · {card.STEPS[card.AT.get(step, 0)]}"}
    if step in PLANNING:
        return {"kind": "running", "text": f"Planning · {PLANNING[step]}"}
    done = plan.done_of(listed) if step in ("build", "test") else ""
    return {"kind": "running", "text": f"Building · {BUILDING.get(step or '', 'starting')}{done}"}


def opened(record: dict, said: dict, pr: dict) -> dict:
    """Its PR, a link to its card on My PRs."""
    shown = f"Draft PR #{pr['number']} · private review" if pr.get("draft") is True else \
        f"PR #{pr['number']}{ON_PRS}"
    untested = " · tests not run here" if (said.get("plan") or {}).get("untested") else ""
    return {"kind": "pr", "text": shown + untested, "href": f"#my-prs/{pr['repo']}/{pr['number']}"}


def delivered(record: dict, said: dict, pr: dict | None) -> dict:
    """After the merge: what Jira says of the ticket once its session said done, else just that the delivery is."""
    jira = said.get("jira")
    if not jira:
        return {"kind": "waits", "text": "Delivery done"}
    closed = jira.get("category") == "done"
    nothing = " \u00b7 nothing for QA" if closed and not jira.get("subtask") else ""
    return {"kind": "waits", "text": f"{'Closed' if closed else jira.get('status') or 'Updated'} in Jira{nothing}"}


def ended(record: dict, said: dict, pr: dict | None) -> dict:
    mine = record.get("byYou")
    return {"kind": "stopped", "text": "You stopped it" if mine else "Its session ended",
            "title": STOPPED if mine else record.get("error") or "", "button": button("Resume", START)}


def asks(record: dict, said: dict, pr: dict | None) -> dict:
    """What it asks you: "Asks you: …" for its one question on the ticket itself; "Waits for you · 2" with questions
    under other keys (a story built as itself asks under its subtasks' keys too)."""
    asked = storywork.asking(said, record.get("key"))
    if [one["key"] for one in asked] == [record.get("key")]:
        return {"kind": "asks", "text": f"Asks you: {asked[0]['question']}", "title": asked[0]["question"]}
    return {"kind": "asks", "text": f"Waits for you · {len(asked)}",
            "title": " · ".join(f"{one['key']}: {one['question']}" for one in asked)}


def decision(record: dict, said: dict, pr: dict | None) -> dict:
    """"Waits for a decision · architect": a question for someone else blocks it (questions.blocking())."""
    asked = said["decisions"]
    roles = list(dict.fromkeys(one["role"] for one in asked))
    return {"kind": "asks", "text": f"Waits for a decision · {', '.join(roles)}",
            "title": " · ".join(one["parts"]["title"] for one in asked)}


def held(what: str, notice: str, record: dict) -> dict:
    """A message of yours Claude Code holds for your approval in its window."""
    return {"kind": "asks", "text": f"Approve {what} in its session",
            "title": f"{notice} · its window: {record.get('tmux')}"}


WORDS = {   # situation.py's names: the row's words (record, said, pr) -> {kind, text, title or href, button}
    "starting": lambda record, said, pr: {"kind": "running", "text": "Starting its session"},
    "failed": lambda record, said, pr: {"kind": "stopped",
                                        "text": f"Could not start: {record.get('error') or 'it broke'}",
                                        "title": record.get("error") or "", "button": button("Start", START)},
    "ended": ended,
    "left": lambda record, said, pr: {"kind": "stopped", "text": f"Stopped before the push: {said['stopped']}",
                                      "title": "Its branch, worktree and plan stay"},
    "dialog": lambda record, said, pr: {"kind": "asks", "text": "Waits for you", "title": record["dialog"]["text"]},
    "asks": asks,
    "decision": decision,
    "answer held": lambda record, said, pr: held("your answer", situation.held_answer(said), record),
    "build held": lambda record, said, pr: held("Build it", record["held"], record),
    "prompt": lambda record, said, pr: {"kind": "asks", "text": "Approve in its session",
                                        "title": PROMPT + (record.get("tmux") or "")},
    "plan ready": lambda record, said, pr: record.get("buildWait") or {
        "kind": "asks", "text": f"Plan ready · {plan.criteria(len((said.get('plan') or {}).get('criteria') or []))}",
        "button": button("Build it", BUILD, primary=True)},
    "answered": running, "planning": running, "building": running,
    "pr": opened,
    "done": delivered,
    "finishing": lambda record, said, pr: {"kind": "running",
                                           "text": f"PR #{said['merged']} merged \u00b7 finishing the delivery"},
}


def words(record: dict, said: dict, pr: dict | None) -> dict:
    about = " · ".join(part for part in (f"In {record.get('repo')}" if record.get("repo") else "", record.get("why"),
                                         record.get("moved")) if part)
    found = WORDS[situation.of(record, said, pr)](record, said, pr)
    return found if "title" in found or "href" in found else dict(found, title=about)


def line(record: dict, said: dict, pr: dict | None, stand: dict | None = None) -> dict:
    """{kind, tone, text, title (a hover) or href (a link), button ({label, act, primary}) or none}: the row's words
    while PR Watch's session holds the ticket. record: starts.py's; said: work.record(); pr: your PR that names the
    key ({repo, number, draft}) or None; stand: prstand.line() of a story at step "pr", which replaces "opening the
    PR" once a PR exists, and is all a delivered story (mergedend.py) says."""
    if record.get("delivered") and stand:                  # a story whose PRs all merged: just what stands, no button
        return {"kind": "waits", "tone": TONES["waits"], "text": stand["text"], "title": record.get("error") or ""}
    found = words(record, said, pr)
    if stand and found["kind"] == "running" and said.get("step") == "pr":
        found = dict(found, **stand)
    if record.get("full") and record.get("state") in starts.RUNNING:   # Start's dialog: Fully automatic
        found = dict(found, text=found["text"] + FULL)
    return dict(found, tone=TONES[found["kind"]])


def waiting(record: dict) -> dict:
    """{key: its row's words} of the story's other subtasks that wait for the record's ticket."""
    first = record["key"]
    return {key: {"kind": "waits", "tone": TONES["waits"], "text": f"Waits for {first}'s PR",
                  "title": f"PR Watch's session takes it once {first}'s PR is merged or closed"}
            for key in record.get("waiting") or []}


def handed(found: dict, story: str) -> dict:
    """The row of a ticket whose session runs: no button and no second link, and "onPrs", the link to its card on My
    PRs (the question, the plan with Build it, the steps and Stop are there, not here)."""
    shown = {key: value for key, value in found.items() if key != "button"}
    if found["kind"] == "pr":
        shown["text"] = shown["text"].replace(ON_PRS, "")
    return dict(shown, onPrs=f"#my-prs/ticket/{story}")


def lines(state_dir: str, found: dict, prompted: Callable[[dict], bool] = lambda record: False,
          dialog: Callable[[dict], dict | None] = lambda record: None,
          builds: Callable[[dict], bool] = lambda record: False, now: datetime | None = None,
          live: Callable[[str, dict], dict | None] = lambda state_dir, record: None,
          wait: Callable[[dict], str | None] = lambda pr: None) -> dict:
    """{key: line()} of each ticket a start of PR Watch's holds, with its "card" (card.py), and of those that wait for
    it while it holds its story (starts.holds()); a session that runs hands over to My PRs (handed()); found:
    who.facts() (your PR of the key); prompted(record): True while a prompt in its session's window waits for you
    (start.Acts' prompted), asked only of a session that runs; dialog(record): Claude Code's own question dialog open
    in its window (start.Acts' dialog), asked only of a session that runs; builds(record): Build by itself takes its
    plan (buildwait.taken()), so a ready one says it waits, as of `now`; live(state_dir, record): the {text, title}
    line of a session that runs, under the row (start.Acts' live; bin/sessionlive.py); wait(pr): what an open PR of a
    story waits for (prstand.py). A story built as itself says its subtasks' steps and questions too
    (storywork.said())."""
    shown = {}
    for story, record in starts.kept(state_dir).items():
        if not isinstance(record, dict) or not record.get("key"):
            continue
        if record.get("state") == "started":
            record = with_waits(state_dir, record, prompted, dialog)
        said = storywork.said(state_dir, story, record)
        its_own = said if said["on"] == record["key"] else work.record(state_dir, record["key"])
        pr = (found.get(said["on"]) or {}).get("pr")      # the PR of the ticket whose step it shows
        said = dict(said, **delivery.facts(state_dir, said["on"], said.get("step"), row_of=record["key"]),   # merge, Jira
                    decisions=[one for key in dict.fromkeys((said["on"], record["key"]))
                               for one in questions.blocking(state_dir, key)])   # questions for others that stop it
        if now and builds(record) and situation.plan_waits(record, said):
            record = dict(record, buildWait=buildwait.line(record, said, now))
        if starts.holds(record, its_own):
            shown.update(waiting(record))
        # a draft a question names: its fold; its sessions in other repos: their lines
        words = drafts.shown(state_dir, card.card(record, said, pr, parts.card(state_dir, story, said["on"])))
        own_subtasks = list(record.get("subtasks") or [])
        if record["key"] == story:                        # the card's count of merged PRs (ticketgroups.js)
            words = dict(words, merged=prstand.counts(state_dir, story, own_subtasks, found)[1])
        stand = prstand.line(state_dir, story, own_subtasks, found, wait) \
            if record["key"] == story and (said.get("step") == "pr" or record.get("delivered")) else None
        mine = dict(line(record, said, pr, stand), card=words,
                    **({"live": found_live} if record.get("state") == "started"
                       and (found_live := live(state_dir, record)) else {}))
        shown[record["key"]] = handed(mine, story) if record.get("state") == "started" else mine
    return shown


def with_waits(state_dir: str, record: dict, prompted: Callable[[dict], bool],
               dialog: Callable[[dict], dict | None]) -> dict:
    """The running session's record with what waits for you in its window: Claude Code's question dialog ("dialog":
    dialog.current()), else any other prompt ("prompt")."""
    opened = dialogs.current(state_dir, record["key"], dialog(record))
    if opened:
        return dict(record, dialog=opened)
    return dict(record, prompt=True) if prompted(record) else record
