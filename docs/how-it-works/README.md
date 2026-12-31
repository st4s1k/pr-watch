# How it works

The parts of PR watch, how they talk to each other, where each file lives, and why it is light.
Back to the [README](../../README.md).

The states a ticket goes through, and who owns each: [A ticket's states](ticket-states/README.md).

## How it fits together

```
 GitHub (one or more hosts)
        │  GitHub's API with your token, check_interval seconds after the last check (Manual: on Check now)
        ▼
 watcher  (in-process in the app: checks by itself, no LaunchAgent)
   ├── notifications ─────────── macOS (a click opens the PR)
   ├── logs/<name>.log · pr-watch.db ─ state folder (errors, health and main's CI in pr-watch.db)
   ├── background reviews ─────── Claude Code or Antigravity in prw's own host (no tmux), one per queue by default, up to 8 at once (automatic review on)
   └── update check ──────────── this repo's releases (git fetch; the app: GitHub's release list), every 6 h;
                                 a quick look at the release list every 5 min
        ▲
 window     (the app's own native window; reads the watcher in-process with no local HTTP server;
             the menu bar shows what needs you)
```

- **The watcher** runs in-process inside the desktop app. It checks by itself; there is no LaunchAgent (the old one is removed). It talks
  to GitHub's API with your token for reads and writes. For HTTPS fetches, pushes, and clones, PR Watch passes a host-scoped auth header through git environment variables and leaves your `~/.gitconfig` unchanged. A quiet check sends one light GraphQL probe per repo and reads only changed items in full.
- **The window** is native. One desktop app process runs the window and watcher in-process with no local HTTP server.
- **The app** is a small native Rust desktop app for macOS, Linux, and Windows: on macOS it includes the window, menu-bar icon and panel, notifications, and login item; Linux and Windows run the window only.

## Where things live

**The app and a git checkout, the same:**

- Settings: `~/.pr-watch/config.json`.
- State: `~/.pr-watch/`, next to the settings. It is no setting.
- A second copy on one Mac: set `PR_WATCH_CONFIG` to the full path of its own file, called `config.json`; its folder is then that copy's state.
  Any other value stops the start, and a window names that value.
- The app's own log: `logs/dashboard.log` inside the state folder.

**In the state folder** (every path, its owner and its lifetime: `crates/types/src/paths.rs`):

- `pr-watch.db`: errors, health, main's CI (`crates/features/pr/src/mainred/`), review marks, sessions and UI state.
- `logs/<name>.log` (such as `events.log`, `actions.log`, `settings.log`): what the watcher saw, what PR Watch did and
  each change to `config.json`. A log holds today; each past day is `logs/archive/<name>-YYYY-MM-DD.log.gz` (read with
  `zless`), kept 7 days (`crates/core/src/rotation.rs`).
- `presets.json`: your own team presets.
- `skills/` and `skills-base/`: your copy of the skills, and the release's copy they merge against.
- `checkouts/`: fix clones, worktrees, and on-demand unwatched repos (`<owner>__<repo>`). Background reviews run in `jobs/<session>/`.
- `jobs/<session>/`: the working folders of sessions that have no repo folder given.
- `session-agents/`: the per-session folders of Antigravity sessions (`.agents/skills/`, `.agents/hooks.json`, `.agents/AGENTS.md`).
- `backups/`: copies of the files pr-watch edits outside it, such as `~/.claude/settings.json`.
- `tokens/`: private mode-600 token files, used only when the system has no password store.

**Elsewhere:**

- `~/.claude/skills/<name>`: links to your copy of each skill.
- `tickets_dir` (`~/tickets`): ticket folders and the review records.

## Why PR Watch is light

A native Rust desktop app that draws its own window, not a web page with a browser packed in (Electron).

| | PR Watch |
|---|---|
| A check that finds nothing new | sends one light GraphQL probe per repo and skips full reads for unchanged items |

An Electron app downloads about 100 MB and carries its own Chromium.
