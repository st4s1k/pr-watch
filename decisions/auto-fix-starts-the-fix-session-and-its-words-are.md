---
name: auto-fix-starts-the-fix-session-and-its-words-are
date: 2026-10-30
section: how-we-build
state: in force
---

# Auto-fix starts the fix session, and its words are the fix table's (prw, 2026-10-30).

A PR in Fixing with open
findings, handed changes or teammates' comments gets its fix session (`prw-fix`, kind fix). That happens after the PR
has waited 10 minutes (`autofix::WAIT`). It needs the global `auto_fix.on` (on by default) and the card's own switch
(`prw switch <repo#pr> auto_fix on|off`) on, and no session holding the PR. `prw claim` holds it back until the PR
leaves Fixing. Your own session, the ticket's plan or build session, is told first, once per set of work. The session
that holds the PR hears only about its own PR. The fix words print one line and refuse with one line. They are `open`,
`ack`, `settled` (an id and fixed, no-code, no-change or not-mine, with `--reply` and, for fixed, the folder) and
`your-call`. `reply` is for a teammate's thread (the draft posted after the push). `change` is for a change handed to
the fix session, which is an item `h<n>`, closed by `settled`, and it holds the merge. The rest are `claim`,
`unclaim`, `now`, `net-failed`, `post-replies` and `fixes-staged`. A word takes its own arguments after it; the guard
checks a form only for the words that have forms. The card's Post posts a draft once, at once. A comment that comes
after the PR merged reaches the ticket's session marked as merged, so it asks first.
Why: the item "What prw does to a PR" part 2 (the maintainer approved no releases and bigger items on 2026-10-30). Auto-fix and its words were spread over about 15 files.
Then (2026-11-05, plan-on-open-pr): "your own session" is the maintainer's own session. PR Watch's plan or build
session never hears a PR's findings, which go to the PR's fix session. Quiz pick "Only the PR's fix session". Why:
finding f1 of team-repo #138 reached API-8103's plan session, whose guard refuses every fix.
Then (2026-11-10, fix-wait-shown): while the 10 minutes run, the card says when the fix session starts: "fix session
starts at 11:54" in the Fix step. It also says it in place of "No session" over the open items. The time is the tick's
own (`autofix::Wait`, as `thread.tell.startsAt`). Nothing is said with Auto-fix off, with a claim, or while your own
session holds the ticket. Why: on a card in Fixing, the rows said "No session" and the step said "yours" during the wait. The maintainer asked why it was not addressing any comments.
Then (2026-11-12 12:06, fix-starts-at): the PR waits no 10 minutes and `autofix::WAIT` goes (the rule "Auto-fix starts
the ticket's dev session itself when none exists", its Then of the same time). The Then of 2026-11-10 ends with it.
The card never says "fix session starts at <time>", since nothing waits for a time.
