"""A stub gh for the tests: answers the calls pr-watch makes from JSON fixtures and never touches GitHub. Its command,
tests/fake-gh/gh, runs main().

State lives in $FAKE_GH_DIR, default $HOME/.fake-gh (the tests always run with a temporary HOME):
    fixtures/hosts.json              {"<host>": {"login", "scopes": [...], "state": "ok|logged-out|down",
                                     "users": {"<login>": {"name"}} (api users/<login>; one not there has no name)}}
    fixtures/repos/<owner>__<name>.json   one repo: default_branch, main_sha, permissions, prs, reviews (each may
                                     have "node_id", else PRR_<id>, and "minimized"), later_reviews {"<pr>":
                                     {"read": N, "reviews": [...]}} (added just before the Nth read of that PR's
                                     reviews: another poster in between), runs, issue_comments (each may have "node_id", else IC_<id>,
                                     and "minimized"),
                                     review_comments (a review's own: by "pull_request_review_id"), "error" (makes every call on it fail), behind {"<head sha>": N} (compare
                                     <main>...<head>: behind_by, else 0), merge_base {"<head sha>": sha}
                                     (its merge_base_commit, else main), branches {"<name>": head sha}
                                     (branches/<name>: else main_sha), pr_commits {"<pr>": [commits as
                                     pulls/<pr>/commits lists them]} (else none),
                                     review_threads {"<pr>": [GraphQL thread nodes: id, isResolved,
                                     resolvedBy {login} or null, path, comments {nodes [{author {login}}]}]},
                                     "graphql_error" (makes only its GraphQL queries fail), checks {"<head sha>":
                                     [statusCheckRollup context nodes, with isRequired]} (else made from runs: checks())
                                     merged [GraphQL PullRequest nodes of its merged PRs: number, title, url,
                                     mergedAt, author, mergedBy, headRefName, headRefOid, isCrossRepository, headRef]
                                     (the search for merged PRs: merged_search(); else none)
                                     check_runs {"<branch>": [check runs as REST lists them on the
                                     branch's newest commit: name, status, conclusion, details_url, head_sha,
                                     started_at, completed_at]} (commits/<branch>/check-runs; else none)
    fixtures/releases/<owner>__<name>.json   the releases of a repo, as GitHub lists them, with each asset's
                                     local file in "path" (release download copies it; its browser_download_url
                                     is that file's file:// address)
    calls.log                        every call, one JSON line
    mutations.log                    every call that would change GitHub (POST/PUT/PATCH/DELETE, auth login,
                                     release create, upload, edit): recorded here and applied to the
                                     fixtures (reviews, dismissals, new issue comments), never sent

Supported: --version; auth status [--hostname] (a host "down" fails it as a revoked token would, as real gh does);
auth login --web; auth refresh; run rerun (recorded); api (GET, and -X/-f/--input writes, answered with the review or comment and its
html_url; comments paged by per_page and page; one review by its id, with its node_id, and its comments) with --jq for the simple forms
the code uses; api graphql: the reviewThreads query (paged by first and after), the reviews(last: N) query (node id,
databaseId, state, isMinimized, body, author; with comments(last: N), the issue comments too), the heads'
statusCheckRollup contexts of several PRs at once (each pr<n>: pullRequest(number: <n>): checks, below; with
reviews(last:) and comments(last:) in the same query: a repo's per-PR reads, batch()), the teammates'
comments of several PRs at once (each alias: its reviews, comments and first page of threads), and any mutation
recorded as a write, minimizeComment (the review's or comment's "minimized") and resolveReviewThread (the thread's
isResolved) also applied; pr list (--state, --head); pr view; pr merge (merge(): a PR's "merge_refused" refuses it);
pr edit --base (edit()); release
create (recorded with the folder it ran in and its notes), release upload (recorded with each file's name and
SHA-256), release edit (recorded), release download -p <name> -D <folder>; api repos/<owner>/<name>/releases
(and /releases/latest: the first published full release there, else a 404); every api GET with -i: the head too,
its Etag the answer's hash (before --jq), and with -H "If-None-Match: <that Etag>" a 304, gh's exit 1; repo
clone (a git clone of the local bare "remote" $HOME/remotes/<owner>/<name>.git, made empty the first time;
Sandbox.push_to pushes to it).
Anything else fails loudly and is logged as "unhandled".
FAKE_GH_SLOW=<seconds>: each call moves the tests' clock (the file PR_WATCH_NOW names) on by that much: a check that
takes long, on the injectable clock. FAKE_GH_GATE=<file>: each call waits while that file is there (30 s at most): a
check held halfway until the test lets it go on (FAKE_GH_GATE_ON=<words>: only the calls with those words).
hosts.json "<host>": {"hang": <seconds>}: each call to that host waits that long (for real), then fails as a network
that cannot reach it does ("dial tcp …: i/o timeout"): the VPN off.
FAKE_GH_PEEK=<file>: each call's line in calls.log has that file's contents as they are then ("peek"): what the
caller had written so far.
fixtures/flaky.json: [{"match": "<words of the call>", "times": N, "error": "<stderr>"}]: the next N calls whose
arguments contain those words fail with that error (logged as "flaky" in calls.log), then they answer: a spotty network.
An entry with "stdout" instead of "error" answers that text with exit 0: half an answer, an HTML page, bad JSON.
An entry with "landed": true is done all the same (its change kept), then fails with its error: an answer lost on its
way back.
"""
import contextlib
import fcntl
import io
import json
import os
import re
import sys
import time

# hashlib, shutil, subprocess and datetime are imported by the few calls that use them: every call imports the rest,
# and the cards' read alone makes about forty

