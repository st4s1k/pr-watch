"""After the first private review of your own PR (bin/selfreview.py), a pass is a recheck, as on others' PRs: it reads
what changed since the last review (self-start prints the range: git diff, or git range-diff after a rebase) and the
code those lines call and that calls them, checks each earlier finding (fixed, still there, or no longer true), and
raises a new finding outside the changed lines only for a real defect; one marked done or not relevant is never raised
again. The first review of a PR stays a full one, and three ways lead back to one: Review now on the card (a
press's queue entry: kind()), and by itself when SHARE % or more of the PR's lines changed since its last full review
(decide(): GitHub's compare when the head only added commits since; after a rebase or a rewrite, the lines that
differ between the PR's diff then and now: bin/myprs/interdiff.py) or a merge commit came since the last review. The record
keeps "fullHead" (the head of the last full review) and "recheck" (true after a recheck: the card says "recheck since
<previousHead>"): fields().

Why: the maintainer, "how come in github it is easy to reach the nothing outstanding stage from the pr watch, but for
my prs after I fix something it always finds something else to fix": each push got a fresh full review, which found
what the last one did not look at (one PR went 2 → 3 → 2 → 0 → 2 new → 0 → 2 new)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews.api import fullreview  # noqa: E402
from myprs.api import interdiff  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase.api import RANGE_PAIRED  # noqa: E402

KEY = "pass"                                           # self-start's file: "full" or "recheck"; self-end reads it
FLAG = "--recheck"                                     # self-start's: the prompt's own command says the kind
SHARE = 40                                             # % of the PR's lines changed since its last full review
SETTLED = "one marked done, not relevant or left as is is settled: never raise it again as a new finding"   # self-start
KIND = {                                               # its prompt's own parts (selfreview.PROMPT, selfreview.KINDS)
    "task": "Recheck your own PR {pr} of {full} ({url}) with the pr-review skill in private mode: one pass over what "
            "changed since its last private review at {since}, then stop.",
    "flag": f" {FLAG}",
    "prints": "the head, the base, the ticket, what this pass is (a recheck since {since} and the range to read, or a "
              "full review), the earlier findings and the file to write",
    "read": "A recheck, as on others' PRs: the PR was reviewed at {since}. Read the range self-start prints (git diff "
            "{since}.., or git range-diff after a rebase) and the code those lines call and that calls them, so a fix "
            "that breaks its neighbour is found. Check each earlier finding at this head: fixed, still there, or no "
            f"longer true; {SETTLED}. A new finding outside the changed lines only for a real defect (wrong "
            "behaviour, data loss, a race, security), wherever it is; anything minor only in the changed lines. When "
            "self-start's pass line says a full review, review the whole PR as a first review instead. When it says "
            "a short pass, do only what it says. With no ticket named there is no ticket to read: review the PR "
            "against its description.",
    "rule": myprs.CRITERIA_RULE,
}


def kind(record, entry):
    """What a private pass reads (selfreview.KINDS), for its queue entry: only the title and description; a recheck
    after a first review; all of it on a first review and on Review now (bin/reviews/fullreview.py pressed(), also its retry
    and Go first on it after). Go first alone only moves a pass ahead: a recheck still, its retry too."""
    if fullreview.pressed(entry):                     # Review now, also over a short pass on the text in line
        return "full"
    if entry.get(myprs.TEXT_ONLY):
        return "description"
    return "recheck" if (record or {}).get("head") else "full"


def compare(repo, base, head):
    """(status, lines, merges) of GitHub's compare of base...head: "ahead" when head only added commits to base (or
    none), else GitHub's word ("diverged", "behind"); lines: the changed lines of its files; merges: its merge commits.
    (None, 0, 0) when gh failed."""
    said = interdiff.compared(repo, base, head,
                              "{status: .status, changes: [.files[]?.changes], parents: [.commits[]?.parents]}")
    if not isinstance(said, dict):
        return None, 0, 0
    status = str(said.get("status") or "") or None
    return (("ahead" if status == "identical" else status), sum(int(n or 0) for n in said.get("changes") or []),
            sum(1 for parents in said.get("parents") or [] if isinstance(parents, list) and len(parents) > 1))


def decide(repo, pr, old, rebase=None):
    """For a pass started as a recheck: ("recheck" or "full", the lines self-start prints). A full review when the PR
    was never reviewed here, when pr-watch's rebase could not be compared (rebase: selfstart.after_rebase()'s (line,
    ranged)), when a merge commit came since the last review (Update branch: it can hold any edit, and range-diff
    skips it, as for others' PRs: watch-prs.py after_update()), or when SHARE % or more of its lines changed since its
    last full review (a rebase or a rewrite since: the lines that differ between its diff then and now). A recheck's
    range: git diff when the head only added commits since the last review, else git range-diff that pairs each
    commit with its old self, however much its patch changed; none after pr-watch's rebase (its own line says what to
    read)."""
    since, head, base = str(old.get("head") or ""), str(pr["headRefOid"]), pr.get("baseRefName") or "main"
    if not since:
        return "full", ["pass: a full review: the first private review of this PR"]
    if rebase and not rebase[1]:
        return "full", ["pass: a full review: the rebase's patches could not be compared"]
    full_at, total = str(old.get("fullHead") or since), int(pr.get("additions") or 0) + int(pr.get("deletions") or 0)
    measured, changed, merges = compare(repo, full_at, head)
    status, merges = (measured, merges) if full_at == since or rebase else compare(repo, since, head)[::2]
    if status == "ahead" and merges:
        return "full", [f"pass: a full review: a merge commit since {since[:7]} (Update branch, or a merge of "
                        f"{base}) can hold any edit, and git range-diff skips it: review the "
                        "whole PR as a first review"]
    rewritten, at = measured not in (None, "ahead"), f"since its last full review at {full_at[:7]}"
    if rewritten:                                     # its compare holds what the base gained too: the PR's diffs
        changed = interdiff.measure(repo, base, full_at, head)
    share = changed * 100 // total if total and changed else 0
    if measured and changed is not None and total and share >= SHARE:
        why = (f"rebased or rewritten {at}: {changed} changed lines differ from its diff then, {share} % of the PR's "
               f"{total}" if rewritten else f"{changed} of the PR's {total} lines ({share} %) changed {at}")
        return "full", [f"pass: a full review: {why} ({SHARE} % or more): review the whole PR as a first review"]
    said = (f"{share} % of the PR's lines changed {at}" if measured == "ahead"
            else "GitHub's compare did not answer: not measured" if not measured
            else f"rebased or rewritten {at}: {share} % of the PR's lines differ from its diff then"
            if changed is not None
            else f"rebased or rewritten {at}: GitHub's compare of its diffs did not answer: not measured")
    lines = [f"pass: a recheck since {since[:7]} ({said})"]
    if rebase:
        return "recheck", lines
    if status == "ahead":
        return "recheck", lines + [f"range: git diff {since}..{head} (what changed since the last review; git log "
                                   f"{since}..{head} lists its commits; a bad revision: git fetch origin first)"]
    return "recheck", lines + [f"range: git range-diff {RANGE_PAIRED} origin/{base} {since} {head} (the "
                               "PR's commits at the last review against its commits now, each paired with its old "
                               "self however much its patch changed: rebased or rewritten since; a bad revision: git "
                               "fetch origin first)"]


def full(begun):
    """True for a full pass: its start file's KEY says so (self-end copies it into the findings file it reads)."""
    return begun.get(KEY) == "full"


def fields(old, begun, head):
    """The record's "fullHead" and "recheck" after a pass (begun: its start file's KEY): a full pass is the new full
    review; any other (a recheck, a pass on the text, the answering review's reading of a push) keeps the earlier
    one, and a record from before them was a full review at its head."""
    last = head if full(begun) else old.get("fullHead") or old.get("head")
    return {**({"fullHead": last} if last else {}), **({"recheck": True} if begun.get(KEY) == "recheck" else {})}
