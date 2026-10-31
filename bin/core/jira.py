"""Jira: where PR Watch's own code reaches it (the jira-ticket skill's scripts, bin/tickets/ticketroot.py's among them,
still reach it themselves; they move here later). Your login is an email and an API token in
~/.config/jira/credentials (JIRA_EMAIL=…, JIRA_TOKEN=…; ./install.sh --jira or the setup page write it), the site is
config.json's jira_site.
call() asks Jira's REST API once and gives its JSON, or raises Refused (the login: HTTP 401 or 403) or Failed (any
other answer, or none), each with words to show. Its stand-in for tests: core/fakes.py's Jira."""
import json
import os
import sys
import urllib.error
import urllib.request
from base64 import b64encode

FILE = os.path.join(os.path.expanduser("~"), ".config", "jira", "credentials")
OWN = os.path.join(os.path.dirname(FILE), "own-comments")   # "<KEY> <id>" per line: comments PR Watch's sessions posted
ME = "/rest/api/3/myself"
SEARCH = "/rest/api/3/search/jql"
PAGE = 100                                             # issues per page: Jira's most
PAGES = 50                                             # 5,000 tickets, Done ones too: a hard limit, years of work
TIMEOUT = 20                                           # s for one answer


class Failed(Exception):
    """Jira gave another answer than the JSON asked for, or none: status is its HTTP status, None for no answer; detail is
    what Jira said was wrong ("Team: required"), "" when it said nothing."""

    def __init__(self, status, text, detail=""):
        super().__init__(text)
        self.status = status
        self.detail = detail


class Refused(Failed):
    """Jira refused the login (HTTP 401 or 403): a wrong email or token, or a personal address."""


def saved(key=None, path=None):
    """(email, token, mode) from the credentials file; empty strings when missing. With `key`: (that value, "", mode)."""
    path, values = path or FILE, {}
    try:
        with open(path) as source:
            for line in source:
                name, _, value = line.strip().partition("=")
                values[name] = value.strip().strip('"').strip("'")
        mode = oct(os.stat(path).st_mode & 0o777)[2:]
    except OSError:
        return "", "", ""
    if key:
        return values.get(key, ""), "", mode
    return values.get("JIRA_EMAIL", ""), values.get("JIRA_TOKEN", ""), mode


def site_of(config):
    """config.json's jira_site, without the spaces and the slash at its end; "" for none."""
    return (config.get("jira_site") or "").strip().rstrip("/")


def login(site, path=None):
    """(email, token) to reach `site` with, or None while the site, the email or the token is missing."""
    email, token, _ = saved(path=path)
    return (email, token) if site and email and token else None


def detail_of(failure):
    """What an HTTP error's body says is wrong, as one line: Jira's errorMessages, then each field's error."""
    try:
        said = json.loads(failure.read() or b"{}")
        found = [str(one) for one in said.get("errorMessages") or []] + [f"{name}: {why}" for name, why in (said.get("errors") or {}).items()]
    except (ValueError, AttributeError, OSError):
        return ""
    return "; ".join(found)[:300]


def call(site, path, body=None, login=None, timeout=TIMEOUT, method=None):
    """Jira's JSON answer to GET site+path, or to a POST of `body` (a dict), or to `method` (a PUT) of it. login:
    (email, token), else the saved one. Raises Refused or Failed."""
    email, token = login or saved()[:2]
    headers = {"Accept": "application/json", "Authorization": "Basic " + b64encode(f"{email}:{token}".encode()).decode()}
    data = None
    if body is not None:
        data, headers["Content-Type"] = json.dumps(body).encode(), "application/json"
    request = urllib.request.Request(site.rstrip("/") + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as answer:
            text = answer.read()
    except urllib.error.HTTPError as failure:
        raise (Refused if failure.code in (401, 403) else Failed)(failure.code, f"HTTP {failure.code}", detail_of(failure)) from None
    except Exception as failure:
        raise Failed(None, f"no answer from {site}: {str(failure)[:120]}") from None
    try:
        return json.loads(text or b"{}")
    except ValueError:
        raise Failed(None, "its answer is not JSON") from None


def me(site, source=None, login=None):
    """Who you are on `site`: Jira's /myself answer ({"accountId", "displayName", ...}), asked once per login and kept,
    dropped when the login changes. Raises Refused or Failed (an answer that failed is not kept). source: what asks
    (login(), call()), this module for none; login: (email, token) to test, always asked and not kept."""
    source = source or sys.modules[__name__]
    if login:
        return source.call(site, ME, login=login)
    key = (site, source.login(site))
    kept = vars(source).setdefault("_me", {})
    if key not in kept:
        kept.clear()
        kept[key] = source.call(site, ME)
    return kept[key]


def pages(source, site, jql, wanted):
    """Every issue of `jql` with the fields `wanted`, page by page, cut at PAGES pages: the one search every reader of
    Jira's issues goes through (My tickets, the ticket-change check). source: what asks (call(): the host's jira).
    Raises Failed."""
    found, token = [], None
    for _ in range(PAGES):
        body = dict({"jql": jql, "fields": wanted, "maxResults": PAGE}, **({"nextPageToken": token} if token else {}))
        page = source.call(site, SEARCH, body)
        found += page.get("issues") or []
        token = page.get("nextPageToken")
        if page.get("isLast") or not token:
            break
    return found
