"""The reviews' Top, its parts for the queue, the starts and the turn (bin/reviews/topqueue.py's QueueTop):
bin/reviewstop.py gives them with its own. Each goes through its module at call time, so a test's patch reaches it;
the modules are imported there, since they import background or the old names, which import this. Each part goes once
its owner moves out (topqueue.py says which)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from reviews.api import fullreview  # noqa: E402
import minereview  # noqa: E402
import preparing  # noqa: E402
import prwatch  # noqa: E402

WATCH = os.path.join(HERE, "watch-prs.py")
OUTSIDE, FULL_REVIEW, MINE_OFF, MINE_KEY = prwatch.OUTSIDE, fullreview.KEY, minereview.OFF, minereview.KEY
CLONING, FETCHING, STARTING = preparing.CLONE, preparing.FETCH, preparing.START


# the settings and the watcher's check
def clock():
    return prwatch.clock()


def gh(host, *args, timeout=120):
    return prwatch.gh(host, *args, timeout=timeout)


def gh_text(host, *args, timeout=30):
    return prwatch.gh_text(host, *args, timeout=timeout)


def gh_path():
    return prwatch.gh_path()


def quiet_minutes(config):
    return prwatch.quiet_minutes(config)


def review_state_file(config, repo):
    return prwatch.review_state_file(config, repo)


def working_hours(config, now):
    return prwatch.working_hours(config, now)


def review_decision(config, repo, lines, now=None, hours=True, author=None, asked=False):
    return prwatch.review_decision(config, repo, lines, now=now, hours=hours, author=author, asked=asked)


def overdue(config, entry, now):
    return prwatch.overdue(config, entry, now)


def interval_of(config):
    return prwatch.interval_of(config)


def reread(config):
    return prwatch.reread(config)


def reread_repo(config, repo):
    return prwatch.reread(config, repo)


def count_auto(config):
    prwatch.count_auto(config)


def claims_dir(config):
    return prwatch.claims_dir(config)


def fold_finished(repo, number, source, state_dir):
    return prwatch.fold_finished(repo, number, source, state_dir)


def login_ready(config, claude, now):
    from health import api as health
    return health.ready(prwatch.HOST, config, claude, now)


# Review now's full review, the switches that decide for an author, My PRs' Auto review
def full_review(entry):
    return fullreview.pressed(entry)


def full_flag(entry):
    return fullreview.flag(entry)


def full_due(repo, number, private):
    return fullreview.due(repo, number, private)


def switch_off(config, repo, entry):
    import autotakes
    return autotakes.off(config, repo, entry)


def switch_author(config, repo, entry):
    import autotakes
    return autotakes.author(config, repo, entry)


def switch_reason(config, repo, entry):
    import autotakes
    return autotakes.reason(config, repo, entry)


def mine_off(config, entry):
    return minereview.stopped(config, entry)


# your private reviews (My PRs)
def reviewed_at(config, repo, number, pr):
    import background
    return background.reviewed_at(config, repo, number, pr)


def private_kind(record, entry):
    import selfrecheck
    return selfrecheck.kind(record, entry)


def private_prompt(config, repo, number, session, name, limit, stay, here, kind):
    import selfreview
    return selfreview.prompt(config, repo, number, session, name, limit, stay, here, kind)


def private_tools(config, repo_name, spelled, here, number):
    import selftools
    return selftools.allowed_tools(config, repo_name, spelled, here, number)


def private_flags(config, repo_name, spelled):
    import selftools
    return selftools.launch_flags(config, repo_name, spelled)


def owed_lines(config, repo_name, number):
    import reviewowes
    return reviewowes.start_lines(config, repo_name, number)


# a review of someone else's PR
def review_tools(config, own, here, spelled):
    import reviewtools
    return reviewtools.allowed_tools(config, own, here, spelled)


def review_flags(config):
    import reviewtools
    return reviewtools.launch_flags(config)


def spec_sites():
    import reviewtools
    return reviewtools.SPEC_SITES


# what a pass's session does, in words
def pass_kind(config, repo_name, number, entry, private_kind):
    import sessionjob
    return sessionjob.pass_kind(config, repo_name, number, entry, private_kind)


def job_of(config, record):
    import sessionjob
    return sessionjob.job_of(config, record)


def job_finished(config, record):
    import sessionjob
    return sessionjob.finished(config, record)


# a pass stopped: its place in line kept, its one more try
def kept_place(entry):
    import passstop
    return passstop.kept(entry)


def stop_over(config, sessions, name, record, now, lock_why, why, detail):
    import passstop
    return passstop.stop(config, sessions, name, record, now, lock_why, why, detail)


def try_again(config, repo, record, retried):
    import passstop
    return passstop.again(config, repo, record, retried=retried)


# a pass's folder, what it found, its card while it starts, the clone's tidy-up
def make_folder(clone, repo, number, path):
    import passfolder
    return passfolder.make(clone, repo, number, path)


def record_found(config, ended):
    import passfound
    passfound.record(config, ended)


def preparing_at(config, repo_name, entry, what):
    preparing.mark(config, repo_name, entry, what)


def prepared(config):
    preparing.clear(config)


def tidy_clone(config, repo_name, where, sessions):
    import clonetidy
    clonetidy.when_idle(config, repo_name, where, sessions)


# the starts that fail
def every_pr(why):
    import startfail
    return startfail.EveryPr(why)


def start_round(config, failing, now):
    import startfail
    return startfail.Round(config, failing, now)


def not_started(config, failing, repo, entry, failure, now):
    import startfail
    return startfail.not_started(config, failing, repo, entry, failure, now)


def started_again(config, failing, key):
    import startfail
    startfail.started_again(config, failing, key)


def pr_key(name, pr):
    import startfail
    return startfail.pr_key(name, pr)


# a paused pass, Claude's plan limit, a lock left on a PR, the queue a pass is in
def go_on_next(config, full, now):
    import pausepass
    return pausepass.go_on_next(config, full, now)


def paused(record):
    import pausepass
    return pausepass.paused(record)


def pause_turn(config, name, record, now):
    import pausepass
    return pausepass.turn(config, name, record, now)


def pause_ends(record, config):
    import pausepass
    return pausepass.ends_at(record, config)


def pause_after(record, minutes, config):
    import pausepass
    return pausepass.after(record, minutes, config)


def plan_holds(config, now):
    import planlimit
    return planlimit.holds(config, now)


def usage_held(config, kind, now):
    return prwatch.HOST.held(config, kind, now)


def plan_turn(config, sessions, name, record, now):
    import planlimit
    return planlimit.turn(config, sessions, name, record, now)


def take_off_lock(config, repo, number, why):
    import stoppedlock
    return stoppedlock.take_off(config, repo, number, why)


def queue_of(entry):
    from reviews.api import reviewqueues
    return reviewqueues.queue_of(entry)


def told_refusals(config, record, what, repo):
    import refusals
    refusals.told(config, record, what, repo)


# the reopened sessions and the review timer, until part 5 moves them
def settle_reopened(config, now):
    import background
    return background.settle_reopened(config, now)


def keep_timer():
    import background
    background.keep_timer()
