"""What the logs keep of one teammate's PR, as facts in time order, for the review map (reviewmap.py): events.log (it
opened, pushes, replies), the runs of its passes (runs.py: each start and end), the passes' own moves in the state log
that have no run (a round before runs were kept, "outcome not kept"), and the approvals GitHub's reviews gave (the card's
"approvedTimes"). Nothing new is stored. A fact is {"at", "kind" ("opened", "news", "start", "end", "approved"),
"why", "by"}, an "opened" or "news" one also "auto" (the watcher's decision was Auto review), an "end" one also "run"
({"kind", "outcome", "findings", "stopped"})."""
from __future__ import annotations

import os
import re
import sys
from collections import deque
from datetime import datetime, timedelta
from typing import Any, Dict, List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from cards.api import recency  # noqa: E402
from core import clock, files, log, statemachine  # noqa: E402
from reviews import passstates, runs  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

LOG_PR = re.compile(r"^(\S+) (\S+) PR (\d+)\b")
NEWS = ("push", "reply", "resolved")                   # the kinds of events.log line (log.describe) that are new for a pass
OUTCOME_NOT_KEPT = "outcome not kept"
CLAIM = timedelta(seconds=60)                          # a session claims its PR up to this long before its run's start is kept
RANK = {"end": 0, "opened": 1, "news": 2, "approved": 3, "start": 4}   # two facts at one time: the order of "When two land together"
Fact = Dict[str, Any]


def event_lines(state_dir: str, count: int = 4000) -> Dict[Tuple[str, int], List[Tuple[str, str, str]]]:
    """{(repo name, PR number): [(time, reason, decision)]} from events.log, oldest first. The reason is what
    watch-prs.py said ("new replies or reviews from james"), without the size; the decision is the watcher's review
    decision ("auto", "notify only (first look)"; "" when none). actions.log is left out on purpose: a hold or a
    failure of pr-watch's is not the PR's activity."""
    found_lines: Dict[Tuple[str, int], List[Tuple[str, str, str]]] = {}
    try:
        with open(os.path.join(state_dir, "events.log")) as log:
            for line in deque(log, maxlen=count):
                found = LOG_PR.match(line)
                if found:
                    reason, _, decision = (line.rstrip("\n").split("): ", 1)[1] if "): " in line else "").partition(" · review: ")
                    found_lines.setdefault((found.group(2), int(found.group(3))), []).append((found.group(1), reason, decision))
    except OSError:
        pass
    return found_lines


def _event_facts(state_dir: str, repo: str, number: int) -> List[Fact]:
    found = []
    for at, reason, decision in event_lines(state_dir).get((repo, number), []):
        said = log.describe(f"{recency.LINE}{reason}")["kind"]
        kind = "opened" if reason.startswith("new PR by") else "news" if said in NEWS else None
        if kind:
            found.append({"at": at, "kind": kind, "why": reason, "by": "author", "auto": decision == "auto"})
    return found


def _run_facts(state_dir: str, repo: str, number: int) -> Tuple[List[Fact], List[Tuple[str, str]]]:
    """The facts of the runs of full passes and the (start, end) of each, newest runs first in the listing."""
    found: List[Fact] = []
    spans: List[Tuple[str, str]] = []
    for run in runs.listed(state_dir, repo, number):
        if run["kind"] in shortpasses.kinds():
            continue
        began = (runs.one(state_dir, repo, number, run["at"]) or {}).get("startedAt") or run["at"]
        spans.append((began, run["at"]))
        found += [{"at": began, "kind": "start", "why": run["kind"] or "full", "by": "app"},
                  {"at": run["at"], "kind": "end", "why": run["outcome"] or "", "by": "session",
                   "run": {"kind": run["kind"] or "full", "outcome": run["outcome"] or "nothing new",
                           "findings": run["findings"], "stopped": run["outcome"] == "stopped"}}]
    return found, spans


def _of_a_run(at: str, spans: List[Tuple[str, str]]) -> bool:
    """True when a kept pass move at `at` falls in a run: its session claimed the PR a little after the pass began."""
    moment = datetime.strptime(at, clock.STAMP)
    return any(datetime.strptime(began, clock.STAMP) - CLAIM <= moment <= datetime.strptime(ended, clock.STAMP)
               for began, ended in spans)


def _kept_facts(state_dir: str, repo: str, number: int, spans: List[Tuple[str, str]]) -> List[Fact]:
    """A round the passes' own moves (passstates.REVIEW) kept that has no run: its start and its end, "outcome not kept"."""
    table = passstates.REVIEW
    kept = files.read_json(statemachine.kept_path(state_dir, table)).get(table.name) or {}
    found: List[Fact] = []
    for key, entry in kept.items():
        if not key.startswith(f"{repo}#{number}@"):
            continue
        moves = entry.get("moves") or []
        for step, move in enumerate(moves):
            if move["to"] != "running" or _of_a_run(move["at"], spans):
                continue
            ended = next((later for later in moves[step + 1:] if later["to"] in ("ended", "stopped")), None)
            found.append({"at": move["at"], "kind": "start", "why": "full", "by": "app"})
            if ended:
                found.append({"at": ended["at"], "kind": "end", "why": OUTCOME_NOT_KEPT, "by": "session",
                              "run": {"kind": "full", "outcome": OUTCOME_NOT_KEPT, "findings": 0,
                                      "stopped": ended["to"] == "stopped"}})
    return found


def facts(state_dir: str, repo: str, number: int, card: Dict[str, Any]) -> List[Fact]:
    """The PR's facts, oldest first; at one time in the order of the table (RANK)."""
    ran, spans = _run_facts(state_dir, repo, number)
    found = _event_facts(state_dir, repo, number) + ran + _kept_facts(state_dir, repo, number, spans)
    found += [{"at": at, "kind": "approved", "why": "approved", "by": "github"} for at in card.get("approvedTimes") or []]
    return sorted(found, key=lambda fact: (fact["at"], RANK[fact["kind"]]))
