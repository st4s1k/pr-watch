"""Open in my session on a review a Usage tab limit holds (POST /api/usage/mine {"key": "web#77"}): your own Claude
session in your folder of the repo, in a window of PR Watch's tmux server named pr-watch+mine-<repo>-<pr> (no review's:
counted as yours, ticketmine.py), its first prompt the review's skill line, so you carry on the work yourself. Only a PR
a limit holds (bin/reviews/usagehold.py); the PR stays in line until you stop it there."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)

PATH = "/api/usage/mine"


def refused(status, message):
    return status, {"ok": False, "message": message}


def open(config, request, now):  # noqa: A001  (the route's name for it)
    """(status, {"ok", "message"}) for the press on a held card: the session opened, or why not."""
    import devhands                                       # here: the app's top imports this module, and these it
    import prwatch
    import ticketmine
    from reviews import api as reviews
    key = str((request or {}).get("key") or "")
    repo, _, number = key.partition("#")
    if not repo or not number.isdigit():
        return refused(400, "no PR named")
    held = reviews.usage_wait(config, key, now).get("usageWait")
    if not held:
        return refused(409, f"{key.replace('#', ' #')}: no limit holds it now")
    try:
        ticketmine.launch(config, ticketmine.folder_to_open(config, repo), f"{ticketmine.PREFIX}{repo}-{number}", f"Review {repo} #{number}",
                          held["prompt"])
    except devhands.Refused as why:
        return refused(409, str(why))
    prwatch.log_action(config["state_dir"], f"{repo} #{number}: a session of yours opened on it while a limit holds its review")
    return 200, {"ok": True, "message": f"Your session on {repo} #{number} is open"}


def register(host):
    """The route, on `host`."""
    host.on("routes", lambda: {("POST", PATH): lambda request, state_dir: open(host.config(), request, host.clock())})