HOME = os.path.expanduser("~")
ROOT = os.environ.get("FAKE_GH_DIR") or os.path.join(HOME, ".fake-gh")
FIX = os.path.join(ROOT, "fixtures")
ARGS = sys.argv[1:]
HOST = os.environ.get("GH_HOST") or "github.com"
ALIAS = re.compile(r"(\w+): pullRequest\(number: (\d+)\)")   # one PR of a query that asks for several


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(name, entry):
    with open(os.path.join(ROOT, name), "a") as out:
        fcntl.flock(out, fcntl.LOCK_EX)
        out.write(json.dumps(entry) + "\n")


def die(text, code=1, kind=None):
    if kind:
        log("calls.log", {"args": ARGS, "host": HOST, "unhandled": kind})
    sys.stderr.write(text.rstrip() + "\n")
    sys.exit(code)


class Locked:
    def __enter__(self):
        self.handle = open(os.path.join(ROOT, ".lock"), "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)

    def __exit__(self, *exc):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()


def load(path, default=None):
    try:
        with open(path) as source:
            return json.load(source)
    except FileNotFoundError:
        return default


def save(path, data):
    with open(path + ".tmp", "w") as out:
        json.dump(data, out, indent=1)
    os.replace(path + ".tmp", path)


def hosts():
    return load(os.path.join(FIX, "hosts.json"), {})


def host_state(host):
    return hosts().get(host) or {"state": "logged-out"}


def repo_path(full):
    return os.path.join(FIX, "repos", full.replace("/", "__") + ".json")


def repo(full):
    data = load(repo_path(full))
    if data is None or data.get("host", "github.com") != HOST:
        die(f"gh: Not Found (HTTP 404)")
    if data.get("error"):
        die(data["error"])
    return data


def need_login():
    state = host_state(HOST).get("state")
    if state == "down":
        die(f"error connecting to api.{HOST}\ncheck your internet connection or https://githubstatus.com")
    if state != "ok":
        die(f"To get started with GitHub CLI, please run:  gh auth login\nAlternatively, populate the GH_TOKEN "
            f"environment variable with a GitHub API authentication token. (not logged in to {HOST})", 4)


def jq(value, expr):
    """The --jq forms the code uses: .a.b, {k: .a.b, ...}, [.a[]?.b] (each item's b), [.a[] | {k: .b, ...}] and
    [.a, .b]|@tsv (tab-separated, as `prw` reads a PR's facts)."""
    def path(obj, dotted):
        each = re.fullmatch(r"\[(\.[\w.]*)\[\]\??(\.[\w.]*)\]", dotted.strip())
        if each:
            return [path(item, each.group(2)) for item in path(obj, each.group(1)) or []]
        for part in [p for p in dotted.strip().lstrip(".").split(".") if p]:
            obj = obj.get(part) if isinstance(obj, dict) else None
        return obj

    def picked(obj, pairs):
        out = {}
        for pair in pairs.strip("{} ").split(","):
            key, _, dotted = pair.partition(":")
            out[key.strip()] = path(obj, dotted)
        return out
    expr = expr.strip()
    table = re.fullmatch(r"\[(\.[\w.,\s]*)\]\s*\|\s*@tsv", expr)
    if table:
        return "\t".join(str(path(value, dotted)) for dotted in table.group(1).split(","))
    mapped = re.fullmatch(r"\[(\.[\w.]*)\[\]\s*\|\s*(\{.*\})\s*\]", expr)
    if mapped:
        return json.dumps([picked(item, mapped.group(2)) for item in path(value, mapped.group(1)) or []])
    if expr.startswith("{"):
        return json.dumps(picked(value, expr))
    found = path(value, expr)
    return found if isinstance(found, str) else json.dumps(found)


ASKED = {"include": False, "if-none-match": None}   # an api GET's -i and the If-None-Match it was sent (api())


def emit(value, expr=None):
    """Prints an answer as gh does. With -i its head first, its Etag the answer's hash: an If-None-Match of that Etag
    is a 304 (real gh prints the head and exits 1; with --jq, on the empty body, a JSON error)."""
    if ASKED["include"]:
        import hashlib
        etag = 'W/"' + hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest() + '"'
        if ASKED["if-none-match"] == etag:
            print(f"HTTP/2.0 304 Not Modified\nEtag: {etag}\n")
            die("unexpected end of JSON input" if expr else "gh: HTTP 304")   # --jq reads the empty body
        print(f"HTTP/2.0 200 OK\nContent-Type: application/json; charset=utf-8\nEtag: {etag}\n")
    if expr:
        print(jq(value, expr))
    else:
        print(json.dumps(value))


def option(name, default=None, args=None):
    args = ARGS if args is None else args
    if name in args:
        index = args.index(name)
        return args[index + 1] if index + 1 < len(args) else default
    return default


# ---------- auth ----------

def auth():
    sub = ARGS[1] if len(ARGS) > 1 else ""
    if sub == "status":
        wanted = option("--hostname")
        table = hosts()
        shown = [h for h in table if (wanted is None or h == wanted) and table[h].get("state") in ("ok", "down")]
        if not shown:
            die(f"You are not logged into any GitHub hosts. To log in, run: gh auth login" if wanted is None
                else f"You are not logged into any accounts on {wanted}")
        down = [host for host in shown if table[host].get("state") == "down"]
        for host in shown:
            entry = table[host]
            if host in down:                           # gh 2.97 when it cannot reach the host: as for a revoked token
                sys.stderr.write(f"{host}\n  X Failed to log in to {host} account {entry.get('login')} (keyring)\n"
                                 f"  - Active account: true\n  - The token in keyring is invalid.\n"
                                 f"  - To re-authenticate, run: gh auth login -h {host}\n")
                continue
            scopes = ", ".join(f"'{s}'" for s in entry.get("scopes", []))
            print(f"{host}\n  ✓ Logged in to {host} account {entry.get('login')} (keyring)\n  - Active account: true\n"
                  f"  - Git operations protocol: https\n  - Token: gho_************************************\n"
                  f"  - Token scopes: {scopes}")
        if down:
            sys.exit(1)
        return
    if sub in ("login", "refresh"):
        host = option("--hostname", HOST)
        log("mutations.log", {"at": now(), "host": host, "method": "AUTH", "path": f"auth {sub}", "args": ARGS})
        print("! First copy your one-time code: FAKE-1234", flush=True)
        print(f"Open this URL to continue in your web browser: https://{host}/login/device", flush=True)
        time.sleep(float(os.environ.get("FAKE_GH_LOGIN_DELAY", "1.5")))
        with Locked():
            table = hosts()
            entry = table.setdefault(host, {})
            entry.update(state="ok", login=entry.get("login") or os.environ.get("FAKE_GH_LOGIN_AS", "octo-reviewer"),
                         scopes=sorted(set(entry.get("scopes", [])) | {"repo", "read:org"}))
            save(os.path.join(FIX, "hosts.json"), table)
        print(f"✓ Logged in as {table[host]['login']}")
        return
    die(f"fake gh: unsupported auth call: {' '.join(ARGS)}", kind="auth")


# ---------- api ----------

def api():
    args = ARGS[1:]
    method, fields, stdin, expr, target, headers, include = None, {}, None, None, None, {}, False
    i = 0
    while i < len(args):
        arg = args[i]
        if arg in ("-X", "--method"):
            method = args[i + 1].upper(); i += 2
        elif arg in ("-f", "-F", "--raw-field", "--field"):
            key, _, value = args[i + 1].partition("="); fields[key] = value; i += 2
        elif arg == "--input":
            stdin = sys.stdin.read() if args[i + 1] == "-" else open(args[i + 1]).read(); i += 2
        elif arg in ("--jq", "-q"):
            expr = args[i + 1]; i += 2
        elif arg in ("-H", "--header"):
            key, _, value = args[i + 1].partition(":"); headers[key.strip().lower()] = value.strip(); i += 2
        elif arg in ("-i", "--include"):
            include = True; i += 1
        elif arg in ("--paginate", "--silent"):
            i += 1
        else:
            target = arg; i += 1
    method = method or ("POST" if fields or stdin is not None else "GET")
    need_login()
    if target == "graphql" and not fields.get("query", "").lstrip().startswith("mutation"):
        return graphql(fields, expr)                   # gh POSTs a query, but it changes nothing
    path, _, query = (target or "").partition("?")
    params = dict(part.split("=", 1) for part in query.split("&") if "=" in part)
    if method != "GET":
        return write(method, path, fields, stdin, expr)
    ASKED.update({"include": include, "if-none-match": headers.get("if-none-match")})
    login = host_state(HOST).get("login")
    if path == "user":
        return emit({"login": login}, expr)
    if path == "rate_limit":                           # `prw`'s look at the network before a check
        return emit({"resources": {"core": {"limit": 5000, "remaining": 4999}}}, expr)
    person = re.match(r"^users/([^/]+)$", path)
    if person:                                         # hosts.json "users": {"<login>": {"name"}}; others: no name
        return emit({"login": person.group(1), "name": None, **host_state(HOST).get("users", {}).get(person.group(1), {})},
                    expr)
    if path == "user/orgs":
        return emit([], expr)
    if path == "user/repos":
        found = []
        folder = os.path.join(FIX, "repos")
        for name in sorted(os.listdir(folder)):
            data = load(os.path.join(folder, name))
            if data.get("host", "github.com") == HOST and not data.get("error") and not data.get("hidden"):
                found.append({"full_name": data["full_name"], "name": data["full_name"].split("/")[1],
                              "private": data.get("private", True), "archived": False,
                              "owner": {"login": data["full_name"].split("/")[0]}})
        for full in host_state(HOST).get("extra_repos", []):
            found.append({"full_name": full, "name": full.split("/")[1], "private": False, "archived": False,
                          "owner": {"login": full.split("/")[0]}})
        return emit(found, expr)
    found = re.match(r"^repos/([^/]+/[^/]+)(/.*)?$", path)
    if not found:
        die(f"fake gh: no fixture for GET {target}", kind="api")
    full, rest = found.group(1), found.group(2) or ""
    if rest == "/releases":                            # with -i, the quick look's conditional request too (emit)
        return emit(releases(full), expr)
    if rest == "/releases/latest":                     # GitHub's Latest: the newest published full release
        latest = next((entry for entry in releases(full) if not entry.get("draft") and not entry.get("prerelease")), None)
        if latest is None:
            die("gh: Not Found (HTTP 404)")
        return emit(latest, expr)
    data = repo(full)
    if rest == "":
        return emit({"full_name": full, "default_branch": data.get("default_branch", "main"),
                     "permissions": data.get("permissions", {"push": True, "pull": True}),
                     "private": data.get("private", True)}, expr)
    if rest == "/pulls" and params.get("state") == "open":   # `prw`'s list of the open PRs' numbers
        import rustreads
        return rustreads.open_numbers(full)
    branch = re.match(r"^/branches/(.+)$", rest)
    if branch:
        return emit({"name": branch.group(1), "commit": {"sha": data.get("branches", {}).get(branch.group(1), data["main_sha"])}}, expr)
    compare = re.match(r"^/compare/([0-9a-f]+)\.\.\.([0-9a-f]+)$", rest)
    if compare:                                        # "behind": {"<head sha>": commits of main it lacks}, else 0
        behind = data.get("behind", {}).get(compare.group(2), 0)
        base = data.get("merge_base", {}).get(compare.group(2), compare.group(1))   # "merge_base": {"<head sha>": sha}
        pair = f"{compare.group(1)}...{compare.group(2)}"   # "compare": {"<base>...<head>": {"status", "files",
        given = data.get("compare", {}).get(pair, {})       # "commits"}}: what a recheck measures (selfrecheck.py)
        return emit({"status": given.get("status", "diverged" if behind else "ahead"), "behind_by": behind,
                     "ahead_by": 1, "merge_base_commit": {"sha": base}, "files": given.get("files", []),
                     "commits": given.get("commits", [])}, expr)
    runs = re.match(r"^/commits/(.+)/check-runs$", rest)
    if runs:                                           # "check_runs": {"<branch>": [REST check runs]}, else none
        found = data.get("check_runs", {}).get(runs.group(1), [])
        return emit({"total_count": len(found), "check_runs": found}, expr)
    commits = re.match(r"^/pulls/(\d+)/commits$", rest)
    if commits:                                        # "pr_commits": {"<pr>": [{"author": {"login"}, "commit": ...}]}
        return emit(data.get("pr_commits", {}).get(commits.group(1), []), expr)
    reviews = re.match(r"^/pulls/(\d+)/reviews$", rest)
    if reviews:
        number = reviews.group(1)
        later = data.get("later_reviews", {}).get(number)
        if later:                                      # another poster, between two reads: before the Nth
            with Locked():
                data = repo(full)
                reads = data.setdefault("review_reads", {})
                reads[number] = reads.get(number, 0) + 1
                if reads[number] == later["read"]:
                    data["reviews"].setdefault(number, []).extend(data["later_reviews"].pop(number)["reviews"])
                save(repo_path(full), data)
        return emit([dict(r, node_id=node_of(r)) for r in data.get("reviews", {}).get(number, [])], expr)
    review = re.match(r"^/pulls/(\d+)/reviews/(\d+)$", rest)
    if review:
        found = [r for r in data.get("reviews", {}).get(review.group(1), []) if str(r["id"]) == review.group(2)]
        if not found:
            die("gh: Not Found (HTTP 404)")
        return emit(dict(found[0], node_id=node_of(found[0])), expr)
    of_review = re.match(r"^/pulls/(\d+)/reviews/(\d+)/comments$", rest)
    if of_review:                                      # one review's inline comments
        return emit([c for c in data.get("review_comments", {}).get(of_review.group(1), [])
                     if str(c.get("pull_request_review_id")) == of_review.group(2)], expr)
    if rest == "/actions/runs":
        return emit({"workflow_runs": data.get("runs", {}).get(params.get("head_sha", ""), [])}, expr)
    comments = re.match(r"^/(issues|pulls)/(\d+)/comments$", rest)
    if comments:
        key = "issue_comments" if comments.group(1) == "issues" else "review_comments"
        since = params.get("since", "")
        found = [c for c in data.get(key, {}).get(comments.group(2), []) if c.get("created_at", "") > since]
        if "per_page" in params:                       # one page, as GitHub pages them (page 1 unless asked)
            size, page = int(params["per_page"]), int(params.get("page", "1"))
            found = found[(page - 1) * size:page * size]
        return emit(found, expr)
    pull = re.match(r"^/pulls/(\d+)$", rest)
    if pull:
        import rustreads                               # `prw` reads the PR as the REST API shapes it
        return emit(rustreads.rest_pull(pr_object(data, full, int(pull.group(1)))), expr)
    die(f"fake gh: no fixture for GET {target}", kind="api")


def node_of(review):
    """A review's GraphQL id: its "node_id" in the fixture, else PRR_<id>."""
    return review.get("node_id") or f"PRR_{review['id']}"


def comment_node(comment):
    """An issue comment's GraphQL id: its "node_id" in the fixture, else IC_<id>."""
    return comment.get("node_id") or f"IC_{comment.get('id')}"


def graphql(fields, expr):
    """A PR's review threads, as GitHub pages them: reviewThreads(first:N, after:<cursor>); the cursor is the
    index of the next thread. Or its last N reviews: reviews(last:N). Any other query fails loudly."""
    query = fields.get("query", "")
    first = re.search(r"reviewThreads\(first:\s*(\d+)", query)
    last = re.search(r"reviews\(last:\s*(\d+)", query)
    if "defaultBranchRef" in query and ALIAS.search(query):
        import rustreads                               # the check of `prw`, not of the old app
        return rustreads.batch(fields, expr)
    if "refs(refPrefix:" in query:
        import rustreads                               # `prw` looking for a branch that names a ticket
        return rustreads.branches(fields, expr)
    if last and "statusCheckRollup" in query and ALIAS.search(query):
        return batch(fields, expr, int(last.group(1)))
    if "statusCheckRollup" in query:
        return checks(fields, expr)
    if "search(query:" in query:
        return merged_search(fields, expr)
    if first and last and ALIAS.search(query):
        return yours(fields, expr, int(first.group(1)), int(last.group(1)))
    if not first and not last and re.search(r"pullRequest\(number: \$number\) \{ comments\(last: 100\)", query):
        data = repo(f"{fields.get('owner')}/{fields.get('name')}")           # `prw` reading a PR's conversation alone
        return emit({"data": {"repository": {"pullRequest": {"comments": {"nodes": comment_nodes(data, fields["number"])}}}}}, expr)
    if not first and not last:
        die(f"fake gh: no fixture for graphql {' '.join(query.split())[:80]}", kind="graphql")
    full = f"{fields.get('owner')}/{fields.get('name')}"
    data = repo(full)
    if data.get("graphql_error"):
        die(data["graphql_error"])
    pr_object(data, full, int(fields.get("number", "0")))
    if last:
        found = {"reviews": {"nodes": review_nodes(data, fields["number"], int(last.group(1)))}}
        if re.search(r"comments\(last:", query):
            found["comments"] = {"nodes": comment_nodes(data, fields["number"])}
        return emit({"data": {"repository": {"pullRequest": found}}}, expr)
    return emit({"data": {"repository": {"pullRequest": {"reviewThreads": threads_page(
        data, fields["number"], int(fields.get("after") or 0), int(first.group(1)))}}}}, expr)


def review_nodes(data, number, last):
    """A PR's last reviews, as reviews(last: N) gives them."""
    return [{"id": node_of(r), "databaseId": r["id"], "state": r["state"], "isMinimized": bool(r.get("minimized")),
             "body": r.get("body", ""), "author": {"login": r["user"]["login"]}}
            for r in data.get("reviews", {}).get(number, [])[-last:]]


def comment_nodes(data, number):
    """A PR's last 100 conversation comments, as comments(last: 100) gives them."""
    return [{"id": comment_node(c), "databaseId": c.get("id"), "isMinimized": bool(c.get("minimized")),
             "body": c.get("body", ""), "author": {"login": c["user"]["login"]}}
            for c in data.get("issue_comments", {}).get(number, [])[-100:]]


def threads_page(data, number, start, size):
    """One page of a PR's review threads, from the index `start` (the cursor)."""
    threads = data.get("review_threads", {}).get(number, [])
    more = start + size < len(threads)
    return {"pageInfo": {"hasNextPage": more, "endCursor": str(start + size) if more else None},
            "nodes": threads[start:start + size]}


def yours(fields, expr, first, last):
    """The teammates' comments read of several PRs at once (bin/teamcomments/read.py), each under its alias (pr12:
    pullRequest(number: 12)): its last reviews, its conversation and the first page of its review threads. A PR that
    is not there fails the whole query, as gh does on its error."""
    full = f"{fields.get('owner')}/{fields.get('name')}"
    data = repo(full)
    if data.get("graphql_error"):
        die(data["graphql_error"])
    found = {}
    for alias, number in ALIAS.findall(fields.get("query", "")):
        pr_object(data, full, int(number))
        found[alias] = {"reviews": {"nodes": review_nodes(data, number, last)},
                        "comments": {"nodes": comment_nodes(data, number)},
                        "reviewThreads": threads_page(data, number, 0, first)}
    return emit({"data": {"repository": found}}, expr)


def batch(fields, expr, last):
    """A repo's per-PR reads at once (bin/prbatch.py), each PR under its alias: its head's checks (head_checks), its head,
    its last reviews (databaseId, state, body, submittedAt, author, commit.oid) and its conversation (author, createdAt);
    pageInfo says when more than `last` reviews or comments are there. A review or comment "bot": true is an app's:
    its author __typename is Bot. A PR that is not there fails the whole query."""
    full = f"{fields.get('owner')}/{fields.get('name')}"
    data = repo(full)
    if data.get("graphql_error"):
        die(data["graphql_error"])
    who = lambda item: {"__typename": "Bot" if item.get("bot") else "User", "login": item["user"]["login"]}
    found = {}
    for alias, number in ALIAS.findall(fields.get("query", "")):
        reviews, talk = data.get("reviews", {}).get(number, []), data.get("issue_comments", {}).get(number, [])
        found[alias] = dict(head_checks(data, full, int(number)), **{
            "headRefOid": pr_object(data, full, int(number)).get("headRefOid"),
            "reviews": {"pageInfo": {"hasPreviousPage": len(reviews) > last},
                        "nodes": [{"databaseId": r["id"], "state": r["state"], "body": r.get("body", ""),
                                   "submittedAt": r.get("submitted_at"), "author": who(r),
                                   "commit": {"oid": r.get("commit_id")}} for r in reviews[-last:]]},
            "comments": {"pageInfo": {"hasPreviousPage": len(talk) > 100},
                         "nodes": [{"author": who(c), "createdAt": c.get("created_at")} for c in talk[-100:]]}})
    return emit({"data": {"repository": found}}, expr)


def merged_search(fields, expr):
    """The search for merged PRs (bin/merged/read.py): each repo:<owner>/<name> of the query's q, its fixture's
    "merged" nodes merged from merged:>=<stamp> on, one page. A repo with no fixture or a broken one fails the whole
    search, as GitHub refuses one that names a repo it cannot see."""
    q = fields.get("q", "")
    since = (re.search(r"merged:>=(\S+)", q) or [None, ""])[1]
    nodes = []
    for full in re.findall(r"repo:(\S+)", q):
        data = load(repo_path(full))
        if data is None or data.get("host", "github.com") != HOST or data.get("error"):
            die("GraphQL: The listed users and repositories cannot be searched either because the resources do not "
                "exist or you do not have permission to view them. (search)")
        if data.get("graphql_error"):
            die(data["graphql_error"])
        nodes += [dict({"repository": {"nameWithOwner": full}}, **node) for node in data.get("merged", [])
                  if (node.get("mergedAt") or "") >= since]
    return emit({"data": {"search": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": nodes}}}, expr)


def checks(fields, expr):
    """The checks on the heads of the PRs the query names, each under its alias (pr203: pullRequest(number: 203)), as
    GitHub answers one query for several PRs; a PR that is not there fails the whole query, as gh does on its error."""
    full = f"{fields.get('owner')}/{fields.get('name')}"
    data = repo(full)
    if data.get("graphql_error"):
        die(data["graphql_error"])
    asked = ALIAS.findall(fields.get("query", ""))
    found = {alias: head_checks(data, full, int(number)) for alias, number in asked}
    return emit({"data": {"repository": found}}, expr)


def head_checks(data, full, number):
    """A PR's checks, as statusCheckRollup { contexts } lists them: "checks" {"<head sha>": [nodes]} when the fixture
    has them, else one CheckRun per workflow of "runs" for that head, its newest run (isRequired: the run's "required",
    true when missing) and the PR's own "statusCheckRollup" items (isRequired: theirs, false when missing); with its
    commits' totalCount, the PR's "commitCount" (1 when missing)."""
    pr = pr_object(data, full, number)
    head = pr.get("headRefOid", "")
    nodes = data.get("checks", {}).get(head)
    if nodes is None:
        nodes = [{"__typename": "CheckRun", "name": run["name"], "status": run["status"].upper(),
                  "conclusion": (run.get("conclusion") or "").upper() or None, "detailsUrl": run.get("html_url"),
                  "startedAt": run.get("created_at"), "completedAt": run.get("updated_at"),
                  "isRequired": run.get("required", True)}
                 for name, run in {run["name"]: run for run in reversed(data.get("runs", {}).get(head, []))}.items()]
        nodes += [dict({"isRequired": False}, **item) for item in pr.get("statusCheckRollup") or []]
    return {"commits": {"totalCount": pr.get("commitCount", 1),
                        "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": nodes}}}}]}}


