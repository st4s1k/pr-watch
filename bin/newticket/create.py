"""Create and Update: the only places PR Watch writes a Jira ticket for New ticket, each on your press, after the preview.
Create reads the project's create screen, copies the sibling's fields (jiraplan.py), sends the ticket and its links, then
the chat says "<KEY> created", the key goes into created.json (My tickets' flow never plans it by itself) and the chat
and its draft end. Update changes an existing ticket's summary and description, after reading it again: a ticket someone
changed since it was read is shown again, never overwritten unseen. Both answer (status, {ok, message, ...}); a Jira that
refuses or fails leaves the draft as it is, with what to do, and Errors gets the status and the key, never a body or a
name."""
import sys
from typing import Any, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from core import files, jira  # noqa: E402
from newticket import adf, draft, jiraplan, needed  # noqa: E402

SOURCE = "New ticket"                                  # the Errors panel's source
NOT_THERE = (404, {"ok": False, "message": "That draft is not there any more."})
NOT_TAKEN = "Jira did not accept it: {detail}. Ask in the chat to change it."
REFUSED = "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again."
FAILED = "Jira did not answer well ({why}). The draft is kept: try again in a minute."


def _answer(status: int, message: str, **more: Any) -> Tuple[int, Dict[str, Any]]:
    return status, dict({"ok": status == 200, "message": message}, **more)


def _failed(host, config: Mapping[str, Any], why: jira.Failed, what: str, key: str) -> Tuple[int, Dict[str, Any]]:
    """The draft stays. A Jira that did not accept the content says what it found wrong, and that is yours to fix in the
    chat, not Errors'; a refusal or a failure of Jira's own gives Errors the status and the key only."""
    if why.status and 400 <= why.status < 500 and not isinstance(why, jira.Refused):
        return _answer(409, NOT_TAKEN.format(detail=why.detail or f"HTTP {why.status}"))
    host.report(SOURCE, "warning", f"Jira did not take {what}{' ' + key if key else ''}: "
                f"{'refused' if isinstance(why, jira.Refused) else 'failed'} (HTTP {why.status or 'none'})", state_dir=config["state_dir"])
    return _answer(409, REFUSED if isinstance(why, jira.Refused) else FAILED.format(why=why))


def _link_id(kinds: List[Dict[str, Any]], kind: str) -> Tuple[str, bool]:
    """(Jira's link type name, True when the words are the inward ones) for the words of a link ("is blocked by")."""
    for one in kinds:
        if kind.lower() == one["inward"].lower():
            return one["name"], True
        if kind.lower() in (one["outward"].lower(), one["name"].lower()):
            return one["name"], False
    raise ValueError(f"Jira has no link called {kind!r}; it has: " + ", ".join(sorted({one["inward"] for one in kinds} | {one["outward"] for one in kinds})))


def _links(host, site: str, key: str, given: List[Dict[str, str]]) -> List[str]:
    """Each link of the new ticket made; the words of the ones that could not be."""
    undone: List[str] = []
    try:
        kinds = host.jira.call(site, "/rest/api/3/issueLinkType")["issueLinkTypes"] if given else []
    except jira.Failed as why:
        return [f"{one['kind']} {one['key']} ({why})" for one in given]
    for one in given:
        try:
            name, inward = _link_id(kinds, one["kind"])
            # Jira's names read backwards: "<new> is blocked by <other>" has the blocker, <other>, as inwardIssue
            ends = {"inwardIssue": {"key": one["key"]}, "outwardIssue": {"key": key}} if inward \
                else {"inwardIssue": {"key": key}, "outwardIssue": {"key": one["key"]}}
            host.jira.call(site, "/rest/api/3/issueLink", dict({"type": {"name": name}}, **ends))
        except (ValueError, jira.Failed) as why:
            undone.append(f"{one['kind']} {one['key']} ({why})")
    return undone


def _finish(host, config, acts, chat_id: str, line: str, link: str) -> None:
    record = chat.get(config["state_dir"], chat_id)
    chat.post(host, chat_id, "status", line, who="app", link=link)
    draft.drop(config["state_dir"], chat_id)
    if record and record["state"] != "ended":
        chat.close(host, config, chat_id, acts)


def _seen(found: Mapping[str, Any], version: Optional[int]) -> Optional[Tuple[int, Dict[str, Any]]]:
    """409 when the draft changed after the preview you pressed in (`version` its version), else None."""
    if version is not None and version != found["version"]:
        return _answer(409, "The draft changed while you looked. Check it again, then press.", changed=True)
    return None


