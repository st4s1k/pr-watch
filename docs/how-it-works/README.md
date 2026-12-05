# How it works

The parts of PR watch, how they talk to each other, where each file lives, and why it is light.
Back to the [README](../../README.md).

The states a ticket goes through, and who owns each: [A ticket's states](ticket-states/README.md).

## How it fits together

```
 GitHub (one or more hosts)
        │  gh, check_interval seconds after the last check ended (Manual: on Check now) — as you, nothing else is contacted
        ▼
 watcher  (`prw serve`: checks by itself, no LaunchAgent)
   ├── notifications ─────────── macOS (a click opens the PR)
   ├── events.log · actions.log ─ state folder, health.json (what the last check found), errors.log
   ├── background reviews ─────── Claude Code or Antigravity in tmux, one per queue by default, up to 8 at once (automatic review on)
   └── update check ──────────── this repo's releases (git fetch; the app: GitHub's release list), every 6 h;
                                 a quick look at the release list every 5 min
        ▲
 dashboard  (the app's window, or a browser → a local page on 127.0.0.1, token-protected; the setup page too;
             the menu bar shows the "your turn" count)
```

- **The watcher** is `prw serve`. It checks by itself; there is no LaunchAgent (the old one is removed). It talks
  to GitHub through `gh` and `git fetch`, as you; nothing else is contacted. A plain REST read (a PR's reviews, the
  repo, main's head) asks with the ETag of its last answer: unchanged, GitHub answers a tiny 304, not counted against
  your API limit, and the kept answer is used. GraphQL reads have no ETag and go in full.
- **The dashboard** is a local page on 127.0.0.1, protected by a token: in the app's window, or in a browser. The
  setup page is served the same way.
- **The app** is a small native Mac app around the dashboard, with the menu-bar icon and its panel.

## Where things live

**The app and a git checkout, the same:**

- Settings: `~/.pr-watch/config.json`.
- State: `~/.pr-watch/`, next to the settings. It is no setting.
- A second copy on one Mac: set `PR_WATCH_CONFIG` to its own `config.json`; its folder is then that copy's state.
- The app's own log: `~/Library/Logs/PR Watch`. A dashboard that does not start: the app shows its error and **Open the
  Log**.

**In the state folder** (every path, its owner and its lifetime: `crates/core/src/paths.rs`):

- `events.log` and `actions.log`: what the watcher saw and what PR Watch did, its own lines only (a press that took
  over 2 s gets one line). A log holds today; each past day is
  `archive/<name>-<day>.log.gz` (read with `zless`), kept 7 days (`bin/logs/`). `errors.log`, the open errors, stays.
- `main-ci.json`: each repo's main as last settled, red or green, and since when it is red: the notifications when
  main goes red or green again (`bin/mainred/`).
- `health.json`: what the last check found. `errors.log`: one record per distinct error.
- `errors-history.log`: every error as it happened, one line each (`.1` past 5 MB): the Logs sheet's Errors tab.
- `settings.log`: each change to `config.json`.
- `presets.json`: your own team presets.
- `skills/` and `skills-base/`: your copy of the skills, and the release's copy they merge against.
- `checkouts/`: the clones background reviews run in, for repos without a `folder`.
- `background/`: the background sessions' own folders.
- `session-agents/`: the per-session folders of Antigravity sessions (`.agents/skills/`, `.agents/hooks.json`, `.agents/AGENTS.md`).
- `backups/`: copies of the files pr-watch edits outside it, such as `~/.claude/settings.json`.
- `gh-etags/`: the last answer of each REST read and its ETag, one file each; one not read for a week goes.
- `pr-watchd.out`: the watcher's own output, for when it will not start.

**Elsewhere:**

- `~/.claude/skills/<name>`: links to your copy of each skill.
- `~/.config/jira/credentials`: your Jira email and token (mode 600).
- `tickets_dir` (`~/tickets`): ticket folders and the review records.

## Why PR Watch is light

A native Mac app on the system's own WebKit, not a web page with a browser packed in (Electron). Measured 2026-10-03:

| | PR Watch | Its budget (a test) |
|---|---|---|
| Download (the DMG) | 1.4 MB | 5 MB |
| The app on disk | 3.5 MB | — |
| Memory with the window open | about 140 MB: the app 77, its page 45, the dashboard server 18 | the server 60 MB, the page's code 20 MB |
| First paint of the page | under 300 ms | 300 ms |
| A hidden window | nothing runs: no timers, no stream, no reads of GitHub for it | nothing |
| A check that finds nothing new | its REST reads come back as 304s: tiny, not counted against your API limit; the CI checks of up to 10 PRs in one GraphQL query | — |

An Electron app downloads about 100 MB and carries its own Chromium.