def write(method, path, fields, stdin, expr):
    """Records a change GitHub would get, applies it to the fixtures, and answers like GitHub."""
    entry = {"at": now(), "host": HOST, "method": method, "path": path, "fields": fields}
    if stdin is not None:
        try:
            entry["input"] = json.loads(stdin)
        except ValueError:
            entry["input"] = stdin
    log("mutations.log", entry)
    if path == "graphql":
        return mutation(fields, expr)
    comment = re.match(r"^repos/([^/]+/[^/]+)/issues/(\d+)/comments$", path)
    if comment and method == "POST":                   # a new issue comment: the next GET lists it
        body = entry.get("input") if isinstance(entry.get("input"), dict) else fields
        with Locked():
            data = repo(comment.group(1))
            comments = data.setdefault("issue_comments", {})
            ids = [c.get("id", 0) for part in comments.values() for c in part]
            new_id = max(ids + [5000]) + 1
            answer = {"id": new_id, "node_id": f"IC_{new_id}", "user": {"login": host_state(HOST).get("login")},
                      "body": body.get("body", ""), "created_at": now(),
                      "html_url": f"https://{HOST}/{comment.group(1)}/pull/{comment.group(2)}#issuecomment-{new_id}"}
            comments.setdefault(comment.group(2), []).append(answer)
            save(repo_path(comment.group(1)), data)
        return emit(answer, expr)
    gone = re.match(r"^repos/([^/]+/[^/]+)/issues/comments/(\d+)$", path)
    if gone and method == "DELETE":                    # an issue comment deleted: the next GET no longer lists it
        with Locked():
            data = repo(gone.group(1))
            for part in data.get("issue_comments", {}).values():
                part[:] = [c for c in part if str(c.get("id")) != gone.group(2)]
            save(repo_path(gone.group(1)), data)
        return emit({}, expr)
    found = re.match(r"^repos/([^/]+/[^/]+)/pulls/(\d+)/reviews(?:/(\d+))?(/dismissals)?$", path)
    if not found:
        return emit({}, expr)
    full, number, review_id, dismissal = found.group(1), found.group(2), found.group(3), found.group(4)
    with Locked():
        data = repo(full)
        reviews = data.setdefault("reviews", {}).setdefault(number, [])
        answer = {}
        if review_id:
            for review in reviews:
                if str(review["id"]) == review_id:
                    if dismissal:
                        review["state"] = "DISMISSED"
                    if "body" in fields:
                        review["body"] = fields["body"]
                    answer = review
        else:
            body = entry.get("input") if isinstance(entry.get("input"), dict) else fields
            ids = [r["id"] for part in data["reviews"].values() for r in part]
            answer = {"id": max(ids + [9000]) + 1, "user": {"login": host_state(HOST).get("login")},
                      "state": {"REQUEST_CHANGES": "CHANGES_REQUESTED", "APPROVE": "APPROVED",
                                "COMMENT": "COMMENTED"}.get(body.get("event"), "COMMENTED"),
                      "body": body.get("body", ""), "submitted_at": now(),
                      **({"commit_id": body["commit_id"]} if body.get("commit_id") else {})}   # the head it was on
            reviews.append(answer)
        save(repo_path(full), data)
    if answer:                                         # as GitHub answers: the review's own page
        answer = dict(answer, html_url=f"https://{HOST}/{full}/pull/{number}#pullrequestreview-{answer['id']}")
    return emit(answer, expr)


