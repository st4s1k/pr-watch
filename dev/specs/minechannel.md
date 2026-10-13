# Open channel: the review that found the problems talks to the session that fixes them

The maintainer (2026-10-02): "I want when I have issues in PRs to press open channel and get a line to copy with copy
button, and already copied when I press open channel, to paste in another session and join the channel, the opened
channel should contain the problems", "terminal sessions die too quickly", then on who answers: "what's the point in
opening a channel if nobody joins?" (picked: the review session joins).

Build (My PRs cards with open findings; the skill open-channel ships with pr-watch since v1.46.0):
- **Open channel** next to "Copy all as prompt". A press: pr-watch writes the channel the skill's way (its file shape,
  `<state_dir>/channels/`, one registry row), named after the PR (`api-199`; taken: `api-199-2`). The first message,
  from "review" to the repo's short name: the PR, its head, every open finding (file, line, problem, suggested fix), in the
  neutral form of "Copy as prompt" (no commands: no fix / test / commit / push lines; the maintainer: "it's up to the
  individual user's session"), and one line: "Questions about a finding, or what was done about it, can go here."
- The join line `/open-channel join api-199` is copied at once (a toast says so) and shown under the button with its
  own Copy, until the channel closes.
- **The review joins as the other side.** Its tmux session still open: pr-watch types `/open-channel join api-199
  review` into it (tmux send-keys on pr-watch's own server). Closed: pr-watch reopens that review with its memory (the item "Open terminal reopens a closed review session", built just before this one),
  `claude --resume <its session id>` in a new background window (record the session id when a private review starts;
  same allowed list, same folder or its worktree again), with that join line as its first message. No session id or
  the resume fails: a fresh background session with the review's record (`self-review/<repo>/<n>.json`) and the PR's
  diff joins instead; the card says which.
- While its channel is open the review's session stays open (no stay_open_minutes close); it closes when the channel
  closes. The channel closes (the skill's close: a close message, then the file and its row) by Close on the card,
  when the PR is merged or closed, or after `channel_hours` (default 24 h) with no new message.
- The card: "Channel api-199 open · joined by review" and the latest message's first line and time; Close.
- Only on the Mac's own page (it starts and types into sessions); the phone shows the state, without the button.
- Settings → Reviews: `channel_hours` with its help (what it gives first). DECISIONS.md: "Open channel on a My PRs card:
  the review that found the problems answers the session that fixes them", with the maintainer's words.
- Tests (fake tmux and claude in the sandbox): the file, the row and the first message's findings; the clipboard and
  the shown line; send-keys to an open session; resume of a closed one with its session id; the fallback; the
  session kept open while the channel is open; close by button, by merge, by time; name taken → -2.
