# Main moving after your approval is no longer news

The maintainer (2026-10-02), on billing #71 in Your turn with "main moved after your approval · 36 s" and Review now:
"do we still need this check after I've added the github workflow?". No: it is left from the old Stale-main guard.
watch-prs.py reason_of() reports "<main> moved to <sha> after the approval" for every PR you approved when main moves;
that sends a notification, puts the card in Your turn with Review now, and Review now then refuses ("main that moved
after the approval is nothing new", decision "Review now follows the rules of an event"). The repos' "Stale main"
workflow (a required check) makes the author update the branch; the push that follows is the real event.

Build:
- The watcher no longer reports main moving after an approval: no event line, no notification, no Your turn, no
  queued pass. Remove the "main" kind in prwatch.py's event parsing, server.py's wording and background.py's
  special case for it (no event of that kind is made any more); events.log lines of that kind already written are
  shown as before in Recent (old lines stay readable).
- An approved PR stays where it is (Quiet / approved). If its "Stale main" check goes red, the card shows the red pill
  as today ("Author must update the branch: main moved") and counts under Author must fix.
- The `main` value kept per PR in the marks (seen["main"]) can stay if something else reads it, else goes.
- DECISIONS.md: in "The Stale-main check lives in each repo as a GitHub workflow", add that a moved main is never
  news for the reviewer, with the maintainer's words.
- Tests (fake gh): main moves after your approval: no event, no notification, the card not in Your turn; a push after
  that is an event as usual; an old events.log line of the main kind still shows in Recent.
