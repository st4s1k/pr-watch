"""New ticket's addresses on the dashboard (the host's routes point; the top gives the acts, bin/chatstart.py's):
    GET  /api/newticket/draft?chat=   the preview of the chat's draft: the two lines, the summary, the body, an edit's
                                      before and after, the ticket it may duplicate
    POST /api/newticket/create        {"chat", "anyway", "version"}: the ticket is created (create.py); 409 with its words
                                      when not, also when the draft changed since the preview of that "version"
    POST /api/newticket/update        {"chat", "version"}: the ticket of an edit is changed (create.py)
    GET  /api/newticket/needed        {"asks": [...]}: a ticket's session's asks for a ticket, each with its words
    POST /api/newticket/needed/open   {"id", "how"}: Open a ticket… (how "open": drafts at once) or Chat about it (how
                                      "chat": talks first) opens the New ticket chat of that ask: {"ok", "chat": {"id"}}
    POST /api/newticket/needed/dismiss {"id"}: Not needed
A chat that is not a New ticket chat, or has no draft, is 404; so is an ask that is not there."""
import sys
from typing import Any, Dict, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from newticket import create, draft, needed, spec  # noqa: E402

PATH = "/api/newticket"
NOT_THERE = (404, {"ok": False, "message": "That draft is not there."})


def lines(found: Mapping[str, Any]) -> list:
    """The preview's two lines: what the ticket is and where, then what Create copies and what stays empty."""
    given, plan = found["fields"], found.get("plan")
    if found["mode"] == "edit":
        return [f"Changing {found['key']}", "Its summary and description change; nothing else does."]
    first = given["type"] + (f" in {given['project']}" if given["project"] else "") + (f", under {given['parent']}" if given["parent"] else "")
    copied = ", ".join(plan["copied"]) if plan and plan["copied"] else "nothing"
    second = f"Copied from {given['like']}: {copied}." if given["like"] else "Nothing is copied from another ticket."
    own = [f"{name} {draft.shown(found, name)}" for name in ("assignee", "sprint", "labels", "priority") if given[name]]
    own += [f"{name} {draft.shown(found, name)}" for name in sorted(given) if name.startswith("customfield_") and given[name]]
    return [first, second + (" Set here: " + ", ".join(own) + "." if own else "") + ("" if given["assignee"] or given["sprint"]
                                                                                        else " Assignee and sprint stay empty.")]


def preview(found: Mapping[str, Any]) -> Dict[str, Any]:
    given = found["fields"]
    shown = {"ok": True, "mode": found["mode"], "key": found["key"], "version": found["version"], "type": given["type"],
             "summary": given["summary"], "body": found["body"], "criteria": draft.criteria(found["body"]), "lines": lines(found),
             "links": [f"{one['kind']} {one['key']}" for one in given["links"]], "assignee": draft.shown(found, "assignee"),
             "sprint": draft.shown(found, "sprint"), "looksLike": given["looks-like"], "missing": (found.get("plan") or {}).get("missing", [])}
    if found["mode"] == "edit":
        shown.update(before=found["before"], after={"summary": given["summary"], "body": found["body"] or found["before"]["body"]})
    return shown


NO_ASK = (404, {"ok": False, "message": "That ask is not there any more."})
CHAT_LINES = {"chat": "New ticket chat started · drafting from {key}'s ask",
              "told": "{new} created · {key}'s session told the key",
              "created": "{new} created · {key}'s session is told when a session of {story} runs"}


def words(found: Mapping[str, Any]) -> Dict[str, Any]:
    """An ask with the words My tickets shows: say, from, again (when asked more than once), line (once a chat has it)."""
    shown = dict(found, say="A ticket is needed", **{"from": f"From: {found['key']}'s session and its notes."})
    if found["count"] > 1:
        shown["again"] = "asked again"
    which = "told" if found["state"] == "created" and found["told"] else found["state"]
    if which in CHAT_LINES:
        shown["line"] = CHAT_LINES[which].format(key=found["key"], story=found["story"], new=found["created"])
    return shown


def table(host, acts, after=None):
    """{(method, path): handler(request, state_dir) -> (status, answer)} on `host`, `acts` what reaches outside; `after`
    is create's (create.py)."""
    def chat_id(request, state_dir):
        """The id of a New ticket chat that is there (eight hex digits, its record), else ""."""
        found = request.get("chat")
        found = str((found[0] if isinstance(found, list) and found else found) or "")
        record = chat.get(state_dir, found)
        return found if record and record["spec"] == spec.NAME else ""

    def seen(request):
        try:
            return int(request["version"])
        except (KeyError, TypeError, ValueError):
            return None

    def read(query, state_dir):
        mine = chat_id(query, state_dir)
        found = draft.load(state_dir, mine) if mine else None
        return (200, preview(found)) if found else NOT_THERE

    def made(request, state_dir):
        mine = chat_id(request, state_dir)
        return create.create(host, host.config(), acts, mine, bool(request.get("anyway")), seen(request), after) if mine else NOT_THERE

    def changed(request, state_dir):
        mine = chat_id(request, state_dir)
        return create.update(host, host.config(), acts, mine, seen(request)) if mine else NOT_THERE

    def unlinked(request, state_dir):
        """The link to ticket `key` comes off the draft (the preview's remove); Undo of the change is not offered here."""
        mine = chat_id(request, state_dir)
        if not mine:
            return NOT_THERE
        key = str(request.get("key") or "")
        found, parts = draft.update(state_dir, mine, lambda one: draft.set_fields(one, [("unlink", key)]) if draft.KEY.fullmatch(key) else [])
        return (200, {"ok": True, "version": found["version"]}) if parts else (404, {"ok": False, "message": "That link is not there."})

    def asks(request, state_dir):
        return 200, {"asks": [words(one) for one in needed.listed(state_dir)]}

    def opened(request, state_dir):
        """The ask's New ticket chat (the one open already, for a second press), seeded. Open a ticket… on a chat that
        talks first tells it to draft now."""
        how = request.get("how")
        found = needed.pick(state_dir, str(request.get("id") or ""), how) if how in ("open", "chat") else None
        if not found:
            return NO_ASK
        config = host.config()
        record = chat.open_chat(host, config, spec.NAME, {"needed": found["id"]}, acts)
        needed.chatting(state_dir, found["id"], record["id"], found["how"])
        needed.seed(state_dir, record["id"], found)
        if how == "open" and found["how"] == "chat":
            chat.send(host, config, record["id"], acts, text="Draft it now.")
            needed.chatting(state_dir, found["id"], record["id"], "open")
        return 200, {"ok": True, "chat": {"id": record["id"]}}

    def dismissed(request, state_dir):
        return (200, {"ok": True}) if needed.dismiss(state_dir, str(request.get("id") or "")) else NO_ASK

    return {("GET", PATH + "/draft"): read, ("POST", PATH + "/create"): made, ("POST", PATH + "/update"): changed, ("POST", PATH + "/unlink"): unlinked,
           
            ("GET", PATH + "/needed"): asks, ("POST", PATH + "/needed/open"): opened, ("POST", PATH + "/needed/dismiss"): dismissed}
