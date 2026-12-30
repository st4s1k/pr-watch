<p align="center"><img src="crates/window/assets/icon.svg" width="220" alt="The PR Watch logo, a white radar P with an amber ping on a blue tile"></p>

<h1 align="center">PR Watch</h1>

<p align="center"><a href="https://github.com/sponsors/st4s1k"><img src="https://img.shields.io/badge/Sponsor-st4s1k-ea4aaa?logo=githubsponsors&logoColor=white" alt="Sponsor"></a></p>

**PR Watch** is a native Rust desktop app for watching GitHub pull requests and sorting them by whose turn is next.

- **Platforms:** Pre-built releases ship for **macOS** (ad-hoc signed), **Linux**, and **Windows** in both editions ([latest release](https://github.com/st4s1k/pr-watch/releases/latest)). Menu-bar tray, desktop notifications, and Login Item are macOS-only.
- **Supported tools:** **GitHub** (`github.com` and GitHub Enterprise), **Jira Cloud** (PR Watch Plus), and local **Claude Code** or **Antigravity** CLI. Both editions also support read-only **Slack** mentions and threads.

## Why PR Watch

GitHub notifications treat every push and comment alike, while cloud review bots need org approval and post public style nitpicks. PR Watch runs on your own machine with your GitHub token and your existing AI CLI login.

| Daily friction | How PR Watch handles it |
|---|---|
| GitHub emails bury PRs that need you | Polls every minute with conditional reads and sorts PRs by turn |
| Cloud bots ask for org seats and server access | Runs locally with your GitHub token in Keychain and your AI CLI login |
| Public AI comments expose unfinished work | Reviews and fixes your own PRs locally before teammates look |
| Generic bots miss team rules and schemas | Reads your rules, skills, and reference repos before commenting |

## What it does

**Watch and triage.** PR Watch polls your repos every minute in the background, even when the window is closed. It sorts every PR by who owns the next move, waits while an author pushes fixes, and updates from a macOS menu-bar panel.

**Team reviews.** Reviews run during your working hours with local Claude Code or Antigravity. PR Watch places a temporary change request while a pass runs so a PR cannot merge mid-review, then clears it into plain comments. It approves or requests changes only where your repo rule asks for a full review, and auto-merge stays off by default.

**Your own PRs (PR Watch Plus).** Every PR shows four stages from review to merge. Automated reviews check your own PRs locally first, and fixes run in an isolated git worktree so your local checkout stays clean. Per-PR switches control `Auto-fix` and `Auto-push`, while `Auto-rebase` and `Auto-merge` stay explicit options in Settings.

**Tickets and safety (PR Watch Plus).** If you connect Jira Cloud, **My tickets** loads your sprint right away and refreshes in the background. **Start** plans one test per acceptance criterion, builds, and opens a draft PR, pausing when you must decide. Built-in **Chat** (also in base PR Watch) quotes findings, and in PR Watch Plus adds Jira quick chips and inline Jira ticket drafting. Command guards block pushes to `main` and unapproved Jira edits. When both Claude Code and Antigravity are signed in, PR Watch switches automatically if one hits a usage cap.

## Editions

Both editions share `~/.pr-watch`, so switching between them keeps your settings and history.

### <img src="crates/window/assets/icon.svg" width="64" align="absmiddle" alt="PR Watch icon, a white radar P with an amber ping on a blue tile"> PR Watch

Watch and review teammates' pull requests with queue, repos, detail, chat, sessions, logs, errors, and usage. Download `PR-Watch-vX.Y.Z.dmg` (macOS), `PR-Watch-vX.Y.Z-linux-x86_64.tar.gz` (Linux), or `PR-Watch-vX.Y.Z-windows-x86_64.zip` (Windows) from the [latest release](https://github.com/st4s1k/pr-watch/releases/latest).

![PR Watch in Spring Night showing PR reviews on the left and the docked Usage pace chart on the right](docs/using/pr-watch-standard.png)

### <img src="crates/window/assets/icon-plus.svg" width="64" align="absmiddle" alt="PR Watch Plus icon, a white radar P with an amber plus on a purple tile"> PR Watch Plus

Everything in PR Watch, plus **My PRs**, **My tickets** (Jira Cloud), Jira ticket drafting and Jira quick chips in **Chat**, `Auto-fix`, and `Auto-push`. Download `PR-Watch-Plus-vX.Y.Z.dmg` (macOS), `PR-Watch-Plus-vX.Y.Z-linux-x86_64.tar.gz` (Linux), or `PR-Watch-Plus-vX.Y.Z-windows-x86_64.zip` (Windows) from the [latest release](https://github.com/st4s1k/pr-watch/releases/latest).

![PR Watch Plus in Spring Night showing My PRs on the left and PR details on the right](docs/using/dashboard-all.png)

## Install

PR Watch requires `git` and a GitHub personal access token with `repo`, `read:org`, and `workflow` scopes. Without Claude Code or Antigravity, it still tracks PR turns and CI checks. Jira Cloud credentials and Docker are optional.

### Pre-built releases

Pick **PR Watch** or **PR Watch Plus** from the [latest release](https://github.com/st4s1k/pr-watch/releases/latest) and download its archive and `.sha256` file.

| Platform | PR Watch | PR Watch Plus | Verify SHA-256 |
|---|---|---|---|
| **macOS** | `PR-Watch-vX.Y.Z.dmg` | `PR-Watch-Plus-vX.Y.Z.dmg` | `shasum -a 256 -c PR-Watch-*.dmg.sha256` |
| **Linux** | `PR-Watch-vX.Y.Z-linux-x86_64.tar.gz` | `PR-Watch-Plus-vX.Y.Z-linux-x86_64.tar.gz` | `sha256sum -c PR-Watch-*-linux-x86_64.tar.gz.sha256` |
| **Windows** | `PR-Watch-vX.Y.Z-windows-x86_64.zip` | `PR-Watch-Plus-vX.Y.Z-windows-x86_64.zip` | `Get-FileHash -Algorithm SHA256 PR-Watch-*-windows-x86_64.zip` |

- **macOS:** Open the `.dmg` and drag the app into **Applications**. Releases are ad-hoc signed. Open the app once, click **Done**, then click **Open Anyway** under **System Settings › Privacy & Security** (or run `xattr -dr com.apple.quarantine "/Applications/PR Watch.app"` or `"/Applications/PR Watch Plus.app"`).
- **Linux:** Extract the `.tar.gz` and run `pr-watch-app` inside the extracted folder.
- **Windows:** Extract the `.zip` and run `pr-watch-app.exe` inside the extracted folder.

### Build from source

Requires the Rust toolchain (`cargo`).

```bash
# macOS single-arch build (use x86_64 on Intel Macs; add --plus for PR Watch Plus)
cargo run --release -p prw-bundle -- --arch arm64

# Linux and Windows bundle (use --plus instead of --reviews-only for PR Watch Plus)
cargo run --release -p prw-bundle -- --reviews-only
```

Universal macOS builds (`--arch "arm64 x86_64"`, the default on macOS) require both `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets installed. Menu-bar tray, desktop notifications, and Login Item are macOS-only; Claude Code and Antigravity sessions work on Linux and Windows.

The first launch opens **Welcome**, checks what is missing, and guides you through adding your first repo. See [Install, update, uninstall](docs/install/README.md).

## Contributing

Report bugs or suggest features in [GitHub Issues](https://github.com/st4s1k/pr-watch/issues), and send code changes through pull requests ([CONTRIBUTING.md](CONTRIBUTING.md)). Read [Development](docs/development/README.md) to build and run the test suite. The autonomous dev runners and board tooling live separately in [pr-watch-dev](https://github.com/st4s1k/pr-watch-dev).

## Docs and license

Read the full [docs](docs/README.md) for [How do I…](docs/using/how-do-i/README.md), [Using the dashboard](docs/using/README.md), [Configuration](docs/configuration/README.md), [Reviews](docs/reviews/README.md), and [Troubleshooting](docs/troubleshooting/README.md).

PR Watch code is dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Third-party writing-standard references live in `skills-prw/prw-writing-std/references/`, and bundled Noto Symbols fonts are licensed under SIL OFL 1.1 ([OFL.txt](crates/ui/assets/fonts/OFL.txt)).