def mutation(fields, expr):
    """minimizeComment on a review (its "minimized" flag) and resolveReviewThread (the thread's isResolved), applied to
    the fixtures of this host and answered as GitHub does; an id nobody has fails as on GitHub. Any other mutation is
    only recorded."""
    query, node = fields.get("query", ""), fields.get("id", "")
    kind = "minimizeComment" if "minimizeComment" in query else "resolveReviewThread" if "resolveReviewThread" in query \
        else None
    if kind is None:
        return emit({}, expr)
    folder = os.path.join(FIX, "repos")
    with Locked():
        for name in sorted(os.listdir(folder)):
            data = load(os.path.join(folder, name))
            if data.get("host", "github.com") != HOST:
                continue
            if kind == "minimizeComment":
                found = [r for part in data.get("reviews", {}).values() for r in part if node_of(r) == node] + \
                    [c for part in data.get("issue_comments", {}).values() for c in part if comment_node(c) == node]
                for review in found:
                    review["minimized"] = True
                answer = {"minimizedComment": {"isMinimized": True}}
            else:
                found = [t for part in data.get("review_threads", {}).values() for t in part if t.get("id") == node]
                for thread in found:
                    thread.update(isResolved=True, resolvedBy={"login": host_state(HOST).get("login")})
                answer = {"thread": {"isResolved": True}}
            if found:
                save(os.path.join(folder, name), data)
                return emit({"data": {kind: answer}}, expr)
    die(f"GraphQL: Could not resolve to a node with the global id of '{node}'")


