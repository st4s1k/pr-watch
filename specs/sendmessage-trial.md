# Trial: channel messages by Claude Code's session messaging (2026-10-03)

Not run to the end: the headless build session was refused three times by Claude Code's automatic permission check
("Create Unsafe Agents") when it started throwaway Claude sessions to measure delivery. What it found first:

- Presence is there without messaging: every Claude session on this Mac writes `~/.claude/sessions/<pid>.json` with its
  name, busy or idle, folder, session id and version. Sessions in IntelliJ (ORD-20, API-018) are listed with a message
  socket. pr-watch can read these files to show a channel's sides as busy, idle or gone.
- Versions 2.1.286 to 2.1.288 carry the messaging; the first version with it is not known.
- Likely blocker for delivery: the messaging tool's own documentation says a session in another permission mode holds
  incoming messages for its user's approval, and they may expire. Review sessions run in dontAsk mode with nobody at
  them; IntelliJ sessions run in default mode. Every message would wait for an approval: not automatable.

Decision taken from this (the maintainer: "if there's a more efficient way, this is what I want"): delivery stays the
channel file; presence comes from Claude Code's session list. A live test of delivery needs an interactive session
the maintainer watches; not queued.
