# Install, update, uninstall

How to install PR Watch (the app or a git checkout), what it needs, how it updates, and how to remove it.
Back to the [README](../../README.md).

## The app

A small native desktop app for macOS, Linux, and Windows.

**Downloads by edition**

| Edition | macOS | Linux | Windows | Scope |
|---|---|---|---|---|
| **PR Watch** (`dev.prwatch.app`) | `PR-Watch-vX.Y.Z.dmg` | `PR-Watch-vX.Y.Z-linux-x86_64.tar.gz` | `PR-Watch-vX.Y.Z-windows-x86_64.zip` | PR reviews, queue, repos, detail, chat, sessions, logs, errors, usage |
| **PR Watch Plus** (`dev.prwatch.plus`) | `PR-Watch-Plus-vX.Y.Z.dmg` | `PR-Watch-Plus-vX.Y.Z-linux-x86_64.tar.gz` | `PR-Watch-Plus-vX.Y.Z-windows-x86_64.zip` | Full workflow: PR reviews, My PRs, My tickets, Jira, Auto-fix, Auto-push |

**macOS**

1. Download the `.dmg` you want and verify it: `shasum -a 256 -c PR-Watch-*.dmg.sha256`.
2. Open it, drag the app onto **Applications**, and open it from Applications.
3. The first launch is blocked once, because the app is not signed: see [The app is not signed](#the-app-is-not-signed).
4. Existing Plus users keep `~/.pr-watch/config.json` and `pr-watch.db` untouched; the updater switches you to `PR Watch Plus.app` without losing data.
5. While something is missing, the app opens on **Welcome**. **Help › Welcome** opens it again.

**Linux**

1. Download **`PR-Watch-vX.Y.Z-linux-x86_64.tar.gz`** (PR Watch) or **`PR-Watch-Plus-vX.Y.Z-linux-x86_64.tar.gz`** (PR Watch Plus) from the newest release and verify it with `sha256sum -c PR-Watch-*-linux-x86_64.tar.gz.sha256`.
2. Extract the archive and run `pr-watch-app` inside the extracted folder.
3. Updates install themselves from the app, or automatically when enabled, matching your installed edition. If you cannot write to the app's folder, PR Watch links the release page instead.

**Windows**

1. Download **`PR-Watch-vX.Y.Z-windows-x86_64.zip`** (PR Watch) or **`PR-Watch-Plus-vX.Y.Z-windows-x86_64.zip`** (PR Watch Plus) from the newest release and verify it with `Get-FileHash -Algorithm SHA256 PR-Watch-*-windows-x86_64.zip` against its `.sha256` file.
2. Extract the archive and run `pr-watch-app.exe` inside the extracted folder.
3. Updates install themselves from the app, or automatically when enabled, matching your installed edition. If you cannot write to the app's folder, PR Watch links the release page instead.
4. Claude Code and Antigravity sessions work on Windows (they start, hear prompts, and end).

Welcome has one row for each thing that is missing, with what to do:

- git, then the GitHub sign-in.
- A provider: Claude Code or Antigravity, for automatic reviews and sessions.
- A repo to watch.
- The Jira login (PR Watch Plus and Dev only, hidden in base PR Watch).

### Its menus and keys

The app runs as one process (`PR Watch.app` / `pr-watch-app`): it has its own menu bar and keys, and **Settings › Shortcuts** lists every action with
its key. Both `pr-watch` (reviews) and `ticket-workflow` (delivery and app control) ship inside the app off `PATH`, and the app adds its `bin/` folder to each session's `PATH`. On macOS, closing the window hides it and PR Watch keeps running in the menu bar. On Linux and Windows, closing the window quits the app cleanly. **Quit** (⌘Q, the panel or the icon's menu) stops
everything, and opening the app starts it again.

A left click on the menu-bar icon opens the panel. A right click opens a menu with **Open PR Watch**, **Check Now**,
**Power On** while PR Watch is shut down, **Settings…**, **Update to …** when a release waits, **Open at Login** (on once by
default; when you log in, only the icon shows), **Uninstall PR Watch…** and **Quit PR Watch (stops watching)**.

