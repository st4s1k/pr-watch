"""What the reviews' sessions' files (bin/reviews/) take from the top: this module is their Top (bin/reviews/top.py),
passed in by each caller (`reviews.reads_now(reviewstop, config, …)`), or bound to it by the files' old names
(bin/jobfiles.py and its kin). Each part is the top's until its owner moves out: the queue, the starts, the turn and
a window's end (bin/background.py), the watcher's marks and state (prwatch), your private review's record
(bin/selfreview.py, bin/selfnews.py), what a review owes your session (bin/reviewowes.py), a dev session's end
(bin/devhands.py) and the automatic update's next try (bin/jobwait.py). Each goes through its module at call time, so
a test's patch reaches it; background and the others are imported there, since they import the old names, which
import this. Importing it registers the short passes' kinds (bin/shortpass.py): a process that loads no background,
such as `bin/jobwait.py retry`, still tells a conflict pass from a review."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import refusals  # noqa: E402
import shortpass  # noqa: E402,F401  (the kinds the top registers)

SOURCE, DONE_FILE, QUIET_FILE = refusals.SOURCE, prwatch.DONE_FILE, prwatch.QUIET_FILE


def end(config, repo_name, number, by):
    import background
    return background.end(config, repo_name, number, by=by)


def close_reopened(config, name, why):
    import background
    return background.close_reopened(config, name, why)


def reopenable(config, record):
    import background
    return background.reopenable(config, record)


def settle_one(config, sessions, name, now):
    import background
    return background.settle_one(config, sessions, name, now)


def save_sessions(config, sessions):
    import background
    background.save_sessions(config, sessions)


def tell(config, said):
    import background
    background.tell(config, said)


def queue(config, repo, number, lines, why, event):
    import background
    return background.queue(config, repo, number, lines, why, event=event)


def tick(config, needs, skip):
    import background
    return background.tick(config, needs, skip=skip)


def busy_workers(config, sessions):
    import background
    return background.slots(config, sessions)[0]


def minutes(config, key):
    import background
    return background.minutes(config, key)


def at_once(config, queue):
    return prwatch.at_once(config, queue)


def off_state(config):
    return prwatch.off_state(config)


def quiet_until(config, entry):
    return prwatch.quiet_until(config, entry)


def mark_of(folder, name):
    return prwatch.mark_of(folder, name)


def live_claims(config):
    return prwatch.live_claims(config)


def agent_loaded(label):
    return prwatch.agent_loaded(label)


def config_path():
    return prwatch.config_path()


def report(source, level, message, **fields):
    return prwatch.report(source, level, message, **fields)


def recovered(source, key, **fields):
    return prwatch.recovered(source, key, **fields)


def private_review(config, repo_name, number):
    import selfreview
    return selfreview.read(config, repo_name, number)


def fixed_locally(finding):
    import selfreview
    return finding.get("mark") == selfreview.LOCALLY


def start_path(config, repo_name, number, who):
    import selfreview
    return selfreview.start_path(config, repo_name, number, who)


def seen_path(config, repo_name, number):
    import selfnews
    return selfnews.seen_path(config, repo_name, number)


def owed(config, repo_name, number):
    import reviewowes
    return reviewowes.owed(config, repo_name, number)


def left(config, repo_name, number, by):
    import reviewowes
    reviewowes.left(config, repo_name, number, by)


def how_ended(name):
    import devhands
    return devhands.how_ended(name)


def update_wait(config):
    from updates import api as updates
    return updates.read_state(prwatch.HOST, config).get("autoWait") or {}


def retry_update(config):
    import jobwait
    return jobwait.start(config)
