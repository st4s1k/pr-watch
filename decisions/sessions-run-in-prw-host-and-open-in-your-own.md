---
name: sessions-run-in-prw-host-and-open-in-your-own
date: 2026-10-29
section: how-we-build
state: in force
---

# Sessions run in `prw host` and open in your own terminal with `prw attach`; tmux goes; the page only watches (2026-10-29).

Each Claude session PR Watch starts runs in a small `prw host <id>` process that holds its hidden
terminal (the portable-pty library from the WezTerm project). It is ConPTY on Windows and a pseudo-terminal on macOS
and Linux. It keeps running with no window open and through PR Watch's updates. It ends when its job is done and comes
back with its memory (`claude --resume`) when needed. There is one Claude process per session. `prw attach <id>`
connects any terminal to it, live, mid-step and typing included. Closing the window detaches, and the session goes
on. `prw sessions` lists them. Open terminal (on the computer, not the phone) starts the terminal named in Settings ›
Terminal, running `prw attach <id>`. The default is Windows Terminal on Windows, Terminal on macOS and the system's
default on Linux. Or use any terminal by its command (PowerShell, Ghostty, WezTerm, kitty ...). The page only watches.
Rust renders a session's screen as HTML and htmx refreshes it every 2 s, on the computer and the phone. xterm.js, the
page's terminal (bin/terminal/, POST /api/terminal/open) and keys sent through the page go. The token and Origin rules
for typing in the page go with them. Claude Code's hooks report to prw (Stop, Notification, SessionEnd, the PreToolUse
guard), and a state's time limit catches a session that stalls. This is the app's sessions; the dev tools' runners are
decided apart.

Why: the maintainer, 2026-10-29: "what if we drop the idea of in app terminals? when opening a terminal open the
native terminal (or the terminal by choice in settings) window with the session", "and I could open a terminal in
let's say powershell on windows?", then "go, replace tmux with prw host and attach". tmux has no Windows build, and
the maintainer's main machine is Windows; one way on all three systems instead of two.
