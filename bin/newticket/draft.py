"""The draft of one New ticket chat, kept in <state_dir>/newticket/<chat>.json so a restart or the phone shows the same
draft: {version, mode create|edit, key, fields, shown, body, before, plan, history}.
fields: type, project, parent, links [{kind, key}], summary, assignee, sprint, labels, priority, like (the ticket whose
fields it copies), looks-like (a ticket that may be the same), customfield_*. shown: the words of a value that Jira knows
by an id ("1234 (Sprint 42)" keeps 1234 in fields and Sprint 42 here). before: an edit's ticket as it was read {summary,
body, updated}. plan: what Create copies, said at `show` (jiraplan.py). history: the draft before each change, so Undo
puts it back. Each call that changes the draft counts one version."""
import os
import re
import sys
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "newticket"
KEY = re.compile(r"[A-Z][A-Z0-9]+-\d+")
WORDED = re.compile(r"(\S+) \((.+)\)")                 # "<id> (<words>)"
LINK = re.compile(r"([a-z][a-z ]*[a-z]) ([A-Z][A-Z0-9]+-\d+)")
FIELDS = ("type", "project", "parent", "summary", "assignee", "sprint", "labels", "priority", "like", "looks-like")
WITH_WORDS = ("assignee", "sprint", "priority")        # and every customfield_*
KEYED = ("parent", "like", "looks-like")
START = {"type": "Task", "assignee": "", "sprint": "", "project": "", "parent": "", "summary": "", "labels": [],
         "priority": "", "like": "", "looks-like": "", "links": []}
HISTORY = 50                                           # drafts kept for Undo
SHORT = 70                                             # characters of a value in a Changed line


def path(state_dir: str, chat_id: str) -> str:
    return os.path.join(state_dir, FOLDER, f"{chat_id}.json")


def created(state_dir: str) -> set:
    """The keys of the tickets PR Watch created for you (created.json beside the drafts): My tickets' flow never plans
    one by itself."""
    return set(files.read_json(os.path.join(state_dir, FOLDER, "created.json")).get("keys") or [])


def remember(state_dir: str, key: str) -> None:
    where = os.path.join(state_dir, FOLDER, "created.json")
    with files.locked(where):
        files.write_json(where, {"keys": sorted(created(state_dir) | {key})})


def load(state_dir: str, chat_id: str) -> Optional[Dict[str, Any]]:
    """The chat's draft, None when it has none (not started, or created and dropped)."""
    return files.read_json(path(state_dir, chat_id)) or None


def drop(state_dir: str, chat_id: str) -> None:
    try:
        os.remove(path(state_dir, chat_id))
    except OSError:
        pass


def update(state_dir: str, chat_id: str, change: Callable[[Dict[str, Any]], Any]) -> Tuple[Dict[str, Any], Any]:
    """`change(draft)` run on the chat's draft (a new one, if there is none) under its lock, then written: (the draft,
    what change returned)."""
    with files.locked(path(state_dir, chat_id)):
        found = load(state_dir, chat_id) or {"version": 0, "mode": "create", "key": "", "fields": dict(START, labels=[], links=[]),
                                             "shown": {}, "body": "", "before": None, "plan": None, "history": []}
        answer = change(found)
        files.write_json(path(state_dir, chat_id), found)
        return found, answer


def shown(draft: Dict[str, Any], name: str) -> str:
    """A field in words: what shown holds, else its value (a list as its items, comma and space)."""
    value = draft["shown"].get(name) or draft["fields"].get(name) or ""
    return ", ".join(value) if isinstance(value, list) else str(value)


def short(text: str) -> str:
    text = " ".join(str(text).split())
    return text if len(text) <= SHORT else text[:SHORT - 1] + "…"


def parse(pair: str) -> Tuple[str, str]:
    """(name, value) of "name=value". Raises ValueError, with why, for a pair no field takes."""
    name, equals, value = pair.partition("=")
    name, value = name.strip(), value.strip()
    if not equals:
        raise ValueError(f"{pair!r} is not name=value")
    if name in ("link", "unlink"):
        if (name == "link" and not LINK.fullmatch(value)) or (name == "unlink" and not KEY.fullmatch(value)):
            raise ValueError(f"{name}= takes " + ('"<kind> <KEY>", for example "is blocked by SHOP-12"' if name == "link" else "a ticket key"))
    elif name not in FIELDS and not re.fullmatch(r"customfield_\d+", name):
        raise ValueError(f"{name} is not a field of the draft; its fields: {', '.join(FIELDS)}, link, unlink, customfield_<n>")
    elif name in KEYED and value and not KEY.fullmatch(value):
        raise ValueError(f"{name} takes a ticket key such as SHOP-12")
    elif name == "project" and value and not re.fullmatch(r"[A-Z][A-Z0-9_]+", value):
        raise ValueError("project takes the project's key such as SHOP")
    return name, value


