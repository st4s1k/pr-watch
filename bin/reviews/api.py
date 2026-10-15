"""Reviews, a plugin (README.md beside it: what it takes, what it gives, the files it owns): the review passes PR Watch
runs in Claude Code sessions. Moved in parts: here are a pass's six steps, its status loop, its lock's body and what
its card shows, a PR's mark, what the review did, a session's tool calls, the model per kind of session and Claude
Code's own, the sessions' log and memory, the switches that take PRs off the queue, and the state folder's records.
The queue, the starts, the tmux sessions and their turn stay at the top for the next parts (bin/background.py).

It hooks Save's two points (register()); the top calls the rest of what it gives here. Each name is typed where it is
defined; tests/typecheck.py checks the types."""
import sys
import typing

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import (actions, calls, claudedefaults, history, lockbody, memory, messages, models,  # noqa: E402
                     passcard, passloop, passmark, records, steps, stepsfile, switchoff, workflows)

if typing.TYPE_CHECKING:                               # types only: the contract's names are the functions below
    from core.host import Host


def register(host: "Host", stops: switchoff.RowsOf) -> None:
    """Save's two points: a kind of review compared by the model and effort it runs with (save.compare), and a
    switch a save turned off takes the PRs it stops off the queue (save.done). stops: which PRs each switch stops, of
    a config (bin/autotakes.py rows())."""
    host.on("save.compare", models.as_read)
    host.on("save.done", lambda config, changed: switchoff.saved(config, changed, stops(config)))


# the state folder (<state_dir>/background/) and what its records say: a session's tmux name, a PR's latest pass
home, load, session_name, reopened_name, REOPENED = (records.home, records.load, records.session_name,
                                                     records.reopened_name, records.REOPENED)
latest, session_at, held_copies = records.latest, records.session_at, records.held_copies
# a pass's six steps: its status file (the step it is on, the steps it skips), a private review's skips
REVIEW_STEPS, PRIVATE_SKIPS = steps.REVIEW_STEPS, steps.PRIVATE
begin_status, read_status, skipped_steps = steps.begin, steps.read, steps.skipped
# a pass's status loop (review-status.py): begun, finished, stopped; the card's steps kept at a private review's end
status_path, status_line, session_folder, pass_record = (passloop.status_path, passloop.status_line,
                                                         passloop.session_folder, passloop.pass_record)
pass_minutes = passloop.minutes_in
begin_pass, finish_pass, keep_steps, end_private = (passloop.begin, passloop.finish, passloop.keep_steps,
                                                    passloop.end_private)
stop_pass, drop_status, stop_status_loops, NO_LOCK = (passloop.stop, passloop.drop_status, passloop.stop_loops,
                                                      passloop.NO_LOCK)
# what the loop reads and writes: the session's log, the step starts and what the lock shows, the lock's body
SessionLog, actions_per_step = actions.SessionLog, actions.per_step
load_starts, save_starts, lock_shows = stepsfile.load_starts, stepsfile.save_starts, stepsfile.shown
running_body, final_steps, final_body, finished_steps = (lockbody.running_body, lockbody.final_steps,
                                                         lockbody.final_body, lockbody.finished_steps)
utc_time = lockbody.utc_time                           # a time every reader of a PR shares: "08:57 UTC (11:57 GMT+3)"
workflow_tables = workflows.workflow_tables
# what the reviewing card shows of a pass this Mac runs, never from GitHub: while it runs, and once it ended
pass_progress, pass_reviewed = passcard.progress, passcard.reviewed
# a PR's mark: what is news since it, what a pass's end records
others_since, keep_silent, since_line = passmark.others_since, passmark.keep_silent, passmark.since_line
no_mark_refused, carried_findings, found_marks = passmark.no_mark_refused, passmark.carried, passmark.found
# a session's tool calls: the why its descriptions give, the hook that refuses one without, a call that changes
why_refusal, call_changes, hook_settings = calls.why_refusal, calls.changes, calls.hook_settings
OWN_STEPS, EDITS, WHY_REFUSED = calls.OWN_STEPS, calls.EDITS, calls.WHY_REFUSED
# the model and effort per kind of session (Settings → Reviews, "Model per review")
model_of, model_flags, model_chosen, model_word = models.of, models.flags, models.chosen, models.word
kind_of, model_rules, model_defaults, clean_models, models_as_read = (models.kind_of, models.rules, models.defaults,
                                                                      models.clean, models.as_read)
OWN_MODEL, NAMED_MODELS, ANSWERING, IMPLEMENTING = (models.OWN, models.NAMED, models.ANSWERS,
                                                    models.IMPLEMENTING)
SESSION_KINDS, KIND_LABELS, PRIVATE_KINDS = models.KINDS, models.LABELS, models.PRIVATE
# Claude Code's own model in words and the effort each model runs at, for Settings' "Default" choices
claude_defaults = claudedefaults.own
# every session PR Watch starts, live or ended: sessions.log
session_started, session_ended, pass_found = history.started, history.ended, history.found
died_words, tidy_history, session_book, each_pass_once = history.died, history.tidy, history.book, history.each_once
history_lines, history_path, WINDOW_GONE, NO_LONGER_HELD = (history.lines, history.path_of, history.GONE,
                                                            history.NO_RECORD)
# the memory each running pass takes; a queue's average, for the question before a worker past 4
sample_memory, memory_per_review, MEMORY_LEAST = memory.sample, memory.per_review, memory.LEAST
# since when settings.log says a switch is off (what it stops leaves the queue at Save: register())
off_since = switchoff.since
# a message to one of your Claude sessions, at the answering model (core/messenger.py)
send = messages.send
