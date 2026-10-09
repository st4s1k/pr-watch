# How it works

The parts of PR watch, how they talk to each other, and where each file lives. Back to the [README](../../README.md).

## How it fits together

```
 GitHub (one or more hosts)
        │  gh, check_interval seconds after the last check ended (Manual: on Check now) — as you, nothing else is contacted
        ▼
 watcher  (LaunchAgent: runs without any app open, survives restarts)
   ├── notifications ─────────── macOS (a click opens the PR)
   ├── events.log · actions.log ─ state folder, health.json (what the last check found), errors.log
   ├── background reviews ─────── Claude Code in tmux, one PR at a time (automatic review on)
   └── update check ──────────── this repo's releases (git fetch; the app: GitHub's release list), every 6 h;
                                 a quick look at the release list every 5 min
        ▲
 dashboard  (the app's window, or a browser → a local page on 127.0.0.1, token-protected; the setup page too;
             the menu bar shows the "your turn" count)
```

- **The watcher** is a background job (a LaunchAgent). It runs without any app open and survives restarts. It talks
  to GitHub through `gh` and `git fetch`, as you; nothing else is contacted. A plain REST read (a PR's reviews, the
  repo, main's head) asks with the ETag of its last answer: unchanged, GitHub answers a tiny 304, not counted against
  your API limit, and the kept answer is used. GraphQL reads have no ETag and go in full.
- **The dashboard** is a local page on 127.0.0.1, protected by a token: in the app's window, or in a browser. The
  setup page is served the same way.
- **The app** is a small native Mac app around the dashboard, with the menu-bar icon and its panel.

## Where things live

**The app:**

- Settings: `~/Library/Application Support/PR Watch/config.json`.
- State: `~/Library/Application Support/PR Watch/state/`.
- The app's own log: `~/Library/Logs/PR Watch`. A dashboard that does not start: the app shows its error and **Open the
  Log**.

**A git checkout:**

- Settings: `config.json` in the checkout (git-ignored).
- State: `~/.pr-watch/` (`state_dir`).

**In the state folder:**

- `events.log` and `actions.log`: what the watcher saw and what it did.
- `pulse.log`: what moved at each check (a PR new, pushed, reviewed, approved, merged or closed, its checks gone red
  or green again), one line each, kept 14 days, for the pulse page; `pulse/` holds what the last check saw and
  when you last looked at the dashboard (`visit.json`).
- `health.json`: what the last check found. `errors.log`: one record per distinct error.
- `errors-history.log`: every error as it happened, one line each (`.1` past 5 MB): the Logs sheet's Errors tab.
- `settings.log`: each change to `config.json`.
- `presets.json`: your own team presets.
- `skills/` and `skills-base/`: your copy of the skills, and the release's copy they merge against.
- `checkouts/`: the clones background reviews run in, for repos without a `folder`.
- `background/`: the background sessions' own folders.
- `backups/`: copies of the files pr-watch edits outside it, such as `~/.claude/settings.json`.
- `gh-etags/`: the last answer of each REST read and its ETag, one file each; one not read for a week goes.
- `pr-watchd.out`: the watcher's own output, for when it will not start.

**Elsewhere:**

- `~/.claude/skills/<name>`: links to your copy of each skill.
- `~/.config/jira/credentials`: your Jira email and token (mode 600).
- `tickets_dir` (`~/tickets`): ticket folders and the review records.
