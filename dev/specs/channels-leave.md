# Channels retire: pr-watch carries its own talk, sessions message each other directly

Queued 2026-10-06 (inbox channels-retire.item): the maintainer, "2. works I think", then "yes queue it".

The maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup? move the channels
to my global skills and leave them there", then "what do channels do then if we found a solution without them?".

## Idea

Once pr-watch carries every message, a PR's talk needs no channel file:
- The record of the talk: kept by pr-watch per finding, shown on the card under it, like a GitHub thread.
- Your session answers with one pr-watch command (e.g. `pr-watch reply jobs 62 f1 "fixed locally"`); pr-watch
  types it into the review.
- No join, watch, leave, close, acks, registry, channel_hours, auto-open; Send to channel becomes "Send to my
  session"; Open channel goes; Auto-fix stays.
- Two dev sessions (api ⇄ web) talk through Claude Code's own session messaging (ListAgents, SendMessage); the
  ticket board (the maintainer's own mod, its own project and session) may show and connect them. pr-watch never
  depends on it.
- open-channel retires: pr-watch stops installing, merging or backing it up, and removes its installed copy only when
  the maintainer says so (no rushed deletes).

The maintainer, after: "now that we have the ticketboard, can we use the same new mechanism to connect two sessions
via ticketboard UI, without channels?", "if so we could retire the channels completely".

## The My PRs card after (the maintainer, 2026-10-06, on platform #358's card: "I expect this to be automatically picked up when channels retire right?")

Every part of today's channel box and the channel words elsewhere on the card, and what becomes of each:
- The channel box goes: its title ("Channel platform-358 open · joined by review"), the sides line ("review: idle ·
  platform: busy"), the join line (`/open-channel join …`) with its Copy, and Close.
- The telling stays, as one line where the box was: "Telling <session> (busy) · told 22:32 · Stop telling", with the
  session pick as today (bin/devsession/devsession.py, bin/devtell.py): it is already session to session.
- "pr-watch → <repo>: no answer from review since 22:27 …" goes: the review is no side any more. When your session's
  reply waits for the review's answer, that finding's own thread says "waiting for the review's answer since 22:27"
  (and "the review's session runs but did not answer (busy): Open terminal shows it" when that is why).
- Waiting means a question: only a message that asks something (a question, a request) waits for an answer.
  "noted, ready to push" asks nothing, so nobody waits on the review after it (2026-10-06 22:32, platform #358:
  pr-watch told the platform session "no answer from review since 22:27" after exactly such a message, a false
  alarm the maintainer read as "session gave no answer and ignored the message?").
- Each finding: "Send to channel" becomes "Send to my session"; its talk shows under it, like a GitHub thread.
- The card's foot: "Send all to channel" becomes "Send all to my session"; "Copy all as prompt" stays.
- The Auto-fix line: "sent to <session> at 22:32", without the channel's words in brackets.

## DECISIONS to change then

"Open channel on a My PRs card", "A channel never leaves a side waiting on nobody", "open-channel ships with
pr-watch", "Send to channel", "Review before the push" (its channel lines), "A private review with nothing left to
answer ends its session by itself" (its channel lines).

## When it ships: tell the ticket board

The maintainer (2026-10-05): "I want you to inform the ticket board session when it's ok to retire channels, cause it
depends on when you deliver the channel free app". Once the release without channels is out, the pr-watch session (not
a build session) sends the session named "ticket-board" (ListAgents) one message: "PR Watch vX.Y.Z has no channels:
you may retire the Channels card and auto-rejoin", and adds the same dated line under "Retire" in
`plugins/ticketboard/HANDOVER-sessions.md` (so a later ticket board session sees it even if that one has ended).
