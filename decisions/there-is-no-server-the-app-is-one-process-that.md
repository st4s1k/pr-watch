---
name: there-is-no-server-the-app-is-one-process-that
date: 2026-12-01
section: how-we-build
state: in force
---

# There is no server: the app is one process that holds the window and the loops (2026-12-01).

The window and the loops (check, review, sessions) run in one process and call the Rust code directly. Closing the
window hides it. The app stays in the menu bar (the tray on Windows and Linux) and keeps working.
A session's command line writes to the database. The app notices a write through `PRAGMA data_version`, as
`crates/features/serve/src/stream.rs` does today every 200 ms inside `prw serve`. The local API, its port, the app
stream and `prw serve` go away. Hooks (`guard`, `event`) and the starts that must outlive a session (`review finish`,
`sessions restart`) stay separate processes.
The app and the command lines talk only through SQLite. A command line's request to the app (status, shutdown, show
window) is a row in a small asks table. The app reads it on a `data_version` change and deletes it. A lock file with the
process id, in the state folder, holds one copy of the app.
The phone switch goes with the server (`serve/src/phone.rs`, `/api/phone`). If a phone app comes, it gets a separate
server that reads the same SQLite.
Why: on 2026-12-01, the maintainer objected to running a window server when the CLI tools belong only to sessions. This replaces "The window never goes through a `prw` command" (which kept `prw serve` as the window's backend) and ends "`prw serve` takes its saved port again" and "Phone access is Same Wi-Fi only". On 2026-12-01, they added that any future phone app will use a separate server reading the same SQLite database.
