"""What the conflict session may run, one list fixed at its launch, in don't-ask mode as the fix session's is
(bin/fixtools.py): reads and searches, git's reads, `git add` and `git rm` for each file it solves, the repo's build and
test commands, its skill, and PR Watch's command with only its two words. It commits, rebases and pushes nothing: PR
Watch continues the rebase and pushes (bin/conflictsession/solved.py). The top builds the flags from these
(core/sessiontop.py: rules())."""

SKILL = "pr-conflict"
WORDS = ("conflicts-solved", "conflicts-call")          # pr-watch-ctl.sh words it may run
BASH = ("git add *", "git rm *")
