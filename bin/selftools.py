"""My PRs: what a private review of your own PRs (bin/selfreview.py) may run, and what it may never run: its allowed
list, its launch flags and its denied list."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard.api import ghbrowser  # noqa: E402
from guard import api as guard  # noqa: E402
import jobfiles  # noqa: E402
import selfreview  # noqa: E402
from myprs import api as myprs  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewtools  # noqa: E402


def allowed_tools(config, repo_name, spelled, here, number=None):
    """What a private pass may run without asking: the skill, reading files, gh pr view/diff/checks/list, gh run
    view (a failed job's log too: gh run view <run> --log-failed) and gh run list (a repo's past runs, to check a
    claim about them), grep, rg and find (bin/guard/searchreads.py), and git's reading commands (git fetch only
    plain: an option of it runs a command; no -C: the prompt says git runs in its folder). Also watch-prs.py
    self-start and self-end, refs.py (the reference repos, fetched and read), prw libfile (a file of a library the
    repo pins, in a package cache), the skill's config.sh and the ticket's fetch (printed only: denied_tools()).
    It writes only in its repo's self-review folder and, for its own pass on PR `number`, its status file (its
    card's steps: bin/reviews/passloop.py). It also has what it needs to answer your session (thread_tools()) and
    pr-watch-ctl.sh report (a PR Watch problem it notices); pr-watch's scripts are in `here`."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob"]
            + [f"Bash(gh {what} *)" for what in ("pr view", "pr diff", "pr checks", "pr list", "run view", "run list")]
            + guard.git_reads() + guard.searches()
            + ["Bash(git fetch)", "Bash(git fetch origin)"]
            + [f"Bash({start} {what} *)" for start in spelled(os.path.join(here, "watch-prs.py"))
               for what in ("self-start", "self-end")]
            + [f"Bash({start} *)" for path in (os.path.join(here, "refs.py"), f"{skills}/pr-review/config.sh")
               for start in spelled(path)]
            + jobfiles.script_tools(jobfiles.libfile(here), spelled, "libfile")
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"]
            + [f"Bash({start} *)" for start in myprs.fetch_starts(spelled)]   # the ticket, printed
            + [f"Edit(/{selfreview.folder(config, repo_name)}/**)"]
            + ([f"Edit(/{reviews.status_path(config, repo_name, number)})"] if number is not None else [])
            + thread_tools(spelled) + jobfiles.ctl_tools(here, spelled, "report"))


def listed(config, repo_name, spelled, here):
    """A private pass's allowed list, then its launch flags: what follows Claude Code's --allowedTools."""
    return allowed_tools(config, repo_name, spelled, here) + launch_flags(config, repo_name, spelled)


def thread_tools(spelled):
    """What a review needs to answer your session (bin/threadreview.py): its answer (threadreply.py), the marks
    (selfmark.py), each round's verdict (settlefinding.py), the read of your fixes before the push (localreview.py)
    and the reading of a push recorded as that head's review (threadread.py), as bin/threadreview.py spells them."""
    here = os.path.dirname(os.path.abspath(__file__))
    return [f"Bash({start} *)" for script in ("threadreply.py", "selfmark.py", "settlefinding.py", "localreview.py",
                                              "threadread.py")
            for start in spelled(os.path.join(here, script))]


def launch_flags(config, repo_name, spelled):
    """Claude Code's flags of a private pass after its allowed list: its record folder (made first if new) and
    tickets_dir when there (reviewtools.records_folder()) as its own folders, so its ls, rg and find there run: outside
    them don't-ask mode refuses even a read-only command (2026-10-07, 2026-10-16). Then denied_tools()."""
    record_folder = selfreview.folder(config, repo_name)
    os.makedirs(record_folder, exist_ok=True)
    return ["--add-dir", record_folder, *reviewtools.records_folder(config), "--disallowedTools", *denied_tools(spelled)]


def denied_tools(spelled):
    """What a private pass may never run, also after an allowed start: git's options that run a command or write a
    file, gh's --web (-w), which opens a page in your browser (bin/guard/ghbrowser.py), grep's, rg's and find's that do
    (bin/guard/searchreads.py), and the ticket's fetch into a file (a second argument)."""
    return (guard.git_reads_refused() + ghbrowser.denied() + guard.searches_refused()
            + [f"Bash({start} * *)" for start in myprs.fetch_starts(spelled)])