The menu bar, the panel and the app's notifications:
[Using → The menu-bar panel](../using/menu-bar-panel/README.md).
Where the app keeps its files: [How it works → Where things live](../how-it-works/README.md#where-things-live).

### The app is not signed

PR Watch has no Apple Developer ID certificate (it costs a paid Apple account), so its releases are not signed or
notarized by Apple. The first time you open it, macOS says:

> *Apple could not verify "PR Watch" is free of malware that may harm your Mac or compromise your privacy.*

That is what macOS says about every app from outside the App Store without Apple's certificate; it does not mean
anything was found. To open it, once:

1. Click **Done** (not *Move to Trash*).
2. Open **System Settings → Privacy & Security** and scroll down to **Security**: "PR Watch was blocked to protect your
   Mac". Click **Open Anyway** and confirm with your password or Touch ID.
3. Open PR Watch again from Applications and click **Open Anyway** in the dialog.

From then on it opens normally, and its updates too (the app installs them itself after verifying each release's Ed25519 signature and SHA-256).

- In a terminal instead of steps 1-3: `xattr -dr com.apple.quarantine "/Applications/PR Watch.app"` (or `"/Applications/PR Watch Plus.app"` for PR Watch Plus).
- To check you have the real file first, match the `.sha256` file on the release page. Run `shasum -a 256 PR-Watch-*.dmg` on macOS, `sha256sum -c PR-Watch-*.tar.gz.sha256` on Linux, or `Get-FileHash -Algorithm SHA256 PR-Watch-*.zip` on Windows.
- Would you rather not do any of this: install from a [git checkout](#from-a-git-checkout). An app built on your own
  Mac is never blocked.

## From a git checkout

To change the code, or to run PR watch from its source:

```bash
git clone <this repo> ~/pr-watch
```

Then build the app from it with `cargo run --release -p prw-bundle -- --link ~/Desktop/PR\ Watch.app` (it needs Rust) and open it.

### Setting it up

**Welcome** lists what is missing, and each row says what to do.

- A row's button opens the right page of Settings, starts a sign-in or adds a repo.
- The skills, Jira and the [permission rules](../reviews/README.md#permission-rules) are in Settings too.

From a git checkout terminal, run `bin/ticket-workflow install` to set up. Run `bin/ticket-workflow install --check` to list missing items and fixes.

### Changing it later

You can change every setting in the window, in Settings.

### A checkout's Desktop app

A git checkout gets the same window and menu bar, built on your Mac.

- `cargo run --release -p prw-bundle -- --link ~/Desktop/PR\ Watch.app` puts it on the Desktop, running the checkout's own files and `config.json`.
- Only the PR Watch app posts notifications.
- It opens at login only once you tick **Open at Login**.

### Moving from a checkout to the app

Both use the same state folder, `~/.pr-watch`, so the review marks, logs and your own team presets go on. One PR Watch app
runs at a time, with no local server or port.

## What macOS will ask

- **Notifications** for *PR Watch* (the app): allow them, or you get no pop-ups. Only the app posts them.
- **"Background Items Added"**: the app, when it opens at login. It must stay allowed in
  System Settings → General → Login Items.
- **Open Anyway**, once, for an app that is not signed (see [The app is not signed](#the-app-is-not-signed)).
- **Desktop access**, once, when a checkout's Desktop app is built. No Gatekeeper prompt: that app is built on your Mac.

## Before you install

**Welcome** names what is missing. The full list, for reference.

| Dependency | Needed for | How to set it up |
|---|---|---|
| **macOS, Linux, or Windows** | the app | — |
| **A GitHub token** for every host you watch | reading PRs, posting reviews, clones, pushes | Settings › Accounts: **Create a token ↗**, paste it, **Save** |
| **Write access** to each watched repo | posting and dismissing change requests | ask a repo admin |
| Jira API token *(optional)* | My tickets, Jira moves and worklogs, and the `jira-ticket` skill | Settings › Accounts: **Work email**, **API token**, **Save** |
| Docker *(optional)* | extra checks some reviews run (e.g. `promtool`) | `brew install --cask docker` |
| Claude Code *(optional)* | automatic reviews and sessions | `brew install --cask claude-code` |
| Antigravity (`agy`) *(optional)* | automatic reviews and sessions | install `agy` and sign in |

- The token needs the `repo`, `read:org` and `workflow` scopes. Settings › Accounts names a missing one when you save.
- For its own clones, fetches, and pushes, git signs in through PR Watch's bundled credential helper with that token. Your `~/.gitconfig` stays unchanged.
- **Welcome** and **Errors › Health** check all of this in one go. From a git checkout, `bin/ticket-workflow install --check` checks `config.json`, git, sign-in, configured AI providers, Docker, and skills.
- It prints the fix with each missing item.

### Jira credentials

My tickets, Jira moves and worklogs use it too, besides the `jira-ticket` skill. Settings › Accounts has **Work email** and
**API token**; the site is `jira_site` in the config. PR Watch keeps your email and token in the system's password store, or in a private file under `~/.pr-watch/tokens/` when there is no store.

1. Create a token: <https://id.atlassian.com/manage-profile/security/api-tokens>
2. Open Settings › **Accounts**, enter your work email and API token, and press **Save**.
3. Use your **work** email. A personal address gives HTTP 401 even with a valid token.

## Updating

New versions come as **releases**: a tag like `v1.2.0` on the upstream branch. A commit on `main` that is in no
release yet is never installed.

**When it looks:**

- The dashboard looks for a new release when it starts, and the watcher every 6 hours (`update_check_interval`; `0`
  turns both off). A look that failed, e.g. offline, is tried again after 30 minutes.
- Between two, the watcher asks GitHub every 5 minutes, and right after the Mac wakes, whether the release list
  changed. It is a conditional request: an unchanged answer is tiny and, with your token, does not count against the
  API limit. A changed list runs the full look at once, so a new release shows within 5 minutes.
- This goes on in Manual: it stops the PR checks, never updates (an update posts
  nothing on GitHub).

**When there is one:**

1. You get **one** notification, and a green **Update** button appears in the top bar (its tooltip names the
   release).
2. Click it to read what changed: each release's notes from `changelog/vX.Y.Z.md` ([CHANGELOG.md](../../CHANGELOG.md)
   lists the releases), so two releases behind shows both. Then **Update now** (or **Cancel**).
3. A checkout fast-forwards to that release and merges skills with your edits using `bin/ticket-workflow update skills`.
4. The app downloads the release's platform archive (`.zip` on macOS, `.tar.gz` on Linux, or `-windows-x86_64.zip` on Windows), its `.sha256` file, and its `.sha256.sig` file. It verifies the Ed25519 signature against the embedded release key, checks the SHA-256, swaps itself in Applications or its app folder, and restarts within seconds in the background. Its window comes back only if it was open. While it installs, the dialog says "Installing the new version…". The watcher's next check runs the new version.
5. **What's new** opens after each update by default (**Show What's new** in Settings › General), and when you click the version in the status bar.

![The update dialog: what changed, then Update now](dashboard-update.png)

**Or let it install itself:** ⚙ Settings → **Install updates automatically** (`auto_update`, off by default).

- Once a look finds a new release, the watcher runs the same safe update by itself: also in Manual and also while
  sessions work ([While a session works](../using/updates/README.md#while-a-session-works)), once per release.
- It sends one notification: *"PR watch updated to v1.2.0: …"*. No "Update available" before it.
- If an update cannot install now, local changes are refused once and announced, a running check retries after 30 minutes (or skips while checking), and only an unreadable `config.json` waits silently for the next check. **Update**'s tooltip and
  dialog say why and when it tries again, and `actions.log` has one line. A release whose download is not attached
  yet is no update until it is.
- When it is not safe (see below), it leaves the **Update** button and tells you why, once.
- A fetch or a download that fails, or a release archive that fails its checks, is tried again 30 minutes later without a notification.

**The version you run** is in the status bar at the bottom of the window: `v1.2.0` on a release, `v1.2.0+3` three commits past it (a checkout of
`main`), the short commit before the first release. Click it to see **What's new** in it. **Check for updates**, in
Settings › **General**, looks right away.

**For the app:** a release is offered only once its platform archive (`.zip` on macOS, `.tar.gz` on Linux, or `-windows-x86_64.zip` on Windows) and `.sha256` file are attached, and self-update verifies its `.sha256.sig` Ed25519 signature against the embedded release key. On an Enterprise host the release is read and downloaded with the host's token.

**A checkout only ever fast-forwards.** It refuses, and tells you why, when:

| Refused because | What to do |
|---|---|
| Files in this copy have local changes | commit or revert them (`git status`), then update |
| This copy has commits that are not in the new release | rebase them onto the release, or `git reset` to it |

**By hand:** `git fetch --tags && git merge --ff-only v1.2.0 && bin/ticket-workflow update skills` does the same (`bin/ticket-workflow install` without `--skills` skips skills).

How releases are made: [Development → Releases](../development/README.md#releases).

## Uninstall

The red **Uninstall PR Watch** button is at the foot of the Settings sections. **Uninstall PR Watch…** is in the app's
menu-bar menu. Nothing of PR Watch keeps running after it. The watcher, every dashboard and the app stop. The review
sessions stop too, and a running pass gives up its lock. Uninstall removes the skill links, the session hook, the
Claude Code permission rules PR Watch added, and the login item. One dialog says so first.

- **Keep my settings** (ticked): your settings, your own team presets, review marks and saved tokens stay, so a reinstall picks up
  where it left off. Unticked, everything PR Watch wrote goes: its settings, the state folder, the app's logs, and the GitHub (`pr-watch-github`) and Jira (`pr-watch-jira`) logins in your password store and private token files. Tokens stay valid until you revoke them at GitHub and Atlassian.
- **What stays, also unticked:** a file in `~/.pr-watch` that PR Watch did not write. Uninstall names it, and the folder stays with it.
- **A second copy**, one whose state folder is not `~/.pr-watch` while a PR Watch in `~/.pr-watch` has settings or a database: its review sessions end, its skill links go and it quits. Unticked, its folder goes too, with the private token files in it. The app, its login item, the session hook, the permission rule and the logins in your password store stay, because the PR Watch in `~/.pr-watch` uses them too. They also stay when Uninstall cannot look into `~/.pr-watch`. The dialog says so first.
- **When Uninstall refuses, unticked:** the state folder (`--state-dir`, `PRW_STATE_DIR` or the folder of `PR_WATCH_CONFIG`) is your home folder or holds it, or it is another folder that also holds files of yours. A state folder that is a link to such a folder is refused too, also as `~/.pr-watch`. So is a folder with neither `config.json` nor `pr-watch.db` in it, unless it is `~/.pr-watch` or empty. Then nothing stops and nothing is removed, and it says why. Remove PR Watch's files there by hand, or keep your settings (`--keep` in a terminal).
- **When `config.json` cannot be read, unticked:** Uninstall knows only github.com, and says that a token of another GitHub host may still be in your password store.

It ends with "Nothing of PR Watch is left running.", or with what still runs and why. Unless it was a second copy, the app then moves itself to
the Trash and quits (a checkout's Desktop app is removed instead). Your own files stay: ticket notes, review records.

If the app will not open, run the bundled command from a terminal, or run `bin/ticket-workflow` from a git checkout.

```bash
"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow" uninstall --keep     # keeps config.json, state folder, logs, and saved tokens
"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow" uninstall --dry-run  # lists what it would remove
"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow" uninstall            # deletes settings, state files, logs, and saved logins too
```

- Dragging the app to the Trash without Uninstall leaves only its login item, with no launchd job.
- Terminal uninstall asks the running app to remove its login item before quitting. If the app is not running, move it to the Trash or turn it off in System Settings › General › Login Items.
