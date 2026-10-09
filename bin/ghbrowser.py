"""gh's option that opens a page in the person's browser, refused on a background session's list also after an
allowed start (`gh pr view 7 --web`): nothing of a pass may show on their screen. Used by the private review
(bin/selfreview.py), the failing-check pass (bin/checkpass.py) and the full review (bin/reviewtools.py). What no rule
catches opens nothing either: each session's gh opens its pages with a command that does nothing (NO_PAGE)."""

# each gh read with --web (-w), and its other one-letter switch that may come bundled before the -w (-cw), or "";
# not gh run list: there -w is --workflow, a read its list needs
READS = {"pr view": "c", "pr diff": "", "pr checks": "", "pr list": "d", "run view": "v"}
# the reads a list with every gh command on it (the full review's Bash(gh *)) also allows, the same way: repo view,
# issue view and list, and gh's own short names of the two lists; repo view's -b takes a branch, so -bw is not a -w
OTHER_READS = {"pr ls": "d", "repo view": "", "issue view": "c", "issue list": "", "issue ls": ""}
# gh browse, refused whole: only its -n (--no-browser) opens nothing, and no rule can let that alone through
BROWSE = "Bash(gh browse*)"
# the session's environment: gh opens a page with GH_BROWSER, here `true`, so a spelling no rule catches opens none
# (`gh pr -R acme/api view 7 -w`, a quoted '-w', another command's --web such as gh workflow view's)
NO_PAGE = "GH_BROWSER=true"


def denied(reads=READS):
    """The rules refusing --web after each read of `reads`, quoted or not, and -w alone or bundled, also before the
    PR's number (`gh pr view -w 7`). A quoted -w ('-w') gets through: a rule with one quote in it is left out, as
    Claude Code may not read it."""
    return [f"Bash(gh {command}*{flag}*)" for command, switch in reads.items()
            for flag in ("--web", " -w", *([f" -{switch}w"] if switch else []))]


def denied_any():
    """The rules for a list that allows every gh command: denied() of READS and OTHER_READS, and gh browse."""
    return denied({**READS, **OTHER_READS}) + [BROWSE]
