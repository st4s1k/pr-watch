"""The steps Claude Code refused a background session (its don't-ask mode), in the Errors panel: one record per step,
named by the pass's kind as the logs name it (bin/background.py's noun(): "Failing-check pass of api #74: a step was
refused: …"), a warning with a hint about that kind's list (its allowed_tools()), so the gap is seen where it is. A
step kept off on purpose (KEPT_OFF) is no gap: it is info, its hint names the tool that does the same, so nobody is
asked to add it. Read from the session's own log at the end of its pass and when its window closes, never while it
runs. A pass of the same kind in the repo with none refused closes them; an update closes every kind's (the step may
be on its list now)."""
import os
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from core import sessionfile  # noqa: E402

SOURCE = "background reviews"                          # in the Errors panel, beside the passes' other records
REFUSED = ": a step was refused: "
HINT = ("The session went on without it, or found another way. pr-watch's list of what a {what} may run lacks this "
        "step: Copy details and send it to whoever keeps your pr-watch.")
# Kept off on purpose, by the tool every pass has that does the same: git grep's -O<pager> runs a command (off the
# private and failing-check lists: bin/gitreads.py), and a grep, cat, ls or find in Bash is what the Grep, Read and
# Glob tools do.
KEPT_OFF = {"git grep": "Grep", "grep": "Grep", "cat": "Read", "ls": "Glob", "find": "Glob"}
NOT_A_READ = {"find": ("-exec", "-ok", "-delete", "-fprint", "-fls")}   # options that make one more than a read
KEPT_OFF_HINT = "Nothing to add to the list: the {tool} tool does the same. The session went on without it, or found " \
                "another way."


def title(what, repo_name):
    """How a refusal's message starts, by the pass's kind: "Failing-check pass of api #"."""
    return f"{what[:1].upper()}{what[1:]} of {repo_name} #"


def kept_off(step):
    """The tool that does what `step` tried when the step is kept off on purpose (KEPT_OFF), None for a gap: also for
    a step that is more than one plain command (`grep x f | sh`, two lines) or more than a read (`find . -delete`:
    NOT_A_READ), which no tool does the same as."""
    lexer = shlex.shlex(step, posix=True, punctuation_chars=True)
    lexer.commenters = ""                              # a # inside a word is no comment to the shell (`a#b; rm x`)
    try:
        words = list(lexer)
    except ValueError:                                 # an unclosed quote
        return None
    if not words or any(mark in step for mark in ("`", "$(", "\n")) \
            or any(word and set(word) <= set("();<>|&") for word in words):
        return None
    name = " ".join(words[:2]) if words[:2] == ["git", "grep"] else words[0]
    if any(word.startswith(NOT_A_READ.get(name, ())) for word in words[1:]):
        return None
    return KEPT_OFF.get(name)


def told(config, record, what, repo):
    """The steps refused in the session of `record`, a pass of kind `what` (repo: its config entry, None when removed
    since), each in errors.log once; record["refused"] keeps what was said."""
    path = health.transcript(record["session"])
    said = record.get("refused") or []
    steps = sessionfile.refused_steps(path) if path else []
    new = [step for step in steps if step not in said]
    if path and not steps:                             # a pass of this kind and repo with none: the old ones close
        prwatch.recovered(SOURCE, title(what, record["repo"]), state_dir=config["state_dir"], prefix=True,
                          repo=record["repo"])
    if not new:
        return
    record["refused"] = said + new
    for step in new:
        tool = kept_off(step)
        prwatch.report(SOURCE, "info" if tool else "warning", f"{title(what, record['repo'])}{record['pr']}{REFUSED}"
                       f"{prwatch.one_line(step, 120)}", detail=step,
                       fix_hint=KEPT_OFF_HINT.format(tool=tool) if tool else HINT.format(what=what),
                       link=prwatch.pr_url(repo, int(record["pr"])) if repo else None, state_dir=config["state_dir"],
                       repo=record["repo"])


def may_work(state_dir):
    """After an update: the steps every kind of pass was refused may be on its list now; their records close."""
    prwatch.recovered_if(state_dir, lambda record: record.get("source") == SOURCE
                         and REFUSED in (record.get("message") or ""))