def create(host, config: Mapping[str, Any], acts, chat_id: str, anyway: bool = False,
           version: Optional[int] = None, after=None) -> Tuple[int, Dict[str, Any]]:
    """Create the ticket of the chat's draft, one press at a time (a second press finds the draft gone). 409 with its
    words when it must not go yet: the draft changed since your preview (`version`), a ticket that looks the same (until
    `anyway`), a field Jira requires that nothing fills, a Jira that refuses or fails. after(config, ask): called once with the
    ask of a ticket's session that this ticket answers."""
    with files.locked(draft.path(config["state_dir"], chat_id) + ".press"):
        return _create(host, config, acts, chat_id, anyway, version, after)


def _create(host, config, acts, chat_id, anyway, version, after):
    state_dir = config["state_dir"]
    found = draft.load(state_dir, chat_id)
    if not found or found["mode"] != "create":
        return NOT_THERE
    stale = _seen(found, version)
    if stale:
        return stale
    given = found["fields"]
    if not given["summary"] or not given["project"]:
        return _answer(409, "The draft has no " + ("summary" if not given["summary"] else "project") + " yet. Ask in the chat.")
    if given["looks-like"] and not anyway:
        return _answer(409, f"{given['looks-like']} looks close. Create anyway?", duplicate=given["looks-like"])
    try:
        site = jiraplan.site_of(host, config)
        type_id, meta = jiraplan.createmeta(host, site, given["project"], given["type"])
        like = jiraplan.sibling(host, site, given["like"])
        me = host.jira.call(site, "/rest/api/3/myself")["accountId"] if given["assignee"] == "me" else ""
        fields = jiraplan.fields_of(found, type_id, meta, like, me)
        lacks = jiraplan.missing(meta, fields)
        if lacks:
            return _answer(409, "Jira needs " + ", ".join(one["name"] for one in lacks) + " for this ticket: ask in the chat.",
                           missing=[one["name"] for one in lacks])
        key = host.jira.call(site, jiraplan.ISSUE, {"fields": fields})["key"]
    except ValueError as why:
        return _answer(409, str(why))
    except jira.Failed as why:
        return _failed(host, config, why, "the new ticket", "")
    draft.remember(state_dir, key)
    asked = needed.created(state_dir, chat_id, key)
    link = f"{site}/browse/{key}"
    undone = _links(host, site, key, given["links"])
    _finish(host, config, acts, chat_id, f"{key} created · {link}" + (f" · not linked: {'; '.join(undone)}" if undone else ""), link)
    if asked and after:
        after(config, asked)
    return _answer(200, f"{key} created.", key=key, link=link, notLinked=undone)


def update(host, config: Mapping[str, Any], acts, chat_id: str, version: Optional[int] = None) -> Tuple[int, Dict[str, Any]]:
    """Change the ticket of the chat's edit draft: its summary and, when the draft has a body, its description. The
    ticket is read again first; one changed since it was read goes back to you with its new before."""
    with files.locked(draft.path(config["state_dir"], chat_id) + ".press"):
        return _update(host, config, acts, chat_id, version)


def _update(host, config, acts, chat_id, version):
    state_dir = config["state_dir"]
    found = draft.load(state_dir, chat_id)
    if not found or found["mode"] != "edit":
        return NOT_THERE
    stale = _seen(found, version)
    if stale:
        return stale
    key = found["key"]
    try:
        site = jiraplan.site_of(host, config)
        now = host.jira.call(site, f"{jiraplan.ISSUE}/{key}")["fields"]
        if (now.get("updated") or "") != found["before"]["updated"]:
            again = {"summary": now.get("summary") or "", "body": adf.text_of(now.get("description")), "updated": now.get("updated") or ""}
            draft.update(state_dir, chat_id, lambda one: one.update(before=again))
            return _answer(409, "Changed in Jira since it was read: check the before and after again.", changedInJira=True)
        sent = {"summary": found["fields"]["summary"]}
        if found["body"]:
            sent["description"] = adf.markdown_to_adf(found["body"])
        host.jira.call(site, f"{jiraplan.ISSUE}/{key}", {"fields": sent}, method="PUT")
    except ValueError as why:
        return _answer(409, str(why))
    except jira.Failed as why:
        return _failed(host, config, why, "the change to", key)
    link = f"{site}/browse/{key}"
    _finish(host, config, acts, chat_id, f"{key} updated · {link}", link)
    return _answer(200, f"{key} updated.", key=key, link=link)
