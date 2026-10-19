"""Ask for reviewers (My tickets' flow, bin/tickets/reviewers.py; Settings › Automation): when
GitHub requested nobody but bots on PR Watch's session's PR (no code owners) and no person reviewed it yet, one person
who reviewed the repo's PRs merged in the last 30 days is requested, in turn by login, so the next PR asks the next
one. Never a bot (GitHub's Bot type, or a login ending "[bot]"), never you, never a PR's author on their own PR.
One GitHub refuses (no collaborator, gone) is passed: the next in turn is asked."""
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from reviewask import record, request  # noqa: E402

DAYS = 30                                              # the merged PRs whose reviewers take turns
SEARCH = ("query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { "
          "author { login } reviews(last: 30) { nodes { author { __typename login } } } } } } }")
PR = ("query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { "
      "pullRequest(number: $number) { reviewRequests(first: 20) { nodes { requestedReviewer { __typename "
      "... on User { login } ... on Bot { login } ... on Team { slug } } } } "
      "latestReviews(first: 30) { nodes { author { __typename login } } } } } }")


def person(node, me):
    """True for a review by a person who is not you."""
    login = ((node or {}).get("author") or {}).get("login")
    return bool(login) and not teamcomments.bot(node) and not teamcomments.same_login(login, me)


def reviewers(host, repo, since):
    """The people who reviewed the repo's PRs merged since `since` (a date), sorted by login: you, bots and each PR's
    author on their own PR (a reply in a thread is a review on GitHub) left out."""
    found = host.github.gh(repo["host"], "api", "graphql", "-f", f"query={SEARCH}",
                           "-f", f"q=repo:{repo['repo']} is:pr is:merged merged:>={since}")
    nodes = (((found or {}).get("data") or {}).get("search") or {}).get("nodes") or []
    logins = {review["author"]["login"] for pr in nodes for review in (pr.get("reviews") or {}).get("nodes") or []
              if person(review, repo.get("me")) and person(review, (pr.get("author") or {}).get("login"))}
    return sorted(logins, key=str.lower)


def in_turn(logins, last):
    """The logins in the order they take turns: the first after `last` (by login, case ignored), round again."""
    at = next((index for index, login in enumerate(logins) if login.lower() > last.lower()), 0)
    return logins[at:] + logins[:at]


def asked_already(pr, me):
    """True when GitHub requested someone other than a bot (code owners, a team) or a person reviewed it already."""
    requested = [(node.get("requestedReviewer") or {}) for node in (pr.get("reviewRequests") or {}).get("nodes") or []]
    reviews = (pr.get("latestReviews") or {}).get("nodes") or []
    people = [one for one in requested if one.get("__typename") != "Bot"
              and not str(one.get("login") or "").endswith("[bot]")]
    return bool(people) or any(person(review, me) for review in reviews)


def ask(host, config, repo, number):
    """At the check after the PR is first seen: [the login asked], or [] when GitHub requested someone, someone reviewed, or nobody is left to ask.
    No answer from GitHub raises; the turn moves past each one asked or refused."""
    owner, name = repo["repo"].split("/", 1)
    found = host.github.gh(repo["host"], "api", "graphql", "-f", f"query={PR}", "-f", f"owner={owner}",
                           "-f", f"name={name}", "-F", f"number={number}")
    pr = (((found or {}).get("data") or {}).get("repository") or {}).get("pullRequest") or {}
    if asked_already(pr, repo.get("me")):
        return []
    since = (host.clock() - timedelta(days=DAYS)).strftime("%Y-%m-%d")
    state_dir = config["state_dir"]
    for login in in_turn(reviewers(host, repo, since), record.last_asked(state_dir, repo["name"])):
        asked = request.review(host, repo, number, login)
        record.turn_taken(state_dir, repo["name"], login, host.clock().strftime(clock.STAMP))
        if asked:
            return [login]
    return []
