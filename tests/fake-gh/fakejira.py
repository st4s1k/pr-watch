"""The fake Jira of the parity run: an HTTP server on a free local port that both apps (the old Python and `prw`) reach
at the config's `jira_site`, as they reach the real one. A fixture folder holds its answers in `jira.json`, a list of
rules, the first that fits answers:

    {"method": "GET", "path": "/rest/api/3/myself", "body": {...}}
    {"method": "POST", "path": "/rest/api/3/search/jql", "contains": "assignee = currentUser()", "body": {...}}
    {"method": "GET", "path": "/si/jira.issueviews:issue-xml/API-7/API-7.xml", "text": "<rss/>"}

`contains` is a piece of the request's body (a search's JQL). A search no rule fits answers an empty last page; any
other call no rule fits answers 404 and is kept in `unanswered`. `seen` keeps every call; `writes()` the ones that
change Jira (not a GET, not a search). Python on purpose, as the rest of the parity kit: it goes when the old Python goes.
"""
import http.server
import json
import threading

SEARCH = "/rest/api/3/search/jql"


class Jira:
    def __init__(self, rules):
        self.rules, self.seen, self.unanswered = rules, [], []
        jira = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def answer(self):
                size = int(self.headers.get("Content-Length") or 0)
                body = self.rfile.read(size).decode() if size else ""
                code, text = jira.answer(self.command, self.path, body)
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(text.encode())

            do_GET = do_POST = do_PUT = do_DELETE = answer

            def log_message(self, format, *args):    # no line per call on the run's output
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def answer(self, method, path, body):
        """(status, text) for one call; the call is kept."""
        self.seen.append({"method": method, "path": path.split("?")[0], "body": body})
        for rule in self.rules:
            if rule["method"] == method and rule["path"] == path.split("?")[0] and rule.get("contains", "") in body:
                return 200, rule["text"] if "text" in rule else json.dumps(rule["body"])
        if method == "POST" and path == SEARCH:
            return 200, json.dumps({"issues": [], "isLast": True})
        self.unanswered.append(f"{method} {path}")
        return 404, "{}"

    def writes(self):
        return sorted(f"{one['method']} {one['path']} {one['body']}" for one in self.seen
                      if one["method"] != "GET" and one["path"] != SEARCH)

    def stop(self):
        self.server.shutdown()
        self.server.server_close()
