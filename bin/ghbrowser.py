"""gh's option that opens a page in the person's browser, refused on a background session's list also after an
allowed start (`gh pr view 7 --web`): nothing of a pass may show on their screen. Used by the private review
(bin/selfreview.py) and the failing-check pass (bin/checkpass.py)."""

# each gh read with --web (-w), and its other one-letter switch that may come bundled before the -w (-cw), or "";
# not gh run list: there -w is --workflow, a read its list needs
READS = {"pr view": "c", "pr diff": "", "pr checks": "", "pr list": "d", "run view": "v"}


def denied():
    """The rules refusing --web after each read of READS, quoted or not, and -w alone or bundled, also before the PR's
    number (`gh pr view -w 7`). A quoted -w ('-w') gets through: a rule with one quote in it is left out, as Claude
    Code may not read it."""
    return [f"Bash(gh {command}*{flag}*)" for command, switch in READS.items()
            for flag in ("--web", " -w", *([f" -{switch}w"] if switch else []))]
