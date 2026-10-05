# No second pass for a head already reviewed

The maintainer: "why are we reviewing again? did the checksum of the branch change?" (billing#58: approved at
06:34:59 on head 7a39580, then a new lock at 06:37:39 and a second approval at 06:39:35, same head).

Cause, from events.log, actions.log, review/billing.json and the PR timeline: push to 7a39580 at 06:31:22;
Review now at 06:32:50; the pass marked 7a39580 reviewed at 06:34:34 (end-pass). A watcher check that had read
review/<repo>.json before that mark (`check_with_count`: `state = load(path)` at the start of the repo) reported
"pushed 714c659 -> 7a39580" at 06:35:01, and the background line started a second pass at 06:37:10.

Fix, both ends:
- Before an event is reported (and queued), the watcher reads that PR's mark again under the file's lock; a mark
  now at the same head (and the same main, no reply or resolve since the mark) drops the event: nothing logged,
  no notification, no pass.
- Before a background pass starts (queued event or Review now), it checks the mark: the PR's head and main equal the
  mark's and nothing new since → it does not start; the line says "already reviewed at 7a39580" (actions.log once),
  as Review now's "nothing new since its last pass" rule already says (DECISIONS).
- Tests (fake gh): a mark written between the state read and the event → no event; a queued pass whose head was
  marked meanwhile → not started, one actions.log line; a real new push after the mark → reviewed as today.