# ---------- pr ----------

def pr_object(data, full, number):
    for pr in data.get("prs", []):
        if pr["number"] == number:
            return dict({"url": f"https://{HOST}/{full}/pull/{number}", "state": "OPEN", "baseRefName":
                         data.get("default_branch", "main"), "isDraft": False, "mergeable": "MERGEABLE",
                         "reviewDecision": "REVIEW_REQUIRED", "additions": 10, "deletions": 0}, **pr)
    die(f"GraphQL: Could not resolve to a PullRequest with the number of {number}.")


def pr():
    sub = ARGS[1] if len(ARGS) > 1 else ""
    need_login()
    full = option("-R") or option("--repo")
    data = repo(full)
    fields = (option("--json") or "").split(",")
    expr = option("-q") or option("--jq")
    pick = lambda obj: {k: obj.get(k) for k in fields if k} if fields != [""] else obj
    if sub == "list":
        state = option("--state", "open")
        found = [pr_object(data, full, p["number"]) for p in data.get("prs", [])]
        found = [p for p in found if (state == "all" or p["state"].lower() == state)
                 and option("--head") in (None, p.get("headRefName"))]
        found.sort(key=lambda p: -p["number"])
        return emit([pick(p) for p in found[:int(option("--limit", "30"))]], expr)   # gh's own default: 30
    if sub == "view":
        return emit(pick(pr_object(data, full, int(ARGS[2]))), expr)
    if sub == "merge":
        return merge(full, int(ARGS[2]))
    if sub == "edit" and option("--base"):
        return edit(full, int(ARGS[2]))
    die(f"fake gh: unsupported pr call: {' '.join(ARGS)}", kind="pr")


