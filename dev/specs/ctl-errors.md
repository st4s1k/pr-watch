# pr-watch-ctl.sh lists and acknowledges error records

The maintainer, 2026-10-06: "so pr-watch-ctl.sh then? for the error ack", then "yes", after: "it's important that
PR Watch doesn't depend on" other tools. The commands are PR Watch's own, for a terminal and scripts; nothing in PR
Watch names who calls them.

## Spec

- `pr-watch-ctl.sh errors [--all] [--json]`: the open records of errors.log (not acknowledged, not recovered; `--all`:
  every record), newest first. Plain: each as `prwatch.py errors` prints it today (error_text), "no errors" when none.
  `--json`: one JSON list of the records as errors.log keeps them (id, severity, source, message, detail, fixHint,
  link, firstSeen, failingSince, lastSeen, recoveredAt, count, acknowledged, acknowledgedAt), `[]` when none. A
  stable shape: a field is added, never renamed or removed.
- `pr-watch-ctl.sh errors-ack <id>…` (or `--all`): acknowledges those records, as the dashboard's Acknowledge does
  (prwatch.acknowledge); prints how many it acknowledged (`0` when none matched); exit 0. An id that is not there is
  no error. Without ids or `--all`: the usage line, exit 2.
- Both read and write through prwatch.read_errors / acknowledge (their lock); the ctl's header lists them with the
  other commands; docs (Errors) name them in one line each.
- DECISIONS: "Error records can be listed and acknowledged from pr-watch-ctl.sh", with the maintainer's words.

## Tests

- `errors --json` lists an open record and leaves out an acknowledged and a recovered one; `--all` has all three.
- `errors` with none prints "no errors"; `--json` prints `[]`.
- `errors-ack <id> <unknown id>` acknowledges the one, prints 1, exit 0; the record shows acknowledged in errors.log
  and on the dashboard's Errors panel.
- `errors-ack` alone: usage, exit 2.
