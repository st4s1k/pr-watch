"""A fix session's GitHub step that failed on the network (its replies, a description edit): the session says
so (`pr-watch-ctl.sh net-failed <repo> <pr> replies|description "<the error>"`, report()) instead of setting a wait
mark for your user. PR Watch pauses as for any drop (DECISIONS.md: "No network is a pause, not errors"), and once the
health check is green the session is told again, once, to finish it (go_on(), from bin/pausedstart.py), the wait mark
the failure left cleared. An error that is not the network (GitHub refused it) is not taken: it goes to your user."""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import github  # noqa: E402
from core.clock import clock  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from thread import api as thread  # noqa: E402

BY = "your session, after the network failed"          # in actions.log


def report(top, config, repo_name, number, what, failure, now=None):
    """(exit code, what to print): the step `what` of the PR's fix session failed with `failure`. On the network it is
    kept for green, and the pause begins; anything else is not taken (exit 1). top: fixpush's Top (top.py)."""
    if what not in fixpush.NET_RETRY:
        return 1, f"{what} is not a step I know: say replies or description"
    if github.failure_kind(failure) != "offline":
        return 1, (f"{repo_name} #{number}: that is not the network ({one_line(failure, 120)}). Nothing kept: "
                   "tell your user what GitHub said.")
    now = now or clock()
    fixpush.change(config["state_dir"], repo_name, number, {"netFailed": {"what": what, "at": fixpush.stamp(now)}})
    host = next((one.get("host") for one in config["repos"] if one["name"] == repo_name), None) or "github.com"
    top.network_failure(failure, host, repo_name, config["state_dir"], fixpush.stamp(now))
    log_action(config["state_dir"], f"{repo_name} PR {number}: your session's {what} failed on the network; "
                                    "it is told again once GitHub answers")
    return 0, (f"{repo_name} #{number}: noted. PR Watch pauses while GitHub does not answer and tells you to finish "
               f"the {what} once it does. Set no wait mark.")


def go_on(top, config, now=None):
    """The pause just ended: each PR whose fix session reported a network failure is told once to finish it, its wait
    mark cleared. Never raises. Returns the PRs told ("<repo>#<PR>"). top: fixpush's Top (top.py)."""
    now, state_dir, told = now or clock(), config["state_dir"], []
    for key, entry in fixpush.read(state_dir).items():
        failed, (repo_name, number) = entry.get("netFailed"), thread.pr_of(key)
        if failed and failed.get("what") not in fixpush.NET_RETRY and repo_name:
            fixpush.change(state_dir, repo_name, number, {"netFailed": None})   # a step no session has any more (push)
            continue
        if not failed or not repo_name:
            continue
        try:
            fixpush.change(state_dir, repo_name, number, {"netFailed": None})   # first: told once
            thread.say(state_dir, repo_name, number, thread.PR_WATCH, thread.YOU, [failed["what"]],
                       fixpush.net_retry(failed["what"], top.ctl("post-replies", repo_name, number)), now,
                       kind=thread.PUSH)
            top.clear_wait(config, repo_name, number, BY)
            log_action(state_dir, f"{repo_name} PR {number}: GitHub answers again; {BY} is told to finish "
                                  f"its {failed['what']}")
            told.append(key)
        except Exception as failure:
            log_action(state_dir, f"{repo_name} PR {number}: not told to finish its {failed['what']}: "
                                  f"{one_line(failure, 200)}")
    return told
