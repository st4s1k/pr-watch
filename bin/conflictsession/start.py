"""The start of a conflict session, in a process of its own (a fetch and a rebase take seconds to minutes; the same
way the check session's start runs, bin/checksession/start.py), the top's side being bin/devhands.py's main():

    devhands.py run conflict <repo> <pr> <state folder>

claim() keeps the record "starting" for the conflict (main's first 7 and the PR's head) and has the top spawn that run.
run() takes the PR's branch (bin/branchhold/: one job at a time; held by another, the record says "waits" and the next
check tries again), rebases it in a worktree of its own with rerere on (bin/rebase/conflictrebase.py) and then:
  - the rebase went through (a resolution seen before was replayed): pushed, state "solved", no session;
  - files conflict: Claude Code starts in that worktree, named `conflict-<ticket>-<repo>-<pr>` (bin/sessions/), with the
    pr-conflict skill and nothing else to do: state "started";
  - Claude Code cannot start: state "call", the branch given back.
Nothing is handed to a running session. What it takes of the top comes in as a Top (core/sessiontop.py)."""
import sys
import traceback
import uuid

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from branchhold import api as branchhold  # noqa: E402
from conflictsession import record, tools  # noqa: E402
from core.clock import STAMP, clock  # noqa: E402
from core.installed import REPO_DIR  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from guard import api as guard  # noqa: E402
from guard.api import buildcommands  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
from rebase import api as rebase  # noqa: E402
from reviews import api as reviews  # noqa: E402
from sessions import api as sessions  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
JOB = "conflict"                                       # its job in branchhold's order and in the session's name
PROMPT = ("PR Watch started this session for one job: the conflict of PR {pr} of {repo} with main ({main}). Your folder "
          "is {where}: PR Watch started a rebase of the PR's branch there and it stopped at {files}. Use the "
          "pr-conflict skill. PR Watch's folder, $PRW in that skill: {prw}")


def stamp(now):
    return now.strftime(STAMP)


def claim(top, config, repo_name, pr, key, now):
    """The conflict's start claimed: the record "starting" for `key` ("<main7>@<head>"), its run spawned in a process of
    its own."""
    record.put(config["state_dir"], repo_name, pr["number"], {"key": key, "state": "starting", "at": stamp(now),
                                                              **({"branch": pr["branch"]} if pr.get("branch") else {})})
    top.spawn(JOB, config["state_dir"], repo_name, pr["number"])


def run(top, config, repo_name, number, now=None):
    """The run claim() spawned: (True, what it did) or (False, why). Nothing breaks it silently: what broke unforeseen
    is a warning in Errors and a call on the card."""
    state_dir, now = config["state_dir"], now or clock()
    kept = record.of(state_dir, repo_name, number)
    if kept.get("state") != "starting":
        return False, "not claimed"
    held = branchhold.take(state_dir, repo_name, number, JOB, now)
    if held:
        record.change(state_dir, repo_name, number, {"state": "waits", "at": stamp(now),
                                                     "why": f"waits: the {held} job holds the branch"})
        return False, f"the {held} job holds the branch"
    try:
        return begin(top, config, repo_name, number, kept, now)
    except Exception as failure:
        branchhold.give(state_dir, repo_name, number, JOB)
        refused = isinstance(failure, top.Refused)
        why = str(failure) if refused else f"it broke: {one_line(failure, 160)}"
        if not refused:
            top.host.report(SOURCE, "warning", f"{repo_name} #{number}: the conflict session's start broke: "
                            f"{one_line(failure, 200)}", detail=traceback.format_exc(), state_dir=state_dir,
                            repo=repo_name)
        record.change(state_dir, repo_name, number, {"state": "call", "at": stamp(now), "why": why})
        log_action(state_dir, f"{repo_name} #{number}: the conflict session could not start: {why}")
        return False, why


def begin(top, config, repo_name, number, kept, now):
    """The steps of a run, cheapest last: the rebase, then the session when files conflict. Gives the branch back when
    no session has it."""
    state_dir = config["state_dir"]
    review = top.review(config, repo_name, number)
    repo = top.watched(config, repo_name)
    main, head = kept["key"].split("@")
    pr = {"number": int(number), "head": head, "branch": kept.get("branch") or top.branch_of(review)}
    base = rebase.default_branch(top.host, repo)
    files, result = rebase.conflict_start(top.host, config, repo, pr, base, selfcarry.review_after_rebase)
    if not files:
        branchhold.give(state_dir, repo_name, number, JOB)
        pushed = result["state"] == "rebased"
        said = "replayed" if pushed else result["text"]
        record.change(state_dir, repo_name, number, {"state": "solved" if pushed else "call", "at": stamp(now),
                                                     "why": said})
        log_action(state_dir, f"{repo_name} #{number}: conflict with main {main}: {said}")
        return pushed, said
    top.ready(config, now, tools.SKILL)
    where = rebase.conflict_folder(config, repo_name, number)
    key = top.ticket_key(config, repo_name, number, review)
    with sessions.reserved(state_dir, JOB, repo_name, number, key) as name:
        session = str(uuid.uuid4())
        limits = guard.limits([where], branches=[], jira_site=config.get("jira_site") or "", ctl_words=tools.WORDS)
        text = PROMPT.format(pr=int(number), repo=repo_name, main=main, where=where, files=", ".join(files),
                             prw=REPO_DIR)
        top.launch(config, repo, name, where, session, name, text, limits,
                   flags=reviews.model_flags(reviews.model_of(config, "conflict")),
                   rules=top.rules(tools.SKILL, tools.WORDS, tools.BASH, where, buildcommands.of(where)))
    record.change(state_dir, repo_name, number, {"state": "started", "name": name, "session": session,
                                                 "branch": pr["branch"], "where": where, "at": stamp(now), "why": None})
    log_action(state_dir, f"{repo_name} #{number}: the conflict with main {main} in {', '.join(files)} "
                          f"goes to its conflict session {name}")
    return True, f"started {name}"