def edit(full, number):
    """pr edit <n> -R <repo> --base <branch>: recorded in mutations.log with the base; the PR's "edit_refused" (its
    stderr) refuses it, else its baseRefName is that branch."""
    log("mutations.log", {"at": now(), "host": HOST, "method": "EDIT", "path": f"pr edit {number}",
                          "base": option("--base"), "args": ARGS})
    with Locked():
        data = load(repo_path(full))
        pr = next((p for p in data.get("prs", []) if p["number"] == number), None)
        if pr is None:
            die(f"GraphQL: Could not resolve to a PullRequest with the number of {number}.")
        if pr.get("edit_refused"):
            die(pr["edit_refused"])
        pr["baseRefName"] = option("--base")
        save(repo_path(full), data)
    print(f"https://{HOST}/{full}/pull/{number}")


def rerun():
    """run rerun <run> [--failed] -R <repo>: recorded in mutations.log with the run and whether only its failed jobs;
    the run "refused" in FAKE_GH_RERUN_REFUSED (its stderr) refuses it."""
    run = ARGS[2] if len(ARGS) > 2 else ""
    log("mutations.log", {"at": now(), "host": HOST, "method": "RERUN", "path": f"run rerun {run}",
                          "failed": "--failed" in ARGS, "repo": option("-R"), "args": ARGS})
    if os.environ.get("FAKE_GH_RERUN_REFUSED"):
        die(os.environ["FAKE_GH_RERUN_REFUSED"])
    print(f"✓ Requested rerun of run {run}")


