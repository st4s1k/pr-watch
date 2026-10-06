"""What push by itself says: the one command pr-watch tells your session once everything is settled, the commit's
message, and the card's line under the findings ("pushed 4a1b2c3 · fixes f1, f3", or why it was not pushed)."""

OFFER = ("Everything on this PR is settled: {ids} fixed and checked by the review, nothing open. When the repo's tests "
         "you ran for them pass (run them again if anything changed since), push them with one command: {command}. "
         "It commits exactly the change the review read, in one commit, and pushes it, never a force push; it refuses, "
         "and says why, when anything else is in the tree or the branch moved on GitHub. Commit or push it no other "
         "way.")
SUBJECT = "Review fixes: {ids}"                         # after the ticket key, when the branch names one
WORDS = 72                                             # a finding's few words in the commit's body, at most
READY = "all agreed · your session pushes it"          # the card's first line, instead of "ready to push"


def offer(ids, command):
    return OFFER.format(ids=", ".join(ids), command=command)


def few(text):
    """A finding's few words: its first line, cut at WORDS characters."""
    line = (str(text or "").strip().splitlines() or [""])[0].strip()
    return line if len(line) <= WORDS else line[:WORDS - 1].rstrip() + "…"


def message(key, fixes):
    """The commit's message: "ABC-12 Review fixes: f1, f3", then each finding's few words. fixes: [(id, words)]."""
    subject = SUBJECT.format(ids=", ".join(one for one, _ in fixes))
    return (f"{key} {subject}" if key else subject) + "\n\n" + "\n".join(f"{one}: {few(words)}" for one, words in fixes)


def pushed(entry):
    return f"pushed {entry['sha'][:7]} · fixes {', '.join(entry.get('ids') or [])}"


def held(entry):
    return f"not pushed: {entry['why']}"
