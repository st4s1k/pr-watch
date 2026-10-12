"""What a review's body is when it is no person's say: the pr-review skill's lock, or the old Stale-main guard's hold,
each by its exact format. The watcher never reads one as a finding, and My PRs never counts one as a change request
(bin/teamcomments/)."""
import re

# The old Stale-main guard's own requests, word for word up to the first full stop: the sweep after an update
# releases the ones still standing, and a review never reads one as a finding. A person's
# finding that only starts the same way ("Checks ran against the old schema only.") is not one of them.
GUARD_ASK = re.compile(r"^(Checks ran against \S+@[0-9a-f]{7}; \S+ is now [0-9a-f]{7}\. "
                       r"|The branch conflicts with \S+ \(now [0-9a-f]{7}\), so no checks have run on [0-9a-f]{7}\. "
                       r"|Checks have not run on [0-9a-f]{7} against \S+@[0-9a-f]{7} yet\. )")
# A review lock of the pr-review skill, by its exact format: the claim "reviewing: starting.", the line of words
# review-status.py writes while the pass runs ("**Reviewing** · step 4 of 6 · …", its body ending "Updated 10:00
# UTC."), or the one it pushes at the end ("**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC"); an older
# version's heading ("### 🟡 reviewing: step 4 of 6, Find", "### 🟢 reviewed: all 6 steps done"), still on older
# PRs. A finding that only uses the words ("While reviewing the footer I found ...", "**Reviewed** · LGTM",
# "**Reviewing** · more tomorrow") is not one.
FINISHED_HEAD = re.compile(r"(?:###[ \t]+[^\w\s]+[ \t]+reviewed:"
                           r"|\*\*Reviewed\*\*(?: [0-9a-f]{7,40})? · (?:[^\n]* · )?finished \d{1,2}:\d\d UTC)")
LOCK_HEAD = re.compile(r"(?:reviewing:|###[ \t]+[^\w\s]+[ \t]+reviewing:"
                       r"|\*\*Reviewing\*\*(?: · step \d+ of \d+\b|[^\n]*\n[\s\S]*\nUpdated \d{1,2}:\d\d UTC)|"
                       + FINISHED_HEAD.pattern + ")")


def is_guard_ask(review):
    """True for a review (or a review body) the old Stale-main guard wrote; never for a person's finding."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(GUARD_ASK.match(body or ""))


def is_finished_lock(review):
    """True for a lock whose pass finished (review-status.py --final): its body starts "**Reviewed** <sha> · " (an
    older version's: "### 🟢 reviewed:"). The latest one stays shown on the PR as the record of what the review did; a
    stopped pass's lock never says it."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(FINISHED_HEAD.match((body or "").lstrip()))


def is_lock(review):
    """True for a review (or a review body) that is a pr-review lock, by its exact format (LOCK_HEAD): running or
    finished, it is scaffolding, never a finding."""
    body = review.get("body") if isinstance(review, dict) else review
    return bool(LOCK_HEAD.match((body or "").lstrip()))
