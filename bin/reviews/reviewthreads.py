"""The review threads the reviewer started on a PR, read from GitHub: what a mark keeps of them (watch-prs.py: who
resolved one since), and how many are open when a pass ends (the finished lock's "1 comment" or "nothing to fix")."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402

THREADS = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { id isResolved resolvedBy { login } path
        comments(first: 1) { totalCount nodes { author { login } } }
        latest: comments(last: 1) { nodes { author { login } createdAt body } } } } } } }"""

FIXED_IN = re.compile(r"\s*Fixed in\b")                 # the reviewer's close-out reply (pr-review skill): not an ask


def my_threads(repo, number):
    """The review threads the reviewer started on a PR, page by page: [{"id", "path", "resolved", "by"}];
    "by" is who resolved it (None while open), "own" that it was the reviewer; "replied" is when the reviewer last replied in it (None: never, or a "Fixed in" close-out)."""
    owner, name = repo["repo"].split("/")
    found, after = [], None
    for _ in range(30):
        page = github.gh(repo["host"], "api", "graphql", "-f", f"query={THREADS}", "-f", f"owner={owner}",
                          "-f", f"name={name}", "-F", f"number={number}",
                          *(["-f", f"after={after}"] if after else []))
        threads = page["data"]["repository"]["pullRequest"]["reviewThreads"]   # type: ignore[index]
        for thread in threads["nodes"]:
            first = (thread["comments"]["nodes"] or [{}])[0]
            last = ((thread.get("latest") or {}).get("nodes") or [{}])[0]
            replied = last.get("createdAt") if (last.get("author") or {}).get("login") == repo["me"] \
                and thread["comments"].get("totalCount", 1) > 1 and not FIXED_IN.match(last.get("body") or "") else None
            if (first.get("author") or {}).get("login") == repo["me"]:
                by = (thread.get("resolvedBy") or {}).get("login") or "someone"   # "someone": a deleted account
                found.append({"id": thread["id"], "path": thread["path"], "resolved": thread["isResolved"],
                              "by": by if thread["isResolved"] else None, "own": by == repo["me"],
                              "replied": replied})
        if not threads["pageInfo"]["hasNextPage"]:
            break
        after = threads["pageInfo"]["endCursor"]
    return found


def thread_marks(threads):
    """What a mark keeps of the reviewer's threads: how many are open, and which are resolved."""
    return {"open": sum(1 for thread in threads if not thread["resolved"]),
            "resolved": sorted(thread["id"] for thread in threads if thread["resolved"])}


def replies_since(threads, started):
    """How many of the reviewer's resolved threads got a reply of the reviewer's after `started` (the pass's start, in
    GitHub's stamp format): a reply there asks for an answer as an open thread does. A thread the reviewer resolved
    itself is its "Fixed in" close-out: not an ask."""
    return sum(1 for thread in threads if thread["resolved"] and not thread.get("own") and started
               and (thread.get("replied") or "") >= started)


def open_comments(repo, number):
    """How many of the reviewer's threads on the PR are open: the finished lock's "N comments" or "nothing to fix".
    None when GitHub does not answer: the lock leaves it out."""
    try:
        return thread_marks(my_threads(repo, number))["open"]
    except Exception:
        return None
