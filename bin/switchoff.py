"""A switch turned off takes the PRs it stops off the review queue at once (<state_dir>/background/queue.json,
bin/background.py), called by prwatch.save_config with the config keys a save turned off: automatic review (every
one it decides: none a more specific rule turns back on), a repo's Auto review (that repo's) and, for both, not the
ones asked for with Review now (you asked: off is Only when you ask, they still start), and My PRs' Auto review
(bin/minereview.py: the private reviews in line by themselves). A running pass is left alone. One actions.log line
per PR. since(): since when settings.log says a switch is off, for the line of a PR that does not start
(bin/background.py)."""
import fcntl
import json
import os
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import autotakes  # noqa: E402
import minereview  # noqa: E402
import prwatch  # noqa: E402


def rows(config):
    """(the config key that went off, which queue entries it stops, why they leave), one per switch. A switch stops
    the PRs it decides for their authors (bin/autotakes.py): not those a more specific rule turns back on."""
    repos = {repo["name"]: repo for repo in config["repos"]}

    def decides(entry, off):
        repo = repos.get(entry.get("repo"))
        return repo is None or autotakes.off(config, repo, entry) == off
    yield "auto_review.enabled", lambda entry: decides(entry, "off"), autotakes.WORDS["off"]
    for name in repos:
        yield (f"repos.{name}.auto_review", lambda entry, name=name: entry.get("repo") == name and decides(entry, "repo off"),
               autotakes.WORDS["repo off"].format(name))
    yield minereview.KEY, minereview.stops, minereview.OFF


def drop(config, off):
    """The keys in `off` went from on to off in this save: what each stops leaves the queue."""
    for key, which, why in rows(config):
        if key in off:
            drop_from_line(config, which, why)


def drop_from_line(config, which, why):
    """The queue entries `which` says (a function of the entry) taken off the line, each with one actions.log line."""
    path = os.path.join(config["state_dir"], "background", "queue.json")
    if not os.path.exists(path):
        return
    with open(path + ".lock", "w") as lock:             # background.locked: one writer at a time
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            with open(path) as source:
                entries = json.load(source)
        except (OSError, ValueError):
            return
        if not isinstance(entries, list):
            return
        gone = [entry for entry in entries if isinstance(entry, dict) and which(entry)]
        if gone:
            prwatch.write_json(path, [entry for entry in entries if entry not in gone])
    for entry in gone:
        prwatch.log_action(config["state_dir"], f"{entry.get('repo')} PR {entry.get('pr')}: background review dropped "
                                                f"from the queue: {why}")


def since(config, key):
    """" since 17:43": when settings.log last says `key` went off; "" when it does not say."""
    try:
        with open(os.path.join(config["state_dir"], prwatch.SETTINGS_LOG)) as log:
            lines = log.read().splitlines()
    except OSError:
        return ""
    line = next((line for line in reversed(lines) if key in line), "")
    if f"{key}: true → false" not in line:
        return ""
    try:
        return f" since {prwatch.when(line.split(' ', 1)[0], datetime.now(timezone.utc))}"   # the log's own clock
    except ValueError:
        return ""
