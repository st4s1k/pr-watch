"""What My tickets' turns after a check say in the Errors panel (source "My tickets"): a step that failed, with why,
which the next check tries again; and its end, once a later check runs it through."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import branches  # noqa: E402

SOURCE = branches.SOURCE                               # "My tickets"
AGAIN = "The next check tries again."


def failed(host: Host, state_dir: str, what: str, why: object) -> None:
    """`what` failed, with why (a text or an exception), in the Errors panel."""
    host.report(SOURCE, "warning", f"{what}: {log.one_line(why, 200)}", fix_hint=AGAIN, state_dir=state_dir,
                recovers=True)


def worked(host: Host, state_dir: str, what: str) -> None:
    """`what` ran through: its failure, if any, goes."""
    host.recovered(SOURCE, what, state_dir=state_dir, prefix=True)