def merge(full, number):
    """pr merge <n> -R <repo> --squash|--merge|--rebase [--match-head-commit <sha>]: recorded in mutations.log with its
    method; the PR's "merge_refused" (its stderr) refuses it, as GitHub's branch rules do, and a head other than the
    one asked for refuses it as GitHub does; else the PR is MERGED (no longer listed as open)."""
    method = next((flag[2:] for flag in ("--squash", "--merge", "--rebase") if flag in ARGS), None)
    log("mutations.log", {"at": now(), "host": HOST, "method": "MERGE", "path": f"pr merge {number}",
                          "merge": method, "head": option("--match-head-commit"), "args": ARGS})
    with Locked():
        data = load(repo_path(full))
        pr = next((p for p in data.get("prs", []) if p["number"] == number), None)
        if pr is None:
            die(f"GraphQL: Could not resolve to a PullRequest with the number of {number}.")
        if pr.get("merge_refused"):
            die(pr["merge_refused"])
        if option("--match-head-commit") not in (None, pr.get("headRefOid")):
            die("GraphQL: Head branch was modified. Review and try the merge again. (mergePullRequest)")
        pr["state"] = "MERGED"
        save(repo_path(full), data)
    print(f"✓ Merged pull request {full}#{number}")


# ---------- release ----------

def releases(full):
    """A repo's releases from fixtures/releases, as the API lists them."""
    listed = load(os.path.join(FIX, "releases", full.replace("/", "__") + ".json"))
    if listed is None:
        die("gh: Not Found (HTTP 404)")
    for entry in listed:
        for asset in entry.get("assets", []):
            asset.setdefault("browser_download_url", "file://" + asset["path"])
    return listed


def release():
    """gh release create <tag> [--title T] [--notes-file F] [--verify-tag] [--draft] [--prerelease], gh release upload
    <tag> <file>... and gh release edit <tag> --draft=false (or --prerelease=false --latest), as bin/release.sh runs
    them; gh release download <tag> -R [host/]owner/name -p <name> -D <folder>, as bin/updates/appinstall.py runs it."""
    kind = ARGS[1] if len(ARGS) > 2 else ""
    if kind not in ("create", "upload", "edit", "download"):
        die(f"fake gh: unsupported release call: {' '.join(ARGS)}", kind="release")
    need_login()
    tag = ARGS[2]
    if kind == "download":
        full = "/".join(option("-R").split("/")[-2:])
        wanted, folder = option("-p"), option("-D", ".")
        entry = next((entry for entry in releases(full) if entry["tag_name"] == tag), None)
        asset = next((asset for asset in (entry or {}).get("assets", []) if asset["name"] == wanted), None)
        if asset is None:
            die(f"release {tag}: no asset matches {wanted}")
        import shutil
        shutil.copyfile(asset["path"], os.path.join(folder, asset["name"]))
        return
    if kind == "upload":
        import hashlib
        files = [arg for arg in ARGS[3:] if not arg.startswith("-")]
        sums = {}
        for path in files:
            with open(path, "rb") as source:
                sums[os.path.basename(path)] = hashlib.sha256(source.read()).hexdigest()
        log("mutations.log", {"at": now(), "host": HOST, "method": "RELEASE", "path": f"release upload {tag}",
                              "args": ARGS, "cwd": os.getcwd(), "files": sums})
        return
    if kind == "edit":
        log("mutations.log", {"at": now(), "host": HOST, "method": "RELEASE", "path": f"release edit {tag}",
                              "args": ARGS})
        return
    notes = option("--notes-file")
    log("mutations.log", {"at": now(), "host": HOST, "method": "RELEASE", "path": f"release create {tag}",
                          "args": ARGS, "cwd": os.getcwd(), "notes": open(notes).read() if notes else None})
    print(f"https://{HOST}/acme/pr-watch/releases/tag/{tag}")


