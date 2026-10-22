"""The ticket, criterion by criterion, in a private review of your own PR (bin/selfreview.py): the "Ticket vs PR"
table a pass writes into its findings file ("acs": each acceptance criterion met, partly, missed or out of scope, with
where in the code and the test it is met), kept in the record the My PRs card shows folded under the findings
("AC 6 of 7 met · 1 partly"), and each finding's severity, critical or minor. The first review gets the ticket and
its parent (the jira-ticket skill's fetch, which only prints: start_lines()) and goes through every criterion before
any detail, and so does a full review (Review now's: bin/reviews/fullreview.py), which makes the table again; a recheck
writes again only the rows of the criteria its change touches, the others stay (table()).
Every criterion partly met or missed is a finding about its code ("ac"), critical (mark_critical(), check()).
The criteria are only what the ticket (or, with none, its parent) lists as such, under any heading, in its own words;
the record keeps that heading, the ticket and whether it numbers them, or that it has none (source()): the card names
them as the ticket does and never shows "AC 3 of 3 met" for criteria the ticket never had.

Why: the maintainer, "convergence is preferable, but I would hope all the critical issues related to the ticket would
be caught in the first review run": a criterion's gap on a PR of theirs came on the 4th pass, as the private review
read the ticket only when its files were already in tickets_dir and never made the table."""
from __future__ import annotations

import os
import re
import sys
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import one_line  # noqa: E402

Row = Dict[str, Any]                                   # one row of the table: {"ac", "says", "verdict", "file", …}
Clip = Callable[[Any, int], str]                       # a field's text, cut at a limit
Locate = Callable[[Dict[str, Any]], Dict[str, Any]]    # a row's "file", "line" and "link", or {}

VERDICTS = ("met", "partly", "missed", "out of scope")
GAPS = ("partly", "missed")                            # each one a finding about it, critical
SEVERITIES = ("critical", "minor")
FETCH = "~/.claude/skills/jira-ticket/jira-fetch.sh"   # the installed skill's, as the prompt and the allowed list say it
ROW = 'each row of "acs" needs "ac" and a "verdict": met, partly, missed or out of scope'
NONE = '"acs" written for a ticket with no criteria: write their heading in "acs_from", or leave "acs" empty'
SOURCE = ("acs_from", "acs_key", "acs_numbered", "noCriteria")   # the record's fields of where its criteria came from
FILE_PART = """ Each finding also has "severity": "critical" or "minor", and "ac": the criterion it is about (its \
"ac" in "acs"), when it is about one. With a ticket, "acs": its criteria (under any heading), one row each, [{"ac" \
(the ticket's number when it numbers them, else its place in the ticket's order: "1", "2" …), "says" (the ticket's \
own words, not a summary), "verdict": "met", "partly", "missed" or "out of scope", "file", "line" (where the code \
meets it), "test" (the test that shows it)}], and "acs_from" (their heading as the ticket writes it: "Acceptance \
criteria", "Definition of done" …), "acs_key" (the ticket they are in: its key, or its parent's) and "acs_numbered" \
(true only when the ticket numbers them); on a recheck only the rows of the criteria the change touches (the others \
stay as they are). The ticket and its parent read, and neither lists criteria: "acs": [] and "acs_from": "". Each \
criterion partly met or missed needs a finding about the code with its "ac": self-end refuses the file without \
one."""                                                                # selfreview.FINDINGS_FILE's end
RULE = (" Critical first: go through the ticket's criteria one by one before any detail (self-start's ticket lines "
        "say how to read them): only what the ticket, or with none its parent, lists as such, under any heading "
        "(Acceptance criteria, Definition of done, Requirements, Given/When/Then), never made up from the "
        "description; each one partly met or missed is a finding with its \"ac\", critical. "
        "Then, critical too: wrong logic or flow, data loss, races, security, and a log line's format or a metric's "
        "name, type or labels that differ from what the ticket asks for (they must match it character for character). "
        "Minor: a description that misstates the code, the tests or the merge risk. Style, formatting, naming and "
        "wording are never findings.")             # a full pass's rule (selfreview.KINDS)


def label(value: Any) -> str:
    """A criterion's name as the card shows it after "AC": "AC 3", "AC-3", "Acceptance criterion 3" and "3" are "3"."""
    words = str(value if value is not None else "").strip()
    return re.sub(r"(?i)^(?:acceptance\s+criteri(?:on|a)|ac)(?![a-z])[\s#:._-]*", "", words)[:40].strip()


