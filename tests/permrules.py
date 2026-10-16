"""Claude Code's permission rules as the tests read them: a Bash(...) rule matches a command as a shell pattern, its
* anything, spaces too; one ending in ":*" is the old literal prefix, with no wildcard (Claude Code 2.1.296); a
--disallowedTools rule wins over an allowed one."""
import fnmatch


def matches(command, rules):
    """True when `command` matches one of the Bash(...) rules."""
    return any(one(command, rule[5:-1]) for rule in rules if rule.startswith("Bash("))


def one(command, pattern):
    """True when `command` matches the Bash rule's `pattern`."""
    if pattern.endswith(":*"):
        return command == pattern[:-2] or command.startswith(pattern[:-2] + " ")
    return fnmatch.fnmatchcase(command, pattern)


def runs(command, allowed, denied):
    """True when the `allowed` rules let `command` through and no `denied` one refuses it."""
    return matches(command, allowed) and not matches(command, denied)


def settings(args):
    """The --settings of a launch's tmux `args`, read from its file (bin/core/launchsettings.py)."""
    import json
    with open(args[args.index("--settings") + 1]) as file:
        return json.load(file)


def launched(args):
    """The allowed and refused rules of a launch's tmux `args`: its settings' permissions, as {"allow": [...],
    "deny": [...]}."""
    permissions = settings(args).get("permissions") or {}
    return {"allow": permissions.get("allow") or [], "deny": permissions.get("deny") or []}
