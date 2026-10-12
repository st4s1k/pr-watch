# PR watch

**Your team's pull requests, watched from your Mac, so reviews start on time and nothing merges on stale checks.**

![The dashboard in each theme: Light, GitHub Light, Ocean Breeze, Spring, Spring Night, Steampunk, GitHub Dark, Dark and Cosmic](docs/using/themes/themes.png)

- **Watches** your repos every minute, even with no app open.
- **Tells you** when a PR is opened, pushed or answered.
- **Puts your turn first**, each card with its reason.
- **Reviews with Claude Code**, and shows each step as it runs.
- **Keeps itself current**: one click installs a new version.

## Install

1. Download `PR-Watch-vX.Y.Z.dmg` from the release marked **Latest**.
2. Open it, and drag **PR Watch** onto **Applications**.
3. Open it from Applications. macOS blocks it once because it is not signed: click **Done**, then **Open Anyway** in
   System Settings → Privacy & Security. [Step by step](docs/install/README.md#the-app-is-not-signed).

To change the code, clone this repo and double-click **`Install PR Watch.command`**.
[More](docs/install/README.md#from-a-git-checkout).

The first run opens the setup. It checks what your Mac needs, then asks for your repos.

## More

All of them in [docs](docs/README.md):

- [How do I…](docs/using/how-do-i/README.md): the common tasks, each in a line or two.
- [Install](docs/install/README.md): the setup step by step, what it needs, the unsigned app, updating, uninstall.
- [Using the dashboard](docs/using/README.md): one page per part with its picture: the header, cards, My PRs, the
  queue, Errors, the logs, the menu-bar panel, the phone, themes, updates, the tour.
- [Configuration](docs/configuration/README.md): ⚙ Settings, one page per section with its picture, team presets.
- [Reviews with Claude Code](docs/reviews/README.md): automatic reviews, background sessions, limits, permissions.
- [How it works](docs/how-it-works/README.md): the watcher, the dashboard, where each file lives, and why it is light.
- [Troubleshooting](docs/troubleshooting/README.md): not logged in, no notifications, no update, a stuck lock.
- [Development](docs/development/README.md): the tests, the pictures, building the app, releases.

---

Like PR watch? **Buy me a coffee**: the button in the dashboard header, or the line on the setup page's last step,
shows how (the details live in [`support.json`](support.json)).
