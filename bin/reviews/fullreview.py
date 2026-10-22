"""Review now is on every PR card and a press runs a full review, on others' PRs and on yours: the whole PR and its
ticket, as a first review, also at a head reviewed before with nothing new since; the passes that start by themselves
stay rechecks. A press marks its queue entry KEY, kept by its retry and by Go first on it after (Go first alone only
moves a pass ahead): pressed().
On others' PRs its prompt starts start-pass with FLAG, which prints LINE in place of "since:" or "after the update:"
(the skill's rules for earlier comments stay: a resolved thread is never raised again, old comments kept honest); on
yours it is the full private review (bin/selfrecheck.py kind()), and findings marked done or not relevant stay
settled. Before it starts, the start step asks only that the PR is still one to review (due()), not that something
is new.

Why: the maintainer, "I want a review button everywhere, so that I could manually trigger a full review, for others'
and mine PRs, on the PR card"."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402

KEY = "full"                                           # a queue entry's and a session record's: Review now pressed
FLAG = "--full"                                        # start-pass's: the prompt's own command says a full review
LINE = ("pass: a full review (Review now): review the whole PR and its ticket as a first review, also at a head "
        "reviewed before; the earlier threads keep their rules: a resolved one is never raised again, and each old "
        "comment is kept honest (§7)")


def pressed(entry):
    """True for a pass Review now asked for (its retry too, Go first on it after): a full review. Go first alone only
    moves a pass ahead."""
    return bool(entry.get(KEY))


def flag(entry):
    """The start command's flag for this queue entry's pass: FLAG for a press, else none."""
    return f" {FLAG}" if pressed(entry) else ""


def due(repo, number, private):
    """The start step's check for a pressed pass, in place of "something new since the last pass": "PR 199 (40
    lines)" while the PR is open and still one to review (others': not a draft, not yours; private: yours), else
    None. Raises RuntimeError when gh fails."""
    pr: dict = github.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "state,isDraft,author,additions,deletions", timeout=60)   # type: ignore[assignment]
    mine = (pr.get("author") or {}).get("login") == repo["me"]
    if pr["state"] != "OPEN" or mine != private or (pr.get("isDraft") and not private):
        return None
    return f"PR {number} ({pr['additions'] + pr['deletions']} lines)"
