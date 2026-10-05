# Handover from the pr-watch session: connect two sessions from the ticket board, without channels

Written 2026-10-05 by the pr-watch session for the ticket board's own session. Build it there; nothing here depends on
PR Watch, and PR Watch must never depend on the ticket board (the maintainer: "without mods, cause mods are only local
to my machine, and another user that installs pr-watch might not have them, or not want them").

## The maintainer's words

- "now that we have the ticketboard, can we use the same new mechanism to connect two sessions via ticketboard UI,
  without channels?", "if so we could retire the channels completely".
- "yes do both, but delegate the work to the ticketboard session, that's related to the ticketboard".
- Earlier: "ticketboard auto-join is just a hotfix for channels closing prematurely".

## Why channels go

- A session "listens" to a channel through a Monitor, and Claude Code ends every Monitor after 30 min at most; only a
  turn of that session starts it again. So a joined session goes deaf (0.7.0's auto-rejoin papers over it).
- Claude Code has its own session messaging: `ListAgents` lists the Claude sessions on this Mac, `SendMessage`
  (to a name from that list) delivers a message that starts a turn in the other session, idle or busy. No file, no
  watch, no join, no expiry.
- PR Watch moves its own PR talk to it (its queue item "Connect a session on a My PRs card"); once that works, it
  stops shipping the open-channel skill.

## What to build (the ticket board's part)

- **A Sessions card:** the other Claude sessions on this Mac, from `~/.claude/sessions/<pid>.json` (fields seen in
  2.1.289: `name`, `cwd`, `status` busy/idle, `sessionId`, `entrypoint`, `peerProtocol`, `messagingSocketPath`): live
  pid only, never headless ones (`entrypoint` sdk-cli) or PR Watch's own (names starting "review ", folders under its
  state folder). A row: name, repo (folder's git origin) and branch, busy or idle and since when. This story's repos
  first.
- **Connect:** picking a row has this session send it one message through `SendMessage` (via `$.command.run`, as
  rejoin does today), e.g. "Connected from <this session's name> (<repo> <branch>), working on <story>: <one line the
  user types>". Replies come back as `<cross-session-message from="...">` in this session; the card shows the
  connected peers and the last message each way.
- **Held for approval:** Claude Code holds a message when the two sessions run in different permission modes (and may
  let it expire); its delivery notice says so. Show it on the row ("waiting for approval in ORD-022").
- **Retire, when the maintainer says so:** the Channels card (0.6.0) and auto-rejoin (0.7.0).

## Not here

- No message socket by hand (`messagingSocketPath`, `peerProtocol` 1): Claude Code's internal protocol, not documented.
- Nothing in PR Watch's folders or its state folder is written by the ticket board.

## Retire

Not yet. The Channels card and auto-rejoin stay until the pr-watch session says PR Watch ships without channels: it
will message this session and add a dated line here (the maintainer, 2026-10-05: "inform the ticket board session
when it's ok to retire channels, cause it depends on when you deliver the channel free app").
