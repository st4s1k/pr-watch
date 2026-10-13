# A review and your session settle each finding together; the card ends clean

Queued 2026-10-06, right after "Channels retire" (it builds on its per-finding threads); it replaces the "best fix"
item proposed the same evening. The maintainer, on platform #358 (a critical finding "fixed" by one CHANGELOG line,
the review's fallback, which the review then accepted): "it is the reviewers job to present the best solution",
"review and dev session can debate btw", "they should compete for a better solution I'm not sure how to make it
work, the whole auto fix, the reviewer catches bugs, the dev sessions analyzes them, they are just suggestions after
all and can do a deeper research if needed, both have to agree in the end and there should be no issue in UI in the
end", then "yes".

## Per finding, until both agree

1. The review posts the problem and its best fix, checked to close the problem: other instances, transactions at the
   same moment, retries, ordering, the ticket's own promise. A fix that only narrows the problem is not offered as
   the fix; a fallback ("name it in the CHANGELOG", "out of scope") only beside the full fix, saying what stays open.
2. Your session takes the fix, or answers with a better one or with evidence; it may research first (read the code,
   run tests, read the ticket and the reference repos).
3. The review checks that answer as it checked the code; the better fix wins, whoever proposed it. It gives in only to
   evidence: the full fix is wrong, or outside the ticket.
4. Each round must bring something new (a fact, a test, a better fix); repeating a position ends the debate. After 3
   rounds with no agreement the finding goes to you: both positions, one line each, and you pick.
5. Agreed: your session builds it, runs the tests, stages it (Auto-fix's rule: never a commit or a push); the review
   reads the staged change and marks the finding fixed. A fallback taken is "left as is" with what stays open, never
   "fixed".

## What you'll see

- Each finding's state on its line: "debating · round 2", "agreed: <the fix in a few words> · fixed, checked by the
  review", "agreed: not a problem (<why>)", "left as is: <what stays open>", or "your call".
- The card ends clean: nothing open that both settled, no warning that is not true. Its top line says what is left
  for you: "all agreed · ready to push", or "1 needs your call".

## Stays

The push is yours. The review never posts on GitHub for your own PRs. One problem per finding, plain words, a small
snippet.

## Tests

- A fix that only narrows the problem (the review's own check says so) is not offered as the fix.
- A counter-proposal with a better fix replaces the review's; the review marks it fixed only after reading the
  staged change.
- 3 rounds without agreement: "your call" with both positions; a repeated position ends the debate early.
- A fallback taken shows "left as is: <what stays open>"; the card's top line counts it as settled, not fixed.
- All settled: the top line says "all agreed · ready to push" and nothing on the card is open.
