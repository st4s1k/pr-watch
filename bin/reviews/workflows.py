"""The lock's tables of a pass's workflows (review-status.py): for each workflow run attached to THIS review
(<status>.workflows, one run id per line) and still running, one table per phase ("k of n done"), from the session's
<session>/subagents/workflows/<run>/journal.jsonl; the agents' own names from <status>.agents.json ({"<agent label>":
["short name", "what it does"]}, written by the session when it launches a workflow; "verify:<lens>:<n>" and
"critic" get a description without an entry). Never a finding's text: the body of a REQUEST_CHANGES reads as an
objection."""
from __future__ import annotations

import glob
import json
import os
import sys
from typing import Any, Dict, Iterator, List, Mapping, Optional, Sequence, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews.actions import count_tool_calls  # noqa: E402
from reviews.steps import coloured, plural  # noqa: E402

DONE, WORKING = "\U0001F7E2", "\U0001F7E1"             # green, yellow circles: a phase done, one running

PHASE_NAMES = {"Find": "Looking for problems", "Verify": "Checking each finding", "Critic": "Looking for gaps"}
Agent = Dict[str, Any]                                 # {label, phase, file (its log), done}


def agent_calls(agent_file: str) -> int:
    try:
        with open(agent_file) as lines:
            return count_tool_calls(lines)
    except OSError:
        return 0


def attached_runs(status: str) -> Set[str]:
    """Workflow runs attached to THIS review: one run id (wf_…) or run directory per line in
    <status-file>.workflows. Nothing attached, nothing shown — a build running in the same session must
    never leak onto someone's PR (seen on two PRs, 2026-09-25)."""
    try:
        with open(status + ".workflows") as runs:
            return {os.path.basename(line.strip().rstrip("/")) for line in runs if line.strip()}
    except OSError:
        return set()


def running_workflows(status: str, wf_dir: Optional[str]) -> Iterator[List[Agent]]:
    runs = attached_runs(status)
    if not wf_dir or not runs:
        return
    for journal in sorted(glob.glob(os.path.join(wf_dir, "*", "journal.jsonl"))):
        if os.path.basename(os.path.dirname(journal)) not in runs:
            continue
        agents: Dict[Any, Agent] = {}
        with open(journal) as lines:
            for line in lines:
                try:
                    event = json.loads(line)
                except ValueError:
                    continue
                key = event.get("key")
                if event.get("type") == "started" and key:
                    agents[key] = {"label": event.get("label", "?"), "phase": event.get("phase") or "Work",
                                   "file": os.path.join(os.path.dirname(journal), f"agent-{event.get('agentId')}.jsonl"),
                                   "done": False}
                elif key in agents:
                    agents[key]["done"] = True
        if agents and not all(agent["done"] for agent in agents.values()):
            yield list(agents.values())


def agent_names(status: str) -> Dict[str, Any]:
    try:
        with open(status + ".agents.json") as names:
            return json.load(names)
    except (OSError, ValueError):
        return {}


def describe(label: str, names: Mapping[str, Any]) -> Tuple[str, str]:
    """Returns (short name, what it does) for an agent label."""
    if label in names:
        name, what = names[label]
        return name, what
    parts = label.split(":")
    if parts[0] == "verify" and len(parts) == 3:
        lens = names.get(f"find:{parts[1]}", [parts[1]])[0]
        return f"{lens} #{parts[2]}", f"Tries to disprove finding {parts[2]} of the {lens} check"
    if label == "critic":
        return "gaps", "Looks for what the other checks missed"
    return parts[-1], ""


def cell(text: Any) -> str:
    return str(text).replace("|", "/").replace("\n", " ")


def workflow_tables(status: str, wf_dir: Optional[str]) -> Tuple[str, int, Tuple[Tuple[str, int, int], ...]]:
    """Returns (markdown, checks running, milestone key) for the workflows still running.
    Phases still running come first and open; finished phases are folded into <details>."""
    running_parts, finished_parts, running, milestone = [], [], 0, []
    names = agent_names(status)
    for agents in running_workflows(status, wf_dir):
        phases: Dict[str, List[Agent]] = {}
        for agent in agents:
            phases.setdefault(agent["phase"], []).append(agent)
        for phase, members in phases.items():
            done = sum(agent["done"] for agent in members)
            running += len(members) - done
            milestone.append((phase, done, len(members)))
            title = f"{PHASE_NAMES.get(phase, phase)}: {done} of {len(members)} done"
            every_agent = table([(agent["label"], [agent]) for agent in members], names)
            if done == len(members):
                # Folded, so it can list every agent.
                finished_parts.append(f"<details><summary>{DONE} {title}</summary>\n\n{every_agent}\n\n</details>")
                continue
            rows = grouped(members)
            if len(rows) == len(members):
                running_parts.append(f"**{WORKING} {title}**\n\n{every_agent}")
                continue
            # Open while it runs, so it shows one row per finder, with every agent in a fold under it.
            running_parts.append(f"**{WORKING} {title}**\n\n{table(rows, names)}\n\n"
                                 f"<details><summary>All {len(members)} checks</summary>\n\n{every_agent}\n\n</details>")
    return "\n\n".join(running_parts + finished_parts), running, tuple(milestone)


def table(rows: Sequence[Tuple[str, List[Agent]]], names: Mapping[str, Any]) -> str:
    return "\n".join(["| | Check | What it does | State |", "|---|---|---|---|"]
                     + [row(label, group, names) for label, group in rows])


def grouped(members: Sequence[Agent]) -> List[Tuple[str, List[Agent]]]:
    """One row per agent, except "verify:<lens>:<n>" agents, which share one row per lens."""
    rows: Dict[str, List[Agent]] = {}
    for agent in members:
        parts = agent["label"].split(":")
        label = f"verify:{parts[1]}" if parts[0] == "verify" and len(parts) == 3 else agent["label"]
        rows.setdefault(label, []).append(agent)
    return list(rows.items())


def row(label: str, group: Sequence[Agent], names: Mapping[str, Any]) -> str:
    total = sum(agent_calls(agent["file"]) for agent in group)
    done = sum(agent["done"] for agent in group)
    marker = DONE if done == len(group) else WORKING
    if label.startswith("verify:") and label.count(":") == 1:
        lens = names.get(f"find:{label.split(':')[1]}", [label.split(":")[1]])[0]
        found = len(group)
        what = f"Tries to disprove the {found} finding{'s' if found > 1 else ''} of the {lens} check"
        state = (f"done, {plural(total, 'action')}" if done == found
                 else f"{done} of {found} done, {plural(total, 'action')}")
        return f"| {marker} | {cell(lens)} | {cell(what)} | {coloured(state, 'green' if done == found else 'orange')} |"
    name, what = describe(label, names)
    state = f"{'done' if done else 'working'}, {plural(total, 'action')}"
    return f"| {marker} | {cell(name)} | {cell(what)} | {coloured(state, 'green' if done else 'orange')} |"