def finding_fields(item: Dict[str, Any], before: Optional[Dict[str, Any]] = None) -> Dict[str, str]:
    """A finding's "severity" (critical or minor; none given: the earlier finding's, else none) and "ac" (the criterion
    it is about; none given: the earlier finding's), for the record."""
    before = before or {}
    severity = str(item.get("severity") or "").strip().lower()
    severity = severity if severity in SEVERITIES else before.get("severity", "")
    ac = label(item.get("ac")) or before.get("ac", "")
    return {**({"severity": severity} if severity else {}), **({"ac": ac} if ac else {})}


def row(item: Any, clip: Clip, locate: Locate) -> Row:
    """One row of the table, as the record keeps it; clip(value, limit): a field's text, locate(item): its "file",
    "line" and "link" (the line on GitHub at the head read), or nothing. Raises ValueError for one that is not a row."""
    if not isinstance(item, dict):
        raise ValueError(ROW)
    ac, verdict, test = label(item.get("ac")), clip(item.get("verdict"), 20).lower(), clip(item.get("test"), 300)
    if not ac or verdict not in VERDICTS:
        raise ValueError(ROW)
    return {"ac": ac, "says": clip(item.get("says"), 600), "verdict": verdict, **locate(item),
            **({"test": test} if test else {})}


def table(old: Dict[str, Any], draft: Dict[str, Any], clip: Clip, locate: Locate, keep: bool = False,
          again: bool = False) -> List[Row]:
    """The record's "acs": the draft's rows over the earlier ones, by "ac" (a recheck writes only the ones its change
    touches; a new one goes last); a draft without "acs", or keep (a pass on the title and description alone): the
    earlier table as it is. The earlier table only of the same ticket ("ticket": the key self-start read): another
    one's starts again, and so does a full review's (again: it went through every criterion). clip and locate as
    row(). Raises ValueError for a row that is not one."""
    rows = [dict(item) for item in (old.get("acs") or [] if same_ticket(old, draft) else [])
            if isinstance(item, dict) and item.get("ac")]
    given = draft.get("acs")
    if keep or given is None:
        return rows
    if not isinstance(given, list):
        raise ValueError(ROW)
    rows = [] if again else rows
    at = {item["ac"]: place for place, item in enumerate(rows)}
    for item in given:
        new = row(item, clip, locate)
        if new["ac"] in at:
            rows[at[new["ac"]]] = new
        else:
            at[new["ac"]] = len(rows)
            rows.append(new)
    return rows


def same_ticket(old: Dict[str, Any], draft: Dict[str, Any]) -> bool:
    """The earlier record is of the ticket this pass read ("ticket": the key self-start read; neither has one: the
    same)."""
    return (old.get("ticket") or None) == (draft.get("ticket") or None)


def read_ticket(old: Dict[str, Any], draft: Dict[str, Any], again: bool = False) -> bool:
    """This pass is told to read the ticket (start_lines()'s fetch line): a full review (again), or none of the
    ticket's criteria known yet (no rows of it, and not "none"). Not the answering review's reading of a push
    ("over" in its start file, self-end copies it): it reads no ticket."""
    known = same_ticket(old, draft) and (old.get("acs") or old.get("noCriteria"))
    return not draft.get("over") and (again or not known)


def source(old: Dict[str, Any], draft: Dict[str, Any], clip: Clip, keep: bool = False,
           again: bool = False) -> Dict[str, Any]:
    """The record's fields of where its criteria came from: "acs_from" (their heading as the ticket writes it),
    "acs_key" (the ticket they are in; none given: the one self-start read), "acs_numbered" (the ticket numbers them),
    or "noCriteria" (the ticket and its parent list none: "acs_from" ""). The draft's when this pass read the ticket
    (read_ticket()), or names a heading over "none"; else, or keep (a pass on the title and description alone), the
    earlier ones of the same ticket, as table() keeps its rows: a recheck never renames them. No ticket: none. clip as
    row(). Raises ValueError for rows written with no heading ("acs_from" "", or "none" kept)."""
    if not draft.get("ticket"):
        return {}
    kept = {key: old[key] for key in SOURCE if same_ticket(old, draft) and key in old}
    given = draft.get("acs_from")
    heading = clip(given, 80) if isinstance(given, str) else None
    if keep or heading is None or not (read_ticket(old, draft, again) or (kept.get("noCriteria") and heading)):
        named = kept
    else:
        named = {"acs_from": heading, "acs_key": clip(draft.get("acs_key") or draft["ticket"], 40),
                 **({"acs_numbered": draft.get("acs_numbered") is True} if heading else {"noCriteria": True})}
    if named.get("noCriteria") and draft.get("acs") and not keep:
        raise ValueError(NONE)
    return named


