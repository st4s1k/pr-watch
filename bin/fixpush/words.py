"""What Auto-push says: what pr-watch tells your session once everything is settled (push the fixes, folded into the
PR's one commit, without asking your user: the switch is their yes), what it tells it once that push is seen (post the
replies of the comments it fixed, then settle the threads by your session's own rules), and the card's line under the
findings ("pushed 4a1b2c3", the page naming what it fixed in words, or why your session was not told). ONE_COMMIT
and THREADS are said wherever a message speaks of a push or of a teammate's thread (bin/myprs/findingwords.py,
bin/devtell.py): pr-watch itself never commits, pushes or resolves a thread."""

ONE_COMMIT = ("A fix is folded into the PR's one commit and force-pushed with a lease on the old head, not added as a "
              "second commit.")
SETTLE = ("resolve the threads that are fixed, and keep open, with a reply saying why, the ones you disagree with or "
          "that wait on something")
THREADS = (f"After the push, reply to each comment that has no reply of yours on GitHub yet (one you gave with "
           f"--reply goes up through pr-watch, not again), {SETTLE}.")
# the switch is your user's yes: a word from pr-watch alone is not, and a session's own rules ask before any push
YES = ("Your user turned Auto-push on for this PR: that is their yes to this push. Push now, without asking them. Ask "
       "them only when what is staged is not what the review read, or a test fails.")
OFFER = (YES + " Everything on this PR is settled, and the review read your local work. Nothing is open. Push the "
         "fixes once the repo's tests you ran for them pass (run them again if anything changed since). " + ONE_COMMIT
         + " Any PR comment follows your own rules. What they fix:\n{fixes}\npr-watch checks the push. It counts as "
         "reviewed when its change over the head reviewed is the change the review read. Any other change is reviewed "
         "again.")
NOTHING_TO_PUSH = ("Nothing to push: apply the new description on GitHub yourself and post your replies with "
                   "{command}.")                       # a fix with no file of the repo in it (bin/fixpush/nopush.py)
REPLIES = ("pr-watch saw your push {sha}: it is the change the review read, and it fixes {ids}. Now post the replies "
           "you drafted to {labels}, with one command: {command}. Each one goes up once, in your user's name. Then "
           + SETTLE + ".")
NET_BACK = "GitHub answers again. What failed on the network was not done: "
NET_RETRY = {"push": NET_BACK + "your push. Push the same fixes again, as before, then post your replies with {command}.",
             "replies": NET_BACK + "your replies. Post them with {command}.",
             "description": NET_BACK + "the edit of the PR's description. Make it again, then post your replies with "
                                       "{command}."}   # bin/fixpush/netfail.py: what a fix session said failed
# the first line of a fix session's push note (skills/pr-fix, step 5): PR Watch's own mark, so core/reviewbody.is_own()
# knows the note and a teammate's comment before it is not read as answered by it
PUSH_NOTE = "<!-- pr-watch:push-note -->"
WORDS = 72                                             # a fix's few words in the message, at most
READY = "all agreed · your session pushes it"          # the card's first line, instead of "ready to push"


def few(text):
    """A fix's few words: its first line, cut at WORDS characters."""
    line = (str(text or "").strip().splitlines() or [""])[0].strip()
    return line if len(line) <= WORDS else line[:WORDS - 1].rstrip() + "…"


def offer(fixes):
    """The words to your session once everything is settled. fixes: [(id, its words)]."""
    return OFFER.format(fixes="\n".join(f"- {one}: {few(words)}" for one, words in fixes))


def nothing_to_push(command):
    """The words to your session when its fix changes no file of the repo: apply it yourself, post the replies."""
    return NOTHING_TO_PUSH.format(command=command)


def replies(sha, ids, labels, command):
    """The words to your session once its push is seen: post the replies drafted to `labels`."""
    return REPLIES.format(sha=sha[:7], ids=", ".join(ids), labels=", ".join(labels), command=command)


def net_retry(what, command):
    """The words to your session once GitHub answers again: finish `what` ("push", "replies", "description")."""
    return NET_RETRY[what].format(command=command)


def pushed(entry):
    """The push line's words: its sha only; the page names what it fixed in words (dashboard/ui/itemwords/)."""
    return f"pushed {entry['sha'][:7]}"


def held(entry):
    return f"not pushed: {entry['why']}"
