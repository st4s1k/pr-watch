"""pr-watch-ctl.sh's ticket-draft: how a New ticket session builds its draft (the only way it does), on the app's host
(bin/ticketdraftctl.py gives it).
    ticket-draft <chat> set <field>=<value>... | body "<markdown, line breaks as \\n>" | edit <KEY> | needs | show
`set` and `body` post ONE Changed line per call, with Undo; `show` posts the draft card; `needs` prints the fields Jira
requires that nothing fills, each with its allowed values. Exit 2 for an unknown field, bad words, a chat that is not
New ticket's (or not open), or a session that is not the chat's; exit 1 for what Jira answered badly."""
import os
import sys
from typing import List, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from core import jira  # noqa: E402
from newticket import adf, clean, draft, jiraplan, spec  # noqa: E402

USAGE = 'usage: pr-watch-ctl.sh ticket-draft <chat> set <field>=<value>... | body "<markdown, line breaks as \\n>" | edit <KEY> | needs | show'
MAX_BODY = 1 << 20                                     # bytes of a body file


def _changed(host, chat_id: str, parts: List[str], before: int) -> None:
    """One Changed line for what `parts` say, its Undo the version before; none: "nothing changed"."""
    if not parts:
        print("nothing changed")
        return
    message = chat.post(host, chat_id, "changed", "Changed: " + " · ".join(parts), undo=str(before))
    print(f"kept changed #{message['n']}")


def _show(host, config: Mapping, chat_id: str, found: dict) -> int:
    """The draft card; what Create would copy is read from Jira once, here (a Jira that does not answer leaves it out)."""
    try:
        found["plan"] = jiraplan.plan(host, jiraplan.site_of(host, config), found)
    except (ValueError, jira.Failed):
        found["plan"] = None
    count = draft.criteria(found["body"])
    what = found["key"] or found["fields"]["type"]
    label = f"Draft {found['version']} · {what} · \"{draft.short(found['fields']['summary'])}\"" + (f" · {count} criteria" if count else "")
    message = chat.post(host, chat_id, "draft", "", label=label, version=found["version"])
    draft.update(config["state_dir"], chat_id, lambda one: one.update(plan=found["plan"]))
    print(f"kept draft #{message['n']}")
    return 0


def _needs(host, config: Mapping, found: dict) -> int:
    given = found["fields"]
    if not given["project"]:
        print("set project first: Jira's create screen is read for a project and a type")
        return 0
    try:
        type_id, meta = jiraplan.createmeta(host, jiraplan.site_of(host, config), given["project"], given["type"])
        like = jiraplan.sibling(host, jiraplan.site_of(host, config), given["like"])
    except (ValueError, jira.Failed) as why:
        print(why, file=sys.stderr)
        return 1
    asked = jiraplan.missing(meta, jiraplan.fields_of(found, type_id, meta, like, "me"))
    for one in asked:
        values = jiraplan.allowed(one)
        print(f"{one['name']} ({one['fieldId']})" + (f": {', '.join(values)}" if values else ""))
    print("" if asked else "nothing is missing")
    return 0


def _known_links(host, config: Mapping, pairs: List) -> None:
    """Raises ValueError, naming the site's link types, for a `link=` whose words the site lacks: it is asked, never guessed."""
    kinds = [value.rsplit(" ", 1)[0] for name, value in pairs if name == "link"]
    if not kinds:
        return
    try:
        known = host.jira.call(jiraplan.site_of(host, config), "/rest/api/3/issueLinkType")["issueLinkTypes"]
    except (ValueError, jira.Failed) as why:
        raise ValueError(f"could not read the site's link types: {why}") from why
    for kind in kinds:
        jiraplan.link_id(known, kind)


