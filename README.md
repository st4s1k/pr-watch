# PR watch

Watches your team's GitHub pull requests from your Mac and tells you what needs a review.

- **Watches** every repo in your config, every minute, even with no app open (a macOS LaunchAgent).
- **Tells you** with a macOS notification when a PR is opened, pushed, or answered, and shows it all on a local dashboard.
- **Blocks** (optional, per repo) a PR whose checks ran on an older default branch: it posts "Rebase … so they run again" as a change request, and takes it back once CI runs on the latest commit.

```
GitHub (one or more hosts) ──gh, every 60 s──> watcher (LaunchAgent) ──> notifications
                                                     │                ──> events.log / actions.log
                                                     └── dashboard (Desktop app, local web page)
```

Everything runs as you, through your `gh` login. Nothing is sent anywhere else.

## Requirements

| Needs | Check |
|---|---|
| macOS | — |
| Python 3 at `/usr/bin/python3` | `xcode-select --install` |
| GitHub CLI, logged in to every host you watch | `brew install gh`, then `gh auth login --hostname <host>` |

## Install

```bash
git clone <this repo> ~/pr-watch && cd ~/pr-watch
./install.sh            # first run creates config.json; edit it, then:
./install.sh            # installs the watcher and the Desktop app
```

`./install.sh --dry-run` shows every step without doing it. Run `./install.sh` again after any manual config change that touches `check_interval` or `label`.

## Config

`config.json` (git-ignored; start from `config.example.json`). Your team's real values live only in your local copy — the example is made up.

| Key | Meaning | Default |
|---|---|---|
| `title` | Name on the dashboard, notifications and Desktop app | `PR watch` |
| `github_host` | Default GitHub host (`github.com` or an Enterprise host) | `github.com` |
| `me` | Your login: your own PRs are skipped, your reviews recognised | — |
| `check_interval` | Seconds between checks (≥ 30) | `60` |
| `notifications` | macOS notifications on | `true` |
| `state_dir` | Logs and review state | `~/.pr-watch` |
| `label` | LaunchAgent name | `local.pr-watch` |
| `repos` | `[{repo, name, blocker, host?, me?}]` — `host`/`me` only when a repo is on another host | — |
| `jira_site`, `tickets_dir`, `reference_repos` | Used by the optional review skills | — |

**Everything is also editable in the dashboard: the gear icon → Settings** (validated before saving, previous version kept as `config.json.bak`, "Undo last save" puts it back).

## Daily use

| Want | Do |
|---|---|
| See everything | Open the Desktop app (tabs per repo, countdown to the next check) |
| Status in a terminal | `bin/pr-watch-ctl.sh status` |
| Pause / resume / check now | dashboard buttons, or `pr-watch-ctl.sh pause`, `resume`, `run` |
| Blocker off everywhere / for one repo | switch on the dashboard, or `pr-watch-ctl.sh blocker-off [repo]` |
| Notifications off | switch, or `pr-watch-ctl.sh notify-off` |
| Take your change requests off one PR | **Unblock** on its card (it stays unblocked until the next push) |
| Logs | `pr-watch-ctl.sh events`, `pr-watch-ctl.sh log` |

## Coding-agent integration (optional)

For reviewing with Claude Code:

- **Session hook** — `./install.sh --claude-hook <repo dir>` prints a SessionStart hook for that repo's `.claude/settings.local.json`; a new session then lists the PRs waiting for review.
- **Follow events live** — run `tail -n 0 -F <state_dir>/events.log <state_dir>/actions.log` as a background monitor.
- **Mark a PR reviewed** — `bin/watch-prs.py mark <repo> <pr> <head the review read>`.
- **Live review status on the PR** — `bin/review-status.py <repo> <pr> <review-id> <status-file> [session-dir]` keeps a "reviewing" change request up to date while a review runs (details at the top of the file).

## Uninstall

```bash
./uninstall.sh            # LaunchAgent, Desktop app, skill links
./uninstall.sh --purge    # also the state folder
```

## Troubleshooting

| Problem | Fix |
|---|---|
| `gh is not logged in to <host>` | `gh auth login --hostname <host>` |
| Watcher not running | `launchctl print gui/$(id -u)/<label>`; errors go to `<state_dir>/pr-watchd.out` |
| Nothing happens after an edit | the watcher reads config.json every cycle; interval/label changes need Settings → Save or `./install.sh` |
| A coding agent refuses to install the LaunchAgent | its auto mode needs permission rules for `launchctl`, `plutil` and `~/Library/LaunchAgents/<label>.plist` — or run `./install.sh` yourself |
