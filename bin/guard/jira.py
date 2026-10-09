"""What PR Watch's own session may not do to Jira: write anything there. PR Watch itself makes the one move to In
Progress when a build starts; the session only reads. Refused (a table: the program, when it writes, why): the
jira-ticket skill's scripts that write, and its sync (it writes your ticket folders); curl or wget sending to Jira
(a search is a read); acli's Jira changes; and a Jira tool (an MCP server's) named for a change (addComment…,
createJiraIssue, jira_update_issue …)."""
from __future__ import annotations

import os
import re
import sys
from typing import Callable, Dict, List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import paths  # noqa: E402
from guard.words import operands, values  # noqa: E402

GUARD = paths.GUARD
WRITES = f"{GUARD}: this session never writes to Jira. PR Watch moves the ticket itself when the build starts."
FOLDERS = f"{GUARD}: this session never syncs tickets: that writes your user's ticket folders. Use jira-fetch.sh."
SENDS = {"POST", "PUT", "PATCH", "DELETE"}
CURL_DATA = ("--json", "--form", "--upload-file")       # and every --data…, -d…, -F… and -T…
WGET_DATA = ("--post-data", "--post-file", "--body-data", "--body-file")
CHANGES = {"add", "create", "edit", "update", "transition", "delete", "remove", "assign", "move", "set", "post",
           "put", "link", "upload", "archive", "clone", "log"}
JIRA_URL = re.compile(r"atlassian\.net|/rest/api/|/rest/agile/")
SEARCH = re.compile(r"/rest/api/\d+/search\b")          # a search may be a POST, and it reads


def _to_jira(args, site):
    """It sends to a Jira address that is no search."""
    return any((JIRA_URL.search(arg) or site and site in arg) and not SEARCH.search(arg) for arg in args)


def _curl_sends(args, site):
    if not _to_jira(args, site) or any(arg in ("-G", "--get") for arg in args):
        return False                                      # -G: the data goes in the address, a read
    method = (values(args, "X", ("--request",)) or [""])[-1].upper()
    return method in SENDS or any(arg in CURL_DATA or arg.startswith("--data") or arg[:2] in ("-d", "-F", "-T")
                                  for arg in args)


def _wget_sends(args, site):
    method = (values(args, None, ("--method",)) or [""])[-1].upper()
    return _to_jira(args, site) and (method in SENDS or any(arg.split("=", 1)[0] in WGET_DATA for arg in args))


PROGRAMS: Dict[str, Tuple[Callable[[List[str], str], bool], str]] = {
    "jira-comment.py": (lambda args, site: True, WRITES),
    "jira-create.py": (lambda args, site: True, WRITES),
    "jira-transition.py": (lambda args, site: len(operands(args)) >= 3, WRITES),   # with a transition: it moves
    "jira-description.py": (lambda args, site: "put" in args, WRITES),
    "jira-sync.sh": (lambda args, site: True, FOLDERS),
    "jira-changes.py": (lambda args, site: "--mark" in args, FOLDERS),
    "acli": (lambda args, site: args[:1] == ["jira"] and bool(CHANGES & set(args[1:])), WRITES),
    "curl": (_curl_sends, WRITES),
    "wget": (_wget_sends, WRITES),
}


def refusal(words: List[str], site: str) -> str:
    """Why a command writes to Jira (`site`: the Jira site's host, or ""), "" when it does not."""
    program = os.path.basename(words[0]) if words else ""
    writes_now, why = PROGRAMS.get(program, (lambda args, site: False, ""))
    return why if writes_now(words[1:], site) else ""


def tool_refusal(tool: str) -> str:
    """Why a tool call (an MCP server's) writes to Jira."""
    if "jira" not in tool.lower():
        return ""
    names = [word.lower() for word in re.split(r"(?<=[a-z0-9])(?=[A-Z])|_", tool.rsplit("__", 1)[-1]) if word]
    verb = next((word for word in names if word != "jira"), "")   # jira_create_issue, createJiraIssue
    return WRITES if verb in CHANGES else ""
