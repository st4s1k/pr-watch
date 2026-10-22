"""What PR Watch's own fixer (Auto-fix's session: bin/devstart.py) may run: one list, fixed at its launch, in don't-ask
mode as a review pass's is (bin/reviewtools.py): what is not on it is refused, and nothing waits on a prompt. The
repo's build and test commands (bin/guard/buildcommands.py), git's reads, git add, git commit --amend and the push with a
lease as pr-fix writes it, gh's reads of the PR and its runs, its description and push note from a file, PR Watch's
own command with only pr-fix's words (CTL_WORDS) and its reads (its threads and their resolving too), the ticket
printed, the skills pr-fix leans on, and writing only in PR Watch's dev worktrees and the temp folders. PR Watch's
guard (bin/guard/) stays on top: it keeps the push to the session's own branches, the writes to its own worktrees,
merges out and Jira read only.
Why: the spec of "With no dev session, PR Watch's own session fixes and pushes", the maintainer's yes of 2026-10-09:
"Its command list is fixed at start, like a review pass's ... Nothing else pushes."
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guard.api import buildcommands  # noqa: E402
from guard.api import ghbrowser  # noqa: E402
from guard import api as guard  # noqa: E402
import jobfiles  # noqa: E402
from myprs import api as myprs  # noqa: E402

# Agent: a long wait (a CI run, a teammate, a rebase check) goes to a background agent, held to this same list, so PR
# Watch's next message lands at once (the maintainer, 2026-10-16: "implementation just has to delegate better")
TOOLS = ("Read", "Grep", "Glob", "TaskStop", "Agent")
# only these skills: a skill's own allowed-tools go without asking while it runs (jira-ticket's curl and python3 would
# run anything); the ticket is printed by its fetch instead (myprs.fetch_starts(), as a private review reads it)
SKILLS = ("pr-fix", "check-reference", "writing-std")
CHECK = "~/.claude/skills/writing-std/check.py"        # writing-std's check of a text, as that skill writes it
# git's writes, whole rules: the fixes staged, folded into the PR's one commit, and pushed with a lease (the guard keeps
# the push on origin, to the session's own branch). Never a rule ending in ":*": Claude Code reads that as the old
# literal prefix, with no wildcard, and refused the push (Claude Code 2.1.296)
GIT = ("git add *", "git rm *", "git mv *", "git commit --amend", "git commit --amend *", "git push --force-with-lease=*")
# gh: the PR and its runs read, its description and the push note from a file, its title inline; no gh api: PR Watch's own commands
# read and resolve its threads (SCRIPTS)
GH = ("gh pr view *", "gh pr diff *", "gh pr checks *", "gh run view *", "gh pr edit * --body-file *",
      "gh pr edit * --title *",
      "gh pr comment * --body-file *")
GH_NEVER = {"gh pr edit": ("--base", "-B")}           # options of an allowed gh write it may never use: another base
# PR Watch's command, only the words pr-fix answers with: its answers, replies and words on comments, a claim, the
# replies posted after the push, a problem reported, a ticket asked for. Each its own rule; don't-ask mode refuses the
# rest: with any word, a teammate's comment could talk it into `auto-merge-on` or `shutdown` (the maintainer, 2026-10-13:
# limit it)
CTL_WORDS = ("ack", "not-mine", "open", "reply", "comment", "change-done", "claim", "unclaim", "post-replies", "unask",
             "report", "now", "ticket-needed", "wait", "unwait", "question", "decided")
# PR Watch's reads and its thread steps, (script, its one command or "" for any): the reference repos, a file of a
# pinned library, the wait for a running build, the config, the PR's review threads and the resolving of one
SCRIPTS = (("refs.py", ""), ("prw", "libfile"), ("buildwait.py", ""), ("prwatch.py", "get"), ("watch-prs.py", "threads"),
           ("watch-prs.py", "resolve"))


def quoted_too(spelled):
    """`spelled` (bin/background.py) with the double-quoted path always among its spellings: pr-fix quotes every
    path of PR Watch's, also one with no space (a checkout's)."""
    return lambda path: list(dict.fromkeys([*spelled(path), f'"{path}"']))


def commands(starts):
    """The rules for each command start, bare and with its arguments."""
    return [rule for start in starts for rule in (f"Bash({start})", f"Bash({start} *)")]


def as_word(start, word):
    """The rules matching `word` as an argument of `start`, the start of one or a goal after a colon: `mvn -B deploy`,
    `mvn deploy:x`, `mvn site:deploy`; not `cargo test --release`."""
    return [f"Bash({start} {word}*)", f"Bash({start} * {word}*)", f"Bash({start} *:{word}*)"]


def scripts(here, spelled):
    """PR Watch's command with each word of CTL_WORDS (jobfiles.ctl_tools()) and its scripts of SCRIPTS in `here`, the
    ticket's fetch and writing-std's check."""
    return ([rule for word in CTL_WORDS for rule in jobfiles.ctl_tools(here, spelled, word)]
            + [rule for name, word in SCRIPTS
               for rule in jobfiles.script_tools(os.path.join(here, name), spelled, word)]
            + [f"Bash({start} *)" for start in myprs.fetch_starts(spelled)]
            + [f"Bash({start} *)" for start in [CHECK] + spelled(os.path.expanduser(CHECK))])


def writes(folders):
    """Editing and writing in each of `folders`, also as its real path (/tmp is /private/tmp)."""
    real = list(dict.fromkeys(path for folder in folders for path in (folder, os.path.realpath(folder))))
    return [f"{tool}(/{folder}/**)" for folder in real for tool in ("Edit", "Write")]   # "//path": an absolute path


def allowed_tools(here, spelled, folders, starts):
    """The session's whole list: TOOLS and SKILLS, the build and test commands of `starts` (buildcommands.of()), grep,
    rg and find (bin/guard/searchreads.py), git's reads and GIT, GH, PR Watch's command and scripts in `here` (scripts()),
    and writing only in `folders`. A path is on it as `spelled` gives it, and double-quoted."""
    spelled = quoted_too(spelled)
    return (list(TOOLS) + [f"Skill({skill})" for skill in SKILLS] + commands(starts) + guard.searches()
            + guard.git_reads()
            + [f"Bash({rule})" for rule in GIT + GH] + scripts(here, spelled) + writes(folders))


def denied_tools(spelled, starts):
    """What it may never run, also after an allowed start: a build step that ships (buildcommands.NEVER), a gh write's
    option of GH_NEVER, git's, grep's, rg's and find's options that run a command or write a file
    (bin/guard/searchreads.py), gh's --web (-w), which opens the person's browser, and the ticket's fetch into a file (a
    second argument)."""
    return ([rule for start in starts for word in buildcommands.NEVER for rule in as_word(start, word)]
            + [rule for start, options in GH_NEVER.items() for option in options for rule in as_word(start, option)]
            + guard.git_reads_refused() + guard.searches_refused() + ghbrowser.denied()
            + [f"Bash({start} * *)" for start in myprs.fetch_starts(quoted_too(spelled))])


def launch_flags(here, spelled, folders, starts):
    """Claude Code's flags of the own fixer: don't-ask mode, `folders` (its dev worktrees and the temp folders) as
    folders of its own, its list with the build and test commands of `starts`, and what it may never run."""
    return (["--permission-mode", "dontAsk"] + [part for folder in folders for part in ("--add-dir", folder)]
            + ["--allowedTools", *allowed_tools(here, spelled, folders, starts),
               "--disallowedTools", *denied_tools(spelled, starts)])
