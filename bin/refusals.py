"""The steps Claude Code refused a background session (its don't-ask mode), in the Errors panel: one warning per step,
named by the pass's kind as the logs name it (bin/background.py's noun(): "Failing-check pass of api #74: a step was
refused: …"), with a hint about that kind's list (its allowed_tools()), so the gap is seen where it is. Read from the
session's own log at the end of its pass and when its window closes, never while it runs. A pass of the same kind in
the repo with none refused closes them; an update closes every kind's (the step may be on its list now)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import presence  # noqa: E402
import prwatch  # noqa: E402
import sessionfile  # noqa: E402

SOURCE = "background reviews"                          # in the Errors panel, beside the passes' other records
REFUSED = ": a step was refused: "
HINT = ("The session went on without it, or found another way. pr-watch's list of what a {what} may run lacks this "
        "step: Copy details and send it to whoever keeps your pr-watch.")


def title(what, repo_name):
    """How a refusal's message starts, by the pass's kind: "Failing-check pass of api #"."""
    return f"{what[:1].upper()}{what[1:]} of {repo_name} #"


def told(config, record, what, repo):
    """The steps refused in the session of `record`, a pass of kind `what` (repo: its config entry, None when removed
    since), each in errors.log once; record["refused"] keeps what was said."""
    path = presence.transcript(record["session"])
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
        prwatch.report(SOURCE, "warning", f"{title(what, record['repo'])}{record['pr']}{REFUSED}"
                       f"{prwatch.one_line(step, 120)}", detail=step, fix_hint=HINT.format(what=what),
                       link=prwatch.pr_url(repo, int(record["pr"])) if repo else None, state_dir=config["state_dir"],
                       repo=record["repo"])


def may_work(state_dir):
    """After an update: the steps every kind of pass was refused may be on its list now; their records close."""
    prwatch.recovered_if(state_dir, lambda record: record.get("source") == SOURCE
                         and REFUSED in (record.get("message") or ""))
