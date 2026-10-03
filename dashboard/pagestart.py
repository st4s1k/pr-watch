"""POST /api/page-error: a page that could not start (dashboard/startguard.js) leaves one record in Errors, so the
cause is kept also when nobody looks at the page."""

WHERE = {"dashboard": "The page", "panel": "The menu-bar panel"}   # which page said it


def failed(request, report):
    """Reports the page's error once per distinct message (report() counts repeats). Returns the answer."""
    message = " ".join(str(request.get("message") or "no message").split())[:300]
    page = WHERE.get(request.get("page"), WHERE["dashboard"])
    report("dashboard", "error", f"{page} could not start: {message}", str(request.get("stack") or "")[:4000] or None,
           "Press Reload on its line. If it stays, quit PR Watch and open it again: the dashboard then starts on the "
           "code installed now.")
    return {"ok": True}
