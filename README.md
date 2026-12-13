# PR Watch

[![Sponsor](https://img.shields.io/badge/Sponsor-st4s1k-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/st4s1k)

**PR Watch is a desktop app for macOS, Linux, and Windows. It watches your team's pull requests, shows whose move it is, and lets Claude Code or Antigravity review and fix them.**

![PR Watch's window in the Spring Night theme: the My PRs cards on the left, the selected PR's details on the right](docs/using/dashboard-all.png)

PR Watch checks your GitHub repos, every minute in the background, even with no window open. It puts your turn first.
With Claude Code or Antigravity, it also reviews PRs, fixes yours and works on your Jira tickets.

## What it does

**Watch**
- Sorts PRs by who has the next move, each with its reason.
- Tells you when a PR is opened, pushed or answered.

**Review**
- Reviews teammates' PRs with Claude Code or Antigravity in your working hours, each step shown live.
- Holds the merge while it reviews, then leaves plain comments; a verdict only where a rule says full.

**My PRs**
- Reviews your PRs in private first. GitHub never sees it.
- Review, Fix, Push and Merge are switches. A session fixes the findings, and PR Watch merges once approved and
  green.
- Rebases on main, re-runs failed checks, and hands conflicts to a session.

**My tickets**
- Lists your Jira tickets by sprint, the last list at once.
- **Start** opens a session that plans one test per acceptance criterion and asks only what blocks it. On
  **Build it** it writes the code and opens the PR.

**Optional extras**
- A ticket-workflow skill for Claude Code.

**Everywhere**
- The menu bar shows your turn, and its panel acts without the dashboard.
- **Errors** lists every problem once, with what to do.
- 14 themes (8 dark, 6 light) and one-click updates.

## Install

1. Download `PR-Watch-vX.Y.Z.dmg` from the release marked **Latest**.
2. Open it, and drag **PR Watch** onto **Applications**.
3. Open it from Applications. macOS blocks it once because it is not signed: click **Done**, then **Open Anyway** in
   System Settings → Privacy & Security. [Step by step](docs/install/README.md#the-app-is-not-signed).

The first run checks what your Mac needs, then asks for your repos.
Claude Code is optional. [More](docs/install/README.md).

## For developers

Clone this repo and read [Development](docs/development/README.md)
and [How it works](docs/how-it-works/README.md).

## Docs

All in [docs](docs/README.md): [How do I…](docs/using/how-do-i/README.md) ·
[Using the dashboard](docs/using/README.md) · [Configuration](docs/configuration/README.md) ·
[Reviews](docs/reviews/README.md) · [Troubleshooting](docs/troubleshooting/README.md).

## License

Free and open source: [MIT license](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).
