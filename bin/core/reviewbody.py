"""What a review's body is when it is no person's say: the pr-review skill's lock, or the old Stale-main guard's hold,
each by its exact format, and PR Watch's own posts in a PR's conversation (is_own()). The watcher never reads one as a
finding, and My PRs never counts one as a change request nor shows one under From reviewers (bin/teamcomments/)."""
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


# The COMMENT review a pass ends with when it may not approve (verdict(), bin/watch-prs.py), word for word: VERDICT
# matches each, its count filled in.
BLOCKING, NOTHING, READY = VERDICTS = ("Reviewed: {count} comment{s}, nothing blocking from me.",
                                       "Reviewed: nothing to add.",
                                       "Reviewed: nothing outstanding, ready for approval.")
VERDICT = re.compile("|".join(re.escape(text).replace(re.escape("{count}"), r"\d+").replace(re.escape("{s}"), "s?")
                              for text in VERDICTS))


def verdict(opened, full):
    """The COMMENT review a pass ends with when it may not approve: (body, ready). opened: the review's comments left
    open; full: a Full review. ready: nothing outstanding at a Full review, the approval left to the person."""
    if opened:
        return BLOCKING.format(count=opened, s="s" if opened > 1 else ""), False
    return (READY, True) if full else (NOTHING, False)   # Comments only (or a rule changed during the pass)


# PR Watch's own posts in a PR's conversation, each by its exact format: a hidden marker ("<!-- pr-watch:…": the
# failing checks' comment and section, the conflicts' comment, the old Stale-main note), the triage note's head
# ("**Triage — head 1a2b3c4.**", bin/reviews/triagenote.py), and the comment a rebase posts (bin/rebase/words.py:
# "Rebased on main 1a2b3c4: new head …", "#12 merged; rebased on main `1a2b3c4`.", "Rebased on #12 `1a2b3c4`, which
# is now on …", "Rebased on #12's new head `1a2b3c4`.").
MARKED = re.compile(r"<!-- pr-watch:")
# the first line of a fix session's push note (skills/pr-fix, step 5): PR Watch's own mark, so is_own() knows the note
# and a teammate's comment before it is not read as answered by it
PUSH_NOTE = "<!-- pr-watch:push-note -->"
NOTE = re.compile(r"\s*\*\*Triage\b")
REBASED = re.compile(r"(?:Rebased on \S+ [0-9a-f]{7}(?: after [^\n]*)?: new head [0-9a-f]{7} \(was [0-9a-f]{7}\)\."
                     r"|#\d+ merged; rebased on \S+ `[0-9a-f]{7}`\.|Rebased on #\d+ `[0-9a-f]{7}`, which is now on "
                     r"|Rebased on #\d+'s new head `[0-9a-f]{7}`\.)")


def is_own(review):
    """True for a review or a comment (or its body) PR Watch wrote, by its exact format: a lock, the old guard's hold,
    a pass's verdict (VERDICT), or a post of its own in the conversation (MARKED, NOTE, REBASED); never a person's
    say."""
    body = (review.get("body") if isinstance(review, dict) else review) or ""
    return bool(MARKED.search(body) or NOTE.match(body) or REBASED.match(body) or VERDICT.fullmatch(body.strip())
                or is_lock(body) or is_guard_ask(body))
