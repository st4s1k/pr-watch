# The word to push says the Auto-push switch is your yes

DECISIONS: "Auto-push needs no dev session: the switch is your yes, and PR Watch's own session pushes when yours is
not there" (2026-10-09, the maintainer: "go with your pick").

## What happened
A PR had its fix staged and settled, Auto-fix, Auto-push and Auto-merge on. PR Watch said "Push the fixes …"; the
dev session answered its user: "Fold and push now? On your yes I fold it …" and waited. A word from PR Watch is not
the user's, and the session's rules ask before any push of new code. The ticket-workflow skill now says the switch is
the user's yes (edited 2026-10-09, installed copy). The message must say it too, for a session whose rules do not.

## Expected
- `bin/fixpush/words.py` OFFER starts with: "Your user turned Auto-push on for this PR: that is their yes to this
  push. Push now, without asking them." Then today's words.
- It asks the user only when what is staged is not what the review read, or a test fails: say so in the same words.
- With Auto-push off, nothing is sent (as today).

## Tests
- tests: the offer's text starts with the yes line; no offer with Auto-push off.
