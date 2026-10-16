"""grep, rg and find in Bash on a session's allowed list, and their options it may never run. Claude Code 2.1.301
(its native build) has no Grep or Glob tool: a session searches with Bash `grep` (its embedded ugrep) or `rg`, and
finds files with `find` (its embedded bfs). The lists keep the Grep and Glob tools too, for a build that still has
them. Used by every session PR Watch starts with a fixed list: the reviews (bin/reviewtools.py, bin/selfreview.py),
the failing-check and conflict passes (bin/checkpass.py, bin/rebase/conflictpass.py) and the own fixer
(bin/fixtools.py).
Why: Errors 02322f97c03b (2026-10-16): "No such tool available: Grep", then a Bash grep refused in don't-ask mode, so
a review pass could not search its work."""

READS = ("grep", "rg", "find")
# options that run a command, write a file or read another config: refused even after an allowed start. ugrep's
# --filter and rg's --pre run a command on each file, ugrep's --view (and its --query, -Q, which opens it) runs a
# viewer, its --save-config writes a file, its --config (or ---) reads options, a filter too, from a file
SEARCH_DENIED = ("--pre", "--filter", "--view", "--query", "-Q", "--save-config", "--config", "---")
# find's actions that do more than print: they run a command (-exec, -execdir, -ok, -okdir), delete (-delete, bfs's
# -rm) or write a file (-fprint, -fprint0, -fprintf, -fls)
FIND_DENIED = ("-exec", "-ok", "-delete", "-rm", "-fprint", "-fls")
DENIED = {"grep": SEARCH_DENIED, "rg": SEARCH_DENIED, "find": FIND_DENIED}


def allowed():
    """Each search command, bare and with its arguments."""
    return [rule for what in READS for rule in (f"Bash({what})", f"Bash({what} *)")]


def denied():
    """The options of DENIED anywhere after their command, quoted or not (`find . '-delete'`): the session's
    --disallowedTools win over its allowed list."""
    return [f"Bash({what} *{option}*)" for what, options in DENIED.items() for option in options]
