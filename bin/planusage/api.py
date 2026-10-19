"""The planusage feature: your Claude plan's numbers and PR Watch's share of them for Settings' Usage tab (README.md
beside it: what it takes, what it gives, the files it owns).

register(host) plugs it in."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from planusage import routes  # noqa: E402

DEFAULTS = {"read": False}                             # config.json's "usage" block: the read asks first


def register(host):
    """Serves the tab's address (routes) and brings its block of config.json (settings)."""
    host.on("routes", lambda: routes.table(host))
    host.on("settings", lambda: {"usage": dict(DEFAULTS)})
