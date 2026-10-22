"""A teammate's say on a PR of yours that is on no line: a comment in its conversation (GitHub's issue comment), and
a review's own text. Each is a thread of read.py's shape of its own, its "kind" saying where it is, so the card, the
status menu, your session's word, Post and Auto-fix take it as a line comment:

    {"id" (GitHub's node id of the comment or the review), "kind": "conversation" | "review", "path": None,
     "line": None, "outdated": False, "url", "by", "answered" (a comment of yours in the conversation answers it),
     "resolved": False (GitHub cannot resolve one: Done or Not relevant on the card closes it here),
     "comments": [it, in authors.comment()'s shape, its text whole, then each comment of yours that answers it],
     "approved" (a review's alone: it approves the PR)}

Left out: yours, a bot's, one hidden on GitHub, PR Watch's own posts (core.reviewbody.is_own(): its triage notes, the
failing checks' and conflicts' comments, a rebase's comment, a pass's verdict, review locks, the old guard's holds), a
review pending or dismissed, and a review's text of FEW words or less ("check comments", "LGTM"; an approval's thanks
run longer: "Looks good to me, thanks!"). A comment of yours counts as a reply only when it is no post of PR Watch's
own: a rebase's comment answers nobody. It answers only the say it names (named.py): its quote, its link or its
author's @login; one that names none answers only the latest say before it. Its label is "c" and the comment's or the
review's GitHub id (read.label()), as a thread's is."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import reviewbody  # noqa: E402
from teamcomments import authors, named  # noqa: E402

KINDS = {"conversation": "in the conversation", "review": "in a review"}   # where one is, as the card says it
FEW = {"COMMENTED": 4, "CHANGES_REQUESTED": 4, "APPROVED": 8}   # by a submitted review's state: its text this short
TEXT = 20000                                           # characters kept: its text whole (GitHub keeps 65536 at most)
AUTHOR = "author { login __typename ... on User { name } }"
COMMENT = "id databaseId url createdAt body isMinimized " + AUTHOR      # a conversation comment's fields
REVIEW = "id databaseId url state body submittedAt createdAt " + AUTHOR  # a review's fields
COMMENTS = "comments(last: 100) { nodes { " + COMMENT + " } }"          # the PR's conversation, newest 100
REVIEWS = "reviews(last: 100) { nodes { " + REVIEW + " } }"              # the PR's reviews, newest 100


def nodes(node, field):
    return [one for one in (((node or {}).get(field) or {}).get("nodes") or []) if one]


def by_a_teammate(node, me):
    """True for a teammate's say: not yours, no bot's, no post of PR Watch's own."""
    return not (authors.same(authors.login_of(node), me) or authors.bot(node) or reviewbody.is_own(node))


def replies(conversation, me):
    """The comments of yours in the conversation, PR Watch's own posts aside, each in authors.comment()'s shape."""
    return [authors.comment(one, me) for one in conversation
            if authors.same(authors.login_of(one), me) and not reviewbody.is_own(one)]


def shown(node, kind, at, me):
    said = dict(authors.comment(node, me, TEXT), at=at)
    return {"id": node.get("id"), "kind": kind, "path": None, "line": None, "outdated": False,
            "url": node.get("url"), "by": said["by"], "name": said["name"], "answered": False, "resolved": False, "comments": [said]}


def of_comment(node, me):
    """A conversation comment as its thread, or None: not a teammate's, or hidden on GitHub."""
    if node.get("isMinimized") or not by_a_teammate(node, me):
        return None
    return shown(node, "conversation", node.get("createdAt"), me)


def of_review(node, me):
    """A review's own text as its thread, or None: not a teammate's, pending or dismissed, or FEW words or less."""
    few = FEW.get(node.get("state"))
    if few is None or not by_a_teammate(node, me) or len(str(node.get("body") or "").split()) <= few:
        return None
    return dict(shown(node, "review", node.get("submittedAt") or node.get("createdAt"), me),
                approved=node.get("state") == "APPROVED")


TYPES = {"IssueComment": of_comment, "PullRequestReview": of_review}   # GitHub's node types read again (fresh.py)


def says(pull, me):
    """[thread] of each teammate's say in the PR (pull: its pullRequest node, with its comments and reviews), no reply
    under any yet."""
    found = [of_comment(one, me) for one in nodes(pull, "comments")] \
        + [of_review(one, me) for one in nodes(pull, "reviews")]
    return [one for one in found if one]


def answered(found, pull, me):
    """The threads `found` with each comment of yours in the PR's conversation under the says it answers
    (named.answers()), in their order."""
    to = [(reply, named.answers(reply, found)) for reply in replies(nodes(pull, "comments"), me)]

    def under(one):
        after = [reply for reply, ids in to if one["id"] in ids]
        return dict(one, answered=bool(after), comments=one["comments"] + after)
    return [under(one) for one in found]


def threads(pull, me):
    """[thread] of the PR (pull: the read's pullRequest node, with its comments and reviews), oldest first."""
    return sorted(answered(says(pull, me), pull, me), key=lambda one: str(one["comments"][0]["at"] or ""))


def again(node, pull, me):
    """One comment or review read again on its own (fresh.py: its node, and its PR with its conversation and its
    reviews) as its thread; None when it is no longer a teammate's say."""
    own = TYPES[node["__typename"]](node, me)
    if not own:
        return None
    return answered([own] + [one for one in says(pull, me) if one["id"] != own["id"]], pull, me)[0]
