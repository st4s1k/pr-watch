"""A repo's per-PR reads in one GraphQL query: each PR's reviews, conversation and checks, CHECKS_AT_ONCE PRs to a query
and the queries side by side, where each PR was three reads of its own (bin/watch-prs.py, the look). What it gives is
the shape the REST reads gave, so the rest of the code does not know the difference: reviews() and comments() turn one
PR's node into it. None when the node does not hold it all (more than 100 reviews or comments, no node): the caller
then reads that PR as before. Not in it: the review threads (read where a mark needs them, bin/resolvedby.py) and each
review's inline comments (asked only for a bare approval): a connection under each of 100 reviews or threads makes a
query cost a hundred times more of GitHub's GraphQL limit, which every check spends."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cardread  # noqa: E402
from core import sidebyside  # noqa: E402

AT_ONCE = 3                                            # queries side by side: ten PRs each
MORE = """ headRefOid reviews(last: 100) { pageInfo { hasPreviousPage } nodes { databaseId state body submittedAt
        author { __typename login } commit { oid } } }
      comments(last: 100) { pageInfo { hasPreviousPage } nodes { author { __typename login } createdAt } }"""   # a PR's part
                                                       # of the query, after its checks; headRefOid: the head they are of


def part(number):
    """One PR's part of the query: its checks (cardread.PR_CHECKS, which ends with the PR's closing brace) and MORE."""
    return cardread.PR_CHECKS.format(n=number).rstrip()[:-1] + MORE + " }\n"


def query(numbers):
    return cardread.CHECKS % "".join(part(number) for number in numbers)


def read(repo, numbers):
    """{PR number: its node} for these PRs of a repo; raises when GitHub does not answer."""
    owner, name = repo["repo"].split("/")

    def ask(some):
        found = cardread.gh(repo["host"], "api", "graphql", "-f", f"query={query(some)}", "-f", f"owner={owner}",
                            "-f", f"name={name}")
        prs = ((found or {}).get("data") or {}).get("repository") or {}
        return {number: prs[f"pr{number}"] for number in some if prs.get(f"pr{number}")}
    chunks = [numbers[at:at + cardread.CHECKS_AT_ONCE] for at in range(0, len(numbers), cardread.CHECKS_AT_ONCE)]
    return {number: node for chunk in sidebyside.answers(ask, chunks, AT_ONCE) for number, node in chunk.items()}


def login(person):
    """Who wrote it as REST names them: a deleted account "ghost", an app with its "[bot]"."""
    login = (person or {}).get("login") or "ghost"
    return f"{login}[bot]" if (person or {}).get("__typename") == "Bot" else login


def reviews(node):
    """The PR's reviews as REST lists them (id, user, state, body, submitted_at, commit_id), oldest first; None when the
    node has none or lacks some."""
    page = (node or {}).get("reviews")
    if not page or page["pageInfo"]["hasPreviousPage"]:
        return None
    return [{"id": r["databaseId"], "user": {"login": login(r.get("author"))}, "state": r["state"],
             "body": r.get("body") or "", "submitted_at": r.get("submittedAt"),
             "commit_id": (r.get("commit") or {}).get("oid")} for r in page["nodes"]]


def comments(node):
    """The PR's conversation comments as REST lists them (user, created_at); None when the node lacks some."""
    page = (node or {}).get("comments")
    if not page or page["pageInfo"]["hasPreviousPage"]:
        return None
    return [{"user": {"login": login(c.get("author"))}, "created_at": c["createdAt"]} for c in page["nodes"]]


def checks(batch):
    """{PR number: its part of cardread.checks_of's answer, with the head it is of} from read()'s nodes."""
    return {number: {"commits": node["commits"], "headRefOid": node.get("headRefOid")}
            for number, node in batch.items() if node.get("commits")}
