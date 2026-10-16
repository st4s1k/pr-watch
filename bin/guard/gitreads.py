"""git's reading commands on a background session's allowed list, and the options it may never run. git runs in the
session's folder, so no -C: its prompt says so. Used by the private review (bin/selfreview.py), the failing-check
pass (bin/checkpass.py) and the conflict pass (bin/rebase/conflictpass.py)."""

# git grep is not one of them: its -O<pager> runs a command, also bundled (-nO<pager>), which no denied rule can catch
# git merge-tree --write-tree writes objects only, no ref or file: the conflict pass reads which files clash with it
READS = ("diff", "log", "show", "status", "blame", "rev-parse", "merge-base", "ls-files", "ls-tree", "cat-file",
         "range-diff", "merge-tree")
# git options that run a command or write a file: refused even after an allowed start (`git diff --output=~/x`)
DENIED = ("--output", "--upload-pack", "--open-files-in-pager", "--ext-diff", "--textconv")


def allowed():
    """Each reading command, bare and with its arguments."""
    return [rule for what in READS for rule in (f"Bash(git {what})", f"Bash(git {what} *)")]


def denied():
    """The options of DENIED anywhere after git, quoted or not (`git diff HEAD '--output=~/x'`): the session's
    --disallowedTools win over its allowed list."""
    return [f"Bash(git *{option}*)" for option in DENIED]
