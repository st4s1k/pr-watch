"""Post on a teammate's comment on its My PRs card: the reply your session drafted (said.py), posted on GitHub in your
name as a reply in the comment's thread (a comment on no line: in the PR's conversation, conversation.py), as drafted
and once (claimed under said.json's lock before the call). In the conversation the reply starts with the comment's
quote, unless the draft names it already (named.reply_to()): a reply there answers only the comment it names. One
write, never tried again once it reached GitHub (core/github.py). A call that never reached GitHub, or that GitHub
refused, gives the draft back for another Post; one that may have landed (it timed out after it was sent) keeps it
posted, so a second click never posts it twice, until the next read shows whether it landed (said.landed(): not
there, Post comes back). A draft keeps Post only until a reply of yours shows in the thread on GitHub, or the thread
is resolved there: then nothing is posted. The thread is read again from GitHub just before the write (fresh.py): the
check's read may be minutes old, and nothing goes when a reply of yours came after the comments your session's word
saw, or a teammate's comment did (it waits for a new word). Nothing is posted without your click, except, with
Auto-push on, the reply to a comment the push your session was told to make fixed, and with Post every reply on a "not
changed" reply too: your session posts it by this same path (bin/postreplies.py). With that switch on, a "not changed"
reply posted holds Merge until its author reads it (readback.py). pr-watch never resolves the thread."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, github, log  # noqa: E402
from teamcomments import fresh, named, read, readback, said  # noqa: E402

REPLY = """mutation($thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { comment { url } } }"""
TIMEOUT = 30                                           # s: a click waits for it


def write(host, repo, key, thread, body):
    """The reply on GitHub: in the review thread, or for a comment on no line in the PR's conversation, naming it.
    Raises what gh raised."""
    body = named.reply_to(thread, body)
    if thread.get("kind"):
        number = key.rsplit("#", 1)[1]
        host.github.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
                       "-f", f"body={body}", timeout=TIMEOUT)
    else:
        host.github.gh(repo["host"], "api", "graphql", "-f", f"query={REPLY}", "-f", f"thread={thread['id']}",
                       "-f", f"body={body}", timeout=TIMEOUT)


def sent(text):
    """True when a failed call may have reached GitHub and landed: a network failure after it was sent (a timeout), not
    one that never left (github.NEVER_SENT) nor GitHub's refusal (an HTTP 4xx, a GraphQL error)."""
    return github.transient(text) and not github.NEVER_SENT.search(text)


def nothing(key, thread, why):
    """Post's answer when nothing is posted on `thread`, and why."""
    return 409, {"ok": False, "message": f"{key}: nothing to post on {read.label(thread)}: {why}"}


def post(host, state_dir, key, thread, by="your Post"):
    """(status, answer) for Post on `thread` (as read) of the PR `key`, "<repo>#<number>": {"ok", "message"}. by: who
    posted it, for actions.log."""
    config = host.config()
    repo = fresh.repo_of(config, key)
    if not repo:
        return 404, {"ok": False, "message": f"{key}: its repo is no longer watched"}
    why = fresh.why_not(thread)
    if why:
        return nothing(key, thread, why)
    word = said.claim(state_dir, key, thread["id"], host.clock().strftime(clock.STAMP), readback.holds(config))
    if not word:
        return nothing(key, thread, "no reply drafted, or it is posted already")
    try:
        why = fresh.refused(host, state_dir, repo, key, thread["id"], int(word.get("seen") or 0))
    except Exception as failure:
        said.unclaim(state_dir, key, thread["id"])
        return 502, {"ok": False, "message": f"Not posted: the thread was not read again on GitHub first: "
                                             f"{log.one_line(failure, 200)}"}
    if why:
        said.unclaim(state_dir, key, thread["id"])
        host.log(state_dir, f"{key}: your reply to {thread.get('by')}'s comment {read.where_is(thread)} not posted "
                            f"({by}): {why}")
        return nothing(key, thread, why)
    draft = word["reply"]
    try:
        write(host, repo, key, thread, draft)
    except Exception as failure:
        text = log.one_line(failure, 200)
        if not sent(text):
            said.unclaim(state_dir, key, thread["id"])
            return 502, {"ok": False, "message": f"Not posted: {text}"}
        said.unclaim(state_dir, key, thread["id"], unsure=True)
        return 504, {"ok": False, "message": f"Maybe posted: {text}. It is not posted again; the next read shows "
                                             "whether it landed, and Post comes back if it did not"}
    host.log(state_dir, f"{key}: your reply to {thread.get('by')}'s comment {read.where_is(thread)} posted on GitHub "
                        f"by {by}: {log.one_line(draft, 160)}")
    return 200, {"ok": True, "message": f"{key}: your reply to {thread.get('by')} is posted on GitHub"}
