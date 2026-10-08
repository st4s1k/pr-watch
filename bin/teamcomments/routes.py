"""The teammates' comments' addresses on the dashboard (the host's routes point):
    POST /api/teamcomments/mark   {"repo" (its short name), "pr", "id" (the thread's), "mark" (marks.MARKS, or "" to
                                  open it again)}: the status menu of a teammate's comment on its My PRs card; here
                                  only, nothing on GitHub
    POST /api/teamcomments/post   {"repo", "pr", "id"}: Post under it, the reply your session drafted posted on
                                  GitHub in your name, once (post.py)"""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import marks, post, read  # noqa: E402

MARK, POST = "/api/teamcomments/mark", "/api/teamcomments/post"
UNASKED = 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>, \"id\": <thread>, \"mark\": "
                                        "\"done\" | \"not relevant\" | \"left as is\" | \"\"}"}


def asked(request):
    """(repo name, PR number, thread id, mark) a request names, or None."""
    name, number, thread, mark = (request.get(key) for key in ("repo", "pr", "id", "mark"))
    if not isinstance(name, str) or not name or isinstance(number, bool) or not isinstance(number, int) \
            or not isinstance(thread, str) or not thread or (mark or "") not in ("",) + marks.MARKS:
        return None
    return name, number, thread, mark or ""


def thread_of(state_dir, key, thread_id):
    """The thread as last read (a resolved one too), or None: no longer on the card."""
    return next((one for one in (read.read(state_dir).get(key) or {}).get("threads") or [] if one["id"] == thread_id),
                None)


def gone(name, number):
    return 404, {"ok": False, "message": f"{name} #{number}: that comment is not open on this card any more"}


def marked(request, state_dir):
    """The status menu's choice kept (handler(request, state_dir) -> (status, answer))."""
    found = asked(request)
    if not found:
        return UNASKED
    name, number, thread, mark = found
    key = f"{name}#{number}"
    if not thread_of(state_dir, key, thread):
        return gone(name, number)
    marks.mark(state_dir, key, thread, mark)
    return 200, {"ok": True, "message": f"{name} #{number}: {f'marked {mark}' if mark else 'open again'} here; "
                                        "nothing changed on GitHub"}


def posted(host):
    """Post's handler on `host` (handler(request, state_dir) -> (status, answer))."""
    def handler(request, state_dir):
        found = asked(dict(request, mark=""))
        if not found:
            return 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>, \"id\": <thread>}"}
        name, number, thread_id, _ = found
        thread = thread_of(state_dir, f"{name}#{number}", thread_id)
        return post.post(host, state_dir, f"{name}#{number}", thread) if thread else gone(name, number)
    return handler


def table(host):
    """{(method, path): handler(request, state_dir) -> (status, answer)}, Post's on `host`."""
    return {("POST", MARK): marked, ("POST", POST): posted(host)}
