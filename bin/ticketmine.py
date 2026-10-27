#!/usr/bin/python3
"""Start in my session on My tickets, the step outside the tickets plugin (bin/tickets/mysession.py keeps the claim
and the record, and calls open_session() through ACTS' mine): your own Claude session on a ticket, with the skill you
picked in Settings › Tickets. It runs in your folder of the repo (prwatch.repo_folders(): the repo's folder, else
~/Workspace/<repo>), in a window on PR Watch's tmux server, pr-watch+mine-<KEY>: no review's, so bin/health/ counts it
as yours, and none PR Watch started (bin/sessions/: ours() is false for it). Unlike PR Watch's own sessions it has no
guard, no permission mode and no model of PR Watch's: your settings and your permission rules, as a session you open
yourself. One that ends within STARTUP of its start (a flag Claude Code refuses) is no start: it says how it ended.
You drive it. Its name carries the key ("<KEY> · <skill>"), so My tickets and the PR's card find it as your session
on the ticket (bin/ticketfacts.py).
runs() says whether it still runs, for the row's menu; window() is Open terminal's (dashboard/termsession.py)."""
import os
import sys
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import dockerenv, home, sessionenv, tmux, tools  # noqa: E402
import devhands  # noqa: E402
import firstprompt  # noqa: E402
import prwatch  # noqa: E402
from sessions import api as sessions  # noqa: E402
from tickets import api as tickets  # noqa: E402

PREFIX = sessions.MINE                               # its window: never PR Watch's own (the name table)
STARTUP = 1.5                                          # s: one that ends this soon did not start
NO_FOLDER = ("no folder of yours for {repo}: none at {guess}, and none set with the repo's ⋯ in Settings › Repos & "
             "rules")
FOLDER_GONE = "your folder of {repo}, {folder}, is gone: set another with the repo's ⋯ in Settings › Repos & rules"


def window_name(key):
    return f"{PREFIX}{key}"


def folder_of(config, repo_name):
    """Your folder of the repo, or None (prwatch.repo_folders(): the watched repos first)."""
    return next((folder for name, folder in prwatch.repo_folders(config) if name == repo_name), None)


def open_session(config, key, repo_name, name, prompt):
    """Your session on ticket `key` in your folder of `repo_name`, named `name`, `prompt` its first prompt:
    {"session", "name", "tmux", "where"}. Raises Refused with why: no folder, no Claude Code or tmux, one opened there
    that still runs."""
    tickets.checked(key)
    host = next((repo["host"] for repo in config["repos"] if repo["name"] == repo_name), None)
    return launch(config, folder_to_open(config, repo_name), window_name(key), name, prompt, host)


def folder_to_open(config, repo_name):
    """Your folder of the repo, where a session of yours opens. Raises Refused with why: none, or one that is gone."""
    where = folder_of(config, repo_name)
    if not where or not os.path.isdir(where):
        repo = devhands.watched(config, repo_name)
        if repo.get("folder"):
            raise devhands.Refused(FOLDER_GONE.format(repo=repo_name, folder=repo["folder"]))
        guess = os.path.join("~", "Workspace", repo["repo"].split("/")[-1])
        raise devhands.Refused(NO_FOLDER.format(repo=repo_name, guess=guess))
    return where


def launch(config, where, window, name, prompt, host=None):
    """Your own Claude session `name` in the folder `where`, in the tmux window `window`, `prompt` its first prompt:
    {"session", "name", "tmux", "where"}. Raises Refused with why: no Claude Code or tmux, one opened there that still
    runs, tmux refusing, or one that ended at once. `host`: its repo's GitHub host (core/sessionenv.py)."""
    import background                                     # here: its import is heavy, and the tab needs none of it
    claude = tools.find("claude")
    if not claude or not tools.find("tmux"):
        raise devhands.Refused("Claude Code or tmux is not installed")
    if tmux.alive(window):
        raise devhands.Refused("your session on it runs already: Open terminal is in its row's menu")
    if tmux.server_of(window):                      # a window kept after its session ended
        tmux.kill(window)
    session = str(uuid.uuid4())
    done = tmux.run("new-session", "-d", "-s", window, "-c", where,
                           *sessionenv.pairs(window, background.pane_path(claude, config['state_dir']), home.explicit(), host),
                           *dockerenv.pairs(config["state_dir"]),
                           *firstprompt.command(config, session, claude, prompt), "--session-id", session,
                           "--name", name,
                           ";", "set-option", "-w", "-t", f"={window}:", "remain-on-exit", "on")
    if done.returncode != 0:
        firstprompt.drop(config, session)
        said = done.stderr or done.stdout or f"exit {done.returncode}"
        raise devhands.Refused("tmux: " + prwatch.one_line(said, 160))
    time.sleep(STARTUP)
    how = tmux.dead(window) or ("" if tmux.server_of(window) else "its window is gone")
    if how:
        tmux.kill(window)
        raise devhands.Refused(f"it ended at once ({how})")
    tmux.run("set-option", "-w", "-t", f"={window}:", "remain-on-exit", "off")   # its end closes it
    return {"session": session, "name": name, "tmux": window, "where": where}


def runs(record):
    """True while the window of a session Start in my session opened runs (record: tickets.opened()'s)."""
    return bool(record.get("tmux")) and tmux.alive(record["tmux"])


def window(config, key):
    """Open terminal's session for ticket `key` (its row's menu): {"name", "session", "attach"} of the one Start in my
    session opened while its window runs, else None."""
    record = tickets.opened(config["state_dir"], key) or {}
    if not runs(record):
        return None
    return {"name": record["tmux"], "session": record["session"], "attach": tmux.attach_command(record["tmux"])}
