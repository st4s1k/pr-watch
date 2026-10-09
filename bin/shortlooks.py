"""The short passes' looks (bin/shortpass.py), a step of the watcher's check (bin/pr-watchd.py) after every repo was
read and before the review starts: the conflict check (bin/conflictpass.py, bin/rebase/: each open PR trial-merged
into main in pr-watch's own clone) and the failing checks (bin/checkpass.py: what the cards' read found red). Each
finds in code what may need a short pass, says it in one event line and puts the pass in line, decided as an
event. Something on GitHub changes only where gh posts as you. Never stops the check: a failure is one error
record per repo and look, closed once it works again."""
import importlib
import os
import sys
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import prwatch  # noqa: E402
import shortpass  # noqa: E402


def run(config, reads, background_on, ran_ok, full_list, event, swapped, at):
    """Each look on each repo the check read well. reads: {"prs": {repo name: its open PRs}, every repo, "cards":
    {repo name: its cards read now}, those read well}; background_on: background sessions run; ran_ok: the check's
    steps that worked ("<repo> watch", "<repo> login"); full_list: the repos whose PR list came back full (older PRs
    may be missing: none is forgotten); event(line): one events.log line; swapped(): ends the check when an update
    swapped the code meanwhile; at: the check's time stamp."""
    settings = prwatch.reread(config)
    for kind, name in shortpass.KINDS.items():          # each kind's look: its module's look(), FAILED and READS
        module = importlib.import_module(name)          # loaded only by this step

        def queue(repo, number, lines, why, data, private, kind=kind):
            if background_on or not why:
                background.tell(config, background.queue(settings, repo, number, lines, why, private=private,
                                                         short_pass={kind: data}))

        for repo in config["repos"]:
            title = repo["name"]
            if f"{title} watch" not in ran_ok or title not in reads[module.READS]:
                continue
            now_repo = prwatch.reread(config, repo)[1] or repo   # its Auto review and rules as they are now
            try:
                for line in module.look(settings, now_repo, reads[module.READS][title], background_on,
                                        posts=f"{title} login" in ran_ok, forget=title not in full_list, queue=queue,
                                        log=event):
                    prwatch.log_action(config["state_dir"], line)
                prwatch.recovered(module.SOURCE, f"{title}: {module.FAILED}", state_dir=config["state_dir"], repo=title)
            except Exception as failure:
                swapped()
                prwatch.report(module.SOURCE, "warning", f"{title}: {module.FAILED}",
                               detail=f"{prwatch.one_line(failure)}\n{traceback.format_exc()}", fix_hint="Nothing was "
                               "posted; reviews go on. It is tried again at the next check.",
                               state_dir=config["state_dir"], at=at, repo=title, recovers=True)
