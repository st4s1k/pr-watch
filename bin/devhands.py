#!/usr/bin/python3
"""The steps of an Auto-fix start (bin/devstart.py) that reach outside: Claude Code's login, git and tmux. The worktree
is of PR Watch's own clone (bin/background.py: checkout(), never your folder), on the PR's branch, at
<state_dir>/checkouts/.dev/<repo>-<PR>; an https clone gets gh as git's credential helper, for the file contents its
partial clone fetches and for the session's push (as bin/rebase.py's auth()). The window is on PR Watch's tmux server,
named so that it is no review's (bin/health/ counts the session in it as yours). The session starts with PR Watch's
guard (bin/guard/): it writes only in its worktree and the temp folder, pushes only to the PR's branch with a lease,
never merges and never writes to Jira, whatever a finding or a comment says. Each step raises Refused with why, in the
card's words. The tests give bin/devstart.py fakes of Hands.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from guard import api as guard  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import sessionenv  # noqa: E402

DEV = ".dev"                                           # <state_dir>/checkouts/.dev/<repo>-<PR>
SKILL = "pr-fix"                                       # PR Watch's own fix skill, the one its session follows


class Refused(Exception):
    """Why a start cannot be made, in the card's words."""


def git(folder, *args, env=None):
    return prwatch.outside(["git", "-C", folder, *args], timeout=300, env=dict(os.environ, **(env or {})))


def worktree_path(config, repo_name, number):
    return os.path.join(config["state_dir"], "checkouts", DEV, f"{repo_name}-{int(number)}")


def drop_worktree(config, repo_name, number):
    """The PR's worktree, if any, goes (its PR merged or closed)."""
    import background                                     # here: its import is heavy, and the card needs none of it
    where = worktree_path(config, repo_name, number)
    if os.path.isdir(where):
        background.drop_copy(config, {"repo": repo_name, "copy": where}, kinds=(DEV,))


def guard_settings(config, where, branch):
    """--settings for the session: the guard's hook, with its worktree and the PR's branch as its own."""
    return guard.settings(guard.limits([where], branches=[branch], jira_site=config.get("jira_site") or ""))


def auth(where, repo):
    """git's environment for a folder of PR Watch's clone (bin/rebase.py: auth())."""
    import rebase
    return rebase.auth(where, repo)


class Hands:
    """What a start does outside; bin/devstart.py's run() takes another for the tests."""

    def ready(self, config, now):
        """Claude Code, tmux and the pr-fix skill are there (without the skill the session would have no rules of
        PR Watch's to follow), and Claude Code is logged in (else it would wait at its login screen)."""
        import background
        claude = background.tool("claude")
        if not claude or not background.tool("tmux"):
            raise Refused("Claude Code or tmux is not installed")
        if not os.path.isfile(background.skill_file(SKILL)):
            raise Refused(f"the {SKILL} skill is not installed (⚙ Settings → Re-run setup → Extras, Install the review "
                          "skills)")
        logged_in, why = health.ready(prwatch.HOST, config, claude, now)
        if not logged_in:
            raise Refused(why)

    def worktree(self, config, repo, number, branch):
        """Its folder, on the PR's branch tracking origin's. One an earlier start left is taken up, moved to origin's
        branch when that goes fast-forward: what it has staged stays."""
        import background
        try:
            clone = background.checkout(config, dict(repo, folder=None))
        except Exception as failure:
            raise Refused(f"no clone of {repo['name']} here: {prwatch.one_line(failure, 160)}")
        if git(clone, "rev-parse", "--verify", "--quiet", f"refs/remotes/origin/{branch}").returncode != 0:
            raise Refused(f"the branch {branch} is gone from GitHub")
        where, env = worktree_path(config, repo["name"], number), auth(clone, repo)
        if os.path.exists(os.path.join(where, ".git")):
            git(where, "merge", "--ff-only", "--quiet", f"origin/{branch}", env=env)   # diverged: as it is
        else:
            git(clone, "worktree", "prune")
            made = git(clone, "worktree", "add", "--quiet", "--track", "-B", branch, where, f"origin/{branch}",
                       env=env)
            if made.returncode != 0:
                raise Refused(f"its worktree was not made: {prwatch.one_line(made.stderr or made.stdout, 160)}")
        background.trust(config, where)
        return where

    def launch(self, config, repo, window, where, session, name, text, branch):
        """Claude Code in its window, `text` its first prompt, as a session you open (your settings and permission
        rules; edits in its own worktree go without asking) with the guard on top (guard_settings()); the window
        stays after it ends, for how it ended (bin/devstart.py: ended())."""
        import background
        if background.server_of(window):
            background.kill(window)
        claude, env = background.tool("claude"), auth(where, repo)
        done = background.tmux("new-session", "-d", "-s", window, "-c", where, "-e",
                               f"PATH={background.pane_path(claude)}", "-e", sessionenv.NO_BYTECODE,
                               *[part for key, value in env.items() for part in ("-e", f"{key}={value}")],
                               claude, text, "--session-id", session, "--name", name, "--permission-mode", "acceptEdits",
                               "--settings", guard_settings(config, where, branch),
                               ";", "set-option", "-w", "-t", f"={window}:", "remain-on-exit", "on")
        if done.returncode != 0:
            raise Refused("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 160))
