"""The last line of each review comment (bin/watch-prs.py start-pass prints it; the pr-review skill copies it).

Only where the pass may approve: a Full review, Approve by itself on, a PR into the repo's default branch. There a
thread the author resolves is their answer, and the review approves without it. Elsewhere (Comments only, the
approval the person's, a PR into another branch) the review never approves, so the line would promise nothing and
none is written. Why: the maintainer (2026-10-08), "this message is irrelevant for PRs that are not auto approved",
"it should say that it won't hold the approve", then "only when the app can approve, then post it"."""

LINE = "_Wrong or disagree? Resolve this thread and the review won't hold back its approval for it._"


def line(level, auto_approve, into_default):
    """The footer for this pass, or None. into_default is called only when it matters (it may ask GitHub)."""
    if level != "full" or not auto_approve:
        return None
    try:
        return LINE if into_default() else None
    except Exception:                                   # unknown: say nothing rather than promise an approval
        return None
