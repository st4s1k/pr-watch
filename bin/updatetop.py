"""What the updates feature (bin/updates/) takes from the top: this module is its Top (bin/updates/top.py), passed
in by each caller (`updates.apply(prwatch.HOST, updatetop, config)`). Each part is the top's until its owner moves
out: the jobs that run now and what Update does to them (bin/jobfiles.py, from the review sessions), a job's end
(bin/jobwait.py), the shut-down state, the working hours, the watcher's next look, the network's records and the
notification (prwatch), the refused steps (bin/refusals.py) and the dashboard's restart on new code
(bin/updaterestart.py); the page's look (dashboard/looks.py) stays. Each goes through its module at call time, so a
test's patch reaches it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import refusals  # noqa: E402
import updaterestart  # noqa: E402

DASHBOARD = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "dashboard")


def off(config):
    return prwatch.off_state(config)


def after_hours(config):
    return prwatch.after_hours(config)


def next_look(config):
    """Seconds to the watcher's next try of a waiting automatic update: its next PR check, or its next start that
    looks for a release alone (every RELEASE_LOOK: Manual, after hours), whichever comes first."""
    return min(prwatch.check_every(config) or prwatch.RELEASE_LOOK, prwatch.RELEASE_LOOK)


def running_jobs(config):
    return jobfiles.running(config)


def stop_jobs(config, jobs):
    return jobfiles.stop(config, jobs)


def keep_for_jobs(config, version):
    return jobfiles.keep(config, version)


def job_ended(config):
    import jobwait                                     # here: jobwait imports this module
    return jobwait.ended(config)


def network_failure(failure, host, place, detail=None, state_dir=None):
    return prwatch.network_failure(failure, host, place, detail=detail, state_dir=state_dir)


def network_recovered(host, state_dir=None):
    prwatch.network_recovered(host, state_dir=state_dir)


def steps_may_work(state_dir):
    refusals.may_work(state_dir)


def after_update(state_dir, result, running):
    return updaterestart.after_update(state_dir, result, running)


def notify(config, text, group=None, subtitle=None):
    return prwatch.notify(config, text, group=group, subtitle=subtitle)


def whats_new_seen(state_dir):
    if DASHBOARD not in sys.path:                      # a command of bin/ (the dashboard's own folder is on its path)
        sys.path.append(DASHBOARD)                     # last: bin's modules keep their names
    import looks                                       # here: only the dashboard's status asks
    return looks.read(state_dir).get("whatsNewSeen")
