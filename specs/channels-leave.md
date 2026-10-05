# Channels retire: pr-watch carries its own talk, sessions message each other directly

Not queued. Waits for the maintainer to use "Connect a session on a My PRs card; pr-watch tells it each new finding"
(`specs/connect-session.md`) and say it works.

The maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup? move the channels
to my global skills and leave them there", then "what do channels do then if we found a solution without them?".

## Idea

Once pr-watch carries every message, a PR's talk needs no channel file:
- The record of the talk: kept by pr-watch per finding, shown on the card under it, like a GitHub thread.
- Your session answers with one pr-watch command (e.g. `pr-watch reply billing 62 f1 "fixed locally"`); pr-watch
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

## DECISIONS to change then

"Open channel on a My PRs card", "A channel never leaves a side waiting on nobody", "open-channel ships with
pr-watch", "Send to channel", "Review before the push" (its channel lines), "A private review with nothing left to
answer ends its session by itself" (its channel lines).

## When it ships: tell the ticket board

The maintainer (2026-10-05): "I want you to inform the ticket board session when it's ok to retire channels, cause it
depends on when you deliver the channel free app". Once the release without channels is out, the pr-watch session (not
a build session) sends the session named "ticket-board" (ListAgents) one message: "PR Watch vX.Y.Z has no channels:
you may retire the Channels card and auto-rejoin", and adds the same dated line under "Retire" in
`~/Workspace/ticket-board/HANDOVER-sessions.md` (so a later ticket board session sees it even if that one has ended).
