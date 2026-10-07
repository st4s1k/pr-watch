"""The teammates' comments' address on the dashboard (the host's routes point):
    POST /api/teamcomments/mark   {"repo" (its short name), "pr", "id" (the thread's), "mark" (marks.MARKS, or "" to
                                  open it again)}: the status menu of a teammate's comment on its My PRs card; here
                                  only, nothing on GitHub"""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import marks, read  # noqa: E402

MARK = "/api/teamcomments/mark"
UNASKED = 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>, \"id\": <thread>, \"mark\": "
                                        "\"done\" | \"not relevant\" | \"left as is\" | \"\"}"}


def asked(request):
    """(repo name, PR number, thread id, mark) a request names, or None."""
    name, number, thread, mark = (request.get(key) for key in ("repo", "pr", "id", "mark"))
    if not isinstance(name, str) or not name or isinstance(number, bool) or not isinstance(number, int) \
            or not isinstance(thread, str) or not thread or (mark or "") not in ("",) + marks.MARKS:
        return None
    return name, number, thread, mark or ""


def marked(request, state_dir):
    """The status menu's choice kept (handler(request, state_dir) -> (status, answer))."""
    found = asked(request)
    if not found:
        return UNASKED
    name, number, thread, mark = found
    key = f"{name}#{number}"
    if thread not in {one["id"] for one in (read.read(state_dir).get(key) or {}).get("threads") or []}:
        return 404, {"ok": False, "message": f"{name} #{number}: that comment is not open on this card any more"}
    marks.mark(state_dir, key, thread, mark)
    return 200, {"ok": True, "message": f"{name} #{number}: {f'marked {mark}' if mark else 'open again'} here; "
                                        "nothing changed on GitHub"}


def table():
    """{(method, path): handler(request, state_dir) -> (status, answer)}."""
    return {("POST", MARK): marked}
