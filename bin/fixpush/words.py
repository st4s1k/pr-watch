"""What Auto-push says: what pr-watch tells your session once everything is settled (push the fixes, folded into the
PR's one commit, without asking your user: the switch is their yes), what it tells it once that push is seen (post the
replies of the comments it fixed, then settle the threads by your session's own rules), and the card's line under the
findings ("pushed 4a1b2c3", the page naming what it fixed in words, or why your session was not told). ONE_COMMIT
and THREADS are said wherever a message speaks of a push or of a teammate's thread (bin/myprs/findingwords.py,
bin/devtell.py): pr-watch itself never commits, pushes or resolves a thread."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import reviewbody  # noqa: E402

ONE_COMMIT = ("PR Watch folds the staged fixes into the PR's one commit and force-pushes it with a lease on the old head, "
              "not as a second commit.")
SETTLE = ("resolve the threads that are fixed, and keep open, with a reply saying why, the ones you disagree with or "
          "that wait on something")
THREADS = (f"After the push, reply to each comment that has no reply of yours on GitHub yet (one you gave with "
           f"--reply goes up through pr-watch, not again), {SETTLE}.")
NOTHING_TO_PUSH = ("Nothing to push: apply the new description on GitHub yourself and post your replies with "
                   "{command}.")                       # a fix with no file of the repo in it (bin/fixpush/nopush.py)
REPLIES = ("PR Watch pushed {sha}, the change the review read, which fixes {ids}, and posted your replies to {labels} in "
           "your user's name. Now " + SETTLE + ".")
NET_BACK = "GitHub answers again. What failed on the network was not done: "
NET_RETRY = {"replies": NET_BACK + "your replies. Post them with {command}.",
             "description": NET_BACK + "the edit of the PR's description. Make it again, then post your replies with "
                                       "{command}."}   # bin/fixpush/netfail.py: what a fix session said failed
PUSH_NOTE = reviewbody.PUSH_NOTE                       # the first line of a fix session's push note (core/reviewbody.py)
WORDS = 72                                             # a fix's few words in the message, at most
READY = "all agreed · PR Watch pushes it"              # the card's first line, instead of "ready to push"


def few(text):
    """A fix's few words: its first line, cut at WORDS characters."""
    line = (str(text or "").strip().splitlines() or [""])[0].strip()
    return line if len(line) <= WORDS else line[:WORDS - 1].rstrip() + "…"


STAGED = (" Every fix staged and answered: {command} [--note <file>] (the PR comment to post with the push, a few lines): "
          "with the PR's Auto-push on, PR Watch then folds the fixes into the PR's one commit and pushes them with a "
          "lease. Push nothing yourself.")   # the end of a fix (bin/apppush/staged.py)


def staged(command):
    """The words that end a protocol: every fix staged and answered, say so with `command`; PR Watch pushes."""
    return STAGED.format(command=command)


def nothing_to_push(command):
    """The words to your session when its fix changes no file of the repo: apply it yourself, post the replies."""
    return NOTHING_TO_PUSH.format(command=command)


def replies(sha, ids, labels):
    """The words to your session once PR Watch pushed: its replies to `labels` are posted, settle the threads."""
    return REPLIES.format(sha=sha[:7], ids=", ".join(ids), labels=", ".join(labels))


def net_retry(what, command):
    """The words to your session once GitHub answers again: finish `what` ("replies", "description")."""
    return NET_RETRY[what].format(command=command)


def pushed(entry):
    """The push line's words: its sha only; the page names what it fixed in words (dashboard/ui/itemwords/)."""
    return f"pushed {entry['sha'][:7]}"


def held(entry):
    return f"not pushed: {entry['why']}"


def foreign(ids, number, under="this change"):
    """The card's one line for ids of another PR a staged change was sent under (bin/threadreply.py); under: the PR's
    open handed change it was taken as (h1), else the change itself."""
    return f"{', '.join(ids)} {'is' if len(ids) == 1 else 'are'} not #{int(number)}'s: read as part of {under}"


def waits(job):
    return f"waits: the {job} job holds the branch"
