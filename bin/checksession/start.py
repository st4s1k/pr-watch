"""The start of a check session, in a process of its own (a fetch and a worktree take seconds to minutes; the same way
the conflict session's start runs, bin/conflictsession/start.py), the top's side being bin/devhands.py's main():

    devhands.py run check <repo> <pr> <state folder>

claim() keeps the record "starting" for the failure (the PR's head and the check) and has the top spawn that run. run()
takes the PR's branch (bin/branchhold/: one job at a time; held by another, the record says "waits" and the next turn
tries again) and starts Claude Code in the PR's dev worktree, named `check-<ticket>-<repo>-<pr>` (bin/sessions/), with
the pr-check skill and the check as its one job: state "started". Claude Code cannot start: state "call", the branch
given back. Nothing is told to a running session. What it takes of the top comes in as a Top (core/sessiontop.py)."""
import sys
import traceback
import uuid

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from branchhold import api as branchhold  # noqa: E402
from checksession import record, tools  # noqa: E402
from core.clock import STAMP, clock  # noqa: E402
from core.installed import REPO_DIR  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from guard import api as guard  # noqa: E402
from guard.api import buildcommands  # noqa: E402
from reviews import api as reviews  # noqa: E402
from sessions import api as sessions  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
JOB = "check"                                          # its job in branchhold's order and in the session's name
PROMPT = ("PR Watch started this session for one job: the required check {check} of PR {pr} of {repo}, red at {head} "
          "after PR Watch ran it again. Its Details link: {url}. Your folder is {where}.{read} Use the pr-check "
          "skill. PR Watch's folder, $PRW in that skill: {prw}")
READ = " The failing-check pass read it: {verdict}\n\n{details}\n\n"


def stamp(now):
    return now.strftime(STAMP)


def claim(top, config, repo_name, number, key, name, now):
    """The check's start claimed: the record "starting" for `key` ("<head>@<check>"), its run spawned in a process of
    its own."""
    record.put(config["state_dir"], repo_name, number, {"key": key, "check": name, "state": "starting",
                                                        "at": stamp(now)})
    top.spawn(JOB, config["state_dir"], repo_name, number)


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
            top.host.report(SOURCE, "warning", f"{repo_name} #{number}: the check session's start broke: "
                            f"{one_line(failure, 200)}", detail=traceback.format_exc(), state_dir=state_dir,
                            repo=repo_name)
        record.change(state_dir, repo_name, number, {"state": "call", "at": stamp(now), "why": why})
        log_action(state_dir, f"{repo_name} #{number}: the check session could not start: {why}")
        return False, why


def prompt(config, repo_name, number, kept, where):
    """The session's first prompt: the check, its link, and the failing-check pass's reading when it read this head."""
    head, name = kept["key"].split("@", 1)
    failing = failingchecks.of(config["state_dir"], repo_name, number)
    check = next((one for one in failing.get("failing") or [] if one.get("name") == name), {})
    found = (failing.get("found") or {}).get(name) or {}
    read = READ.format(verdict=found["verdict"], details=found.get("details") or "") \
        if found.get("verdict") and found.get("head") == head else ""
    return PROMPT.format(check=name, pr=int(number), repo=repo_name, head=head, url=check.get("url") or "(none)",
                         where=where, read=read, prw=REPO_DIR)


def begin(top, config, repo_name, number, kept, now):
    """The session in the PR's dev worktree. The branch stays with it until it says staged or gives the check back."""
    state_dir = config["state_dir"]
    review = top.review(config, repo_name, number)
    repo, branch = top.watched(config, repo_name), top.branch_of(review)
    top.ready(config, now, tools.SKILL)
    where = top.worktree(config, repo, number, branch)
    key = top.ticket_key(config, repo_name, number, review)
    with sessions.reserved(state_dir, JOB, repo_name, number, key) as name:
        session = str(uuid.uuid4())
        limits = guard.limits([where], branches=[], jira_site=config.get("jira_site") or "", ctl_words=tools.WORDS)
        top.launch(config, repo, name, where, session, name, prompt(config, repo_name, number, kept, where), limits,
                   flags=reviews.model_flags(reviews.model_of(config, "checks")),
                   rules=top.rules(tools.SKILL, tools.WORDS, tools.BASH, where, buildcommands.of(where)))
    record.change(state_dir, repo_name, number, {"state": "started", "name": name, "session": session,
                                                 "branch": branch, "where": where, "at": stamp(now), "why": None})
    log_action(state_dir, f"{repo_name} #{number}: the red check {kept['check']} goes to its check session {name}")
    return True, f"started {name}"

