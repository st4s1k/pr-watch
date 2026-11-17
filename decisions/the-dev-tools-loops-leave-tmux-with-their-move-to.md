---
name: the-dev-tools-loops-leave-tmux-with-their-move-to
date: 2026-10-31
section: how-we-build
state: in force
---

# The dev tools' loops leave tmux with their move to Rust; PR Watch's sessions keep it for now (2026-10-31).

One
Rust supervisor, started by launchd at login, owns the runners, the watchdog and the other loops as its children. It
starts each again on a crash or on new code (the supervisor pattern of supervisord and Erlang's supervisors). So no
loop runs old code and its state is one typed read. It comes with the planned move of the dev tools to Rust, not
before. PR Watch's ticket and review sessions keep tmux until Windows is a real target; then a PTY host (portable-pty,
with the page's xterm.js). Why: the maintainer, "maybe we shouldn't use tmux anymore? ... pros, cons", quiz "Loops off
it with the Rust tools". That night the paused runners kept code from 02:30 in their tmux sessions, ignored VIP and
pause here, and auto mode refused to end one.
Then (2026-11-14 02:47): its first piece is `prw-dev tray`, a menu bar icon that starts at login and lives as long as
the work. Its menu shows each lane's state, Open the devboard, Pause all or Resume all, Stop all or Start all, and
Stop all and quit last. Cmd+Q in the devboard window closes only the window. Why: Cmd+Q left nine loops running with
nothing on screen to show them. The maintainer, 01:54: "what if I want to stop the app, and it turns out there's
still stuff working in background?", then "Yes, queue it" to the mockup (topic devboard-tray).
Then (2026-11-16 15:07): no build runner runs old code past one item. A build runner checks its program at the top of
every pass, not only when its queue is empty. A new program ends the runner after the item it ships, by the stop path
it has, and the runner starts on the new program. Why: three runners ran the program of 2026-11-14 until 15:07 today.
So the VIP fix of 2026-11-15 never ran, and the refactor lane lost four hours to 30-minute waits at the usage gate.
The maintainer, 2026-11-16: "Queue it (Recommended)" on [vip-parts-gate-1].
