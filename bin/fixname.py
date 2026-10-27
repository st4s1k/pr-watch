"""The session a PR's own fix session record holds, checked against the name table (bin/sessions/): a fix PR's record
whose window is named for another PR goes (2026-10-27: messages for #121 went to #120's session, because sessions were
found by a name they shared); with no record kept, the PR Watch window the table names for this PR is claimed. Called
by bin/ticketsession.py chosen(), for a PR that is a ticket of its own (fixsession.py)."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from sessions import api as sessions  # noqa: E402


def pick(config, ticket, number, kept, running, now):
    """The fix PR's record (`kept`, ticketsession.kept_for()'s, or None) after the name table has its say: None once
    one whose window is named for another PR is dropped (actions.log; not one you gave it on the card or a session claimed), else the record claimed for the window named
    for this PR (by PR Watch), else `kept`. running: {session id: row}, devsession.by_id()."""
    import ticketsession                                  # here: it imports this module
    repos, at = [one["name"] for one in config.get("repos") or []], ticket["repo"]
    named = sessions.read((running.get((kept or {}).get("session")) or {}).get("tmux"), repos) or {}
    if kept and kept.get("claimed") not in ("card", "session") and named.get("pr") is not None and (named["repo"], named["pr"]) != (at, int(number)):
        kept = ticketsession.dropped(config, ticket["key"], kept["name"], "is named for another PR")
    row = None if kept else sessions.for_pr([one for one in running.values() if one.get("by_pr_watch")], repos, at,
                                            int(number))
    if row:
        ticketsession.claim(config, ticket["key"], row, f"named for {at} #{number}", now, by=ticketsession.STARTED)
    return ticketsession.read(config).get(ticket["key"]) if row else kept
