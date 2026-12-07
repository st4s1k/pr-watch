---
name: a-runners-red-error-goes-to-the-dev-boards-errors
date: 2026-10-26
section: how-we-build
state: in force
---

# A runner's red error goes to the dev board's Errors card, is sorted by the errors loop and queued as a tools bug item; Notifications keep only news (2026-10-26).

"Runner stopped", "Bug runner stopped", "Bugs inbox:/Tests inbox: ... not applied" and "Stuck: ..." become Errors
records. They carry the source "Tests runner", "Bug runner" and so on, next to the installed app's records. The errors
loop sorts each one as it does the app's (a bug item, known, network, other); a bug item goes to the tools lane. The
Errors row shows what the sorting made of it ("queued: tools bug <title>"). Notifications show releases, test results
and costly builds only. The dev chat (`pr-watch-dev`) gets one line per new record. The path exists
(`tellSession('pr-watch-dev', line, folder)` in `runner/ts/flowworld.mjs`, used by the flow watch and the clone wait,
`runner/ts/livewait.mjs`), so no new path. The errors loop calls it once per record. Why: "Tests inbox: inbox not
applied: fatal: unable to read tree (a79d72d2e5f..." sat unseen on the board; the maintainer, to "Where should the
runners' red errors go?", "Errors, sorted, and I'm told". The picture, `~/.pr-watch-dev/mockups/runner-errors/errors.png`, waits
for the maintainer's yes before the item is queued.
Then (2026-11-03): the loop reads PR Watch's errors with `prw errors --json` and acknowledges them with `prw
errors-ack`. When it cannot read them, the Errors row says so in red with the reason, never as 0. It queues an app
defect in the Rust lane, as DECISIONS "No work goes into the old Python app after the switch" asks. `run-queue.sh
restart` starts the loop again on new code. Each error record carries the release it happened on, and "came back"
reads it there. Why: since the switch on 31 Oct the loop had called `pr-watch-ctl.sh`, which the app no longer ships,
and it said nothing. PR Watch's Errors link showed 29 open errors while the row showed none in progress. The
maintainer took the quiz's picks on 2026-11-03 (items errors-loop-reads-prw and rust-error-records-carry-release).
Then (2026-11-13). The row says "not queued" only, as `inbox-take` is gone and so is its "inbox not applied". Tools
item inbox-goes.

Then (2026-11-27, 23:40). The dev chat no longer gets one line per new record. A record the watch handled itself goes
only to `state/queue.log`. Handled means queued as a bug, folded into a queued item, or refused on purpose. The dev
chat gets a line only for what needs it. That is a record the watch could not queue, an outward action, or a wait for
the maintainer. What the watch handled comes as one summary line an hour at most. Why: between 22:50 and 23:30 one fix session's refusals sent
the dev chat about 12 lines, and none needed anyone. The maintainer asked "wtf is going on with flow-watch". Built by
`item-the-flow-watch-tells-the`.
Then (2026-12-01): nothing goes to the dev chat any more, and `watch.sh` goes for good. Each fact shows on its own devboard card. See DECISIONS "The devboard needs no chat".
Then (2026-12-03): a Check now button in the Errors head asks the loop to read at once and never triages by hand. Why: the maintainer asked for a button to check errors in PR Watch from the Errors title without waiting up to 10 minutes.
