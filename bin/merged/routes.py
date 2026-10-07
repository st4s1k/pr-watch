"""The merged cards' addresses on the dashboard (the host's routes point):
    POST /api/merged/remove   {"repo" (its short name), "pr"}: × on a merged card, off this page; nothing on GitHub
    POST /api/merged/branch   {"repo", "pr"}: Delete remote branch (branch.py); only on the Mac (the dashboard's
                              LOCAL_ONLY), never from the phone"""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from merged import branch, marks, read  # noqa: E402

REMOVE, BRANCH = "/api/merged/remove", "/api/merged/branch"
UNASKED = 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>}"}


def asked(request):
    """(repo name, PR number) a request names, or None."""
    name, number = request.get("repo"), request.get("pr")
    if not isinstance(name, str) or not name or isinstance(number, bool) or not isinstance(number, int):
        return None
    return name, number


def table(host):
    """{(method, path): handler(request, state_dir) -> (status, answer)}, the handlers on `host`."""
    def on_one(act):                                      # the PR the request names, as the check last read it
        def handler(request, state_dir):
            pr = asked(request)
            if not pr:
                return UNASKED
            key = f"{pr[0]}#{pr[1]}"
            found = read.read(state_dir).get(key)
            if not found:
                return 404, {"ok": False, "message": f"{key} is not a merged PR on this page"}
            return act(state_dir, key, found)
        return handler

    def removed(state_dir, key, pr):
        marks.remove(state_dir, key, pr["mergedAt"], host.clock().strftime(clock.STAMP))
        return 200, {"ok": True, "message": f"{key} removed from this page; nothing changed on GitHub"}
    return {("POST", REMOVE): on_one(removed),
            ("POST", BRANCH): on_one(lambda state_dir, key, pr: branch.delete(host, state_dir, key, pr))}
