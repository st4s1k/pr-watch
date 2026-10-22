"""What the teammates' comments tests share (the tests beside it, and tests/test_teammerge.py): GitHub's answers as
the kit gives them, and the steps of a test: the check, its read, the card, the posts, your session's word."""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from core import files  # noqa: E402
from teamcomments import api, fresh, post, read  # noqa: E402

NOW = "2026-10-07T16:00:00Z"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
READ = ("api", "graphql")
FRESH = READ + ("-f", "query=" + fresh.QUERY)          # one thread read again just before a post
PAGE = READ + ("-f", "query=" + read.QUERY)            # a PR's threads after its first 100
WRITE = READ + ("-f", "query=" + post.REPLY)           # a post
TALK = ("api", "-X", "POST", "repos/acme/api/issues/12/comments")   # a post in the PR's conversation
NOTE = "Small comment, it was this way before, just without the wait for the event."   # an approval's note


def said(number, by, text, name=None):
    author = dict({"login": by}, **({"name": name} if name else {}))   # name: the GitHub name, when they set one
    return {"databaseId": number, "url": f"https://github.com/acme/api/pull/12#discussion_r{number}",
            "createdAt": "2026-10-07T14:05:00Z", "body": text, "author": author}


def thread(id_, *comments, resolved=False, outdated=False, path="src/db.py", line=42):
    return {"id": id_, "isResolved": resolved, "isOutdated": outdated, "path": path, "line": line,
            "originalLine": line, "comments": {"nodes": list(comments)}}


def talk(number, by, text, at="2026-10-07T14:05:00Z", kind="User"):
    """A comment in the PR's conversation (GitHub's issue comment), as the read gives it."""
    return {"id": f"IC_{number}", "databaseId": number, "createdAt": at, "body": text,
            "url": f"https://github.com/acme/api/pull/12#issuecomment-{number}",
            "author": {"login": by, "__typename": kind}}


def review(number, by, state, text, at="2026-10-07T14:06:00Z"):
    """A review with its own text, as the read gives it."""
    return {"id": f"PRR_{number}", "databaseId": number, "state": state, "body": text, "submittedAt": at,
            "createdAt": at, "url": f"https://github.com/acme/api/pull/12#pullrequestreview-{number}",
            "author": {"login": by, "__typename": "User"}}


def pr(*threads, reviews=(), comments=()):
    """GitHub's answer to the read of PR #12: its review threads, its reviews ((login, state) or review()) and the
    comments in its conversation (talk()); under the batch's alias (pr12) and as one PR's read of its next pages."""
    node = {"reviews": {"nodes": [one if isinstance(one, dict) else {"state": one[1], "author": {"login": one[0]}}
                                  for one in reviews]},
            "comments": {"nodes": list(comments)},
            "reviewThreads": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": list(threads)}}
    return {"data": {"repository": {"pullRequest": node, "pr12": node}}}


def prs(numbers, *threads):
    """GitHub's answer to the batch read of these PRs, each with these threads."""
    node = pr(*threads)["data"]["repository"]["pullRequest"]
    return {"data": {"repository": {f"pr{number}": node for number in numbers}}}


def read_before(kit, **shape):
    """PR #12 as an earlier check read it, at the updated time the cards still say (Fixture.cards()): nothing open,
    no change request, and `shape` as that read gave it (none by a release before the mark)."""
    files.write_json(read.path(kit.state_dir), {"api#12": dict({
        "updatedAt": "2026-10-07T15:00:00Z", "readAt": "2026-10-07T15:02:00Z", "changesRequested": [], "threads": []},
        **shape)})


def on_github(kit, *threads):
    """GitHub's answer to the read of one thread just before a post (fresh.py), for each of these threads."""
    for one in threads:
        kit.github.answers[FRESH + ("-f", f"thread={one['id']}")] = {"data": {"node": one}}


def no_line_on_github(kit, said_now, *conversation, reviews=()):
    """GitHub's answer to the read of one comment in the conversation (talk()) or one review (review()) just before a
    post (fresh.py), with the PR's conversation and its reviews now."""
    kind = "PullRequestReview" if "state" in said_now else "IssueComment"
    node = dict(said_now, __typename=kind, **{fresh.ON[kind]: {"comments": {"nodes": list(conversation)},
                                                               "reviews": {"nodes": list(reviews)}}})
    kit.github.answers[FRESH + ("-f", f"thread={said_now['id']}")] = {"data": {"node": node}}


class Fixture:
    """The steps of a test, for a TestCase."""

    def kit(self, answer):
        kit = Kit(at=NOW, config={"repos": REPOS, "me": "me"}, answers={READ: answer}).plug(api)
        self.addCleanup(kit.close)
        return kit

    def cards(self, kit, updated="2026-10-07T15:00:00Z", error=None, mine=12):
        """The cards the check read: one PR of yours, #12 (or the numbers `mine` lists), with its updated time."""
        numbers = mine if isinstance(mine, (list, range)) else [mine] if mine else []
        with open(os.path.join(kit.state_dir, "dashboard-cards.json"), "w") as out:
            json.dump({"repos": {"api": {"name": "api", "error": error, "stale": False,
                                         "mine": [{"number": one, "updatedAt": updated} for one in numbers]}}}, out)

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())

    def reads(self, kit):
        return [words for _, words, _ in kit.github.calls if words[:2] == READ]

    def card(self, kit):
        return api.card(kit.state_dir, "api", 12)

    def writes(self, kit):
        """The posts sent to GitHub: the call's words."""
        return [words for _, words, _ in kit.github.calls if words[:4] == WRITE]

    def said_by_session(self, kit, thread_id, state, why="because", reply="", head="h1", at=NOW):
        """Your session's word on a thread, having seen every comment of it the check read."""
        seen = api.newest(next(one for one in api.found(kit.state_dir)["api#12"]["threads"] if one["id"] == thread_id))
        api.say(kit.state_dir, "api#12", thread_id, state, why, reply, at, head=head, seen=seen)
