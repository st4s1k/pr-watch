"""What a ticket's session says through its own commands (ask, planned, ticket-needed, pr) shown in the ticket's chat
too: the chat of the story, opened when it is not (it borrows the session, so opening starts nothing). It never raises:
a failure goes to Errors and the command that said it still succeeds."""
import sys
import traceback
from typing import Any

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from ticketchat import spec  # noqa: E402
from tickets import api as tickets  # noqa: E402

SOURCE = "Chat"                                        # the Errors panel's source, as the chat part's
PLAN_LINES = 12                                        # lines of the plan its card shows


def show(host: Any, acts: Any, state_dir: str, key: str, kind: str, text: str, who: str = "session", **fields: Any) -> None:
    """A message of `kind` in the chat of ticket `key`'s story, `who` saying it (the session, or the app for a line); the
    message names `key` (fields["key"]). acts: the chat part's (bin/chatstart.py's ACTS)."""
    try:
        config = dict(host.config(), state_dir=state_dir)
        story = spec.story_of(state_dir, key)
        found = chat.refresh(config, chat.open_chat(host, config, spec.NAME, {"key": story}, acts), host.clock())
        if kind == "plan":                                # Build it goes to the ticket the session's start is on
            fields.setdefault("build", tickets.start_record(state_dir, story).get("key") or key)
        chat.post(host, found["id"], kind, text, who=who, **dict({"key": key}, **fields))
    except Exception as failure:
        host.report(SOURCE, "warning", f"{key}: the ticket's chat did not show its {kind}: {failure}",
                    detail=traceback.format_exc(), state_dir=state_dir)


def plan_text(state_dir: str, key: str) -> str:
    """The plan card's text: ticket `key`'s repo and its criteria with their status, the first PLAN_LINES lines."""
    plan = tickets.work(state_dir, key)["plan"]
    lines = ([f"Repo: {plan['repo']}"] if plan["repo"] else []) + [f"- [{one['status']}] {one['text']}" for one in plan["criteria"]]
    return "\n".join(lines[:PLAN_LINES])
