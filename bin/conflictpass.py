"""The conflict pass, a short pass (bin/shortpasses/) that suggests how to resolve a conflict with main. Finding the
conflict is code: the conflict check (bin/rebase/: look_conflicts()) trial-merges each open PR into main in pr-watch's
own clone at the watcher's check (bin/shortpasses/: the looks), and only a PR in conflict gets a short session,
decided here as an event (Pass): automatic review, the working hours, its repo's Auto review, the size limit (the
PR's diff in the conflicting files only) and the daily limit (counted), after the full reviews in its queue
(bin/background.py: PR reviews, or My PRs for yours). The setting suggest_conflicts (global, per repo, per author:
prwatch.pr_settings) off, or a Not reviewed PR: no pass (Not reviewed: no event either).
The pass (a session with only the two commands below, Read, Grep and Glob): `watch-prs.py conflict-start` prints, per
file, the PR's change, main's change since the PR's base and the merge's conflict hunks; the session writes its
suggestions into one file; `watch-prs.py conflict-end` posts them as ONE PR comment (replacing its earlier one), or,
on your own PR, keeps them for the My PRs card (nothing on GitHub). No lock, approval, change request or triage note.
Both steps and the record: bin/rebase/ (command() runs them for bin/shortpasses/)."""
import os
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import shorttop  # noqa: E402
from rebase import api as rebase  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

SOURCE = "conflict suggestions"
NOUN, AGAIN = "conflict pass", "A new conflict (main or the PR moved) starts another."   # bin/shortpasses/
SETTING, FAILED, READS = "suggest_conflicts", "conflict check failed", "prs"   # its switch; its look's error, reads
GONE = "the conflict changed or is gone, or its suggestions are off"   # why one in line did not start


class Pass:
    """The conflict check's pass (bin/rebase/: Pass), by the rules every event follows (bin/shortpasses/: decide).
    queue: the looks' (bin/shortpasses/), which puts a pass in line or takes one off."""

    def __init__(self, config, repo, background_on, queue):
        self.config, self.repo, self.background_on, self.queue = config, repo, background_on, queue

    def wanted(self, pr):
        return shortpasses.wanted(self.config, self.repo, pr.get("author"), pr.get("mine"), SETTING)

    def decide(self, pr, conflict):
        level = prwatch.pr_settings(self.config, self.repo, pr.get("author"))["review_level"] if not pr.get("mine") \
            else None
        if level == "none":                            # Not reviewed: nothing at all
            return None
        return shortpasses.decide(shorttop, self.config, self.repo, pr, SETTING, NOUN, self.background_on, self.queue,
                                  conflict)

    def drop(self, pr):
        if self.queue:
            self.queue(self.repo, int(pr["number"]), None, None, True, bool(pr.get("mine")))


def look(config, repo, prs, background_on, posts=True, forget=True, queue=None, log=None):
    """The looks' look at one repo (bin/shortpasses/): the conflict check (bin/rebase/), its passes decided here.
    queue(repo, number, lines, why, conflict, private): puts a pass in line, or takes one off; log(line): one
    events.log line. Returns what to say in actions.log."""
    decided = Pass(config, repo, background_on, queue)
    return rebase.look_conflicts(prwatch.HOST, config, repo, prs, background_on, decided, posts=posts, forget=forget,
                                 log=log)


def command(config, action, args, repo, number, session, own):
    """Its two commands, as bin/shortpasses/ runs them: conflict-start prints what the session needs; conflict-end
    posts its suggestions as one PR comment, or keeps them on your own PR's card. (exit code, what to print)."""
    author = rebase.conflict_of(prwatch.HOST, config, repo["name"], number).get("author")
    private = author == repo["me"]                     # yours: nothing on GitHub
    if action == "conflict-start":
        os.makedirs(own, exist_ok=True)
        return rebase.conflict_start(prwatch.HOST, config, repo, number, own), ""
    try:
        return rebase.conflict_end(prwatch.HOST, config, repo, number, own, private, none=len(args) == 4)
    except Exception as failure:                          # gh: the comment was not posted
        return 1, f"not posted: {prwatch.one_line(failure, 200)}"


def still_due(config, repo, entry):
    """Just before a queued conflict pass starts: None when it is no longer due (the conflict is gone or another one
    replaced it, the PR moved on, the setting is off now), else ""."""
    conflict = entry.get("conflict") or {}
    now = rebase.conflict_of(prwatch.HOST, config, repo["name"], entry["pr"])
    if not now.get("files") or now.get("head") != conflict.get("head") \
            or sorted(now.get("files") or []) != sorted(conflict.get("files") or []):
        return None
    author = repo["me"] if entry.get("private") else now.get("author")
    if not prwatch.pr_settings(config, repo, author)[SETTING]:
        return None
    return ""


PROMPT = """Suggest how to resolve the conflicts of PR {pr} of {full} ({url}) with main: one short pass, then stop. \
pr-watch started this session in the background (tmux session {name}); its session id is {session}. {whose}
It runs in don't-ask mode: each Bash call is one plain command with its values written in (no ;, &&, $(...)).
1. Run {watch} conflict-start {repo} {pr} {session}: per conflicting file it prints the PR's change, main's change \
since the PR's base, and the conflict hunks of the merge. Read more of the repo with Read, Grep and Glob when needed.
2. Write {file} with the Write tool: for each conflicting file a line "## <path>", then one line "PR:" (what the PR \
changes there), one line "main:" (what main changed), then "Suggested resolution:" and a short code block of the \
resolved lines. Plain words; suggestions only, the author decides. No other text.
3. Run {watch} conflict-end {repo} {pr} {session} ({where}). There is nothing to read back.
To stop early: {watch} conflict-end {repo} {pr} {session} --none.
The pass has {limit} minutes. When it is done, say so in one line and wait; this window closes {stay} minutes after."""


def prompt(config, repo, number, session, name, own, private, limit, stay, here):
    watch = shlex.quote(os.path.join(here, "watch-prs.py"))
    return PROMPT.format(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), name=name, session=session,
                         whose="This PR is your person's own: nothing goes to GitHub." if private else
                         "No lock, no review, no approval: one comment on the PR.",
                         watch=watch, repo=repo["name"], file=shlex.quote(os.path.join(own, rebase.CONFLICT_FILE)),
                         where="it keeps the file unchanged on the My PRs card" if private else
                         "it posts the file unchanged as one PR comment and prints its link",
                         limit=limit, stay=stay)


def allowed_tools(own, spelled, here):
    """The session's whole list: the two commands (in `here`), reading, and writing only in its own folder."""
    watch = os.path.join(here, "watch-prs.py")
    return (["Read", "Grep", "Glob"]
            + [f"Bash({start} {step} *)" for start in spelled(watch) for step in ("conflict-start", "conflict-end")]
            + [f"Edit(/{own}/**)", f"Write(/{own}/**)"])
