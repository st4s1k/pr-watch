---
name: the-checks-interval-is-the-only-timer-for-remote
date: 2026-10-20
section: how-we-build
state: in force
---

# The check's interval is the only timer for remote state.

Every check reads GitHub and Jira fresh from its own
round's data. A read or a retry that failed goes again at the next check, never on a timer of its own. In
`bin/core/checkround.py`, something kept before the last check started is due. Reads are batched into GraphQL. Your
PRs' teammates' comments are one query per 10 PRs (`bin/teamcomments/read.py`), beside the cards' query, at every
check. Before, a PR was read only when its updated time moved, or every 10 min with something open. So a resolve or a
retry came a round or ten minutes late. They join the cards' `CHECKS` query only once a feature can add to it through
a hook point (its own item). The retries that wait for the next check are a failed Auto-fix start (`bin/devstart.py`)
and the worktree it could not make (`bin/devcheckouts.py`). The others are Plan's failed start
(`bin/tickets/autoplan.py`) and the Jira ask for a ticket's story (`bin/tickets/ticketroot.py`). The last is the one
more try of a lock an end-pass left (`bin/locksleft.py`). A guard test (`tests/test_architecture.py`,
`NoHiddenTimers`) fails on a new module-level `timedelta(...)` that is not in this list. It fails the same way on a
number under a name with AGAIN or RETRY. Kept, as no read of GitHub or Jira, or one inside a single check:
- `bin/answerclock.py` NUDGE, STUCK: a session's unanswered question, a reminder and a red mark.
- `bin/cards/authors.py` NAME_RETRY, NAME_DAYS: a display name. A failed read waits an hour, a good one a week. A
  candidate for the next check, but it is only a name on a card, and the plan kept it.
- `bin/chat/session.py` IDLE, NO_ANSWER, AGAIN: a chat's session ends after 30 idle minutes. "no answer" shows after
  10 min. A send that may have arrived waits 10 min before it goes again.
- `bin/devsession/claimwait.py` WAIT, GAP: the wait for a session of yours before PR Watch's own starts.
- `bin/devsession/stale.py` IDLE: a session no record knows ends only after an hour idle (Claude Code's list).
- `bin/health/running.py` COMING_UP and `bin/tickets/settle.py` COMING_UP. A record or start under 2 min old may have
  no session yet, so it is not ended.
- `bin/takeover.py` AGAIN_WITHIN: a fix session started again and ended within 30 min, and the ticket asks.
- `bin/ticketsession.py` RESTART_WAIT: a restarted session is listed again within 5 min, else it ended.
- `bin/devend.py` QUICK, WAIT: how a session PR Watch started ends.
- `bin/devstart.py` STARTING and `bin/tickets/start.py` STARTING. A start whose process died is over.
- `bin/conflictsession/api.py` STARTING, LEAVES: a conflict session's start whose process died is over; a session that
  is done is closed a minute after.
- `bin/checksession/record.py` STARTING and `bin/checksession/api.py` LEAVES. The same for a check session.
- `bin/errors/announcing.py` SAME_CAUSE, STAYS_FIXED and `bin/errors/model.py` REOPEN_AFTER. Errors' notices.
- `bin/health/login.py` KEPT: Claude Code's login check, not GitHub's.
- `bin/limitsaid.py` NO_TIME, LONGEST and `bin/planlimit.py` DAY_AWAY. Claude's plan limit.
- `bin/myprs/behind.py` RETRY: a failed count skipped for the rest of one check's process.
- `bin/netpasses.py` AFTER and `bin/netpause/api.py` DROP_BEFORE. The network pause.
- `bin/prwatch.py` CLAIM_TTL, OWNER_SILENCE: review claims and the watch owner, local locks.
- `bin/refs/refs.py` OLD: a note that the last fetch is old, no wait.
- `bin/reviewowes.py` AGAIN and `bin/thread/record.py` AGAIN. A dead session or run, not restarted every minute.
- `bin/reviews/keepgoing.py` IDLE and `bin/reviews/rogue.py` GRACE. A review session's idle time.
- `bin/reviews/reviewfacts.py` CLAIM: how long before its run's kept start a review session may claim its PR, on
  "Where it is"; local records only.
- `bin/tickets/ticketroot.py` LOOK_AGAIN: the local tickets folder's walk.
- `bin/tickets/buildwait.py` LATE and `dashboard/threadcard.py` LATE. Words for a long wait.
- `bin/tickets/finish.py` LIMIT, STALE: a session's time to say done; a merge from before the switch.
- `bin/tickets/prs.py` LEEWAY: the Mac's clock against GitHub's.
- `bin/reviews/tell.py` CHECK_AFTER: the wait before a session's log is read for a message that got no answer.
- `bin/updates/state.py` RETRY: PR Watch's own update check, on its own settled interval.
- `dashboard/stream.py` RETRY_MS: the page connecting to the dashboard again.

Why: the maintainer, 2026-10-20, on the bar's "every 1m": "I assume every remote state is updated using this check, I
don't want hidden timers"; then "combine what you can in graphql calls to reduce number of calls".
