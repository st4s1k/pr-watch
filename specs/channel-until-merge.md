# A PR's channel stays open until the PR merges or closes

Out of the queue (the maintainer, 2026-10-05: "drop 1, let 2's test decide"): `channel-signal.md` goes first; this
comes back only if its messages are lost.

The maintainer (2026-10-05): "ticketboard auto-join is just a hotfix for channels closing prematurely, while the PR is
not merged - a channel shouldn't close, the sessions hurry to close the channel after the first wave of found
issues, the channel is closed and when a PR get's a new push of fixes, the review starts again with another wave of
issues, but the channel is closed, file is present but noone is listening anymore".

## Today: three ways a channel closes early

1. pr-watch: `channeltalk.turn()` closes a channel once `nothing_left()` (all fixed, every finding marked, ready to
   push). The next push brings new findings, and the channel is gone.
2. pr-watch: `channel.due()` closes a channel quiet for `auto_review.channel_hours` (24 h). A PR often waits longer.
3. The sessions: the open-channel skill's step 9 lets any side close (write `close`, delete the file). The fixing
   session does it after the first wave.

And nobody comes back: the joined review session ends with the channel; the hook tells a fixing session once per
channel per session, never again. The ticket board's auto-rejoin (another project) papers over this; the fix is here.

## Now

- **Closes only on merge, PR close, or Close on the card.** Not when nothing is left open, not after quiet hours.
  `channeltalk.turn()` stops closing; `channel.due()` keeps only the merged/closed PR path.
- **Nothing left open:** pr-watch writes one line to all: "nothing open at abc1234; the channel stays until the PR
  merges" (or "ready to push …" as today), once per head. The card says the same, muted, no close note.
- **No session closes a PR's channel.** The open-channel skill: a channel pr-watch opened for a PR (its registry row
  names the PR) is closed only by pr-watch; "close the channel" from a session there means leave (step 8), and the
  session says so to its user. The join line and the hook's line say "leave, never close: it stays until the PR
  merges". A `close` line a session writes anyway: pr-watch answers "still open until #N merges" and keeps the
  record; a deleted file is written again (header and participants) at the next message pr-watch sends.
- **A new wave brings both sides back.** When a private review posts new findings into the channel:
  - the review's side: joined again if its session left (the same way channelauto's due join does: typed into its
    window, reopened with its memory, else a new session);
  - the fixing side: the hook tells a session on that branch again at its next prompt, once per new result (not
    once per channel per session), when that session is not watching the channel (presence: idle, not watching, or
    left).
- **A message to the review with nobody listening** rejoins the review's side at once (today: a "no answer" line
  after 5 min).
- **The review's session may still end** after `channel_hours` with no message (memory on the Mac), with its leave
  line; the channel stays and the next result or message brings it back. Settings' help for `channel_hours` says
  that: "how long the review's session waits in a quiet channel", not "closes the channel".

## No mods

The maintainer: "without mods, cause mods are only local to my machine, and another user that installs pr-watch might
not have them, or not want them". pr-watch uses only what every Claude Code install has: hooks (they speak at a
prompt), the session's own watch of the channel file (Monitor: it wakes an idle session), and later, if a test shows
it delivers without an approval, Claude Code's session messaging. Keeping the channel open is what lets the fixing
session's watch hear the next wave with no prompt and no mod.

## DECISIONS

New rule: **pr-watch never depends on a Claude Code mod**, with the words above.

Change, with the maintainer's words above:
- "Open channel on a My PRs card": "The channel closes by Close, by merge or close of the PR, or after
  `channel_hours` (24) with no message" → by Close, or by merge or close of the PR.
- "A channel never leaves a side waiting on nobody": "A channel lives only while its PR has an open finding" →
  lives until the PR merges or closes; no session closes it.
- "Review before the push": "Nothing left open: the channel closes with 'ready to push'" → says ready to push and
  stays.
- "A private review with nothing left to answer ends its session by itself": a session the channel holds ends after
  `channel_hours` quiet, and comes back with the next result.

## Tests

Plain functions where they can (channeltalk, channel, channelhint), fake gh, injectable clock:
- every finding fixed: the channel stays, one "nothing open at …" line, said once per head;
- quiet for channel_hours: the channel stays, the review's session ends with its leave line;
- PR merged or closed: the channel closes as today;
- a new private review with new findings: the review side rejoins; the hook tells a branch session again that is not
  watching, and not one that is;
- a message to a review side that left: it rejoins at once;
- a session's `close` line: pr-watch answers, the record stays; a deleted file comes back at the next result;
- the skill and the join line: "leave, never close" for a PR channel.
