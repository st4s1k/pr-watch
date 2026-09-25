# PR watch

**Your team's pull requests, watched from your Mac — so reviews start on time and nothing merges on stale checks.**

![Dashboard: every open PR with its review and CI state](docs/dashboard-all.png)

- **Watches** every repo you list, every minute, even when no app is open.
- **Tells you** with a macOS notification when a PR is opened, pushed, or answered.
- **Blocks** (optional, per repo) a PR whose checks ran on an older default branch, and unblocks it once CI runs on the latest.
- **Shows it all** on a local dashboard: one card per PR, a tab per repo, and every setting editable in place.

## Quick start

```bash
git clone <this repo> ~/pr-watch && cd ~/pr-watch
./install.sh --check      # what is missing, and the command that fixes it
./install.sh              # first run creates config.json — set "me" and your repos in it
./install.sh              # installs the watcher and the Desktop app
```

Then open the app on your Desktop — it is named after your `title`. You can change every setting later on the dashboard (⚙ Settings).

## How it fits together

```
 GitHub (one or more hosts)
        │  gh, every check_interval seconds — as you, nothing else is contacted
        ▼
 watcher  (LaunchAgent: runs without any app open, survives restarts)
   ├── notifications ─────────── macOS
   ├── events.log · actions.log ─ state folder
   └── rebase blocker ─────────── posts / takes back one change request per stale PR
        ▲
 dashboard  (Desktop app → a local page on 127.0.0.1, token-protected)
```

## Before you install

