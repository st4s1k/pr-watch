"""The ticket made for a ticket's session's ask is told to that session (bin/newticket/needed.py), in one line naming the
key: it puts the key in the story's status comment under Waiting on and goes on. The asking session is found by its id,
among the ticket sessions (My tickets' starts) and the fix sessions (bin/devstart.py) that run; one that ended gets the
story's running session. With none running nothing is sent: the next check tries again, and a key is told once.

due(config, ask=None) tells the ask of a ticket that was just created, or each created ask not told yet; after() is what
the New ticket chat's Create calls (it tells on a thread of its own); register(host) hooks due() after each check."""
import sys
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from newticket import api as newticket  # noqa: E402
from tickets import api as tickets  # noqa: E402
import devstart  # noqa: E402
from reviews import api as reviews  # noqa: E402
from health import api as health  # noqa: E402

TOLD = ('{new} is created for your ask "{what}": a subtask of {story}, assigned to your user. Put it in the story\'s '
        "status comment under Waiting on; its work starts from My tickets in its own repo. Go on with yours.")


def session_of(config, found):
    """The running session to tell for the ask: the one that asked (a ticket's, then a fix session), else its story's; None
    with none."""
    runs = [one for one in (*tickets.started(config["state_dir"]).values(),
                            *(kept for kept in devstart.read(config).values() if health.live(kept) is not False))
            if isinstance(one, dict) and one.get("session")]
    return (next((one for one in runs if found["session"] and one["session"] == found["session"]), None)
            or tickets.started(config["state_dir"]).get(found["story"]))


def tell(config, found):
    """The ask's key sent to its session, once (the telling is taken first, so a check and a Create do not both send); nothing
    is sent, and it is tried at the next check, when none runs or the send failed."""
    record = session_of(config, found)
    if not record or not newticket.take_tell(config["state_dir"], found["id"]):
        return
    status = "failed"
    try:
        status, _ = reviews.tell(config, record, TOLD.format(new=found["created"], what=found["what"], story=found["story"]))
    finally:
        if status not in reviews.TOLD:
            newticket.told(config["state_dir"], found["id"], False)


def due(config, ask=None):
    for found in [ask] if ask else newticket.untold(config["state_dir"]):
        tell(config, found)


def after(config, found):
    """What Create calls once a ticket is made for an ask: the telling goes on a thread of its own, since a send waits for
    the session (up to two minutes) and Create must answer."""
    threading.Thread(target=due, args=(config, found), daemon=True).start()


def register(host):
    host.on("check", lambda config, state_dir, at: due(config))
