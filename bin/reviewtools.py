"""What a background review session may use without asking (its --allowedTools: it runs in don't-ask mode), and the
public spec pages it may read to quote the rule it cites (its prompt names them: bin/background.py's prompt_of()).
The list stays tight: a step added to it is its exact spelling, as the web pages are (DECISIONS "A background
session's allowed list stays tight")."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import jobfiles  # noqa: E402

SPEC_SITES = ("swagger.io", "spec.openapis.org")      # the OpenAPI spec pages: a WebFetch of only these hosts


def allowed_tools(config, own, here, spelled):
    """The fixed list a session may use without asking: the skill, reading files, gh, git, pr-watch's own scripts (in
    `here`, its link's bin: jobfiles.link()), the skills' helpers (also as ~/.claude/skills/..., as the skills write
    them), writing only in the review record folder (tickets_dir) and the session's own folder, rm only there, and
    reading the spec pages (SPEC_SITES). A path is on it as `spelled` (bin/background.py) gives it."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob", "TaskStop", "Bash(gh *)", "Bash(git *)"]
            + [f"Bash({start} *)" for path in jobfiles.scripts(here) + [f"{skills}/pr-review/config.sh"] for start in spelled(path)]
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"] + jobfiles.report_tools(here, spelled)
            + [f"Bash({folder}/jira-ticket/*)" for folder in (skills, "~/.claude/skills")]
            + [f"Bash(rm {start}/*)" for start in spelled(own)]
            + [f"Edit(/{config['tickets_dir']}/**)", f"Edit(/{own}/**)"]      # "//path": an absolute path
            + [f"WebFetch(domain:{site})" for site in SPEC_SITES])