| Dependency | Needed for | How to set it up | How to check |
|---|---|---|---|
| **macOS** | the background job (launchd) and notifications (osascript) | — | `sw_vers` |
| **Python 3** (the system one, 3.9+) | every script | `xcode-select --install` | `/usr/bin/python3 --version` |
| **GitHub CLI** `gh` | all GitHub calls | `brew install gh` | `gh --version` |
| **gh logged in** to every host you watch, scopes `repo` + `read:org` | reading PRs, posting reviews | `gh auth login --hostname <host>` (add scopes: `gh auth refresh --hostname <host> --scopes repo,read:org`) | `gh auth status --hostname <host>` |
| **Write access** to each watched repo | posting and dismissing change requests | ask a repo admin | `./install.sh --check` |
| Jira API token *(optional)* | the `jira-ticket` skill | see [Jira credentials](#jira-credentials) | `./install.sh --check` |
| Claude Code *(optional)* | automatic reviews with the skills | [claude.com/claude-code](https://claude.com/claude-code) | `claude --version` |
| Docker *(optional)* | extra checks some reviews run (e.g. `promtool`) | `brew install --cask docker` | `docker version` |

`./install.sh --check` tests all of this in one go — including that `gh` works **without a login shell**, the way the background job runs it — and prints `OK` or `MISSING` with the fix.

### Jira credentials

Only for the `jira-ticket` skill.

1. Create a token: <https://id.atlassian.com/manage-profile/security/api-tokens>
2. Save it:
   ```bash
   mkdir -p ~/.config/jira
   cat > ~/.config/jira/credentials <<'EOF'
   JIRA_SITE=https://<your-site>.atlassian.net
   JIRA_EMAIL=<your work email>
   JIRA_TOKEN=<the token>
   EOF
   chmod 600 ~/.config/jira/credentials
   ```
3. Use your **work** email. A personal address gives HTTP 401 even with a valid token.

## Configuration

`config.json` (git-ignored, created from `config.example.json`). Your team's real values live only in your copy — the example is made up.

| Key | What it does | Default |
|---|---|---|
| `title` | Name on the dashboard, notifications and Desktop app | `PR watch` |
| `github_host` | Default GitHub host — `github.com` or your Enterprise host | `github.com` |
| `me` | Your login: your own PRs are skipped, your reviews recognised | — |
| `repos` | `[{repo, name, blocker}]`; add `host` / `me` for a repo on another host | — |
| `check_interval` | Seconds between checks (30 or more) | `60` |
| `notifications` | macOS notifications | `true` |
| `state_dir` | Logs, review state, switches | `~/.pr-watch` |
| `label` | Name of the background job | `local.pr-watch` |
| `jira_site` · `jira_team` · `tickets_dir` · `reference_repos` | Used by the review skills | — |

**Everything is editable on the dashboard: ⚙ Settings.** It checks each value (every repo must be readable with `gh`), keeps the previous version as `config.json.bak` ("Undo last save"), and reloads the watcher when the interval or label changes.

![Settings](docs/dashboard-settings.png)

## Daily use

| You want to… | Do this |
|---|---|
| See what needs you | Open the Desktop app. Each repo has a tab; amber = waiting for review, red = blocked |
| Check right now | **Check now**, or `bin/pr-watch-ctl.sh run` |
| Stop everything for a while | **Pause** / **Resume**, or `pr-watch-ctl.sh pause` / `resume` |
| Silence notifications | the **Notifications** switch, or `pr-watch-ctl.sh notify-off` |
| Turn the rebase blocker off | the switch — for all repos in the top bar, per repo next to its name — or `pr-watch-ctl.sh blocker-off [repo]` |
| Take your change requests off one PR | **Unblock** on its card. It stays unblocked until the author pushes again |
| Read the logs | **Events log** / **Actions log**, or `pr-watch-ctl.sh events` / `log` |
| Status in a terminal | `bin/pr-watch-ctl.sh status` |

![One repo's tab](docs/dashboard-tab.png)

**What the blocker does.** When a PR's latest checks ran against an older commit of the default branch (or it conflicts with it), the watcher posts one change request: *"Checks ran against main@abc1234; main is now def5678. Rebase on main and push so they run again."* When CI runs on the latest commit, it dismisses that request by itself. It never touches your own PRs, drafts, or a PR you are in the middle of reviewing.

## Automatic reviews with Claude Code *(optional)*

The repo ships the skills an automatic review uses. They read your `config.json`, so nothing personal lives in them.

| Skill | What it does |
|---|---|
| `pr-review` | Reviews one PR end to end: locks it while reviewing, reads the ticket and the code, posts one short comment per problem with a fix, and gives the verdict |
| `jira-ticket` | Downloads a ticket and its parent into `tickets_dir`, and keeps a `WORK.md` per ticket |
| `simple-message` | Writes plain, short messages for people without context (Jira comments, questions) |

Set it up:

```bash
./install.sh --skills                        # links the skills into ~/.claude/skills
./install.sh --claude-hook ~/code/my-service  # prints a hook for that repo: new sessions list the PRs waiting
```

`--skills` never overwrites a folder you already have; `--force-skills` moves it to `~/.claude/skill-backups/` first. The skills edit themselves as they learn — those edits land in this repo, so commit them.

While a session runs, follow the watcher live with a background monitor on
`tail -n 0 -F <state_dir>/events.log <state_dir>/actions.log`. After a review, mark the PR seen:
`bin/watch-prs.py mark <repo> <pr> <head>`.

**Claude Code refuses to install the watcher ("Unauthorized Persistence").**
Its auto mode blocks new background jobs until you allow them. Either run `./install.sh` yourself, or add these to `permissions.allow` in `~/.claude/settings.json`:
`"Bash(launchctl:*)"`, `"Bash(plutil:*)"`, `"Edit(~/Library/LaunchAgents/<label>.plist)"`, and `"Edit(//<repo dir>/.claude/settings.local.json)"` for the hook.

## Troubleshooting

**`./install.sh` says gh is not logged in.**
Run `gh auth login --hostname <host>` for that host, then `./install.sh --check`.

**The dashboard shows "Paused" or "check overdue".**
Press **Resume**. Still stuck? `launchctl print gui/$(id -u)/<label>` shows the job, and errors are in `<state_dir>/pr-watchd.out`.

**I edited config.json by hand and nothing changed.**
The watcher reads it on every check. A new `check_interval` or `label` needs **Save** in Settings, or `./install.sh`.

**A repo shows "GitHub error".**
`gh` cannot read it: check the name, your access, and `gh auth status --hostname <host>`.

**No notifications appear.**
Check the **Notifications** switch, and allow notifications for *Script Editor* in System Settings → Notifications.

## Uninstall

```bash
./uninstall.sh            # removes the background job, the Desktop app and the skill links
./uninstall.sh --purge    # also deletes the state folder
```
