# Install, update, uninstall

How to install PR watch (the app or a git checkout), what it needs, how it updates, and how to remove it.
Back to the [README](../../README.md).

## The app

A small native Mac app: the dashboard in its own window, and the number of PRs waiting for you in the menu bar.

1. Download **`PR-Watch-vX.Y.Z.dmg`** from the newest release. Its SHA-256 is next to it:
   `shasum -a 256 PR-Watch-*.dmg`.
2. Open it, drag **PR Watch** onto **Applications**, and open it from Applications (not from the disk image).
3. The first launch is blocked once, because the app is not signed: see [The app is not signed](#the-app-is-not-signed).
4. The first launch opens the setup; later ones the dashboard.

The setup checks what a DMG cannot hold, each with a button (**Install GitHub CLI**, **Sign in to GitHub**, **Install Claude Code**):

- `gh` and its login.
- Claude Code (optional, for automatic reviews).

### Its menus and keys

The app's menus are a Mac app's, so the dashboard works from the keyboard:

| Menu | Items |
|---|---|
| **PR Watch** | **About PR Watch** (its version), **Check for Updates…**, **Settings…** ⌘,, **Take the Tour**, **Hide** ⌘H, **Quit** ⌘Q (it stops everything; opening the app starts it again). If the app ends any other way, such as a crash, it opens again within a minute. |
| **Edit** | Undo, Redo, Cut, Copy, Paste, Select All, and **Find…** ⌘F: the search of what is open (Settings' search, the Logs sheet's Events filter). |
| **View** | **Dashboard** ⌘1, **Logs** ⌘L (the dashboard's Logs sheet), **Errors**, **Open the new window** ([the preview of the native window](../using/README.md#the-new-window-preview)). |
| **PR** | **Check Now** ⌘R, then **Manual** and **1 min between checks** to **1 h between checks**: the interval in use is ticked, as in the header's picker. |
| **Window** | Minimize ⌘M, Zoom, **Close** ⌘W (the watcher goes on), Bring All to Front. |

The window keeps its size and place, and comes up painted in your theme (no white flash). A right click shows no web
menu (Reload, Inspect Element); text you can copy (PR titles, findings, errors, logs, code) selects, the app's own
labels and buttons do not. A hidden window runs nothing: it reads again the moment it shows.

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

From then on it opens normally, and its updates too (the app installs them itself, after checking each release's SHA-256).

- In a terminal instead of steps 1-3: `xattr -dr com.apple.quarantine "/Applications/PR Watch.app"`.
- To check you have the real file first: `shasum -a 256 PR-Watch-*.dmg` must print the value in the `.sha256` file
  next to the DMG on the release page.
- Would you rather not do any of this: install from a [git checkout](#from-a-git-checkout). An app built on your own
  Mac is never blocked.

## From a git checkout

To change the code, or to run PR watch from its source:

```bash
git clone <this repo> ~/pr-watch
```

Then build the app from it with `bin/build-app.sh --link ~/Desktop/PR\ Watch.app` (it needs Rust and `swiftc`) and open it. A setup page opens in the app.

### The setup, step by step

1. **Before you start** (only when something blocks): what your Mac needs, as buttons: **Install git**, **Install GitHub
   CLI**, **Sign in to GitHub** (a one-time code), **Install Claude Code**. A failed install keeps its reason under its row, and **Sign in to GitHub**
   waits until the GitHub CLI is installed.
2. **Your repos**: your GitHub host and login, then the list of your repos to tick.
   - **Your team (optional)** is there only with [team presets](../configuration/repos-and-rules/README.md#team-presets). Pick
     your team and **Use it**: it ticks its repos with their switches and fills its hours and interval.
3. **Start watching**: one button.
   - It ends with **Watching N repos, first check passed**, then the dashboard.
   - The skills, the ticket-workflow skill, the ticket board and Jira are set in ⚙ Settings. Reviews run in copies pr-watch
     keeps of your repos. A repo's own local folder and the
     [permission rules](../reviews/README.md#permission-rules) are in ⚙ Settings too.

![The setup: before you start, your repos, start watching](setup-wizard.png)

In a terminal instead: `prw install`. `prw install --check` lists what is missing and the command
that fixes it.

### Changing it later

You can change every setting on the dashboard (⚙ Settings), or run the setup again from there.

- A setup run again has **✕ Cancel** at the top: back to the dashboard, nothing saved.
- After a change it asks first (**Keep editing** / **Leave**). Escape, closing the app's window, quitting the app,
  **Settings…** (in both its menus) and the menu-bar menu's **Update to …** ask the same.
- The browser asks before its tab closes.

### A checkout's Desktop app

A git checkout gets the same window and menu bar, built on your Mac.

- `bin/build-app.sh --link ~/Desktop/PR\ Watch.app` puts it on the Desktop, running the checkout's own files and `config.json`.
- It needs `swiftc`, from the Command Line Tools.
- Only the PR Watch app posts notifications.
- It opens at login only once you tick **Open at Login**.

### Moving from a checkout to the app

Both use the same state folder, `~/.pr-watch`, so the review marks, logs and your own team presets go on. One `prw serve`
runs at a time.

## What macOS will ask

- **Notifications** for *PR Watch* (the app): allow them, or you get no pop-ups. Only the app posts them.
- **"Background Items Added"**: the app, when it opens at login. It must stay allowed in
  System Settings → General → Login Items.
- **Open Anyway**, once, for an app that is not signed (see [The app is not signed](#the-app-is-not-signed)).
- **Desktop access**, once, when a checkout's Desktop app is built. No Gatekeeper prompt: that app is built on your Mac.

## Before you install

The setup page checks all of this for you. For reference:

| Dependency | Needed for | How to set it up |
|---|---|---|
| **macOS** | the app and notifications | — |
| **GitHub CLI** `gh` | all GitHub calls | `brew install gh`, or <https://cli.github.com> |
| **gh logged in** to every host you watch | reading PRs, posting reviews | `gh auth login --hostname <host>` |
| **Write access** to each watched repo | posting and dismissing change requests | ask a repo admin |
| Jira API token *(optional)* | My tickets, Jira moves and worklogs, and the `jira-ticket` skill | `prw jira login` |
| Docker *(optional)* | extra checks some reviews run (e.g. `promtool`) | `brew install --cask docker` |
| Claude Code *(optional)* | automatic reviews | `brew install --cask claude-code` |
| `swiftc` *(a checkout's Desktop app, and releases)* | building the app | `xcode-select --install` |

- `gh` needs the scopes `repo` and `read:org`, logged in as the login in `me`.
- `prw install --check` tests all of this in one go: it lists git, `gh`, sign-in, config, Claude Code, Docker and
  skills as `OK`, `MISSING` or optional.
- It prints the fix with each. Config values still copied from the example are reported as such; no fix
  points at a made-up host.

### Jira credentials

My tickets, Jira moves and worklogs use it too, besides the `jira-ticket` skill. ⚙ Settings → Jira has **Work email** and
**API token**; the site is `jira_site` in the config. The credentials file keeps only your email and token.

1. Create a token: <https://id.atlassian.com/manage-profile/security/api-tokens>
2. `prw jira login` asks for your email and the token, and saves them to `~/.config/jira/credentials`
   (mode 600). Settings → Jira does the same.
3. Use your **work** email. A personal address gives HTTP 401 even with a valid token.

## Updating

New versions come as **releases**: a tag like `v1.2.0` on the upstream branch. A commit on `main` that is in no
release yet is never installed.

**When it looks:**

- The dashboard looks for a new release when it starts, and the watcher every 6 hours (`update_check_interval`; `0`
  turns both off). A look that failed, e.g. offline, is tried again after 30 minutes.
- Between two, the watcher asks GitHub every 5 minutes, and right after the Mac wakes, whether the release list
  changed. It is a conditional request: an unchanged answer is tiny and, with a gh login, does not count against the
  API limit. A changed list runs the full look at once, so a new release shows within 5 minutes.
- This goes on in Manual: it stops the PR checks, never updates (an update posts
  nothing on GitHub).

**When there is one:**

1. You get **one** notification, and a green **Update** button appears in the dashboard (its tooltip names the
   release).
2. Click it to read what changed: the section of every release after yours, from [CHANGELOG.md](../../CHANGELOG.md), so
   two releases behind shows both. Then **Update now** (or **Cancel**).
3. A checkout fast-forwards to that release, then merges the skills only (`prw update skills`, merged with your edits); there is no background job or app
   step. The page reloads on its own.
4. The app instead takes the release's `.zip` and `.zip.sha256`, checks the SHA-256, swaps itself in Applications and
   restarts by itself within seconds, in the background (its window comes back only if it was open). Right before
   the swap, the page says "Updating to vX.Y.Z · the app restarts by itself to finish"; never while it downloads or
   waits for a running check. The watcher's next check runs the new version.
5. After an update, **What's new** opens by itself, once, with every release since the version you last saw. It
   waits while Settings, a dialog or the tour is open, and never brings the app to the front (a hidden window shows
   it when it opens). Tick **Don't show this after updates** to get a short note "Updated to vX.Y.Z" instead;
   ⚙ Settings → Updates → **Show What's new** (`update_show_whats_new`) turns it back on.

![The update dialog: what changed, then Update now](dashboard-update.png)

**Or let it install itself:** ⚙ Settings → **Install updates automatically** (`auto_update`, off by default).

- Once a look finds a new release, the watcher runs the same safe update by itself: also in Manual and also while
  sessions work ([While a session works](../using/updates/README.md#while-a-session-works)), once per release.
- It sends one notification: *"PR watch updated to v1.2.0: …"*. No "Update available" before it.
- One that cannot install now (a running check, local changes) waits for the next check, within 5 minutes: **Update**'s tooltip and
  dialog say why and when it tries again, and actions.log has one line. A release whose download is not attached
  yet is no update until it is.
- When it is not safe (see below), it leaves the **Update** button and tells you why, once.
- A fetch or a download that fails, or an app's `.zip` that fails its checks, is tried again 30 minutes later, without a
  notification.
- The version in the top bar then has a dot after it; its tooltip says **auto-update on**.

**The version you run** is in the top bar: `v1.2.0` on a release, `v1.2.0+3` three commits past it (a checkout of
`main`), the short commit before the first release. Click it to see **What's new** in it. **Check for updates**, at
the top of the side column, looks right away.

**For the app:** a release is offered only once its `.zip` and `.zip.sha256` are attached. On an Enterprise host `gh` must be
logged in there to see the releases: the setup page has its **Sign in to GitHub**.

**A checkout only ever fast-forwards.** It refuses, and tells you why, when:

| Refused because | What to do |
|---|---|
| Files in this copy have local changes | commit or revert them (`git status`), then update |
| This copy has commits that are not in the new release | push them, or `git reset` to the release |

**By hand:** `git fetch --tags && git merge --ff-only v1.2.0 && prw install` does the same.

How releases are made: [Development → Releases](../development/README.md#releases).

## Uninstall

The red **Uninstall PR Watch** button is at the foot of ⚙ Settings' sections; **Uninstall PR Watch…** is in the app's menu-bar menu and on
the setup page. Nothing of PR Watch keeps running after it: the watcher, the review sessions (a running pass is
stopped and its lock comes off), every dashboard and the app stop; the watcher, the skill links, the session hook
and the login item are removed. One dialog says so first:

- **Keep my settings** (ticked): your settings, your own team presets and review marks stay, so a reinstall picks up
  where it left off. Unticked, everything PR Watch wrote goes: its settings, the state folder and the app's logs.

It ends with "Nothing of PR Watch is running any more", or with what still runs and why. The app then moves itself to
the Trash and quits (a checkout's Desktop app is removed instead). Your own files stay: ticket notes, review records.

Or in a terminal:

```bash
prw uninstall --keep            # stops and removes all of the above, keeps config.json, the state folder and the logs
prw uninstall --dry-run         # says what it would remove
prw uninstall                   # also deletes config.json, the state folder and the app's logs
```

- The app dragged to the Trash without Uninstall: only its login item stays; there is no launchd job.
