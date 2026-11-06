"""The reads Rust's check makes of a repo, answered from the fixtures the old app's tests use (fakegh.py), so one
fixture folder feeds the old app and `prw` alike (the parity run, rust/prw/tests/testsuite/parity_both.rs):
  gh api repos/<o>/<n>/pulls?state=open&per_page=100 --paginate --jq .[].number   the open PRs' numbers, one a line
  gh api repos/<o>/<n>/pulls/<N> --jq <...>                      one PR as REST shapes it (rest_pull)
  gh api graphql -f query=<refs(refPrefix: "refs/heads/") ...>  the repo's branches: its PRs' (`$key` narrows to the ones naming it)
  gh api graphql -f query=<defaultBranchRef and pr<N>: pullRequest(number: N) ...>  the PRs' nodes (query.rs)
A PR's optional fixture keys on top of the old ones: "headRefName", "body", "mergeStateStatus". Its "reviewRequests" are
the old app's own: gh's objects, {"login": ...}.
"""
import fakegh

THREADS = 100


def open_numbers(full):
    """The numbers of the repo's open PRs, one a line: every PR of the fixture's "prs" is open."""
    for pr in fakegh.repo(full).get("prs", []):
        print(pr["number"])


def failed_runs(full, head):
    """gh run list -R <repo> --commit <sha> --status failure --json databaseId --jq .[].databaseId: the ids of the head's
    failed runs, the number the run's address ends in (the old app reads the same id from the check's address)."""
    runs = fakegh.repo(full).get("runs", {}).get(head, [])
    for run in runs:
        if run.get("conclusion") == "failure":
            print(run["html_url"].rsplit("/", 1)[-1])


def person(login, name=None, bot=False):
    return {"login": login, "name": name, "__typename": "Bot" if bot else "User"}


def known_name(login):
    """The name GraphQL gives an author: the one the host's "users" of hosts.json has (what the old app reads by REST)."""
    return fakegh.host_state(fakegh.HOST).get("users", {}).get(login, {}).get("name")


def review(full, number, item):
    who = person(item["user"]["login"], bot=bool(item.get("bot")))
    return {"id": fakegh.node_of(item), "url": f"https://{fakegh.HOST}/{full}/pull/{number}#pullrequestreview-{item['id']}",
            "state": item["state"], "body": item.get("body", ""), "submittedAt": item.get("submitted_at"),
            "createdAt": item.get("submitted_at"), "author": who, "commit": {"oid": item.get("commit_id")}}


def comment(full, number, item):
    return {"id": fakegh.comment_node(item), "url": f"https://{fakegh.HOST}/{full}/pull/{number}#issuecomment-{item.get('id')}",
            "createdAt": item.get("created_at"), "body": item.get("body", ""), "isMinimized": bool(item.get("minimized")),
            "author": person(item["user"]["login"], bot=bool(item.get("bot")))}


def thread(item):
    """A review thread as Rust reads it: its first comment and its last three; the fixture's nodes lack `last`."""
    seen = item.get("comments", {}).get("nodes", [])
    plain = [dict({"author": {"login": c.get("author", {}).get("login", "")}, "body": "", "url": "", "createdAt": ""}, **c)
             for c in seen]
    return {"isOutdated": False, "line": None, "resolvedBy": None, **item,
            "comments": {"nodes": plain[:1]}, "last": {"nodes": plain[-3:]}}


def branches(fields, expr):
    """The repo's branches, as its open PRs' heads (the fixture's "headRefName", else `pr<number>`); with a `$key` only
    the ones that name it, in any case."""
    data = fakegh.repo(f"{fields.get('owner')}/{fields.get('name')}")
    names = [pr.get("headRefName") or f"pr{pr['number']}" for pr in data.get("prs", [])]
    key = fields.get("key", "").lower()
    found = [{"name": name} for name in names if key in name.lower()]
    refs = {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": found}
    return fakegh.emit({"data": {"repository": {"refs": refs}}}, expr)


def rest_pull(pr):
    """GET repos/<o>/<n>/pulls/<N> as the REST API shapes it: the state in lower case, the head's sha, the author's login,
    the base branch (the fixture's PRs are shaped as gh's CLI says them)."""
    author = pr["author"]["login"] if isinstance(pr["author"], dict) else pr["author"]
    return {"number": pr["number"], "state": pr["state"].lower(), "head": {"sha": pr["headRefOid"]},
            "user": {"login": author}, "base": {"ref": pr["baseRefName"]}, "title": pr.get("title", "")}


def node(data, full, number):
    pr = fakegh.pr_object(data, full, number)
    key = str(number)
    mergeable = pr.get("mergeable", "MERGEABLE")
    branch = pr.get("headRefName") or f"pr-{number}"
    return dict({
        "number": number, "title": pr.get("title", ""), "body": pr.get("body", ""), "headRefName": branch,
        "baseRefName": pr["baseRefName"], "headRefOid": pr.get("headRefOid", ""), "isDraft": pr["isDraft"],
        "merged": False, "mergedBy": None, "isCrossRepository": False, "headRef": {"name": branch}, "closed": False,
        "mergeable": mergeable, "mergeStateStatus": pr.get("mergeStateStatus", "DIRTY" if mergeable == "CONFLICTING" else "CLEAN"),
        "additions": pr["additions"], "deletions": pr["deletions"],
        "author": person(pr["author"]["login"], pr["author"].get("name") or known_name(pr["author"]["login"])),
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": asked["login"]}} for asked in pr.get("reviewRequests", [])]},
        "comments": {"nodes": [comment(full, number, c) for c in data.get("issue_comments", {}).get(key, [])[-100:]]},
        "reviews": {"nodes": [review(full, number, r) for r in data.get("reviews", {}).get(key, [])[-100:]]},
        "reviewThreads": {"nodes": [thread(t) for t in data.get("review_threads", {}).get(key, [])[:THREADS]]},
    }, **fakegh.head_checks(data, full, number))


def batch(fields, expr):
    """The query for several PRs of a repo, each under its alias; a PR that is not there fails the whole query."""
    full = f"{fields.get('owner')}/{fields.get('name')}"
    data = fakegh.repo(full)
    if data.get("graphql_error"):
        fakegh.die(data["graphql_error"])
    found = {"defaultBranchRef": {"name": data.get("default_branch", "main")}}
    for alias, number in fakegh.ALIAS.findall(fields.get("query", "")):
        found[alias] = node(data, full, int(number))
    return fakegh.emit({"data": {"repository": found}}, expr)
