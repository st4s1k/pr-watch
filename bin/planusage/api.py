"""The planusage feature: your Claude plan's numbers and PR Watch's share of them for Settings' Usage tab (README.md
beside it: what it takes, what it gives, the files it owns).

register(host) plugs it in."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from planusage import hold, routes, series  # noqa: E402

# config.json's "usage" block: the read asks first; the limits (% of the week or the window, None for none) start with it
DEFAULTS = {"read": False, "week": None, "window": None, "stop_week": None, "stop_window": None, "resume": False,
            "gap": None}


def register(host):
    """Serves the tab's address (routes), brings its block of config.json (settings), holds the passes that no limit
    lets start (pass.start), picks the first read's limits (save.done) and keeps the week's series (check)."""
    host.on("routes", lambda: routes.table(host))
    host.on("settings", lambda: {"usage": dict(DEFAULTS)})
    host.on("pass.start", lambda config, kind, now: hold.check(host, config, kind, now))
    host.on("save.done", lambda config, changed: hold.on_read_turned_on(host, config, changed))
    host.on("check", series.keep)
