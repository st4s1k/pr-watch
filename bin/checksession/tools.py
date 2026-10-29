"""What the check session may run, one list fixed at its launch, in don't-ask mode as the fix session's is
(bin/fixtools.py): reads and searches, git's reads, `git add` and `git rm` for each file it fixes, gh's reads of the
PR, its checks and their runs, the repo's build and test commands, its skill, and PR Watch's command with only its two
words. It reruns, commits and pushes nothing: PR Watch pushes (bin/checksession/staged.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import tools as coretools  # noqa: E402
import fixtools  # noqa: E402
import jobfiles  # noqa: E402
from guard import api as guard  # noqa: E402
from guard.api import buildcommands  # noqa: E402
from reviews import api as reviews  # noqa: E402

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # bin/
SKILL = "pr-check"
WORDS = ("check-staged", "check-call")                 # pr-watch-ctl.sh words it may run
READS = ("Read", "Grep", "Glob")
GIT = ("git add *", "git rm *")
GH = ("gh pr view *", "gh pr checks *", "gh run view *")


def launch_flags(spelled, where, starts):
    """Claude Code's flags: don't-ask mode, its worktree `where` as its folder, the list above with the build and test
    commands of `starts` (buildcommands.of()), writing only in `where`, and what it may never run."""
    spelled = fixtools.quoted_too(spelled)
    allowed = [*READS, f"Skill({SKILL})", *fixtools.commands(starts), *guard.searches(), *guard.git_reads(),
               *[f"Bash({rule})" for rule in (*GIT, *GH)],
               *[rule for word in WORDS for rule in jobfiles.ctl_tools(HERE, spelled, word)],
               *fixtools.writes([where])]
    denied = [rule for start in starts for word in buildcommands.NEVER for rule in fixtools.as_word(start, word)] \
        + guard.git_reads_refused() + guard.searches_refused()
    return ["--permission-mode", "dontAsk", "--add-dir", where, "--allowedTools", *allowed,
            "--disallowedTools", *denied]


def rules(where, starts):
    """launch_flags() with the Bash rules followed by their twins behind the person's command prefixes
    (reviews.twinned(), as devhands.pr_rules() does)."""
    import background
    return reviews.twinned(launch_flags(background.spelled, where, starts),
                           background.pane_path(coretools.find("claude") or ""))
