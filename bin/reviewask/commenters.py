"""The teammates who only commented, to ask again (again.py): from the card's teamcomments part, the logins whose
every comment is settled (answered, resolved or marked) and with a fix the current head carried (the word of the
session, "pushed" at the head). Never a bot or you. One with a comment still open, or whose fixes an earlier push
carried, is not in the list."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import api as teamcomments  # noqa: E402


def of(team, head, me):
    """The sorted logins: team is the card's part (teamcomments.card()) or None."""
    settled, carried, open_ = set(), set(), set()
    for thread in (team or {}).get("threads") or []:
        logins = {one.get("by") for one in [thread] + (thread.get("comments") or []) if not one.get("mine")} - {None}
        (settled if thread.get("answered") else open_).update(logins)
        if thread.get("answered") and ((thread.get("said") or {}).get("pushed") == head):
            carried.update(logins)
    return sorted(login for login in carried - open_ if not login.endswith("[bot]")
                  and not teamcomments.same_login(login, me))
