"""The Errors panel's addresses on the dashboard (the host's routes point):
    GET  /api/errors               errors.log, newest first, each record with its text for Copy details, the badge's
                                   summary and the file's path
    POST /api/errors/acknowledge   {"ids": [...]} or {"all": true}: acknowledges those records; answers as GET does
    POST /api/page-error           a page that could not start (dashboard/startguard.js): one record (pagestart.py)"""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from errors import model, pagestart, records  # noqa: E402


def answer(state_dir, message=None):
    """errors.log for the panel: newest first, each with its text for Copy details, and the badge's summary."""
    found = [dict(record, text=records.error_text(record)) for record in reversed(records.read_errors(state_dir))]
    return {"ok": True, "message": message, "errors": found, "summary": records.errors_summary(state_dir),
            "path": records.errors_path(state_dir)}


def table(host):
    """{(method, path): handler(request, state_dir) -> (status, answer)}, the handlers on `host`."""
    def listed(request, state_dir):
        return 200, answer(state_dir)

    def acknowledged(request, state_dir):
        ids = request.get("ids")
        if not request.get("all") and not (isinstance(ids, list) and all(isinstance(i, str) for i in ids)):
            return 400, {"ok": False, "message": "send {\"ids\": [...]} or {\"all\": true}"}
        done = model.acknowledge(host, state_dir, None if request.get("all") else set(ids))
        return 200, answer(state_dir, f"Acknowledged {done} error{'' if done == 1 else 's'}" if done
                           else "Nothing to acknowledge")
    def page_failed(request, state_dir):
        return 200, pagestart.failed(host, request, state_dir)
    return {("GET", "/api/errors"): listed, ("POST", "/api/errors/acknowledge"): acknowledged,
            ("POST", "/api/page-error"): page_failed}
