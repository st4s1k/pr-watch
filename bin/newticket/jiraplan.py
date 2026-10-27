"""What Create sends to Jira, worked out from Jira's own create screen: the jira-ticket skill's jira-create.py logic
(adf.py loads its SKIP, SKIP_NAMES and create_value) on the host's Jira. A new ticket copies from its sibling (`like`)
every field the screen has that the sibling set, except the planning fields; the draft's own values come on top. A field
the screen requires that neither gives is missing: the chat asks for it, nothing is guessed."""
import sys
from typing import Any, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from newticket import adf  # noqa: E402

ISSUE = "/rest/api/3/issue"
SUBTASK_NAMES = ("subtask", "sub-task")
AUTO = {"project", "issuetype", "summary", "description", "reporter"}   # filled by the draft or by Jira itself


def site_of(host, config: Mapping[str, Any]) -> str:
    """The Jira site to reach. Raises ValueError, in plain words, while the site or the login is missing."""
    site = jira.site_of(config)
    if not site:
        raise ValueError("Jira is not set up: add your Jira site in Settings.")
    if host.jira is None or not host.jira.login(site):
        raise ValueError("No Jira login is saved: add your email and token on the setup page.")
    return site


def createmeta(host, site: str, project: str, type_name: str) -> Tuple[str, List[Dict[str, Any]]]:
    """(the type's id, the fields of its create screen) in `project`. Raises ValueError, with why, for a type the
    project does not have; core.jira's Failed and Refused for Jira's own answers."""
    types = host.jira.call(site, f"{ISSUE}/createmeta/{project}/issuetypes")["issueTypes"]
    found = next((one for one in types if one["name"].lower() == type_name.lower()), None)
    if not found and type_name.lower() in SUBTASK_NAMES:                  # a site names its subtask type its own way
        found = next((one for one in types if one.get("subtask")), None)
    if not found:
        raise ValueError(f"{project} has no ticket type {type_name}; it has: {', '.join(one['name'] for one in types)}")
    meta = host.jira.call(site, f"{ISSUE}/createmeta/{project}/issuetypes/{found['id']}?maxResults=200")
    return found["id"], meta["fields"]


def sibling(host, site: str, key: str) -> Dict[str, Any]:
    """The fields of the ticket `key` to copy from, {} for none named."""
    return host.jira.call(site, f"{ISSUE}/{key}")["fields"] if key else {}


def copied(like: Mapping[str, Any], meta: List[Dict[str, Any]]) -> Tuple[Dict[str, Any], List[str], List[str]]:
    """(the values to send, the names of the fields copied, the names left): jira-create.py's copy_fields, which skips
    the planning fields and leaves a field whose kind it cannot copy."""
    values, words, left = adf.copy_fields(meta, like)
    return values, [one.partition("=")[0] for one in words], left


def _custom(schema: Mapping[str, Any], value: str, words: str) -> Any:
    """A custom field's value in the shape its kind takes: the id of a choice, a list of them (comma list), a list of
    strings, a number, an account, else what create_value gives or the text. Raises ValueError, with why, for a number
    that is not one."""
    kind, items = schema.get("type"), schema.get("items")
    parts = [one.strip() for one in value.split(",") if one.strip()]
    if kind == "array":
        return [{"id": one} for one in parts] if items in ("option", "component", "version") else parts
    if kind == "number":
        try:
            return float(value)
        except ValueError:
            raise ValueError(f"{value!r} is not a number") from None
    if kind == "user":
        return {"accountId": value}
    return adf.create_value(schema, {"id": value, "value": words, "name": words}) or value


def _own(draft: Mapping[str, Any], meta: List[Dict[str, Any]], me: str) -> Dict[str, Any]:
    """The draft's own values as Jira's fields, over what was copied. `me`: the account id "me" stands for."""
    fields, given = {}, draft["fields"]
    by_id, by_name = {one["fieldId"]: one for one in meta}, {one["name"]: one for one in meta}
    if given["labels"]:
        fields["labels"] = given["labels"]
    if given["priority"]:
        fields["priority"] = {"id": given["priority"]} if given["priority"].isdigit() else {"name": given["priority"]}
    if given["assignee"]:
        fields["assignee"] = {"accountId": me if given["assignee"] == "me" else given["assignee"]}
    if given["sprint"]:
        sprint = by_name.get("Sprint")
        if not sprint:
            raise ValueError("this ticket type's create screen has no Sprint field")
        fields[sprint["fieldId"]] = int(given["sprint"]) if given["sprint"].isdigit() else given["sprint"]
    for fid, value in given.items():
        if fid.startswith("customfield_") and value:
            one = by_id.get(fid)
            fields[fid] = _custom(one["schema"], value, draft["shown"].get(fid, value)) if one else value
    return fields


def fields_of(draft: Mapping[str, Any], type_id: str, meta: List[Dict[str, Any]], like: Mapping[str, Any],
              me: str = "") -> Dict[str, Any]:
    """Everything Create's POST carries as `fields`: the project, the type, the summary, the description (as ADF), the
    parent (the draft's, else the sibling's), what the sibling gives, then the draft's own."""
    given = draft["fields"]
    fields: Dict[str, Any] = {"project": {"key": given["project"]}, "issuetype": {"id": type_id}, "summary": given["summary"]}
    if draft["body"]:
        fields["description"] = adf.markdown_to_adf(draft["body"])
    parent = given["parent"] or (like.get("parent") or {}).get("key")
    if parent:
        fields["parent"] = {"key": parent}
    fields.update(copied(like, meta)[0])
    fields.update(_own(draft, meta, me))
    return fields


def missing(meta: List[Dict[str, Any]], fields: Mapping[str, Any]) -> List[Dict[str, Any]]:
    """The screen's required fields (no default) that `fields` does not fill."""
    return [one for one in meta if one.get("required") and not one.get("hasDefaultValue") and one["fieldId"] not in fields
            and one["fieldId"] not in AUTO]


def allowed(one: Mapping[str, Any]) -> List[str]:
    """The words of the values a field takes, [] when it takes any text."""
    return [str(value.get("value") or value.get("name") or value.get("id")) for value in one.get("allowedValues") or []]


def plan(host, site: str, draft: Mapping[str, Any]) -> Optional[Dict[str, Any]]:
    """What Create would copy and leave, for the preview's two lines: {copied, left, missing}, None when the draft has no
    project yet. Raises what createmeta and sibling raise."""
    given = draft["fields"]
    if not given["project"]:
        return None
    type_id, meta = createmeta(host, site, given["project"], given["type"])
    like = sibling(host, site, given["like"])
    _, names, left = copied(like, meta)
    return {"copied": names, "left": left, "missing": [one["name"] for one in missing(meta, fields_of(draft, type_id, meta, like, "me"))]}


def link_id(kinds: List[Dict[str, Any]], kind: str) -> Tuple[str, bool]:
    """(Jira's link type name, True when the words are the inward ones) for the words of a link ("is blocked by")."""
    for one in kinds:
        if kind.lower() == one["inward"].lower():
            return one["name"], True
        if kind.lower() in (one["outward"].lower(), one["name"].lower()):
            return one["name"], False
    raise ValueError(f"Jira has no link called {kind!r}; it has: " + ", ".join(sorted({one["inward"] for one in kinds} | {one["outward"] for one in kinds})))
