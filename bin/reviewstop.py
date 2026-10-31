"""What the reviews' sessions' files (bin/reviews/) take from the top: this module is their Top (bin/reviews/top.py),
passed in by each caller (`reviews.reads_now(reviewstop, config, …)`), or bound to it by the files' old names
(bin/jobfiles.py and its kin). Each part is the top's until its owner moves out: the queue, the starts, the turn and
a window's end (bin/background.py), the watcher's marks and state (prwatch), your private review's record
(bin/selfreview.py, bin/selfnews.py), what a review owes your session (bin/reviewowes.py), a dev session's end
(bin/devhands.py) and the automatic update's next try (bin/jobwait.py). Each goes through its module at call time, so
a test's patch reaches it; background and the others are imported there, since they import the old names, which
import this. Importing it registers the short passes' kinds (bin/shortpass.py): a process that loads no background,
such as `bin/jobwait.py retry`, still tells a conflict pass from a review. Its parts for the queue, the starts and
the turn (bin/reviews/topqueue.py's QueueTop) are bin/queuetop.py's."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import home  # noqa: E402
import prwatch  # noqa: E402
import refusals  # noqa: E402
import shortpass  # noqa: E402,F401  (the kinds the top registers)
from queuetop import (  # noqa: E402,F401  (QueueTop's parts: the queue's, the starts' and the turn's)
    WATCH, OUTSIDE, FULL_REVIEW, MINE_OFF, MINE_KEY, CLONING, FETCHING, STARTING, clock, gh, gh_text, gh_path,
    quiet_minutes, review_state_file, working_hours, review_decision, overdue, interval_of, reread, reread_repo,
    count_auto, claims_dir, fold_finished, login_ready, full_review, full_flag, full_due, switch_off, switch_author,
    switch_reason, mine_off, reviewed_at, private_kind, private_prompt, private_tools, private_flags, owed_lines,
    review_tools, review_flags, spec_sites, pass_kind, job_of, job_finished, kept_place, stop_over, try_again,
    make_folder, record_found, preparing_at, prepared, tidy_clone, every_pr, start_round, not_started, started_again,
    pr_key, go_on_next, paused, pause_turn, pause_ends, pause_after, plan_holds, plan_turn, usage_held, take_off_lock, queue_of,
    told_refusals, settle_reopened, keep_timer)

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


def live_claims(config, now=None):
    return prwatch.live_claims(config, now)


def agent_loaded(label):
    return prwatch.agent_loaded(label)


def config_passed_on():
    return home.explicit()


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


def dev_records(config):
    import devstart
    from chat.api import thread
    from tickets import api as tickets
    from health import api as health
    records = [*(one for one in [*devstart.read(config).values(), *thread.chats(config["state_dir"])]
                 if health.live(one) is not False),
               *tickets.started_windows(config["state_dir"])]           # a ticket's start, its parts too: its state machine's word
    return [{"tmux": record.get("tmux"), "session": record.get("session")}
            for record in records if isinstance(record, dict) and record.get("tmux")]


def how_ended(name):
    from core import tmux
    return tmux.ended(name)


def update_wait(config):
    from updates import api as updates
    return updates.read_state(prwatch.HOST, config).get("autoWait") or {}


def retry_update(config):
    import jobwait
    return jobwait.start(config)
