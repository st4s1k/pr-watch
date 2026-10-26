"""What a background review session may use without asking (its --allowedTools: it runs in don't-ask mode), and the
public spec pages it may read to quote the rule it cites (its prompt names them: bin/background.py's prompt_of()),
and what it may never run though the list allows its start (its --disallowedTools). The list stays tight: a step added
to it is its exact spelling, as the web pages are (DECISIONS "A background session's allowed list stays tight")."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guard.api import ghbrowser  # noqa: E402
import jobfiles  # noqa: E402
from guard import api as guard  # noqa: E402

SPEC_SITES = ("swagger.io", "spec.openapis.org")      # the OpenAPI spec pages: a WebFetch of only these hosts


def allowed_tools(config, own, here, spelled):
    """The fixed list a session may use without asking: the skill, reading files, gh, git, pr-watch's own scripts (in
    `here`, its link's bin: jobfiles.link()), the skills' helpers (also as ~/.claude/skills/..., as the skills write
    them), writing only in the review record folder (tickets_dir) and the session's own folder, rm only in the own one, mkdir only in
    tickets_dir (a ticket's folder: the jira-ticket skill), reading the spec pages (SPEC_SITES), and searching with grep, rg and find (bin/guard/searchreads.py). A path is on it
    as `spelled` (bin/background.py) gives it."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob", "TaskStop", "Bash(gh *)", "Bash(git *)"]
            + [f"Bash({start} *)" for path in jobfiles.scripts(here) + [f"{skills}/pr-review/config.sh"] for start in spelled(path)]
            + jobfiles.script_tools(jobfiles.libfile(here), spelled, "libfile")
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"] + jobfiles.ctl_tools(here, spelled, "report")
            + [f"Bash({folder}/jira-ticket/*)" for folder in (skills, "~/.claude/skills", *real_skill_folders(skills))]
            + [f"Bash(rm {start}/*)" for start in spelled(own)]
            + [f"Bash(mkdir {flag}{start}/*)" for start in spelled(config["tickets_dir"]) for flag in ("", "-p ")]
            + [f"Edit(/{config['tickets_dir']}/**)", f"Edit(/{own}/**)"]      # "//path": an absolute path
            + [f"WebFetch(domain:{site})" for site in SPEC_SITES] + guard.searches())


def denied_tools():
    """What a session may never run, also after its Bash(gh *): gh browse, and --web (-w) of gh's PR, run, repo and
    issue reads, which open a page in your browser (bin/guard/ghbrowser.py), and the options of grep, rg and find that run a
    command or write a file (bin/guard/searchreads.py)."""
    return ghbrowser.denied_any() + guard.searches_refused()


def launch_flags(config):
    """Claude Code's flags of a session with this list, after it, at its start and when reopened: the review record
    folder (tickets_dir) and the skills' folder, when there, as its folders, so a grep or find there runs (outside
    them don't-ask mode refuses even a read-only command, whatever the list says), then its denied_tools()."""
    return records_folder(config) + ["--disallowedTools", *denied_tools()]


def linked_folders(skills):
    """The folders the skill links in `skills` point into (the real parent of each linked skill), once each."""
    if not os.path.isdir(skills):
        return []
    return [os.path.dirname(os.path.realpath(path)) for path in sorted(os.path.join(skills, name) for name in os.listdir(skills))
            if os.path.islink(path) and os.path.isdir(path)]


def real_skill_folders(skills):
    """The folders the skill links point into (linked_folders()), as an absolute path and as ~/... under the home."""
    home = os.path.expanduser("~")
    spellings = []
    for folder in linked_folders(skills):
        spellings.append(folder)
        for base in dict.fromkeys((home, os.path.realpath(home))):
            if folder.startswith(base + os.sep):
                spellings.append("~" + folder[len(base):])
    return spellings


def records_folder(config):
    """["--add-dir", folder] for each read-only folder that is there: tickets_dir (a session's own folder for its reads
    of the ticket, the public review's and a private pass's: bin/selfreview.py) and ~/.claude/skills (a grep of a
    skill's file) and <state_dir>/tickets (a ticket session's folder, where its rules line points). Writes stay with
    allowed_tools(): only tickets_dir and the session's own folder. An installed skill is a link into another folder
    (<state_dir>/skills) and Claude Code checks the real path, so that folder is added too."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    folders = [config.get("tickets_dir") or "", skills,
               os.path.join(config.get("state_dir") or "", "tickets") if config.get("state_dir") else "",
               *linked_folders(skills)]
    return [flag for folder in dict.fromkeys(folders) if folder and os.path.isdir(folder) for flag in ("--add-dir", folder)]