def _body_of(rest: List[str]) -> str:
    """The body the command gives: its one argument as the markdown (a session's list allows one plain command, so the text
    is in its quotes), or, for a one-line argument that is a file, the file's text. A one-line argument may spell its line
    breaks as a literal `\\n`: Claude Code refuses a quoted newline followed by `#`. Raises ValueError, with why."""
    if len(rest) != 1:
        raise ValueError("body takes the markdown in one quoted argument, or one file")
    if "\n" in rest[0]:
        return rest[0][:MAX_BODY]
    if not os.path.isfile(rest[0]) or os.path.getsize(rest[0]) > MAX_BODY:
        if "\\n" in rest[0]:
            return rest[0][:MAX_BODY].replace("\\n", "\n")
        raise ValueError(f"{rest[0][:40]!r} is no file under 1 MB; body takes the markdown in one quoted argument, or one file")
    with open(rest[0], encoding="utf-8", errors="replace") as source:
        return source.read()


def _edit(host, config: Mapping, chat_id: str, key: str) -> int:
    """The draft becomes a change of ticket `key`, read as it is now."""
    if not draft.KEY.fullmatch(key):
        print(f"{key} is not a ticket key", file=sys.stderr)
        return 2
    try:
        site = jiraplan.site_of(host, config)
        read = host.jira.call(site, f"{jiraplan.ISSUE}/{key}")["fields"]
    except (ValueError, jira.Failed) as why:
        print(f"could not read {key}: {why}", file=sys.stderr)
        return 1
    before = {"summary": read.get("summary") or "", "body": adf.text_of(read.get("description")), "updated": read.get("updated") or ""}

    def become(found: dict) -> None:
        other = found["mode"] == "edit" and found["key"] != key        # a second ticket: nothing of the first stays
        found.update(mode="edit", key=key, before=before, version=found["version"] + 1, body="" if other else found["body"])
        found["fields"]["summary"] = before["summary"] if other else found["fields"]["summary"] or before["summary"]
    draft.update(config["state_dir"], chat_id, become)
    chat.post(host, chat_id, "changed", f"Changed: now changing {key} instead of creating a ticket")
    print(f"editing {key}")
    return 0


def main(host, argv: List[str], environ: Mapping[str, str] = os.environ) -> int:
    """Runs `ticket-draft <chat> <word> ...` on the host; returns the exit code. A Claude Code session (`environ` names it)
    uses only its own chat."""
    if len(argv) < 2:
        print(USAGE, file=sys.stderr)
        return 2
    chat_id, word, rest = argv[0], argv[1], list(argv[2:])
    config = host.config()
    state_dir = config["state_dir"]
    record = chat.get(state_dir, chat_id)
    if not record or record["state"] == "ended" or record["spec"] != spec.NAME:
        print(f"chat {chat_id} is not an open New ticket chat", file=sys.stderr)
        return 2
    if not chat.owns(record, environ):
        print(f"chat {chat_id} is not this session's chat", file=sys.stderr)
        return 2
    try:
        if word == "set":
            pairs = [draft.parse(one) for one in rest]
            if not pairs:
                raise ValueError(USAGE)
            _known_links(host, config, pairs)
            found, parts = draft.update(state_dir, chat_id, lambda one: draft.set_fields(one, pairs))
            _changed(host, chat_id, parts, found["version"] - 1)
            return 0
        if word == "body":
            text, cut = clean.clean(_body_of(rest))
            found, parts = draft.update(state_dir, chat_id, lambda one: draft.set_body(one, text))
            if cut:
                chat.post(host, chat_id, "status", "Cut from the draft: " + " and ".join(cut), who="app")
            _changed(host, chat_id, parts, found["version"] - 1)
            return 0
        if word == "edit" and len(rest) == 1:
            return _edit(host, config, chat_id, rest[0])
        if word in ("needs", "show") and not rest:
            found = draft.load(state_dir, chat_id) or draft.update(state_dir, chat_id, lambda one: None)[0]
            return _needs(host, config, found) if word == "needs" else _show(host, config, chat_id, found)
    except ValueError as why:
        print(why, file=sys.stderr)
        return 2
    print(USAGE, file=sys.stderr)
    return 2
