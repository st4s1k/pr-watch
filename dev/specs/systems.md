# What differs per system

PR Watch builds and runs on macOS, Windows, and Linux.

## Rules

- Keep everything that differs per system behind one core adapter, with a stand-in for tests.
- Send every outside write through an adapter's write side, including GitHub, git push, Jira, session starts, notifications, and files outside the state folder.

## Per-system adapters

| What | Core adapter | macOS | Windows | Linux | Crate or tool |
|---|---|---|---|---|---|
| A session's terminal | `session` | pseudo-terminal | ConPTY | pseudo-terminal | `portable-pty`, `vt100` |
| A session's socket | `session` | Unix socket | named pipe for your user | Unix socket | `tokio`, `windows-sys` |
| Your terminal in raw mode and its size | `attach` | raw mode | raw mode | raw mode | `crossterm` |
| The state folder | `home` | `~/.pr-watch` | `%USERPROFILE%\.pr-watch` | `~/.pr-watch` | `dirs` |
| Finding `gh`, `git`, `claude`, `agy` | `programs` | PATH and Homebrew | PATH, `.exe` and `.cmd` | PATH | `which` |
| Installing a missing tool | `programs` | `brew` | `winget` | distro package manager | system tool, fake in tests |
| Checking if a process is alive | `processes` | `libc::kill` | `OpenProcess` | `libc::kill` | `libc`, `windows-sys` |
| Saved secrets | `secrets` | Keychain | Credential Manager | Secret Service | Keychain on macOS, `keyring` elsewhere |
| Local time | `clock` | system zone | system zone | system zone | `chrono` |
| Notifications | `notify` | macOS app notify | not built (stand-in) | not built (stand-in) | macOS app |
| Opening a link or folder | `open` | `open` | `start` | `xdg-open` | system tool |
| Self-update | `updates` | `.zip` | `.zip` | `.tar.gz` | built in |
| Start at login | `window` | `SMAppService` | not built (`NoLogin`) | not built (`NoLogin`) | `SMAppService` on macOS |

Each adapter has its stand-in, and the test suite runs on all three systems every night.

## Windows messaging

A message to a Claude session has no adapter. Claude Code carries it over a Unix socket on macOS and Linux, including WSL 2, and over a named pipe on native Windows. PR Watch's messenger uses Claude Code's `SendMessage` (`crates/features/sessions/src/messenger.rs`). A session inside WSL 2 cannot reach a native Windows session, so PR Watch runs on the same side as its sessions.

Next step on Windows:

1. Check that the messenger reaches a session's named pipe. It sends to `uds:` and the path in `messagingSocketPath`. The session's `/status` shows its address in the Peer address row.
