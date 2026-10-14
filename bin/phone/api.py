"""Open on your phone, a plugin (README.md beside it: what it takes, what it gives, the files it owns): the dashboard
on your phone over the same Wi-Fi, through a second listener on this Mac's local network address, Settings' switch
and its QR code, and the one-time cleanup of the rule an older release left.

It hooks one point, routes (Settings' GET and POST /api/phone). What it needs of the dashboard comes in as a Top
(top.py), which the dashboard builds from its own parts. Each name is typed where it is defined; tests/typecheck.py
checks the types."""
from __future__ import annotations

import sys
from typing import TYPE_CHECKING

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from phone import phone, routes  # noqa: E402
from phone.access import Access  # noqa: E402,F401  (what register gives the dashboard)
from phone.top import Top  # noqa: E402,F401  (what the dashboard's parts must be)

if TYPE_CHECKING:
    from core.host import Host

# who may come in on the listener: an address without its brackets or zone, a device of the network's own range
plain, allowed_client = phone.plain, phone.allowed_client
# phone.json, the network phone access was turned on in, forgotten (uninstall's phone off: bin/phonectl.py)
forget = phone.forget


def register(host: Host, top: Top) -> Access:
    """Hooks Settings' addresses (routes) and gives the dashboard its phone access: the listener (who may come in
    asks it), its loop (a thread of the dashboard's) and its stop."""
    access = Access(host, top)
    host.on("routes", lambda: routes.table(host, access))
    return access
