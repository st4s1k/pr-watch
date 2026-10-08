"""What Auto-push says: what pr-watch tells your session once everything is settled (push the fixes your own way),
what it tells it once that push is seen (post the replies of the comments it fixed), what the old command says now,
and the card's line under the findings ("pushed 4a1b2c3 · fixes f1, f3", or why your session was not told)."""

OFFER = ("Everything on this PR is settled, and the review read your local work. Nothing is open. Push the fixes "
         "once the repo's tests you ran for them pass (run them again if anything changed since). Push them the way "
         "you push in this repo: your own rules for the commit, the push and any PR comment. What they fix:\n{fixes}\n"
         "pr-watch checks the push. It counts as reviewed when its change over the head reviewed is the change the "
         "review read, also when folded into the PR's commit and force-pushed. Any other change is reviewed again.")
REPLIES = ("pr-watch saw your push {sha}: it is the change the review read, and it fixes {ids}. Now post the replies "
           "you drafted to {labels}, with one command: {command}. Each one goes up once, in your user's name. Never "
           "resolve a thread.")
GONE = ("{repo} #{pr}: pr-watch no longer commits or pushes. Push the settled fixes the way you push in this repo; "
        "pr-watch checks the push.")
WORDS = 72                                             # a fix's few words in the message, at most
READY = "all agreed · your session pushes it"          # the card's first line, instead of "ready to push"


def few(text):
    """A fix's few words: its first line, cut at WORDS characters."""
    line = (str(text or "").strip().splitlines() or [""])[0].strip()
    return line if len(line) <= WORDS else line[:WORDS - 1].rstrip() + "…"


def offer(fixes):
    """The words to your session once everything is settled. fixes: [(id, its words)]."""
    return OFFER.format(fixes="\n".join(f"- {one}: {few(words)}" for one, words in fixes))


def replies(sha, ids, labels, command):
    """The words to your session once its push is seen: post the replies drafted to `labels`."""
    return REPLIES.format(sha=sha[:7], ids=", ".join(ids), labels=", ".join(labels), command=command)


def gone(repo_name, number):
    """What `push-fixes` says now: it writes nothing."""
    return GONE.format(repo=repo_name, pr=int(number))


def pushed(entry):
    return f"pushed {entry['sha'][:7]} · fixes {', '.join(entry.get('ids') or [])}"


def held(entry):
    return f"not pushed: {entry['why']}"