# ---------- repo clone ----------

def clone():
    """gh repo clone <owner/name> <folder> [-- <git flags>]: a clone of the local bare remote of that repo."""
    if ARGS[1:2] != ["clone"] or len(ARGS) < 4:
        die(f"fake gh: unsupported repo call: {' '.join(ARGS)}", kind="repo")
    need_login()
    repo(ARGS[2])                                       # an unknown repo fails as on GitHub
    import subprocess
    remote = os.path.join(os.path.expanduser("~"), "remotes", ARGS[2] + ".git")
    if not os.path.isdir(remote):
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", remote], check=True)
    subprocess.run(["git", "clone", "-q", remote, ARGS[3]], check=True)


def slow():
    """FAKE_GH_SLOW: the tests' clock file moves on, written whole (the watcher reads it meanwhile), under the lock:
    the cards' read runs gh calls side by side, and each moves it on once (outside the lock, two that read the same
    time moved it on once, and one wrote over the other's .tmp)."""
    step, clock = os.environ.get("FAKE_GH_SLOW"), os.environ.get("PR_WATCH_NOW")
    if not (step and clock and os.path.isfile(clock)):
        return
    from datetime import datetime, timedelta
    with Locked():
        with open(clock) as source:
            moment = datetime.strptime(source.read().strip(), "%Y-%m-%dT%H:%M:%SZ") + timedelta(seconds=float(step))
        with open(clock + ".tmp", "w") as out:
            out.write(moment.strftime("%Y-%m-%dT%H:%M:%SZ"))
        os.replace(clock + ".tmp", clock)


def gate():
    """FAKE_GH_GATE: waits while the test holds the gate (its file is there); FAKE_GH_GATE_ON=<words>: only a call whose
    arguments contain them."""
    held, end = os.environ.get("FAKE_GH_GATE"), time.time() + 30
    if os.environ.get("FAKE_GH_GATE_ON", " ".join(ARGS)) not in " ".join(ARGS):
        return
    while held and os.path.exists(held) and time.time() < end:
        time.sleep(0.05)


def flaky():
    """fixtures/flaky.json: fails this call while its entry has tries left, counting one down. Returns a "landed"
    entry instead: main() does the call, then fails it."""
    path, words = os.path.join(FIX, "flaky.json"), " ".join(ARGS)
    with Locked():
        entries = load(path, [])
        entry = next((e for e in entries if e["match"] in words and e.get("times", 0) > 0), None)
        if entry is None:
            return
        entry["times"] -= 1
        save(path, entries)
    log("calls.log", {"args": ARGS, "host": HOST, "flaky": entry.get("error") or entry.get("stdout")})
    if entry.get("landed"):
        return entry
    if "stdout" in entry:                              # an answer that is not what was asked: bad JSON, exit 0
        sys.stdout.write(entry["stdout"])
        sys.exit(0)
    die(entry["error"])


def lag():
    """hosts.json "slow": this host answers after that many seconds."""
    seconds = host_state(HOST).get("slow")
    if seconds and ARGS[:1] != ["--version"]:
        time.sleep(float(seconds))


def hang():
    """hosts.json "hang": this host cannot be reached; the call waits, then times out."""
    seconds = host_state(HOST).get("hang")
    if seconds and ARGS[:1] != ["--version"]:
        time.sleep(float(seconds))
        die(f"Post \"https://api.{HOST}/graphql\": dial tcp 10.0.0.1:443: i/o timeout")


def main():
    if not os.path.isdir(ROOT):
        die(f"fake gh: no {ROOT}: run it through tests/sandbox.sh or tests/run.sh", 2)
    entry = {"at": now(), "args": ARGS, "host": HOST}
    if os.environ.get("FAKE_GH_PEEK"):
        entry["peek"] = load(os.environ["FAKE_GH_PEEK"])
    log("calls.log", entry)
    slow()
    gate()
    lost = flaky()
    hang()
    lag()
    if lost:                                           # done, its answer lost: the change stays, the caller sees an error
        with contextlib.redirect_stdout(io.StringIO()):
            try:
                answer()
            except SystemExit:
                pass
        die(lost["error"])
    return answer()


def answer():
    """The call itself, by its first word."""
    if not ARGS or ARGS[0] in ("--version", "version"):
        print("gh version 2.99.0-fake (2026-01-01)\nhttps://github.com/cli/cli/releases/tag/v2.99.0-fake")
        return
    if ARGS[0] == "auth":
        return auth()
    if ARGS[0] == "api":
        return api()
    if ARGS[0] == "pr":
        return pr()
    if ARGS[0] == "release":
        return release()
    if ARGS[:2] == ["run", "rerun"]:
        return rerun()
    if ARGS[:2] == ["run", "list"]:
        import rustreads                               # `prw`'s list of a head's failed runs
        return rustreads.failed_runs(option("-R"), option("--commit"))
    if ARGS[0] == "repo":
        return clone()
    die(f"fake gh: unsupported call: {' '.join(ARGS)}", kind="other")

