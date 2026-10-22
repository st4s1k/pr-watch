"""The review threads the reviewer started on a PR, read from GitHub: what a mark keeps of them (watch-prs.py: who
resolved one since), and how many are open when a pass ends (the finished lock's "1 comment" or "nothing to fix")."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402

THREADS = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { id isResolved resolvedBy { login } path comments(first: 1) { nodes { author { login } } } } } } } }"""


def my_threads(repo, number):
    """The review threads the reviewer started on a PR, page by page: [{"id", "path", "resolved", "by"}];
    "by" is who resolved it (None while open)."""
    owner, name = repo["repo"].split("/")
    found, after = [], None
    for _ in range(30):
        page = github.gh(repo["host"], "api", "graphql", "-f", f"query={THREADS}", "-f", f"owner={owner}",
                          "-f", f"name={name}", "-F", f"number={number}",
                          *(["-f", f"after={after}"] if after else []))
        threads = page["data"]["repository"]["pullRequest"]["reviewThreads"]   # type: ignore[index]
        for thread in threads["nodes"]:
            first = (thread["comments"]["nodes"] or [{}])[0]
            if (first.get("author") or {}).get("login") == repo["me"]:
                by = (thread.get("resolvedBy") or {}).get("login") or "someone"   # "someone": a deleted account
                found.append({"id": thread["id"], "path": thread["path"], "resolved": thread["isResolved"],
                              "by": by if thread["isResolved"] else None})
        if not threads["pageInfo"]["hasNextPage"]:
            break
        after = threads["pageInfo"]["endCursor"]
    return found


def thread_marks(threads):
    """What a mark keeps of the reviewer's threads: how many are open, and which are resolved."""
    return {"open": sum(1 for thread in threads if not thread["resolved"]),
            "resolved": sorted(thread["id"] for thread in threads if thread["resolved"])}


def open_comments(repo, number):
    """How many of the reviewer's threads on the PR are open: the finished lock's "N comments" or "nothing to fix".
    None when GitHub does not answer: the lock leaves it out."""
    try:
        return thread_marks(my_threads(repo, number))["open"]
    except Exception:
        return None
