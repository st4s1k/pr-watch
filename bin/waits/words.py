"""A wait mark in words: its link's name ("Slack"), and its line in actions.log, said as settings.log says a change:
"<what>: <before> → <after> (<where>)"."""
import sys
from typing import Any, Dict, Optional
from urllib.parse import urlparse

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

WHO, WHAT, LINK = 60, 300, 2000                        # the most each keeps, in characters
LINKS = (("slack.com", "Slack"), ("atlassian.net", "Jira"), ("jira", "Jira"), ("confluence", "Confluence"),
         ("github", "GitHub"), ("teams.microsoft.com", "Teams"))   # a part of the link's host: the name it shows
Mark = Dict[str, Any]


def one_line(text: Any, limit: int) -> str:
    """The text on one line, its spaces single, cut at `limit` characters."""
    return " ".join(str(text or "").split())[:limit]


def link(url: Any) -> Optional[str]:
    """The link as kept: "" for none, the URL for an http or https one, None for anything else."""
    url = one_line(url, LINK)
    if not url:
        return ""
    found = urlparse(url)
    return url if found.scheme in ("http", "https") and found.netloc else None


def link_name(url: str) -> str:
    """"Slack" for a Slack link, "Jira" for a Jira one…, else its host without "www."; "" for no link."""
    host = (urlparse(url).hostname or "").lower() if url else ""
    return next((name for part, name in LINKS if part in host), host[4:] if host.startswith("www.") else host)


def change(mark: Optional[Mark]) -> str:
    return f"waits for {mark['who']}: {mark['what']}" if mark else "none"


def logged(repo_name: str, number: int, ticket: str, before: Optional[Mark], after: Optional[Mark], where: str) -> str:
    """"api PR 196: wait mark of API-3937: none → waits for Lena: which markets count as void? (API-12:
    pr-watch-ctl.sh wait)"."""
    return f"{repo_name} PR {number}: wait mark of {ticket}: {change(before)} → {change(after)} ({where})"
