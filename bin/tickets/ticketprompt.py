"""The words of the first prompt of PR Watch's own session on a ticket (bin/ticketstart.py) that depend on what came
before it: the story's subtask that came before and its open PR, the base (base_said()); and a part's, PR Watch's
session in another repo the plan names (part_said(), bin/tickets/parts.py): its change and the session that planned
the ticket, which owns the plan and the steps."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

BUILT = " Your user said Build it before: go on with the build."
WAIT = " Build only on pr-watch's word Build it."
PART = ("You build one part of {key} in {repo}: {change}. PR Watch's session \"{name}\" in {first} planned the ticket "
        "and builds the rest; its plan is $WORK/plan.md, read it, never write it, never run `$CTL step`. Your notes: "
        "$WORK/notes-{repo}.md. Your part's tests are your own. Reach its PR with `$CTL change`.")
AFTER = " The story's subtask {after} came before it, in a worktree of its own: yours is at origin's main."
STACKED = (" {after}'s PR #{number} is open, on {branch}, and Jira says {key} needs {after}: your base is {branch}. "
           "Branch from origin/{branch} and open your PR with `--base {branch}`.")
MAY_STACK = (" {after}'s PR #{number} is still open, on {branch}. When your change needs code only that PR has, your "
             "base is {branch}: branch from origin/{branch} and open your PR with `--base {branch}`. Else it is "
             "main. Your plan says which and why.")


def base_said(held):
    """What the first prompt says of the subtask that came before (held["after"]) and of the base: its PR still
    open ("afterPr") is the base when Jira links them, else the session's choice; "" for the story's first."""
    if not held.get("after"):
        return ""
    said, pr = AFTER.format(after=held["after"]), held.get("afterPr")
    if pr:
        said += (STACKED if pr.get("linked") else MAY_STACK).format(after=held["after"], key=held["key"],
                                                                     number=pr["number"], branch=pr["branch"])
    return said


def part_said(held):
    """A part's words: its change, the session that planned the ticket, and whether Build it was said before."""
    first = held.get("first") or {}
    return PART.format(key=held["key"], repo=held["repo"], change=held.get("change") or "",
                       name=first.get("name") or "", first=first.get("repo") or "") + (BUILT if held.get("build") else WAIT)