def _snapshot(draft: Dict[str, Any]) -> Dict[str, Any]:
    return {"version": draft["version"], "fields": dict(draft["fields"], labels=list(draft["fields"]["labels"]),
                                                       links=list(draft["fields"]["links"])),
            "shown": dict(draft["shown"]), "body": draft["body"]}


def _changed(draft: Dict[str, Any], what: Callable[[Dict[str, Any]], List[str]]) -> List[str]:
    """`what(draft)`'s changes, as the words of a Changed line; the version moves, and the draft before is kept for
    Undo, only when something changed."""
    before = _snapshot(draft)
    parts = what(draft)
    if parts:
        draft["history"] = (draft["history"] + [before])[-HISTORY:]
        draft["version"] += 1
    return parts


def set_fields(draft: Dict[str, Any], pairs: List[Tuple[str, str]]) -> List[str]:
    """Each (name, value) put in the draft: the words of what changed, one a field ("type Task → Story", "sprint → Sprint
    42", "link → is blocked by SHOP-4664"), [] when nothing did."""
    def apply(found: Dict[str, Any]) -> List[str]:
        parts, fields = [], found["fields"]
        for name, value in pairs:
            if name == "link":
                kind, key = LINK.fullmatch(value).groups()                               # type: ignore[union-attr]
                if {"kind": kind, "key": key} not in fields["links"]:
                    fields["links"].append({"kind": kind, "key": key})
                    parts.append(f"link → {kind} {key}")
                continue
            if name == "unlink":
                gone = [one for one in fields["links"] if one["key"] == value]
                fields["links"] = [one for one in fields["links"] if one["key"] != value]
                parts += [f"unlinked {one['kind']} {value}" for one in gone]
                continue
            old = shown(found, name)
            words = WORDED.fullmatch(value) if name in WITH_WORDS or name.startswith("customfield_") else None
            fields[name] = [one.strip() for one in value.split(",") if one.strip()] if name == "labels" \
                else words.group(1) if words else value
            found["shown"].pop(name, None)
            if words:
                found["shown"][name] = words.group(2)
            new = shown(found, name)
            if new != old:
                parts.append(f"{name} {short(old)} → {short(new)}" if old else f"{name} → {short(new)}")
        return parts
    return _changed(draft, apply)


def criteria(body: str) -> int:
    """How many numbered criteria the body has: its numbered items under the heading that names criteria."""
    count, inside = 0, False
    for line in body.split("\n"):
        if line.startswith("#"):
            inside = "criteria" in line.lower()
        elif inside and re.match(r"\d+\. ", line):
            count += 1
    return count


def set_body(draft: Dict[str, Any], text: str) -> List[str]:
    """The body (markdown) from `text`: a first line "# <title>" is not part of it, it is the summary while the draft
    has none. The words of what changed, [] when nothing did."""
    def apply(found: Dict[str, Any]) -> List[str]:
        parts, title = [], re.match(r"# (.+)\n", text)
        body = text[title.end():] if title else text
        body = body.strip("\n")
        if title and not found["fields"]["summary"]:
            name = re.sub(r"^[A-Z][A-Z0-9]+-\d+ · ", "", title.group(1).strip())
            found["fields"]["summary"] = name
            parts.append(f"summary → {short(name)}")
        if body != found["body"]:
            found["body"] = body
            count = criteria(body)
            parts.append(f"body → {len(body.splitlines())} lines" + (f", {count} criteria" if count else ""))
        return parts
    return _changed(draft, apply)


def undo(state_dir: str, chat_id: str, token: str) -> Optional[str]:
    """The draft put back as it was at version `token` (the one the Changed line came from): what it did, in words, or
    None when the draft or that version is not there."""
    def back(found: Dict[str, Any]) -> Optional[str]:
        old = next((one for one in found["history"] if str(one["version"]) == str(token)), None)
        if not old:
            return None
        found["fields"], found["shown"], found["body"] = old["fields"], old["shown"], old["body"]
        found["version"] += 1
        return f"the draft is back as it was in version {old['version']}"
    if not load(state_dir, chat_id):
        return None
    return update(state_dir, chat_id, back)[1]
