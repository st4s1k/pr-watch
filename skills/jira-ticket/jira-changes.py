#!/usr/bin/env python3
"""Show what changed in Jira issues since we last looked, without downloading them again.

  jira-changes.py ABC-1 ABC-2 ...          print changes since the baseline, per issue
  jira-changes.py --mark ABC-1 ABC-2 ...   same, then record "seen up to now" for each issue

Baseline per issue: the last --mark (<tickets_dir>/.jira-seen.json), else the <updated> of the
local XML export (<tickets_dir>/**/ABC-1.xml). One search call reads every issue's `updated`;
only the issues that moved get their changelog and comments read.

Exit codes: 0 nothing changed · 10 something changed · 2 usage · 3 no credentials · 4 Jira error
"""
import base64
import difflib
import email.utils
import glob
import json
import os
import re
import subprocess
import sys
import urllib.parse
import urllib.request
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
TEXT_FIELDS = {"description", "summary", "Acceptance Criteria", "environment"}
MAX_DIFF_LINES = 40


def config(key):
    return subprocess.run([os.path.join(HERE, "config.sh"), key], capture_output=True, text=True).stdout.strip()


def credentials():
    path = os.environ.get("JIRA_CREDENTIALS", os.path.expanduser("~/.config/jira/credentials"))
    if not os.path.isfile(path):
        print(f"jira-changes: no credentials at {path} (run ./install.sh --jira in the pr-watch folder)",
              file=sys.stderr)
        sys.exit(3)
    values = {}
    for line in open(path):
        if "=" in line and not line.lstrip().startswith("#"):
            name, value = line.strip().split("=", 1)
            values[name] = value.strip().strip('"').strip("'")
    return values


def parse_time(text):
    if not text:
        return None
    text = text.strip()
    if re.match(r"^\d{4}-\d{2}-\d{2}T", text):
        return datetime.strptime(re.sub(r"\.\d+", "", text), "%Y-%m-%dT%H:%M:%S%z")
    return email.utils.parsedate_to_datetime(text)


class Jira:
    def __init__(self, site, email_address, token):
        self.site = site.rstrip("/")
        self.auth = "Basic " + base64.b64encode(f"{email_address}:{token}".encode()).decode()

    def get(self, path, **params):
        url = f"{self.site}{path}"
        if params:
            url += "?" + urllib.parse.urlencode(params)
        request = urllib.request.Request(url, headers={"Authorization": self.auth, "Accept": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.load(response)
        except Exception as failure:
            print(f"jira-changes: {path} failed: {failure}", file=sys.stderr)
            sys.exit(4)


def seen_path(tickets_dir):
    return os.path.join(tickets_dir, ".jira-seen.json")


def load_seen(tickets_dir):
    try:
        return json.load(open(seen_path(tickets_dir)))
    except (OSError, ValueError):
        return {}


def export_updated(tickets_dir, key):
    matches = glob.glob(os.path.join(tickets_dir, "**", f"{key}.xml"), recursive=True)
    for path in matches:
        text = open(path, encoding="utf-8", errors="replace").read()
        item = text[text.find("<item>"):]
        found = re.search(r"<updated>(.*?)</updated>", item, re.S)
        if found:
            return parse_time(found.group(1)), "export " + os.path.relpath(path, tickets_dir)
    return None, "no baseline"


def text_diff(before, after):
    lines = [line for line in difflib.unified_diff(
        (before or "").splitlines(), (after or "").splitlines(), lineterm="", n=0)
        if not line.startswith(("---", "+++", "@@"))]
    real = [line for line in lines if line[1:].strip()]
    shown = real[:MAX_DIFF_LINES]
    extra = f"\n      … {len(real) - len(shown)} more lines" if len(real) > len(shown) else ""
    return "\n".join("      " + line[:220] for line in shown) + extra


def main(argv):
    mark = "--mark" in argv
    keys = [arg.upper() for arg in argv if not arg.startswith("--")]
    if not keys:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    creds = credentials()
    site = config("jira_site") or creds.get("JIRA_SITE", "")
    tickets_dir = os.path.expanduser(config("tickets_dir"))
    jira = Jira(site, creds["JIRA_EMAIL"], creds["JIRA_TOKEN"])
    me = jira.get("/rest/api/3/myself").get("accountId")
    seen = load_seen(tickets_dir)

    found = jira.get("/rest/api/3/search/jql", jql=f"key in ({','.join(keys)})",
                     fields="updated,summary,status", maxResults=len(keys))
    current = {issue["key"]: issue["fields"] for issue in found.get("issues", [])}

    changed_any = False
    for key in keys:
        if key not in current:
            print(f"{key}  not found or no access")
            continue
        fields = current[key]
        updated = parse_time(fields["updated"])
        if key in seen:
            baseline, source = parse_time(seen[key]), "last --mark"
        else:
            baseline, source = export_updated(tickets_dir, key)
        if baseline is not None and updated <= baseline:
            print(f"{key}  unchanged since {baseline:%Y-%m-%d %H:%M}Z ({source}) · {fields['status']['name']}")
            continue
        changed_any = True
        since = f"{baseline:%Y-%m-%d %H:%M}Z ({source})" if baseline else "ever (no baseline)"
        print(f"{key}  CHANGED since {since} · now {fields['status']['name']} · {fields['summary'][:70]}")
        start = 0
        while True:
            page = jira.get(f"/rest/api/3/issue/{key}/changelog", startAt=start, maxResults=100)
            for history in page.get("values", []):
                when = parse_time(history["created"])
                if baseline and when <= baseline:
                    continue
                author = history.get("author", {})
                who = "you" if author.get("accountId") == me else author.get("displayName", "?")
                for item in history.get("items", []):
                    field = item.get("field")
                    head = f"  {when:%Y-%m-%d %H:%M}Z  {who}  {field}"
                    if field in TEXT_FIELDS:
                        diff = text_diff(item.get("fromString"), item.get("toString"))
                        print(head + (":\n" + diff if diff else ": whitespace or formatting only"))
                    else:
                        print(f"{head}: {item.get('fromString') or '-'} -> {item.get('toString') or '-'}")
            if page.get("isLast", True) or not page.get("values"):
                break
            start += len(page["values"])
        comments = jira.get(f"/rest/api/3/issue/{key}/comment", orderBy="-created", maxResults=50)
        for comment in comments.get("comments", []):
            when = parse_time(comment.get("updated") or comment.get("created"))
            if baseline and when <= baseline:
                continue
            author = comment.get("author", {})
            who = "you" if author.get("accountId") == me else author.get("displayName", "?")
            print(f"  {when:%Y-%m-%d %H:%M}Z  {who}  comment")
        if mark:
            seen[key] = fields["updated"]

    if mark:
        with open(seen_path(tickets_dir), "w") as out:
            json.dump(seen, out, indent=1, sort_keys=True)
    return 10 if changed_any else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
