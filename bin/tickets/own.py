"""What a ticket's row says while PR Watch's own session is on it (starts.py's record, the session's steps and plan
from work.py), and the one button the row then has. Its words, in the order the session goes: "Starting its session";
"Planning · reading the ticket"; "Asks you: …"; "Plan ready · 4 criteria" with Build it ("Approve Build it in its
session" while Claude Code holds that message for your approval); "Building · tests, 3 of 4 criteria"; "Draft PR #201
· private review", a link to its card ("PR #201 · on My PRs" once you mark it ready); "Stopped before the push:
reassigned to Ana" for a ticket that left you (left.py). One that could not start says why, with Start; one whose
session ended, with Resume (a new session goes on from the plan). A story's other subtask you pressed Start on: "Waits
for ABC-11's PR", dim. The kinds order the rows of a group (view.ORDER): asks, then running, then a PR; their tone
colours the dot (amber yours, blue running, none for one that waits)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import starts, work  # noqa: E402

PLANNING = {None: "reading the ticket", "read": "reading the ticket", "plan": "writing the plan"}
BUILDING = {"planned": "starting", "build": "the change", "test": "tests", "pr": "opening the draft PR"}
START, BUILD = "start", "build"                        # the row's acts: POST /api/tickets/start, /api/tickets/build
TONES = {"asks": "you", "stopped": "you", "running": "run", "pr": "run", "waits": ""}   # amber yours, blue running


def criteria(number: int) -> str:
    return "1 criterion" if number == 1 else f"{number} criteria"


def done_of(listed: list) -> str:
    """", 3 of 4 criteria" of a plan with criteria, "" without."""
    done = sum(one["status"] == "done" for one in listed)
    return f", {done} of {criteria(len(listed))}" if listed else ""


def button(label: str, act: str, primary: bool = False) -> dict:
    return {"label": label, "act": act, "primary": primary}


def started(record: dict, said: dict, pr: dict | None) -> dict:
    """The row's words for a session that runs (state "started"); said: what it reported (work.record())."""
    step, plan = said.get("step"), said.get("plan") or {}
    listed = plan.get("criteria") or []
    if said.get("stopped"):
        return {"kind": "stopped", "text": f"Stopped before the push: {said['stopped']}",
                "title": "Its branch, worktree and plan stay"}
    if said.get("question"):
        return {"kind": "asks", "text": f"Asks you: {said['question']}", "title": said["question"]}
    if step in PLANNING:
        return {"kind": "running", "text": f"Planning · {PLANNING[step]}"}
    if step == "planned" and record.get("held"):
        return {"kind": "asks", "text": "Approve Build it in its session",
                "title": f"{record['held']} · its window: {record.get('tmux')}"}
    if step == "planned" and not record.get("build"):
        return {"kind": "asks", "text": f"Plan ready · {criteria(len(listed))}",
                "button": button("Build it", BUILD, primary=True)}
    if step == "pr" and pr:
        shown = f"Draft PR #{pr['number']} · private review" if pr.get("draft", True) else \
            f"PR #{pr['number']} · on My PRs"
        untested = " · tests not run here" if plan.get("untested") else ""
        return {"kind": "pr", "text": shown + untested, "href": f"#my-prs/{pr['repo']}/{pr['number']}"}
    shown = BUILDING.get(step or "", "starting")
    return {"kind": "running", "text": f"Building · {shown}{done_of(listed) if step in ('build', 'test') else ''}"}


def words(record: dict, said: dict, pr: dict | None) -> dict:
    state, about = record.get("state"), " · ".join(part for part in (
        f"In {record.get('repo')}" if record.get("repo") else "", record.get("why"), record.get("moved")) if part)
    if state == "starting":
        return {"kind": "running", "text": "Starting its session", "title": about}
    if state == "failed":
        return {"kind": "stopped", "text": f"Could not start: {record.get('error') or 'it broke'}",
                "title": record.get("error") or "", "button": button("Start", START)}
    if state == "ended":
        return {"kind": "stopped", "text": "Its session ended", "title": record.get("error") or "",
                "button": button("Resume", START)}
    found = started(record, said, pr)
    return found if "title" in found or "href" in found else dict(found, title=about)


def line(record: dict, said: dict, pr: dict | None) -> dict:
    """{kind, tone, text, title (a hover) or href (a link), button ({label, act, primary}) or none}: the row's words
    while PR Watch's session holds the ticket. record: starts.py's; said: work.record(); pr: your PR that names the
    key ({repo, number, draft}) or None."""
    found = words(record, said, pr)
    return dict(found, tone=TONES[found["kind"]])


def waiting(record: dict) -> dict:
    """{key: its row's words} of the story's other subtasks that wait for the record's ticket."""
    first = record["key"]
    return {key: {"kind": "waits", "tone": TONES["waits"], "text": f"Waits for {first}'s PR",
                  "title": f"PR Watch's session takes it once {first}'s PR is merged or closed"}
            for key in record.get("waiting") or []}


def lines(state_dir: str, found: dict) -> dict:
    """{key: line()} of each ticket a start of PR Watch's holds, and of those that wait for it while it holds its
    story (starts.holds()); found: who.facts() (your PR of the key)."""
    shown = {}
    for record in starts.kept(state_dir).values():
        if not record.get("key"):
            continue
        said = work.record(state_dir, record["key"])
        if starts.holds(record, said):
            shown.update(waiting(record))
        shown[record["key"]] = line(record, said, (found.get(record["key"]) or {}).get("pr"))
    return shown
