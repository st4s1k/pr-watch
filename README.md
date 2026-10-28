# PR Watch

**A Mac app that watches your team's pull requests, shows whose move it is, and lets Claude Code review and fix
them.**

![PR Watch's main page in the Spring Night theme: your turn first, then a review running, then the author's turn](docs/using/dashboard-all.png)

PR Watch checks your GitHub repos, a minute between checks, in the background, even with no window open. It puts your turn first.
With Claude Code, it also reviews PRs, fixes yours and works on your Jira tickets.

## What it does

**Watch**
- Sorts PRs by who has the next move, each with its reason.
- Tells you when a PR is opened, pushed or answered.

**Review**
- Reviews teammates' PRs with Claude Code in your working hours, each step shown live.
- Holds the merge while it reviews, then leaves plain comments; a verdict only where a rule says full.

**My PRs**
- Reviews your PRs in private first. That review never reaches GitHub.
- Review, Fix, Push and Merge are switches. A session fixes the findings, and PR Watch merges once approved and
  green.
- Rebases on main, re-runs failed checks, and hands conflicts to a session.

**My tickets**
- Lists your Jira tickets by sprint.
- **Start** opens a session that plans one test per acceptance criterion and asks only what blocks it. On
  **Build it** it writes the code and opens the PR.

**Optional extras**
- A ticket-workflow skill and a ticket board for Claude Code; **How it works ›** shows each skill's steps.

**Everywhere**
- The menu bar shows your turn, and its panel acts without the dashboard.
- Your phone shows the same page on the same Wi-Fi.
- **Errors** lists every problem once, with what to do.
- Nine themes, a tour, one-click updates.

## Install

1. Download `PR-Watch-vX.Y.Z.dmg` from the release marked **Latest**.
2. Open it, and drag **PR Watch** onto **Applications**.
3. Open it from Applications. macOS blocks it once because it is not signed: click **Done**, then **Open Anyway** in
   System Settings → Privacy & Security. [Step by step](docs/install/README.md#the-app-is-not-signed).

The first run checks what your Mac needs, such as `gh` logged in, then asks for your repos.
Claude Code is optional. [More](docs/install/README.md).

## For developers

Clone this repo and double-click **`Install PR Watch.command`**. Then read [Development](docs/development/README.md)
and [How it works](docs/how-it-works/README.md).

## Docs

All in [docs](docs/README.md): [How do I…](docs/using/how-do-i/README.md) ·
[Using the dashboard](docs/using/README.md) · [Configuration](docs/configuration/README.md) ·
[Reviews](docs/reviews/README.md) · [Troubleshooting](docs/troubleshooting/README.md).

---

Like PR Watch? **Buy me a coffee** with the button in the dashboard header ([how](support.json)).

## License

Free and open source, under your choice of the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE).
