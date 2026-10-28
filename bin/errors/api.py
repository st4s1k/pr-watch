"""The errors feature: one record per distinct failure in <state_dir>/errors.log, announced when it matters, shown in
the dashboard's Errors panel (README.md beside it: what it takes, what it gives, the files it owns).

register(host) plugs it in. The rest is what other parts may call: the functions that need the host take it first."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from errors import announcing, ctl, history, model, records, routes  # noqa: E402

DEFAULTS = announcing.DEFAULTS                         # config.json's "errors" block
# the records, read and said: no host needed
ERRORS_FILE, errors_path, read_errors, resolved, errors_summary, error_text = (
    records.ERRORS_FILE, records.errors_path, records.read_errors, records.resolved, records.errors_summary,
    records.error_text)
error_key, redact, notice_text, notices = (records.error_key, records.redact, announcing.notice_text,
                                          announcing.notices)
group_key = records.group_key                          # the key of a group's one record (report(group=...))
# every occurrence, one line each (the Logs sheet's Errors tab)
HISTORY_FILE, HISTORY_FIELDS, history_path = history.HISTORY_FILE, history.FIELDS, history.history_path
SCRIPTS_GONE = model.SCRIPTS_GONE                     # the LaunchAgent's guard writes this record itself
# the model: on the host it was registered with
acknowledge, announce_recovered, scripts_back = model.acknowledge, model.announce_recovered, model.scripts_back
recovered_if = model.recovered_if                     # open records picked by what they say
# pr-watch-ctl.sh's errors, errors-ack and report on the host (bin/errorsctl.py: their command line, and their Top);
# who runs report, as its environment names it
run_ctl, caller = ctl.main, ctl.caller


def register(host):
    """Takes every failure reported to the host (errors), says "works again" after each check of the watcher
    (check), serves the Errors panel's addresses and the one a page that could not start posts to (routes) and
    brings its block of config.json (settings)."""
    kinds = {"report": model.report, "recovered": model.recovered}
    host.on("errors", lambda kind, *args, **fields: kinds[kind](host, *args, **fields))
    host.on("check", lambda config, state_dir, at: model.announce_recovered(host, state_dir, at=at))
    host.on("routes", lambda: routes.table(host))
    host.on("settings", lambda: {"errors": dict(DEFAULTS)})
