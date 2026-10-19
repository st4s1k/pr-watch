"""A review session's tool calls, judged: the why each Bash description gives ("<what it does> — to <why>", as the
pr-review skill asks; the card's "What it did" reads it, actions.py), the hook that refuses a call without
one (`background.py why`, hook_settings()), and whether a call changes something (changes(): the hook refuses that
too while a newer review of its PR runs, bin/newerreview.py). Plain functions of the call: nothing is read or run."""
from __future__ import annotations

import os
import re
import shlex
import sys
from typing import Any

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import claudesettings  # noqa: E402

# a command's description, "<what it does> — to <why>" (the pr-review skill; the lock's rows read the why from it)
WHY = re.compile(r"\s+(?:[\u2014\u2013]|--?)\s+(?=to\b)", re.I)
WHY_ASKED = "to the description: what you want to know"         # background.py why: its refusal, and what
WHY_REFUSED = f"Add ' — to <why>' {WHY_ASKED}"                    # review-status.py finds a refused call by
GH_FIELDS = re.compile(r"\s(?:-f|-F|--field|--raw-field|--input)\s|-X\s*(?:POST|PATCH|PUT|DELETE)\b")
OWN_STEPS = ("watch-prs.py", "review-status.py", "review-plan.py", "refs.py", "prw", "config.sh", "threadreply.py",
             "selfmark.py", "localreview.py", "threadread.py", "settlefinding.py", "pr-watch-ctl.sh")   # pr-watch's own: no why
READ_GIT = {"log", "show", "diff", "status", "blame", "rev-parse", "ls-files", "ls-tree", "grep", "cat-file",
            "range-diff", "merge-base", "describe", "shortlog", "rev-list", "name-rev", "reflog", "fetch", "help",
            "version", "for-each-ref", "show-ref", "whatchanged", "diff-tree", "diff-files", "diff-index"}
EDITS = ("Edit", "Write", "MultiEdit", "NotebookEdit")   # the tools that change a file
GH_READS, GH_READ_VERBS = {"auth", "search", "help", "version", "browse"}, {"view", "diff", "checks", "list", "status"}


def gh_writes(command: str) -> bool:
    """True for a gh api call that changes something on GitHub: fields without -X GET, and a GraphQL call only
    when it is a mutation (a GraphQL read passes its query as a field too)."""
    if not re.search(r"\bgh\s+api\b", command):
        return False
    if re.search(r"\bgh\s+api\s+graphql\b", command):
        return "mutation" in command
    return bool(GH_FIELDS.search(command)) and not re.search(r"(?:-X|--method)\s*GET\b", command)


def why_refusal(call: Any) -> str:
    """Why a session's tool call is refused, "" when it may run: a Bash call whose description has no " — to <why>".
    None needed where the card never shows the description: pr-watch's own scripts, the skills' helpers, rm in its
    own folder, a post on GitHub and the setup lookups (fixed words, bookkeeping), and a helper agent's call (the
    card shows the agent's own description)."""
    if not isinstance(call, dict) or call.get("tool_name") != "Bash" or not isinstance(call.get("tool_input"), dict) \
            or call.get("agent_id"):
        return ""
    command, said = str(call["tool_input"].get("command") or ""), str(call["tool_input"].get("description") or "")
    try:
        first = shlex.split(command)[0] if command.strip() else ""
    except ValueError:                                    # an unclosed quote: Claude Code refuses it anyway
        first = command.split()[0] if command.split() else ""
    if first == "rm" or os.path.basename(first) in OWN_STEPS or "/skills/jira-ticket/" in first \
            or gh_writes(command) or re.match(r"\s*gh\s+(?:repo\s+view|auth)\b", command):
        return ""
    what, *why = WHY.split(said.strip(), 1)
    return "" if what.strip() and why and why[0].strip().lower() != "to" else WHY_REFUSED


def hook_settings(here: str) -> str:
    """--settings for a session: its PreToolUse hook (`background.py why`, in `here`), for this session only: on Bash
    (a why in each description) and on every edit (no change while a newer review of its PR runs: newerreview.py);
    and Claude Code's attribution off (core/claudesettings.py)."""
    hook = {"type": "command", "command": shlex.quote(os.path.join(here, "background.py")) + " why"}
    return claudesettings.dumps({"PreToolUse": [{"matcher": "|".join(("Bash",) + EDITS), "hooks": [hook]}]})


def changes(call: Any) -> bool:
    """True for a tool call that changes something: Edit and Write, a gh call that posts or edits (gh api with
    fields, gh pr review, comment, edit, …), a git command other than reading, rm, and pr-watch's own write steps
    (watch-prs.py, review-status.py, review-plan.py). Reading stays allowed."""
    if not isinstance(call, dict):
        return False
    if call.get("tool_name") in EDITS:
        return True
    if call.get("tool_name") != "Bash" or not isinstance(call.get("tool_input"), dict):
        return False
    command = str(call["tool_input"].get("command") or "")
    try:
        words = shlex.split(command)
    except ValueError:
        words = command.split()
    if not words:
        return False
    first = os.path.basename(words[0])
    if first in ("rm", "watch-prs.py", "review-status.py", "review-plan.py", "mv", "cp", "tee", "touch", "mkdir"):
        return True
    if first == "gh":                                     # gh api: only one that posts; gh pr review, comment, …
        if words[1:2] == ["api"]:
            return bool(gh_writes(command) or re.search(r"--method[\s=]+(?:POST|PATCH|PUT|DELETE)\b", command, re.I))
        return not (words[1:2] and words[1] in GH_READS or words[2:3] and words[2] in GH_READ_VERBS)
    if first == "git":
        rest = words[1:]
        while rest and rest[0].startswith("-"):           # -C <folder>, -c <key=value>, --no-pager
            rest = rest[2:] if rest[0] in ("-C", "-c") else rest[1:]
        return bool(rest) and rest[0] not in READ_GIT
    return False
