"""What the check session may run, one list fixed at its launch, in don't-ask mode as the fix session's is
(bin/fixtools.py): reads and searches, git's reads, `git add` and `git rm` for each file it fixes, gh's reads of the
PR, its checks and their runs, the repo's build and test commands, its skill, and PR Watch's command with only its two
words. It reruns, commits and pushes nothing: PR Watch pushes (bin/checksession/staged.py). The top builds the flags
from these (core/sessiontop.py: rules())."""

SKILL = "pr-check"
WORDS = ("check-staged", "check-call")                 # pr-watch-ctl.sh words it may run
BASH = ("git add *", "git rm *", "gh pr view *", "gh pr checks *", "gh run view *")
