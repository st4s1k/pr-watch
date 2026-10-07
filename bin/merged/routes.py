"""The merged cards' addresses on the dashboard (the host's routes point):
    POST /api/merged/remove   {"repo" (its short name), "pr"}: × on a merged card, off this page; nothing on GitHub
    POST /api/merged/branch   {"repo", "pr"}: Delete remote branch (branch.py); only on the Mac (the dashboard's
                              LOCAL_ONLY), never from the phone
    POST /api/merged/clear    {"prs": [{"repo", "pr"}, …]}: Clear all on the Merged list, each one off this page
    POST /api/merged/branches {"prs": [{"repo", "pr"}, …]}: Delete merged branches…, each one's branch as Delete
                              remote branch does it, one after another; only on the Mac
The last two answer {"ok": all of them done, "message": what was done, "results": [each one's answer, its "repo" and
"pr" with it]}."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from merged import branch, marks, read  # noqa: E402

REMOVE, BRANCH = "/api/merged/remove", "/api/merged/branch"
CLEAR, BRANCHES = "/api/merged/clear", "/api/merged/branches"
LOCAL = (BRANCH, BRANCHES)                             # they write to GitHub: never from the phone
UNASKED = 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>}"}
UNASKED_MANY = 400, {"ok": False, "message": "send {\"prs\": [{\"repo\": <name>, \"pr\": <number>}, …]}"}


def asked(request):
    """(repo name, PR number) a request names, or None."""
    name, number = request.get("repo"), request.get("pr")
    if not isinstance(name, str) or not name or isinstance(number, bool) or not isinstance(number, int):
        return None
    return name, number


def asked_many(request):
    """[(repo name, PR number)] a request's "prs" names, each once, or None when it names none or one is not one."""
    listed = request.get("prs")
    if not isinstance(listed, list) or not listed:
        return None
    found = [asked(one) if isinstance(one, dict) else None for one in listed]
    return None if None in found else list(dict.fromkeys(found))


def counted(results, did, what):
    """One line for a request on many: "Removed 6 from this page", or "Removed 5 of 6 …; <why one failed>". what(n):
    the words after the count, n the PRs asked about."""
    done, failed = sum(1 for one in results if one["ok"]), [one["message"] for one in results if not one["ok"]]
    told = f"{did} {done} of {len(results)}" if failed else f"{did} {done}"
    return f"{told} {what(len(results))}" + "".join(f"; {why}" for why in failed)


def table(host):
    """{(method, path): handler(request, state_dir) -> (status, answer)}, the handlers on `host`."""
    def on(state_dir, name, number, act, merged):          # the PR named, as the check last read it
        key = f"{name}#{number}"
        found = merged.get(key)
        if not found:
            return 404, {"ok": False, "message": f"{key} is not a merged PR on this page"}
        return act(state_dir, key, found)

    def on_one(act):
        def handler(request, state_dir):
            pr = asked(request)
            return on(state_dir, *pr, act, read.read(state_dir)) if pr else UNASKED
        return handler

    def on_many(act, did, what):
        def handler(request, state_dir):
            prs = asked_many(request)
            if not prs:
                return UNASKED_MANY
            merged, results, status = read.read(state_dir), [], 200
            for name, number in prs:
                said, answer = on(state_dir, name, number, act, merged)
                results.append(dict(answer, repo=name, pr=number))
                status = said if status == 200 else status    # the first failure's
            return status, {"ok": status == 200, "message": counted(results, did, what), "results": results}
        return handler

    def removed(state_dir, key, pr):
        marks.remove(state_dir, key, pr["mergedAt"], host.clock().strftime(clock.STAMP))
        return 200, {"ok": True, "message": f"{key} removed from this page; nothing changed on GitHub"}

    def deleted(state_dir, key, pr):
        return branch.delete(host, state_dir, key, pr)
    return {("POST", REMOVE): on_one(removed), ("POST", BRANCH): on_one(deleted),
            ("POST", CLEAR): on_many(removed, "Removed", lambda n: "from this page; nothing changed on GitHub"),
            ("POST", BRANCHES): on_many(deleted, "Deleted", lambda n: f"merged branch{'' if n == 1 else 'es'} on GitHub")}
