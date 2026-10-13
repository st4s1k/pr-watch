"""A teammate's thread read again from GitHub just before a reply goes to it (post.py), and before your session is
told to post its replies (bin/pushseen.py). The check's read may be minutes old, and your session replies on GitHub
by its own rules, so a reply of yours may be there already: then nothing is posted. One GraphQL read of the thread (a
comment on no line: of it and the PR's conversation and reviews, conversation.py); when it gives a reason to post
nothing, the thread read replaces the one read before (read.keep()), so the card shows it at once."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import conversation, read, said  # noqa: E402

# each type's name for its PR, its conversation and its reviews in it (which say a reply of yours answers: named.py):
# GitHub has one pullRequest nullable, the other not, and one name for both would not merge
ON = {"IssueComment": "commentOn", "PullRequestReview": "reviewOn"}
AFTER = {kind: f" {name}: pullRequest {{ {conversation.COMMENTS} {conversation.REVIEWS} }}"
         for kind, name in ON.items()}
QUERY = """query($thread: ID!) { node(id: $thread) { __typename
  ... on PullRequestReviewThread { """ + read.THREAD + """ }
  ... on IssueComment { """ + conversation.COMMENT + AFTER["IssueComment"] + """ }
  ... on PullRequestReview { """ + conversation.REVIEW + AFTER["PullRequestReview"] + """ } } }"""
NO_NODE = re.compile(r"Could not resolve to a node")   # GitHub's answer for a thread deleted there
GONE = "it is no longer on GitHub"


def repo_of(config, key):
    """The watched repo of the PR `key`, "<repo>#<number>" (its "host" and "me"), or None."""
    name = key.rsplit("#", 1)[0]
    return next((entry for entry in config.get("repos") or [] if entry["name"] == name), None)


def why_not(thread, seen=None):
    """Why nothing is to be posted on the thread (as read), or None. seen: the newest teammate's comment the
    session's word saw (said.py); a reply of yours after it is there already, and a teammate's comment after it
    means the word no longer holds."""
    if not thread:
        return GONE
    if not read.unresolved(thread):
        return "it is resolved on GitHub"
    comments = thread.get("comments") or []
    if thread.get("answered") or (seen is not None and any(one.get("mine") and int(one.get("id") or 0) > seen
                                                           for one in comments)):
        return "a reply of yours is there already"
    if seen is not None and read.newest(thread) > seen:
        return f"{comments[-1].get('by')} commented after your session's word, so it waits for a new one"
    return None


def thread(host, repo, thread_id):
    """The thread as GitHub has it now, in read.thread()'s shape; None when GitHub has it no longer. Raises what gh
    raised."""
    try:
        found = host.github.gh(repo["host"], "api", "graphql", "-f", f"query={QUERY}", "-f", f"thread={thread_id}",
                               timeout=read.TIMEOUT)
    except Exception as failure:
        if NO_NODE.search(str(failure)):
            return None
        raise
    node = ((found or {}).get("data") or {}).get("node")
    if not node:
        return None
    kind = node.get("__typename")
    return conversation.again(node, node.get(ON[kind]), repo["me"]) if kind in ON else read.thread(node, repo["me"])


def refused(host, state_dir, repo, key, thread_id, seen):
    """Why nothing is to be posted on the thread as GitHub has it now (why_not()), or None; a thread with a reason is
    kept so in read.json. Raises what gh raised."""
    on_github = thread(host, repo, thread_id)
    why = why_not(on_github, seen)
    if why and on_github:
        read.keep(state_dir, key, on_github)
    return why


def unanswered(host, state_dir, config, key, threads):
    """Of these threads (as read) of the PR `key`, the ones GitHub still has open with no reply of yours since your
    session's word, each read now (refused()). A read that fails keeps its thread: post.py reads it again before it
    posts."""
    repo, words, still = repo_of(config, key), said.of(state_dir).get(key) or {}, []
    for one in threads:
        seen = int((words.get(one["id"]) or {}).get("seen") or 0)
        try:
            why = refused(host, state_dir, repo, key, one["id"], seen) if repo else why_not(one)
        except Exception:                                 # out of reach: the post's own read decides
            why = None
        if not why:
            still.append(one)
    return still
