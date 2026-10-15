# reviews

The review passes PR Watch runs in Claude Code sessions: a pass's six steps and its status loop, the lock's body and
what the reviewing card shows, a PR's mark, what the review did, a session's tool calls, the model per kind of session,
the sessions' log and memory, the switches that take PRs off the queue, the state folder's records, and the sessions'
files: the running jobs, a first prompt, what a running review reads, a start between two checks, a finished window's
end and the rogue sessions. It moves in from the top in parts (the item "Move-out: reviews into a plugin"). Here now, one job per module:

- `steps.py`: the six steps of a pass, its status file (the step it is on, the steps it skips from its start) and what
  the lock and the card say of them.
- `passloop.py`: a pass's status file and its loop (`bin/review-status.py`, run by its path): begun with the pass,
  its finished steps kept at its end, stopped with it (`stop_loops()`, which was `prwatch.stop_status_loops`).
- `stepsfile.py`: `<status>.steps.json`, the loop's file beside the status: where each step began in the session's
  log, what the running lock shows, the finished steps.
- `lockbody.py`: the body of the "reviewing" lock while the pass runs and once it ended, within GitHub's size limit.
- `stepper.py`: the stepper the lock opens with under its line of words: one coloured bar and name per step, as math.
- `workflows.py`: the lock's tables of the workflows attached to a pass.
- `passcard.py`: what the reviewing card reads of a pass's files, never GitHub.
- `actions.py`: what the review did, in plain words, per step, from the session's own log.
- `passmark.py`: a PR's mark: what is news since the last pass, what a pass's end records.
- `calls.py`: a session's tool calls judged: the why each description gives, the hook that refuses one without it,
  a call that changes something.
- `models.py`: the model and effort each kind of session runs with (Settings → Reviews, "Model per review"); Claude
  Code's own by default.
- `claudedefaults.py`: Claude Code's own model and effort, which a session runs with when PR Watch passes none, for
  Settings' "Default (…)" choices. Read from Claude Code's settings and a session's transcript, never written.
- `history.py`: `sessions.log`, every session PR Watch starts, live or ended.
- `memory.py`: the memory each running pass takes, and a queue's average.
- `switchoff.py`: a switch turned off takes the PRs it stops off the queue, told by Save's save.done point; since
  when it is off.
- `records.py`: the state folder (`<state_dir>/background/`) and what its records say of a session.
- `messages.py`: a message to one of your Claude sessions: core's messenger with Claude Code's session list and the
  answering model.
- `top.py`: the `Top`, what the sessions' files need of the top until it moves (the queue, the starts, the turn, a
  window's end, the watcher's marks, your private review's record, what a review owes your session).
- `jobfiles.py`: the jobs that run now, Update's stop, and the sessions' links to pr-watch's scripts, with the versions
  kept for them.
- `jobwait.py`: a job's end tries the automatic update that waits for it, at once.
- `firstprompt.py`: a new session's first prompt, kept off tmux's command line in the session's job folder.
- `readsnow.py`: what the review of a PR that runs now reads, so the queue never starts a second pass for that head.
- `startsoon.py`: a queued review starts while its queue has a free worker: after a repo's look, and between checks.
- `sessionend.py`: a finished review's window: when it closes, what `actions.log` says then, what its card says.
- `rogue.py`: the rogue sessions, looked for at every check and on the Sessions sheet, and End it on a red row.

DECISIONS.md: "Reviews run in the background", "A review shows on the PR what it did", "A reviewing card lists the
review's six steps and what it did, live, from the pass's own files", "A review's commands say why, and pr-watch's own
sessions are held to it", "Each kind of session has its own model and effort", "Every session PR Watch starts is kept
4 weeks, live or ended", "A pass never starts for a head already reviewed with nothing new since".

## What it takes

- From core: `core.files` (a file written whole, under its lock), `core.log` (one line in `actions.log`, one line of
  text, `settings.log`'s name), `core.clock` (stamps, the clock, "14:41"), `core.commands` (`ps` for the status loops
  and the memory, `git rev-parse` for a checkout's top), `core.messenger` (one message to a session's socket).
- From the health feature's api: `TMUX_PREFIX` (a session's tmux name starts with it); Claude Code's session list
  (`send()`); Claude Code's folder and a session's transcript (`claude_defaults()`).
