<p align="center"><img src="crates/window/assets/icon.svg" width="220" alt="The PR Watch logo, a white radar P with an amber ping on a blue tile"></p>

<h1 align="center">PR Watch</h1>

<p align="center"><a href="https://github.com/sponsors/st4s1k"><img src="https://img.shields.io/badge/Sponsor-st4s1k-ea4aaa?logo=githubsponsors&logoColor=white" alt="Sponsor"></a></p>

**PR Watch** is a native Rust desktop app for macOS, Linux, and Windows. It watches GitHub and GitHub Enterprise pull requests and sorts them by whose turn is next. With Claude Code or Antigravity, it also runs reviews, fixes, and optional Jira tickets.

## Why PR Watch

GitHub notifications treat every push and comment alike, while cloud review bots need org approval and post public style nitpicks. PR Watch runs on your own machine with your GitHub token and your existing AI CLI login.

| Daily friction | How PR Watch handles it |
|---|---|
| GitHub emails bury PRs that need you | It polls every minute with conditional reads and sorts PRs by turn |
| Cloud bots ask for org seats and server access | It runs locally with your GitHub token in keychain and your AI login |
| Public AI comments expose unfinished work | It reviews and fixes your own PRs privately before teammates look |
| Generic bots miss team rules and schemas | It reads your rules, skills, and reference repos before commenting |

## What it does

**Watch and triage.** PR Watch polls your repos every minute in the background, even when the window is closed. It sorts every PR by who owns the next move, waits while an author pushes fixes, and updates from a menu-bar panel.

**Team reviews.** Reviews run during your working hours with Claude Code or Antigravity. PR Watch places a temporary change request while a pass runs so a PR cannot merge mid-review, then clears it into plain comments. It approves or requests changes only where your repo rule asks for a full review, and auto-merge stays off by default.

**Your own PRs.** Every PR shows four stages from review to merge. Automated reviews check your own PRs locally first, and fixes run in an isolated git worktree so your local checkout stays clean. Per-PR switches control `Auto-fix` and `Auto-push`, while `Auto-rebase` and `Auto-merge` stay explicit options in Settings.

**Tickets, chat, and safety.** If you connect Jira, **My tickets** loads your sprint right away and refreshes in the background. **Start** plans one test per acceptance criterion, builds, and opens a draft PR, pausing when you must decide. Built-in chat quotes findings and drafts follow-up Jira tickets inline. Command guards block pushes to `main` and unapproved Jira edits. When both Claude Code and Antigravity are signed in, PR Watch switches automatically if one hits a usage cap.

## Editions

All three editions share `~/.pr-watch`, so switching between them keeps your settings and history.

### <img src="crates/window/assets/icon.svg" width="64" align="absmiddle" alt="PR Watch icon, a white radar P with an amber ping on a blue tile"> PR Watch

Watch and review teammates' pull requests with queue, repos, detail, chat, sessions, logs, errors, and usage. Download `PR-Watch-vX.Y.Z.dmg` on macOS.

![PR Watch in Spring Night showing PR reviews on the left and the docked Usage pace chart on the right](docs/using/pr-watch-standard.png)

### <img src="crates/window/assets/icon-plus.svg" width="64" align="absmiddle" alt="PR Watch Plus icon, a white radar P with an amber plus on a purple tile"> PR Watch Plus

Everything in PR Watch, plus **My PRs**, **My tickets**, Jira, `Auto-fix`, and `Auto-push`. Download `PR-Watch-Plus-vX.Y.Z.dmg` on macOS.

![PR Watch Plus in Spring Night showing My PRs on the left and PR details on the right](docs/using/dashboard-all.png)

### <img src="crates/window/assets/icon-dev.svg" width="64" align="absmiddle" alt="PR Watch Dev icon, an amber radar P with white code brackets on a dark tile"> PR Watch (Dev)

Everything in PR Watch Plus, plus maintainer dev tools, runner lanes, and usage pace charts. Download `PR-Watch-Dev-vX.Y.Z.dmg` on macOS.

![PR Watch Developer edition in Spring Night showing runner lanes, violet dev rails, and usage pace charts](docs/development/devboard.png)

## Install

PR Watch requires `git` and a GitHub personal access token with `repo`, `read:org`, and `workflow` scopes. Without Claude Code or Antigravity, it still tracks PR turns and CI checks. Jira credentials and Docker are optional.

Download your platform archive and verify it with `shasum -a 256` against its `.sha256` file from the **Latest** release.

**macOS**
1. Pick your edition from [Editions](#editions) and download its `.dmg` from the **Latest** release.
2. Open the `.dmg` and drag the app into **Applications**.
3. Open the app once, click **Done** on the Gatekeeper warning, then open **System Settings**, choose **Privacy & Security**, and click **Open Anyway**.

You can also run `xattr -dr com.apple.quarantine "/Applications/PR Watch.app"`, or build from source with `cargo run --release -p prw-bundle --` (`--reviews-only`, `--plus`, or `--dev`) using Rust.

**Linux and Windows**
1. Extract `PR-Watch-vX.Y.Z-linux-x86_64.tar.gz` or `PR-Watch-vX.Y.Z-windows-x86_64.zip`.
2. Run `pr-watch-app` or `pr-watch-app.exe` inside the extracted folder.

Both are early versions. The app checks for updates and installs them itself; if its folder cannot be written to, it links the release page instead. Claude Code and Antigravity sessions work on Linux and Windows.

The first launch opens **Welcome**, checks what is missing, and guides you through adding your first repo. See [Install, update, uninstall](docs/install/README.md).

## Developer edition

Contributors working on PR Watch itself can build `PR Watch (Dev)` from source against their own clone or fork. It docks build queues, runner lanes, and quota pace charts inside the window. Report bugs or suggest features in [GitHub Issues](https://github.com/st4s1k/pr-watch/issues), and send code changes through pull requests ([CONTRIBUTING.md](CONTRIBUTING.md)). Read [Development](docs/development/README.md) and [Dev tools](docs/development/dev-tools.md) to build and run it.

## Docs and license

Read the full [docs](docs/README.md) for [How do I…](docs/using/how-do-i/README.md), [Using the dashboard](docs/using/README.md), [Configuration](docs/configuration/README.md), [Reviews](docs/reviews/README.md), and [Troubleshooting](docs/troubleshooting/README.md).

Free and open source under the [MIT license](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).