def recorded(old: Dict[str, Any], draft: Dict[str, Any], clip: Clip, locate: Locate, keep: bool = False,
             again: bool = False) -> Tuple[List[Row], Dict[str, Any]]:
    """The record's "acs" (table()) and the fields of where they came from (source()); none in the ticket: no rows.
    Arguments as table()'s."""
    named = source(old, draft, clip, keep, again)
    return ([] if named.get("noCriteria") else table(old, draft, clip, locate, keep, again)), named


def gaps(rows: List[Row]) -> Dict[str, str]:
    """{ac: verdict} of the criteria partly met or missed."""
    return {item["ac"]: item["verdict"] for item in rows if item.get("verdict") in GAPS}


def set_verdict(rows: List[Row], ac: Any, verdict: str) -> None:
    """Sets the verdict of the row for criterion ac (set in place); no such row: nothing."""
    for item in rows:
        if item.get("ac") == label(ac):
            item["verdict"] = verdict


def about_code(findings: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """The findings about the code: one about the PR's title or description ("where") never stands for a criterion."""
    return [item for item in findings if not item.get("where")]


def mark_critical(rows: List[Row], findings: List[Dict[str, Any]]) -> None:
    """Each finding about the code that names a criterion partly met or missed is critical (set in place)."""
    open_ones = gaps(rows)
    for item in about_code(findings):
        if item.get("ac") in open_ones:
            item["severity"] = "critical"


def check(rows: List[Row], findings: List[Dict[str, Any]]) -> None:
    """Raises ValueError naming the first criterion partly met or missed with no finding about the code that names it."""
    named = {item.get("ac") for item in about_code(findings)}
    for ac, verdict in gaps(rows).items():
        if ac not in named:
            raise ValueError(f'AC {ac} is {verdict}: add a finding about the code with "ac": "{ac}" (critical), or '
                             "write its row again if this head meets it")


def fetch_starts(spelled: Callable[[str], List[str]]) -> List[str]:
    """The fetch (it prints the ticket) as a command starts with it: as the prompt writes it (~ unquoted, so the shell
    expands it), and its path as spelled() gives it (bin/background.py)."""
    return [FETCH] + spelled(os.path.join(os.path.expanduser("~"), FETCH[2:]))


def start_lines(ticket: Optional[Tuple[str, str]], record: Optional[Dict[str, Any]], fetch: bool = True,
                again: bool = False, before: str = "") -> List[str]:
    """What self-start prints after its ticket line: with a ticket and no table of it yet, or again (a full review:
    the table made again, table()), how to read it and its parent (not with fetch false: a pass on the title and
    description alone, or the answering review's reading of a push, reads no ticket); with its table, the rows, for
    a recheck to keep up to date, each whole (a row written again from a cut one stays cut); with none in the ticket
    ("noCriteria"), that it has none. ticket: ticketkey.in_pr()'s (key, where), or None. before: the words in front of
    the fetch that bring its text back whole past a hook of the person's that shortens it (hookrewrites.bypass())."""
    record = record or {}
    if not ticket:
        return []
    if not read_ticket(record, {"ticket": ticket[0]}, again):
        if record.get("noCriteria"):
            return [f"criteria: none in {record.get('acs_key') or ticket[0]} or its parent, at "
                    f"{str(record.get('head'))[:7]}: review against the description"]
        heading = f" ({record['acs_from']})" if record.get("acs_from") else ""
        return ([f"criteria{heading}, at {str(record.get('head'))[:7]} (ac, verdict, what it asks): write again in "
                 "\"acs\" only the rows the change touches; the others stay as they are, and so do \"acs_from\", "
                 "\"acs_key\" and \"acs_numbered\": leave them out"]
                + [f"  AC {item['ac']} {item['verdict']} {one_line(item.get('says') or '', None)}".rstrip()
                   for item in record["acs"]])
    if not fetch:
        return []
    return [f"ticket's text: {before}{FETCH} {ticket[0]} prints it (XML; read only, never into a file), then the same "
            "for its parent (the key in its <parent> tag); a fetch that fails: say so in the summary, leave out \"acs\" "
            "and \"acs_from\" (the next pass reads it again), and review against the description. Go through its "
            "criteria (under any heading; with none, its parent's) one by one, before any detail: one row of \"acs\" "
            "each, in the ticket's own words and order; none in either: \"acs\": [] and \"acs_from\": \"\", and "
            "review against the description"]