- From the host: Save's two points, `save.compare` and `save.done` (`register()`).
- From core, for the sessions' files: `core.tmux` and `core.tools` (the windows, a window's clients, tmux's place),
  `core.commands` (`ps` for the jobs and the rogue processes), `core.installed` (the copy a session's link points at).
- From the short passes' api: a record's kind and noun (a short pass ends and counts as its own kind of job). From the
  threads' api: your session's messages to the review and what waits for its answer. From the updates' api: a job in
  words, as the automatic update's wait names it (`job_ended()`).
- From the top, as a `Top` (`top.py`; the app's is `bin/reviewstop.py`): a pass's Stop and a reopened window's close,
  whether a session reopens, the turn of one session and `sessions.json`'s save, what a turn said, the queue and the
  start step, the busy workers and how many may run, a pass's minutes, the shut-down state, the quiet wait, the
  watcher's marks and the live claims, the LaunchAgent, this install's config, the Errors panel, your private
  review's record and a finding fixed locally, its start and seen files, what a review owes your session, a dev
  session's end, the automatic update's wait and its next try.
- From the top, as arguments: `gh` (`prwatch.gh`: what is news since a PR's mark, `others_since()`); the windows'
  processes (`rogue.windows`: the memory of a running pass, `sample_memory()`); a queue's kinds of session
  (`reviewqueues.KINDS[queue]`: `memory_per_review()`); which queue entries each switch stops (`autotakes.rows()`:
  `register()`, for the drop at a save); Settings' pattern of a list (`settings.api.one_of`: `model_rules()`); a
  pass's short-pass kind, your private review's kind, its latest pass and Review now (`kind_of()`); what a session
  does, in words (`bin/sessionjob.py`: `session_started()`).
- From the environment: `HOME` (`~/.claude/projects/<project>/<session>.jsonl`, a session's log for the action
  counts); `ANTHROPIC_MODEL` and `CLAUDE_CODE_EFFORT_LEVEL` (Claude Code's own model and effort, as Claude Code picks
  them: `claude_defaults()`).

## What it gives

It hooks Save's two points (`register(host, stops)`, from `bin/prwatch.py`): `save.compare` compares a kind of
review by the model and effort it runs with, so the first Save, which writes each kind's default out, changes nothing;
`save.done` takes what a switch turned off stops off the queue. The top calls the rest of its api. Each name is typed.

| Name | What it gives | Who calls it |
|---|---|---|
| `home`, `load`, `session_name` | the state folder `<state_dir>/background/<parts>`; a JSON file read as the kind it should be; a PR's tmux name | `bin/background.py` (keeps them as its own names for its many callers) |
| `reopened_name`, `REOPENED`, `latest`, `session_at`, `held_copies` | a reopened session's tmux name and its end; a PR's latest pass (`past.json`); the session in a window; the folders reopened sessions hold | `bin/background.py`, `bin/sessionend.py`, `bin/threadreview.py`, `bin/readsnow.py`, `dashboard/server.py`, … |
| `REVIEW_STEPS`, `PRIVATE_SKIPS` | the six steps; the steps a private review skips | `bin/review-status.py`, `bin/selfstart.py`, `bin/cardread.py` |
| `begin_status`, `read_status`, `skipped_steps` | a pass's first status; (step, detail, waiting) of its status file; the steps it skips | `bin/review-status.py`, `tests/test_decisions.py` |
| `status_path`, `status_line`, `session_folder`, `pass_record`, `pass_minutes` | a pass's status file; start-pass's line of it; a session's log folder; what its start kept; how long it has run | `bin/watch-prs.py`, `bin/selfstart.py`, `bin/selfreview.py`, `bin/review-status.py` |
| `begin_pass`, `finish_pass`, `keep_steps`, `end_private` | a pass's status and loop begun; `--final` run; the card's finished steps kept; a private review's end | `bin/watch-prs.py`, `bin/selfstart.py` |
| `stop_pass`, `drop_status`, `stop_status_loops`, `NO_LOCK` | a stopped pass's loop and status gone; an ended pass's status and skips gone; the loops of a status file stopped; a loop with no lock | `bin/background.py`, `bin/watch-prs.py`, `bin/selfstart.py` |
| `SessionLog`, `actions_per_step` | a session's tool calls, read as the log grows; each call in its step | `bin/review-status.py` |
| `load_starts`, `save_starts`, `lock_shows` | the step starts of this session's log; them and what the lock shows, kept for the card | `bin/review-status.py` |
| `running_body`, `final_steps`, `final_body`, `finished_steps`, `workflow_tables` | the lock's body while it runs and once it ended, the card's finished steps, the workflows' tables | `bin/review-status.py` |
| `utc_time` | a time every reader of a PR shares: "08:57 UTC (11:57 GMT+3)" | `bin/planlimit.py` (the lock's dismissal: when a pass goes on after the plan's reset) |
| `pass_progress`, `pass_reviewed` | what the reviewing card shows of a running pass, and of the last one that ended | `bin/background.py`, `bin/sessionend.py` |
| `others_since`, `keep_silent`, `since_line`, `no_mark_refused`, `carried_findings`, `found_marks` | who wrote since a PR's mark; the silent approvals kept; start-pass's since line; why end-pass refuses `--no-mark`; what a new mark keeps; what a pass's end records it found (ready, held, clean, your approval dropped) | `bin/watch-prs.py` |
| `why_refusal`, `call_changes`, `hook_settings` | why a session's call is refused; whether it changes something; the session's hook | `bin/background.py` (`why`, its starts), `bin/threadreview.py` |
| `OWN_STEPS`, `EDITS`, `WHY_REFUSED` | pr-watch's own scripts (no why needed); the tools that edit a file; the hook's refusal | `bin/newerreview.py`, tests |
| `model_of`, `model_flags`, `model_chosen`, `model_word`, `kind_of` | a kind's model and effort; claude's flags; what a start passes and keeps; a session's model in words; a pass's kind | `bin/background.py`, `bin/threadreview.py`, `bin/ticketstart.py`, `dashboard/modelweek.py`, `dashboard/sessionsheet.py` |
| `model_rules`, `model_defaults`, `clean_models`, `models_as_read` | Settings' rules and defaults of each kind; the keys Save keeps; the config as sessions read it | `bin/setup.py`, `dashboard/settingsread.py`, `bin/reviewsave.py`, `bin/prwatch.py` |
| `OWN_MODEL`, `NAMED_MODELS`, `ANSWERING`, `IMPLEMENTING`, `SESSION_KINDS`, `KIND_LABELS`, `PRIVATE_KINDS` | Claude Code's own model; the models a row names (Opus, Sonnet); the kinds of the review answering your session and of a ticket's session; every kind and its row; your private passes' kinds | `claudedefaults.py`, `bin/reviewqueues.py`, `bin/passfound.py`, … |
| `session_started`, `session_ended`, `pass_found`, `died_words`, `tidy_history` | `sessions.log`'s start, end and "found" lines; a session that died, in words; each check's tidy | `bin/background.py`, `bin/ticketstart.py`, `bin/threadreview.py`, `bin/passfound.py`, `bin/rogue.py` |
| `session_book`, `each_pass_once`, `history_lines`, `history_path`, `WINDOW_GONE`, `NO_LONGER_HELD` | every session the log knows; each pass once; the log's lines and path; the words of a gone window and of one no record holds | `dashboard/sessionsheet.py`, `dashboard/modelweek.py`, `claudedefaults.py`, `bin/devhands.py`, … |
| `sample_memory`, `memory_per_review`, `MEMORY_LEAST` | each running pass's peak memory; a queue's average; how many it needs | `bin/background.py`, `dashboard/workerask.py` |
| `off_since` | since when a switch is off (what it stops leaves the queue at a save: `register`) | `bin/background.py`, `bin/autotakes.py` |
| `send` | a message to one of your Claude sessions, at the answering model: (status, notice) | `bin/threadcarry.py`, `bin/threadsender.py`, `bin/ticketstart.py`, `bin/skilltalk.py` |
| `claude_defaults` | Claude Code's own model in words and the effort each model runs at, for Settings' "Default (…)" choices | `dashboard/settingsread.py` |
| `register` | Save's two points hooked: the kinds compared as sessions read them, the drop of what a switch turned off stops | `bin/prwatch.py` (the app's host) |
| `TIMER` | the review timer's window | `bin/background.py`, `rogue.py` |
| `running_jobs`, `stop_jobs`, `job_ended`, `keep_for_jobs`, `KEPT_VERSIONS` | the jobs that run now; Update's stop; a job's end tries a waiting update; the version kept for running jobs and its folder | `bin/updatetop.py`, `bin/jobwait.py`, `bin/background.py` (through the old names) |
| `link_scripts`, `prune_links`, `job_scripts`, `jar_script`, `ctl_script`, `ctl_tools`, `script_tools` | a session's link to the scripts and the gone ones pruned; the scripts it runs; the allowed-list rules for them | `bin/background.py`, `bin/reviewtools.py`, `bin/selfreview.py`, `bin/fixtools.py`, `bin/devhands.py`, `bin/threadreview.py` |
| `first_prompt_command`, `drop_first_prompt` | what tmux runs to start a session with its first prompt; the file of a start that failed | `bin/background.py`, `bin/devhands.py`, `bin/threadreview.py`, `bin/ticketmine.py` |
| `reads_now`, `pass_reads`, `already_read`, `entry_reads`, `thread_reads`, `thread_busy`, `private_pass`, `sessions_of`, `THREAD_FILES` | what the running review of a PR reads; what a pass read before its end; a queue entry's head; the review answering your session | `bin/background.py`, `bin/mineevent.py`, `bin/newerreview.py`, `bin/passstop.py`, `bin/threadread.py`, `bin/selfreview.py` |
| `queue_events`, `worker_free`, `after_look`, `start_due`, `worker_freed`, `start_stepped`, `needs_of`, `FREED` | the check's events queued; a free worker; the start after a repo's look; the tick's start between checks; the marks of a freed worker and of a start step | `bin/pr-watchd.py`, `bin/prwatch.py`, `bin/background.py`, `bin/passstop.py`, `bin/pausepass.py` |
| `closing`, `pass_closing`, `close_why`, `reopened_why`, `finished_line`, `window_ended`, `forget_ended`, `past_session`, `end_when_clean` | what a finished window's card says of its end; why it closes now; the lines of its end; a PR's latest closed session; a clean review's end at its last mark | `bin/background.py`, `dashboard/server.py`, `dashboard/sessionsheet.py`, `dashboard/mine.py` |
| `rogue_windows`, `rogue_scan`, `rogue_rows`, `rogue_check`, `rogue_count`, `own_parts`, `held_sessions`, `end_rogue` | the windows on PR Watch's server; what runs and what is held; the rogue sessions and each check's warning; PR Watch's own parts; End it | `bin/background.py`, `dashboard/sessionsheet.py` |

The top's old names (`bin/jobfiles.py`, `bin/firstprompt.py`, `bin/readsnow.py`, `bin/startsoon.py`,
`bin/sessionend.py`, `bin/rogue.py`, and `bin/jobwait.py`'s `ended`) are these names bound to the app's `Top`, for
their callers until they move.

## The files it owns

In `<state_dir>/background/` (`home()`), per pass `pr-watch-<repo>-<PR>/`: `status` (line 1 "<step> <what is
happening>", line 2 what it waits for), `status.skipped.json` (the steps it skips, with why), `status.steps.json` (the
loop's step starts, what the lock shows, the finished steps), `status.pass.json` (what its start kept: marker, head,
the loop's pid, the session's folder, when it began; and its end's open comments), `status.log` (the loop's output),
and the session's `status.workflows`, `status.agents.json`, `status.interval`. `<state_dir>/sessions.log`: one JSON
line per start, end, move and "found". Also in `background/`: `ended.json` (a window that closed with nothing to
answer, for its card), `rogue.json` (the last check's rogue sessions), and the marks `freed`, `freed.<queue>` and
`start-step`. `<state_dir>/jobs/<session>/`: a session's link to the scripts and its first prompt;
`<state_dir>/app-old/<version>/`: a version kept for the jobs that run on it.

It reads, and the top still writes: `background/queue.json` (it drops entries when a switch goes off, under its lock),
`background/sessions.json`, `reopened.json` and `past.json` (the session records), `settings.log` (since when a switch
is off), `actions.log` (one line per PR a switch drops). It reads Claude Code's own files and never writes them:
`~/.claude/projects/*/<session>.jsonl`, a session's `subagents/workflows/*/journal.jsonl` and `settings.json`.

## Its tests

`tests/` in this folder, plain functions, a temporary state folder or the test kit: seconds, no install, no Chrome. No
process starts (the loop's `Popen` and `ps` are stand-ins). `test_api.py` checks the contract: the names above, each
typed, no import of the top, and pyright finds no fault in the modules (`tests/typecheck.py`, on this Mac only). The
top's parts that use it keep their tests: `tests/test_cardsteps.py`, `tests/test_decisions.py` (the loop run in a dry
run), `tests/test_sessionhistory.py`, `tests/test_sessionmemory.py`, `tests/test_reviewmodels.py`,
`tests/test_minereview.py`, `tests/test_rules.py`, `tests/test_sessions.py`, `tests/test_claudedefaults.py` (with
Settings' read of it), `tests/test_kit.py` (the app's host hooks Save's points), … . `test_sessionfiles.py` gives the
sessions' files a `Top` of its own; with the app's (`tests/test_reviewstop.py`) they keep their tests:
`tests/test_jobfiles.py`, `tests/test_jobwait.py`, `tests/test_firstprompt.py`, `tests/test_threadread.py`,
`tests/test_startsoon.py`, `tests/test_sessionend.py`, `tests/test_sessionhistory.py`.

## Still at the top, for the next part

- `bin/background.py`: the queue (`queue()`, its waits and order), the starts (`start()`, `start_next()`, the clone,
  the pass's own folder), the turn of the sessions (`settle()`, the time limit, a session that died), reopening a
  closed session, `save_sessions()` (it writes `past.json`; it needs the short passes), the review timer and
  `listing()`: they lean on the queue, the private review's record (`bin/selfreview.py`) and the short passes.
  The tmux calls are core's now (`core/tmux.py`, its stand-in `fakes.Tmux`).
- `bin/review-status.py`'s loop itself (run by its path): it reads the config, posts on GitHub and reports to
  errors.log.
- `bin/sessionjob.py`: what a pass's session does, in words, and how it finished; it reads the short passes, your
  private review's record and Review now.
