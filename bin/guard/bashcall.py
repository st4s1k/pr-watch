"""A Bash call checked command by command, in the order they run (shell.py). Each simple command is first taken out
of what only runs it (env, nohup, time, timeout, nice, xargs, command, exec, sudo; python3 or bash before a
script), and bash -c and eval are read again as commands. Then each rule of RULES in turn; the first refusal wins.
cd moves the folder the next commands run in; NAME=value sets a name the next paths may use."""
from __future__ import annotations

import os
import sys
from typing import Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import ctlcall, github, gitcall, jira, paths, pushes, shell, writes  # noqa: E402
from guard.words import short, skip_options  # noqa: E402

GUARD = paths.GUARD
PREFIXES = {                                           # what only runs the command after it: its valued options
    "env": ("-u", "-S", "-C", "-P"), "command": (), "nohup": (), "time": (), "exec": ("-a",), "nice": ("-n",),
    "timeout": ("-s", "-k", "--signal", "--kill-after"), "caffeinate": ("-t", "-w"),
    "sudo": ("-u", "-g", "-C", "-D", "-h", "-p", "-U"),
    "xargs": ("-I", "-n", "-L", "-P", "-d", "-E", "-s", "-a", "-J", "-R", "-S")}
SHELLS = {"bash", "sh", "zsh", "dash"}
SCRIPTS = SHELLS | {"python", "python3"}               # one before a script runs the script
SETS = {"export", "declare", "local", "readonly", "typeset"}
DEEPEST = 5                                            # bash -c "bash -c …": past that, refused


def refusal(text: str, cwd: Optional[str], names: Dict[str, str], limits: Dict, depth: int = 0) -> str:
    """Why the Bash call `text`, run in `cwd`, does what this session may not; "" when it may run."""
    if depth > DEEPEST:
        return f"{GUARD}: a command inside {DEEPEST} others is too deep to read. Run it plainly."
    try:
        found = shell.commands(text)
    except (ValueError, RecursionError) as failure:     # RecursionError: $(…) inside $(…) a thousand times
        return f"{GUARD}: it could not read this command ({str(failure) or 'too deep'}). Write it plainer."
    names = dict(names, PWD=cwd or "")
    for command in found:
        words = unwrap(command.words)
        if not words:
            names.update((name, paths.expand(value, names)) for name, value in command.assigns)
        why = _inner(words, cwd, names, limits, depth) or next(
            (said for said in (rule(words, command.redirects, cwd, names, limits) for rule in RULES) if said), "")
        if why:
            return why
        cwd = _moved(words, cwd, names)
        names.update(_set(words, names))
        names["PWD"] = cwd or ""
    return ""


def unwrap(words: List[str]) -> List[str]:
    """The command a prefix runs: `env A=1 nohup git push` is `git push`; `python3 x.py` is `x.py`."""
    while words:
        program = os.path.basename(words[0])
        if program in PREFIXES:
            words = skip_options(words[1:], PREFIXES[program])
            while program == "env" and words and shell.ASSIGN.match(words[0]):
                words = words[1:]
            if program == "timeout" and words:
                words = words[1:]                         # its duration
        elif program in SCRIPTS and len(words) > 1 and not words[1].startswith("-"):
            words = words[1:]
        else:
            return words
    return words


def _inner(words, cwd, names, limits, depth):
    """bash -c "…" and eval …: the text they run, checked as a call of its own."""
    program = os.path.basename(words[0]) if words else ""
    flag = next((i for i, word in enumerate(words[1:], 1) if short(word, "c")), None) \
        if program in SHELLS else None                    # -c, -lc
    if flag is not None and flag + 1 < len(words):
        return refusal(words[flag + 1], cwd, names, limits, depth + 1)
    if program == "eval":
        return refusal(" ".join(words[1:]), cwd, names, limits, depth + 1)
    return ""


def _moved(words, cwd, names):
    """The folder after `cd`/`pushd`; None once it cannot be known."""
    if not words or words[0] not in ("cd", "pushd"):
        return cwd
    if words[1:2] == ["-"]:
        return None                                       # the folder before: not followed
    target = next((word for word in words[1:] if not word.startswith("-")), "~")
    return paths.resolve(target, cwd, names)


def _set(words, names):
    """export A=1 and its kin: the names they set."""
    if not words or words[0] not in SETS:
        return []
    return [(word.split("=", 1)[0], paths.expand(word.split("=", 1)[1], names)) for word in words[1:]
            if shell.ASSIGN.match(word)]


def _github(words, redirects, cwd, names, limits):
    return github.refusal(words)


def _pushes(words, redirects, cwd, names, limits):
    if not words or os.path.basename(words[0]) != "git":
        return ""
    return pushes.refusal(gitcall.parts(words[1:], cwd, names), limits)


def _jira(words, redirects, cwd, names, limits):
    return jira.refusal(words, limits.get("jira", ""))


def _ctl(words, redirects, cwd, names, limits):
    """pr-watch-ctl.sh with a word not given, its path and word as set before (CTL=…; "$CTL" shutdown)."""
    return ctlcall.refusal([paths.expand(word, names) for word in words[:2]], limits.get("ctl_words", []))


def _writes(words, redirects, cwd, names, limits):
    """A write outside the session's folders: a redirect, a file command, git in another folder."""
    targets = [(word, cwd) for word in writes.written(words, redirects)]
    if words and os.path.basename(words[0]) == "git":
        git = gitcall.parts(words[1:], cwd, names)
        folder = git.folder
        if gitcall.changes_folder(git):
            if folder is None:
                return f"{GUARD}: git runs in a folder it cannot read. Run it in your own folder."
            targets.append((folder, None))
        targets += [(word, folder) for word in gitcall.made(git)]
    return next((said for said in (paths.refusal(word, folder, names, limits.get("folders", []))
                                   for word, folder in targets) if said), "")


RULES: Tuple[Callable[[List[str], List[Tuple[str, str]], Optional[str], Dict[str, str], Dict], str], ...] = (
    _github, _pushes, _jira, _ctl, _writes)
