# PR watch

**Your team's pull requests, watched from your Mac — so reviews start on time and nothing merges on stale checks.**

![The dashboard in each theme: Light, Ocean Breeze, Spring, Spring Night, Steampunk, Dark and Cosmic](docs/themes.png)

- **Watches** every repo you list, every minute (or only when you press **Check now**), even when no app is open.
- **Tells you** with a macOS notification when a PR is opened, pushed, answered, or someone else resolves one of your comments on it. A click opens the PR. When something of its own breaks, it tells you too, and again when it works.
- **Puts your turn first**: one list, "Your turn" on top, one colour per card, the reason and how long it waited.
- **Stale-main guard** (optional, per repo): holds a PR until its checks have run on the latest main, and lets it go once they have.
- **Keeps itself current**: a new version shows up with its changelog; install it in one click, or let it install itself.
- **Looks the way you like**: Light, Dark, Ocean Breeze, Cosmic, Steampunk, Spring or Spring Night, or Auto to follow macOS.

## Quick start

**The app:** download `PR-Watch-vX.Y.Z.dmg` from the newest release, drag **PR Watch** onto **Applications**, open it: the setup below opens in its window. See [Desktop app](#desktop-app).
The app has no Apple certificate yet, so macOS blocks its first launch: see [The app is not signed](#the-app-is-not-signed) (one click, once).

**From a git checkout** (to change the code):

```bash
git clone <this repo> ~/pr-watch
```

Then double-click **`Install PR Watch.command`** in that folder. A setup page opens in your browser:

1. **Check** — what your Mac needs, each with a **Fix** button (e.g. `brew install gh` or its download page, or a GitHub login with a one-time code).
2. **You & repos** — your GitHub host and login, then **Your team (optional)** (only with [team presets](#team-presets)): pick your team and **Use it** to tick its repos with their switches and fill its hours and interval (**Undo** takes it back); then the list of your repos to tick.
3. **Options** — Stale-main guard, notifications, automatic review and its hours, how often to check (`0`: only when you press **Check now**).
4. **Extras** (optional) — three switches: the review skills (what Claude follows to review a PR: needed for automatic reviews and whenever you ask Claude to review one; on while automatic review is on, until you switch them, and **Install** warns when they are off), **Show waiting PRs when you start Claude in one of these repos** (one hook in `~/.claude/settings.json`; nothing is written in your repos) and Jira (so Claude can read the ticket behind a PR). Reviews run in copies pr-watch keeps of your repos; a repo's own local folder and the [permission rules](#automatic-review-on-off-or-limited) are in ⚙ Settings.
5. **Install** — one button. If the Stale-main guard would hold PRs at once, it lists them first: **Turn on**, or install with the guard off. It ends with **Installed and working** (the first check and a test notification), then the dashboard. In Manual it ends with **Installed** and a test notification; the first check waits for **Check now**.

In a terminal instead: `./install.sh` (the first run asks three questions: host, login, repos; a fourth, with the list, only when the guard would hold PRs at once). `./install.sh --check` lists what is missing and the command that fixes it.

> **What macOS will ask**
> - **Notifications** for *PR Watch* (the DMG app), or *Script Editor* / *terminal-notifier* (a git checkout): allow them, or you get no pop-ups.
> - **"Background Items Added"**: that is the watcher, and the app when it opens at login. They must stay allowed in System Settings → General → Login Items.
> - **Open Anyway**, once, for a DMG that is not signed (see [Desktop app](#desktop-app)).
> - **Desktop access**, once, when a checkout's Desktop app is built. No Gatekeeper prompt: that app is built on your Mac.

You can change every setting later on the dashboard (⚙ Settings), or run the setup again from there. A setup run again has **✕ Cancel** at the top: back to the dashboard, nothing saved. After a change it asks first (**Keep editing** / **Discard**); Escape, closing the app's window, quitting the app, **Settings…** (in both its menus) and the menu-bar menu's **Update to …** ask the same, and the browser asks before its tab closes.

![The setup: check, repos, options, extras, install](docs/setup-wizard.png)

## Desktop app

A small native Mac app: the dashboard in its own window, and the number of PRs waiting for you in the menu bar.

1. Download **`PR-Watch-vX.Y.Z.dmg`** from the newest release (its SHA-256 is next to it: `shasum -a 256 PR-Watch-*.dmg`).
2. Open it, drag **PR Watch** onto **Applications**, and open it from Applications (not from the disk image).
3. The first launch is blocked once, because the app is not signed: see [The app is not signed](#the-app-is-not-signed).
4. The first launch opens the setup; later ones the dashboard. The setup checks what a DMG cannot hold, each with a **Fix** button: `gh` and its login, Python 3 (Apple's Command Line Tools; when they are missing the app offers to install them before anything else), and Claude Code (optional, for automatic reviews).

The menu-bar icon shows the count (the PRs waiting for your review pass at the watcher's last check, less the ones being reviewed now); it greys while paused or in Manual, and a red dot means a critical error. A click opens its panel, in your theme: the watcher's state and time, **Check now**, **Pause** / **Resume**, the interval, the three switches, then **Your turn**, **Reviewing now** (its step and progress) and **Held by the guard**, 5 rows each with **Review**, **Terminal** or **Unblock**, a new release with **Update**, and at the foot **Dashboard**, **Logs**, **Errors**, **Settings** and **Quit**. A right click (or Control-click) opens the plain menu: **Open Dashboard**, **Check Now**, **Pause** / **Resume**, **Settings…** and **Open at Login** (on from the first launch). Notifications come in the app's name; a click opens the PR. Turned off for PR Watch in System Settings, they are off: nothing else sends them. Closing the window keeps the app in the menu bar; quitting it leaves the watcher running, as it is a background job.

Settings and state live in `~/Library/Application Support/PR Watch` (`config.json`, and `state/`); the app's own log is in `~/Library/Logs/PR Watch` (a dashboard that does not start: the app shows its error and **Open the Log**). **Update** downloads the release's DMG, checks its SHA-256 and signature, swaps the app in Applications and restarts it in the background (its window comes back only if it was open); the watcher's next check runs the new version. A release is offered to the app only once its DMG and `.sha256` are attached. On an Enterprise host `gh` must be logged in there to see the releases: the setup page has its **Log in**.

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

From then on it opens normally, and its updates too (the app installs them itself, after checking each DMG's SHA-256).
In a terminal instead of steps 1-3: `xattr -dr com.apple.quarantine "/Applications/PR Watch.app"`.

To check you have the real file first: `shasum -a 256 PR-Watch-*.dmg` must print the value in the `.sha256` file next to
the DMG on the release page. Would you rather not do any of this: install from a git checkout (see
[Quick start](#quick-start)); an app built on your own Mac is never blocked.

A git checkout gets the same window and menu bar, built on your Mac: `./install.sh` puts it on the Desktop, running the checkout's own files and `config.json` (it needs `swiftc`, from the Command Line Tools). Its notifications still come from Script Editor or terminal-notifier, and it opens at login only once you tick **Open at Login**.

**Moving from a checkout to the DMG app:** the app's first setup offers **Import its settings**: the checkout's repos, switches and state folder, so its review marks, logs and your own team presets go on. The last step, **Install**, then moves the watcher to the app. A dashboard whose watcher runs another copy says so on top, with **Run it from here**. Only these two move the watcher: an update, an interval or a Settings save in a copy that does not run it leaves it where it is.

`bin/build-app.sh` builds the app and the DMG into `dist/` and prints the SHA-256. Each release gets its DMG twice over: `bin/release.sh` builds it on the maintainer's Mac and attaches it, and `.github/workflows/release-dmg.yml` builds it on a macOS runner (`macos-latest`, or the label in the repo variable `MACOS_RUNNER`), signed and notarized when the Developer ID secrets are set, and replaces it.

## How it fits together

```
 GitHub (one or more hosts)
        │  gh, check_interval seconds after the last check ended (Manual: on Check now) — as you, nothing else is contacted
        ▼
 watcher  (LaunchAgent: runs without any app open, survives restarts)
   ├── notifications ─────────── macOS (a click opens the PR)
   ├── events.log · actions.log ─ state folder, health.json (what the last check found), errors.log
   ├── Stale-main guard ───────── posts / takes back one change request per stale PR
   ├── background reviews ─────── Claude Code in tmux, one PR at a time (automatic review on)
   └── update check ──────────── this repo's releases (git fetch; the app: GitHub's release list), every 6 h;
                                 a quick look at the release list every 5 min
        ▲
 dashboard  (the app's window, or a browser → a local page on 127.0.0.1, token-protected; the setup page too;
             the menu bar shows the "your turn" count)
```

## Before you install

The setup page checks all of this for you. For reference:

| Dependency | Needed for | How to set it up |
|---|---|---|
| **macOS** | the background job (launchd) and notifications | — |
| **Python 3** (the system one, 3.9+) | every script | `xcode-select --install` (Apple's Command Line Tools) |
| **GitHub CLI** `gh` | all GitHub calls | `brew install gh`, or <https://cli.github.com> |
| **gh logged in** to every host you watch, scopes `repo` + `read:org`, as the login in `me` | reading PRs, posting reviews | `gh auth login --hostname <host>` |
| **Write access** to each watched repo | posting and dismissing change requests | ask a repo admin |
| terminal-notifier *(optional)* | a click on a notification opens the PR | `brew install terminal-notifier` |
| Jira API token *(optional)* | the `jira-ticket` skill | `./install.sh --jira` |
| Docker *(optional)* | extra checks some reviews run (e.g. `promtool`) | `brew install --cask docker` |
| Claude Code *(optional)* | automatic reviews | `brew install --cask claude-code` |
| tmux *(optional)* | automatic reviews in the background, in a session you can open | `brew install tmux` |
| `swiftc` *(a checkout's Desktop app, and releases)* | building the app | `xcode-select --install` |

`./install.sh --check` tests all of this in one go — including that `gh` works **without a login shell**, the way the background job runs it, and that `gh` posts as the login in `me` — and prints `OK` or `MISSING` with the fix. Config values still copied from the example are reported as such; no fix points at a made-up host.

### Jira credentials

Only for the `jira-ticket` skill. The site is `jira_site` in the config (Settings); the credentials file keeps only your email and token.

1. Create a token: <https://id.atlassian.com/manage-profile/security/api-tokens>
2. `./install.sh --jira` asks for your email and the token, and saves them to `~/.config/jira/credentials` (mode 600). The setup page's Extras step does the same and tests the token.
3. Use your **work** email. A personal address gives HTTP 401 even with a valid token.

## Configuration

`config.json` (git-ignored; the app keeps it in `~/Library/Application Support/PR Watch`). The setup writes it; `config.example.json` shows every key with a `_help` line. Your team's real values live only in your copy — the example is made up.

| Key | What it does | Default |
|---|---|---|
| `title` | Name on the dashboard, notifications and Desktop app | `PR watch` |
| `github_host` | Default GitHub host — `github.com` or your Enterprise host | `github.com` |
| `me` | The login `gh` posts as: your own PRs are skipped, your reviews recognised. Checked on save | — |
| `repos` | `[{repo, name, blocker}]`; `blocker` is the Stale-main guard for that repo (`stale_main_guard` works too); add `host` / `me` for a repo on another host, and `folder` (your local clone) for where its background reviews run | — |
| `check_interval` | Seconds from the end of one check to the start of the next (30 or more), so checks never overlap; a new value applies from the next check, with no reload. `0` is Manual: the watcher checks only when you press **Check now** (the Stale-main guard runs in that check too; the update check still runs by itself, every `update_check_interval`). The header's presets set Manual or 1 min to 1 h | `60` |
| `notifications` | macOS notifications: PR events, and errors (see [Errors](#errors)); a critical error notifies also when this is off | `true` |
| `errors` | `{still_failing_minutes}` — an error that goes on notifies again after this many minutes (`0`: only the first time and when it works again) | `{"still_failing_minutes": 30}` |
| `state_dir` | Logs, review state, switches, your own team presets | `~/.pr-watch` (the app: `~/Library/Application Support/PR Watch/state`) |
| `label` | Name of the background job | `local.pr-watch` |
| `auto_review` | `{enabled, hours, max_lines, max_per_day, background, session_minutes, stay_open_minutes, quiet_minutes, model, effort}` — whether a coding agent reviews new events by itself, when (`hours: {from, to}`, local time, 24 h), and its limits; per repo `"auto_review": false`. `background`: the watcher starts that session itself, in tmux; `session_minutes`: the time limit of one pass; `stay_open_minutes`: how long a session stays open for questions after its pass; `quiet_minutes`: while the author is working through your unanswered comments, how long a PR must have no new event before its pass starts (at most 3 times this long); `model` (`sonnet`, `opus`) and `effort` (`low` to `max`): what the background session runs with | on, 08:00–19:00, no limits, in the background, 30 min, 30 min, 5 min, Claude Code's own model and effort |
| `auto_update` | Install a new release by itself when it is safe | `false` |
| `update_check_interval` | Seconds between the watcher's looks for a new release of this tool, also while paused and in Manual (the dashboard also looks when it starts); between two, a quick look every 5 min asks whether the release list changed; `0` turns all of them off. A value in `config.json` stays until you change it | `21600` (6 h) |
| `update_branch` | The branch whose releases (tags like `v1.2.0`) this copy installs, e.g. `main` or `origin/main`; empty = the branch this copy tracks | — |
| `jira_site` · `jira_team` · `tickets_dir` | Used by the review skills | `tickets_dir`: `~/tickets` |
| `reference_repos` | Local git folders the review skills read for decisions and contracts (e.g. an architecture repo, a shared library). Always at their latest main: `bin/refs.py sync` fetches them, and reads go to `origin/<default branch>` at the commit fetched, never to the folder's files; nothing there is pulled, checked out or reset. ⚙ Settings shows each one's last fetch ("fetched 5 min ago · main at abc1234") with **Fetch now** | — |
| `approval_skip_checks` | No longer changes anything: the review waits for no check (not in ⚙ Settings). A card still names such a check while only it runs and no check is red ("Deploy running") | `[]` |

**Everything is editable on the dashboard: ⚙ Settings.** A key missing from `config.json` shows its default, and a field you empty goes back to it (in grey). **Save** shows once something differs from what is saved (Enter in a field saves too). A value out of range turns its field red with its rule as you type (one already wrong in `config.json` is red when Settings opens); a Save with a problem saves nothing, puts the cursor in the first field to fix and names them all at the top. It checks each value (every repo must be readable with `gh`, and `gh` must be logged in as `me`), keeps the previous version as `config.json.bak` ("Undo last save"), and reloads the watcher when Manual is switched on or off, or the state folder or label changes. The fields nobody needs day to day (**State folder**, **LaunchAgent name**, **Update from branch**) are in a closed **Advanced** part at the end, each with when to change it; one that is not its default says what the default is. A problem there opens it.

![Settings](docs/dashboard-settings.png)

### Team presets

A team preset is a team's repos with their switches (Stale-main guard, automatic review), and optionally the automatic-review hours, the check interval and the Jira team. The built-in ones are in `presets/default-presets.json`: one per team, each repo with the evidence that it is the team's (CODEOWNERS, the Jira Team field of the tickets in its PRs). The file's `_help` describes the format. Your own are in `<state_dir>/presets.json` (`~/.pr-watch/presets.json`; the app: `~/Library/Application Support/PR Watch/state/presets.json`), in the same format (each preset names its host; the evidence is optional): an update never touches it (the app's swaps only the app), and `./uninstall.sh` keeps it unless `--purge`, as the app's **Uninstall** does. The app's **Import its settings** keeps the checkout's state folder, so its presets come along.

- **In the setup**: step 2's **Your team (optional)** box lists them, yours first. **Use it** ticks the team's repos in the list below, each tagged with the team's name (its evidence on hover), sets their switches and fills its hours and interval; a green line says what changed, with **Undo**. A second team adds on top of the first. You can still change every repo after; nothing is saved until **Install**.
- **Later**: ⚙ Settings → **Apply a team preset…** (under Repos), the same list and changes. **Apply** saves the form through the normal Save, with any other edit you have not saved yet (the changes say so): it is checked with GitHub, and the Stale-main guard lists the PRs it would hold first.
- **Your own**: ⚙ Settings → **Team presets…**, next to it, lists yours and the built-in ones (tagged "built-in"). **New preset** starts an empty one; **New from your config** fills it with the repos you watch and their switches, your hours, interval and Jira team. **Edit** changes one of yours: its title, host, Jira team, hours, interval, and its repos with their switches and evidence, checked like Settings (no other preset may have its title). A built-in preset never changes: **Duplicate** makes one of yours from it, and **Delete** only hides it on this Mac; **Restore built-ins** brings back every one you hid. Each change is saved at once; a preset another tab changed or deleted since you opened it is not saved over without asking.
- Applying adds, it never removes: a repo you watch that the preset does not list stays, and the changes name it ("Not in this preset, kept"). A preset's Jira team fills yours only when it is empty.
- Without any preset there is no **Your team** box and no **Apply a team preset…**; **Team presets…** is always there. A built-in file that is wrong: step 2 of the setup and Settings say what is wrong with it. Your own file that is wrong: **Team presets…** says so, and your next change there keeps it as `presets.json.broken` and starts a new one. Both also go to **Errors**.

## Daily use

![Dashboard: your turn first, then reviews running, then the author's turn](docs/dashboard-all.png)

| You want to… | Do this |
|---|---|
| See what needs you | Glance at the menu bar, or open the app. **Your turn** is on top, smallest first; each card says why, and how long ago that happened (amber after 3 h) |
| Jump to a PR | Click the card title, a pill (CI red, the hold, a change request) or a row in **Recent** (5 a page, newest first; **Previous** / **Next**) |
| Check more or less often | The hand (**Manual**) and **1m 5m 15m 30m 1h** next to the countdown; the current one is lit. It saves `check_interval`, like ⚙ Settings: the next check counts from the end of the last one, no reload (switching Manual on or off reloads the watcher). Manual: no PR check by itself, not even at login; only **Check now** checks, and **Pause** turns that off too. Updates still run on their own schedule. Where the Stale-main guard holds PRs, Manual asks first: they stay blocked until you press **Check now** |
| Change the look | The theme button next to ⚙ Settings, or ⚙ Settings → **Theme**, in two groups: **Default** (Auto, Light, Dark) and **Colour themes** (Ocean Breeze, Cosmic, Steampunk, Spring, Spring Night). Auto follows macOS and is the default. This browser keeps it |
| Check right now | **Check now** — it says what it found ("held web #77", "nothing new"). Pressed while a check runs, it checks again right after that one (the chip says **checking now · again right after**). Or `bin/pr-watch-ctl.sh run` |
| Turn the watcher off | **Shut down**, first in the controls row: no PR checks, no reviews, no updates, also after a restart, until **Power on**. It asks first about a review that runs (let it finish or stop it) and the Stale-main guard's holds (release them). The dashboard stays open. `pr-watch-ctl.sh shutdown` / `power-on` |
| Stop the PR checks for a while | **Pause** → *1 hour* or *until I resume*: no PR checks, holds or PR notifications. It stays paused after a restart and after an update. Updates still run. `pr-watch-ctl.sh pause [seconds]` / `resume` |
| Silence notifications | the **Notifications** switch, or `pr-watch-ctl.sh notify-off` (a critical error still notifies) |
| Stop (or limit) automatic reviews | the **Automatic review** switch and its hours next to it, per repo **Auto review**, limits in ⚙ Settings, or `pr-watch-ctl.sh auto-review-off [repo]` / `auto-review-hours 08:00 19:00` — see [Automatic review](#automatic-review-on-off-or-limited) |
| Watch, stop or close a review running in the background | its card: **Open terminal** shows that Claude session in the page (type into it, answer its questions and permission prompts; Esc and Tab go to the session; Close leaves it running), **Stop** ends the pass, **Close** closes a finished one's window; the tooltip has `tmux attach -t pr-watch-web-77`, which opens it in a terminal. Or `pr-watch-ctl.sh review-stop web 77` — see [Background review sessions](#background-review-sessions) |
| Review one PR now, in the background | **Review now** on its card in **Your turn** (also after a pass that was stopped or failed): it goes ahead of the PRs that only came in (several cards: in the order you press them) and starts at once when no other review runs; each card says its place. Outside the working hours it waits for them; with nothing new since its last pass, over the size or the daily limit it does not start, and the card says why. Or `pr-watch-ctl.sh review-now web 77` |
| Turn the Stale-main guard on or off | the switch — for all repos in the top bar, per repo in **Repos**. It lists the PRs it will hold before it starts, and asks **Also release the PRs it blocked?** when it goes off — the same with ⚙ Settings, **Undo last save**, the setup and **Uninstall** |
| Let one held PR go | **Unblock** on its card. It dismisses only the guard's hold (never your review findings), and the PR stays free until the author pushes again. Unblock and release do nothing while `gh` is logged in as someone else than `me`, and never touch a hold that sits on your own change request (GitHub counts only your latest review, so dismissing that hold would lift your finding) |
| Read the logs | **Events log** / **Actions log** (the Logs window: by day, filtered, new lines live; Show the file in Finder), or `pr-watch-ctl.sh events` / `log` |
| See what went wrong | **Errors**, at the end of the tabs row, with the health check on top — see [Errors](#errors) |
| See what pr-watch did under your name | **Activity**, next to **Errors** — see [Activity](#activity) |
| Status in a terminal | `bin/pr-watch-ctl.sh status` (also shows the version and any update) |
| Get the newest version | **Update** in the top bar — see [Updating](#updating) |

The chip next to the title is the watcher's health: green **OK · 30 s ago** (counted from the end of the last check, as is the countdown to the next one; **checking now** alone while a check runs; in Manual **manual · last check Sat 14:41**, with a still hand instead of the countdown), amber **GitHub down since 14:02** (no network, or GitHub answers 502–504), **GitHub error in api, web**, **api: repo not found or no access** (renamed, deleted, or not visible to this login) or **api: watch failed** (from the first failed check), red **Stopped** or **gh not logged in**, grey **Paused since Sat 03:11**. The actions log gets a failure once, a "still failing" line at most every 30 minutes while it goes on, and one "recovered" line when it works again; **Errors** counts it every time. When GitHub fails, the cards stay as they were, greyed, "as of 14:01" — also after the dashboard restarts. When the page's data is old, the cards turn grey and the chip keeps its state and adds **data from 12:04**, or **page not updated since 12:04** when the dashboard server stopped. Every time on the page and the setup page reads the same way: **14:41** today, **yesterday 14:41**, **Sat 14:41** within a week, then **26 Sept 14:41**. A notification link like `#api/209` opens that card on the dashboard.

![One repo's tab](docs/dashboard-tab.png)

### Errors

Every error pr-watch runs into goes to `<state_dir>/errors.log`, once per distinct error: a check that failed, GitHub down, `gh` logged in as someone else, an update check, an update or a reference-repo fetch that failed (in the desktop app also its download, or a DMG that fails its checks or cannot be swapped in), an automatic update that was refused, a Settings save or a watcher that would not load, **Run it from here** or **Import its settings** that failed, a release whose DMG did not build or attach, a background review that did not start, was stopped at its time limit, whose session died or whose lock stayed on the PR, a step a background review was refused (once per command), a finished lock that could not be folded away (and tmux, Claude Code or the review skill missing while background reviews are on); and, as Info, an upstream branch with no release to update to yet. The same error again only counts up. **Errors** (a count while some are open, red when one is an error or critical) lists them newest first: how bad (Critical, Error, Warning, Info), where from, how often and when, what to do, and a link. Filter by severity and source. **Copy details** puts the whole record on the clipboard; **Acknowledge** (one, all, or with a filter set the ones it shows) takes it off the count. An acknowledged error comes back when it happens again after it stopped: a check step, a reference repo, an update check or a background review that worked in between, any other error after an hour without it. Tokens and passwords are blanked out before anything is written; above 256 KB the oldest records move to `errors.log.1`. In a terminal: `bin/prwatch.py errors` (`all` shows the acknowledged ones too).

**Notifications.** An Error or a Critical one is also a macOS notification: the first time, **Still failing since 14:02** every 30 minutes while it goes on and until you acknowledge it (⚙ Settings → **Still failing after (min)**, `errors.still_failing_minutes`; `0` only the first time), and once it has worked again for 10 minutes (**web watch works again**, or **Fixed: …**): an error that comes and goes in between stays one notification, and an acknowledged one stays acknowledged. A warning or an info shows only in the panel, and so does an automatic update that failed: it is tried again by itself 30 minutes later. A critical error always notifies, also with the **Notifications** switch off; **Pause** stops them all. In the desktop app they come in its name, as every notification (turned off for PR Watch in System Settings, they are off). The watcher and the dashboard never announce the same event twice, and errors with one cause at once (`gh` logged out fails every repo, the same failure in two repos) are one notification. While the dashboard is open, the same words show there as a toast.

**Health.** On top of the panel, one line per part, green, amber or red, with the fix under a problem: the watcher (loaded, and its last finished check no older than three intervals or than the end of a timed pause, or one running now; Paused says so, and whether updates go on; Manual says so, and is late only when a **Check now** started no check: its start every 5 minutes for updates checks no PR; one that runs another copy, e.g. the app next to a checkout, is amber with **Run it from here**), each repo's last good check (amber once it is older than three intervals), the login of `gh` on each host (asked every 5 minutes; **Check again** asks now; amber **cannot reach github.com** while GitHub or the network is out of reach), while reviews run in the background whether one can start (tmux, Claude Code and the pr-review skill there, and no start that fails for every PR, such as Claude Code logged out) and which one runs, the state folder (can it be written, also on a full disk), the installed skills (the files you edited, kept on updates; amber while one is kept in two versions), `config.json` (checked as ⚙ Settings checks it, without asking GitHub), and the last look for updates. The dashboard runs the same check every 5 minutes while it runs: a watcher that is not loaded or no longer checks, `gh` logged out or as someone else and a `config.json` Settings would refuse go to **Errors** (and, critical ones, a notification); a state folder it cannot write to is a notification only (**Errors** lives in that folder); a failing repo or look for updates is there already. In a terminal: `bin/prwatch.py health`.

**What the Stale-main guard does.** It holds a PR until its checks have run on the latest main. When a PR's latest checks ran against an older commit of the default branch (or it conflicts with it), the watcher posts one change request: *"Checks ran against main@abc1234; main is now def5678. Rebase on main and push so they run again."* When CI runs on the latest commit, it dismisses that request by itself. It never touches your own PRs, drafts or a PR you are in the middle of reviewing. On a PR your own change request already blocks it posts no hold on top of your finding and releases none from under it: it leaves one plain comment with the same words instead, once per push. It posts nothing when `gh` is logged in as someone else than `me`. A card always shows your open change request, also under a hold.

### Activity

**Activity**, next to **Errors**, lists everything pr-watch did under your name, newest first, 20 a page: the Stale-main guard's holds and plain comments posted, holds released (checks on the latest main, the guard turned off, replaced by a new one), PRs you unblocked, review passes (the last one marked on each PR, the ones running now, and each background review session started, finished, stopped or closed), updates installed (the app's too, and those installed while paused or in Manual) and Settings changes with the keys they changed. Filter by kind and repo. A row opens what it is about: the hold or comment on GitHub, the PR, ⚙ Settings or **What's new**. It is read from `actions.log` (each change on GitHub there now ends with its link), `settings.log` and the review marks. Each change to `config.json` (⚙ Settings, the Automatic review switch and hours, a repo's switches, the check presets, the setup page, `pr-watch-ctl.sh`) adds one line to `settings.log`: `config changed: check_interval, repos.web.blocker`; so does each team preset of yours saved, deleted, hidden or shown again, **Import its settings** and **Run it from here** (`team preset saved: Payments`, `watcher moved here from /Applications/PR Watch.app`).

## Updating

New versions come as **releases**: a tag like `v1.2.0` on the upstream branch. A commit on `main` that is in no release yet is never installed. The dashboard looks for a new release when it starts, and the watcher every 6 hours (`update_check_interval`; `0` turns both off); a look that failed, e.g. offline, is tried again after 30 minutes. Between two, the watcher asks GitHub every 5 minutes, and right after the Mac wakes, whether the release list changed (a conditional request: an unchanged answer is tiny and, with a gh login, does not count against the API limit); a changed list runs the full look at once, so a new release shows within 5 minutes. This goes on while the watcher is paused and in Manual: they stop the PR checks, never updates (an update posts nothing on GitHub). When there is one:

1. You get **one** notification, and a green **Update** button appears in the dashboard (its tooltip names the release).
2. Click it to read what changed — the section of every release after yours, from [CHANGELOG.md](CHANGELOG.md), so two releases behind shows both — then **Update now** (or **Cancel**).
3. The dashboard fast-forwards this copy to that release, refreshes what the new version needs (Desktop app, background job — only what changed — and the skills, merged with your edits), and restarts itself. The page reloads on its own. The app instead downloads the release's DMG, checks its SHA-256 and signature, swaps itself in Applications and restarts.

**Or let it install itself**: ⚙ Settings → **Install updates automatically** (`auto_update`, off by default). Once a look finds a new release, the watcher runs the same safe update by itself — also while paused or in Manual, never while a review runs on this Mac, once per release — and sends one notification: *"PR watch updated to v1.2.0: …"*. When it is not safe (see below) it leaves the **Update** button and tells you why, once. A fetch or a download that fails, or an app's DMG that fails its checks, is tried again 30 minutes later, without a notification. The version in the top bar then has a dot after it; its tooltip says **auto-update on**.

The top bar shows the version you run: `v1.2.0` on a release, `v1.2.0+3` three commits past it (a checkout of `main`), the short commit before the first release. Click it to see **What's new** in it, or **Check for updates**, at the right of the tabs row, to look right away.

![The update dialog: what changed, then Update now](docs/dashboard-update.png)

**A checkout only ever fast-forwards.** It refuses — and tells you why — when:

| Refused because | What to do |
|---|---|
| Files in this copy have local changes | commit or revert them (`git status`), then update |
| This copy has commits that are not in the new release | push them, or `git reset` to the release |

**By hand:** `git fetch --tags && git merge --ff-only v1.2.0 && ./install.sh` does the same.

**For contributors:** every change adds a `### <title>` under `## Unreleased` at the top of `CHANGELOG.md`, then one to four bullets starting with **Added**, **Changed** or **Fixed**. That is what people read before they update. The sections from before releases (`## <date> · <title>`) stay as they are.

**Releases:** `bin/release.sh v1.2.0` checks that the working tree is clean, that this copy is level with the upstream branch, that `v1.2.0` is newer than the last release, that `## Unreleased` says something and that `gh` is logged in to the remote's host, then runs `tests/run.sh`, takes the README pictures again (`docs/make-theme-preview.sh` and `docs/make-screenshots.sh`, with `v1.2.0` in the header; without Google Chrome they stay as they are, and a picture script that fails stops the release like a failing test, with its log) and checks that the upstream branch did not move meanwhile. Then it turns that heading into `## v1.2.0 · <date>`, commits it with the pictures that changed (the five with the header every time: it shows the new version) as "Release v1.2.0", tags that commit `v1.2.0`, builds the desktop app from it, pushes both, creates the GitHub release (`gh release create`) with that section as its notes, as a draft until the DMG and its `.sha256` are attached (`gh release upload`), then publishes it. If the build or the push fails, it takes the commit and the tag back: nothing is released, run it again. `--dry-run` does every check, the pictures (into a temp folder: it lists the ones that would change) and the DMG build too, and changes nothing; `--no-dmg` releases without the app (published at once; the workflow attaches the DMG); `--no-pictures` keeps the pictures as they are.

## Automatic reviews with Claude Code *(optional)*

**Run `./install.sh` in your own terminal**, not from inside a coding-agent session: in auto mode Claude Code refuses to install background jobs ("Unauthorized Persistence").

The repo ships the skills an automatic review uses. They read your `config.json`, so nothing personal lives in them.

| Skill | What it does |
|---|---|
| `pr-review` | Reviews one PR end to end: locks it while reviewing, reads the ticket and the code, posts one short comment per problem with a fix, and gives the verdict |
| `jira-ticket` | Downloads a ticket and its parent into `tickets_dir`, and keeps a `WORK.md` per ticket |
| `simple-message` | Writes plain, short messages for people without context (Jira comments, questions) |
| `check-reference` | Answers questions from the reference repos (decision records, service docs, event schemas, API contracts) at their latest main, with links at the commit read; `pr-review` reads them the same way |

Set it up (the setup page's Extras step does the same):

```bash
./install.sh --skills                          # installs the skills for Claude (a copy you may edit)
./install.sh --session-list                    # new Claude sessions in a clone of a watched repo list the PRs waiting
./install.sh --rules                           # the permission rules, with this install's real paths
```

`--skills` puts a copy of each skill in `<state_dir>/skills/`, linked from `~/.claude/skills/`; it never overwrites a folder you already have there, and `--force-skills` moves it to `~/.claude/skill-backups/` first. The skills edit themselves as they learn, and any Claude session may edit them: those edits stay. Each update merges them with the new release, file by file (`bin/skillsync.py`, against the release's copy in `<state_dir>/skills-base/`): a file you did not edit takes the release's, one the release did not change stays yours, and when both changed, a clean merge is written; when both changed the same lines, yours stays active and the release's goes next to it as `<file>.new`, named once in the Errors panel. An older install's links into the app or the checkout are copied out at the next update, with the edits made through them. The Health line **Skills** lists the files you edited. To change a skill for everyone, change it in this repo. `--session-list` (config `session_list`, the Extras switch **Show waiting PRs when you start Claude**) adds one SessionStart hook to `~/.claude/settings.json` (a copy of the old file goes to `<state_dir>/backups/` first; `--dry-run` says what it would do). It runs in every Claude session you start, and speaks only when the session's folder is a clone of a watched repo (its git `origin`, https or ssh, on github.com or your Enterprise host; a subfolder or a worktree counts); anywhere else it prints nothing. Nothing is ever written in a repo: an update takes out the per-repo hooks and backups an older version left in `.claude/` (only its own; never a file git tracks), and pr-watch's own copies keep `.claude/` out of git (`.git/info/exclude`).

### Background review sessions

With automatic review on, the watcher starts the review itself: one Claude Code session per PR that needs a pass, inside tmux, so it survives a dashboard restart and you can open it. One pass at a time, smallest PR first, in the working hours; the next starts when the pass ends. A PR whose event came outside the working hours gets its pass when they start.

- **Wait while the author answers**: a new PR, or a push, reply or resolve with none of your comments open, starts its pass at once. A pass waits only while some of your review comments on the PR are still open and unanswered (no reply since yours, not resolved) and the author keeps pushing or replying: it starts as soon as all are answered (seen at the next check), after `quiet_minutes` (5) with no new event, or at 3 × `quiet_minutes` at most, so the author's round of fixes gets one pass, not three. The card says **waits: 2 of your 3 comments unanswered · starts by 10:52 at the latest**; actions.log says when a wait starts and why it ended. **Review now** does not wait; **Check now** does. A wait that ends between two checks starts its pass within 10 s (in Manual, at the next **Check now**). `0`: never wait.
- **Model and effort**: ⚙ Settings → **Review with** (Default, Sonnet, Opus) and **Effort** (Default, Low to Max), passed to `claude` as `--model` and `--effort` only when chosen. Sonnet or a lower effort uses less of your plan; Opus or a higher effort finds more in large or tricky PRs. Default: what Claude Code uses when you open it.

- **Where**: in the repo's local folder (`folder` in ⚙ Settings → Repos). Without one, in a clone pr-watch keeps in `<state_dir>/checkouts/`; your own folders are never touched. Before each pass it runs `git fetch origin` there, so the review compares with today's main; a fetch moves only origin's branches, never your files or your branches.
- **What it runs**: `claude "<prompt>"` in tmux session `pr-watch-<repo>-<pr>`. The prompt: the `pr-review` skill on that PR, with the claim and release steps and the session's id. **Open terminal** on its card opens it in the page: the dashboard's server runs `tmux attach` on a pseudo-terminal and the page shows it with xterm.js (MIT, in `dashboard/vendor/`); closing the panel detaches. Only on the Mac itself (never through the phone's address), with the page's token and its own Origin on every request. `tmux attach -t pr-watch-web-77` in a terminal opens it too (**Open terminal**'s hover has the command); detach with Ctrl-b d.
- **What it may do without asking** (`--allowedTools`, a fixed list): the skill, reading files (Read, Grep, Glob), `gh`, `git`, pr-watch's own scripts (`watch-prs.py`, `review-status.py`, `refs.py`), the skills' helpers (also written `~/.claude/skills/...`), writing only in `tickets_dir` (the review record) and its own folder in `<state_dir>/background/`, and `rm` only in that folder. While the skill runs, its own list (`allowed-tools` in `skills/pr-review/SKILL.md`) counts too, and so do the allow rules in your own `~/.claude/settings.json`. Anything else is refused (`--permission-mode dontAsk`): nothing waits for an answer while nobody watches. A compound command (`;`, `&&`, `$(...)`, `VAR=value` in front) never matches the list, so the prompt and the skill say one plain command per call, and the GraphQL steps are pr-watch commands (`watch-prs.py hide`, `resolve`, `threads`). A step it was refused anyway is in **Errors** once, with the command, when its pass ends.
- **How long**: a pass still running after `session_minutes` (30) is stopped, and put back in line once, behind the PRs that wait; stopped there a second time, it only notifies, and **Review now** on its card starts another. After its pass a session stays open `stay_open_minutes` (30) for your questions, then closes. Between two checks (Manual, a pause) a small time keeper, tmux session `pr-watch-timer`, does this; it ends when no session is left.
- **Stop and Close** on its card (**Reviewing now**: "by session 35fba710 · Open terminal · Stop"): Stop ends the pass now, releases its claim and takes its reviewing lock off the PR (dismissed and folded away), so the PR is not left blocked (a session that claimed the PR since keeps its lock); it is not tried again by itself: its next event, or **Review now**, starts a new pass. Close closes a finished session's window. A recheck you asked for in that window is ended the same way when the window closes, by Close or after its time open for questions. `pr-watch-ctl.sh review-stop <repo> <pr>` does the same. Each start, finish, stop and failure is a line in **Recent** and the actions log.
- **Cost**: each pass uses your Claude usage like a session you open; a session waiting for questions uses none. The limits below (hours, size, per day) and the switch keep it in check.

It needs tmux, Claude Code and the `pr-review` skill: the setup's Check step has a **Fix** button for tmux (`brew install tmux`), its Extras step installs the skills (**Install the review skills**), and the dashboard header says **Background reviews need tmux** (or **the pr-review skill**) until they are there. **Review in the background** off in ⚙ Settings (`auto_review.background: false`), or one of the three missing, brings back the session you open yourself, below. Claude Code must be logged in (`claude auth login`; the Check step says so), else no pass starts: the PRs wait in line and are tried again at each check, one notification says why, and the header says **Background reviews not starting** until one starts. A repo whose folder, clone or fetch fails holds back only its own PRs. The first session in a new folder may ask whether you trust the folder: a pass with no claim 3 min after its start says **May be waiting for your answer** on its card and in a notification; open it (**Open terminal**, or `tmux attach`) and answer, or **Stop** it. Each of these failures, a pass stopped at its time limit and a session that died are in **Errors** too, with what to do; each is marked recovered once that works again (the tool is there, a PR starts, a pass of that repo finishes). In the desktop app the scripts and the state folder have spaces in their paths (`/Applications/PR Watch.app/…`, `~/Library/Application Support/PR Watch/state`): the session's prompt and its allowed list give them quoted.

### A session you open *(without background sessions)*

While a session runs, it follows the watcher live with a background monitor on
`<state_dir>/events.log` and `<state_dir>/actions.log` (`bin/watch-events.sh`). After a review, mark the PR seen:
`bin/watch-prs.py mark <repo> <pr> <head>`. The dashboard shows a running review on its card — step, progress bar, what it waits for — and turns it red when the lock has not moved for 10 minutes.

**One session per review pass.** Only one session follows the events (the watch owner). The dashboard header says **Watched by session 5e55a0b1** while its heartbeat is at most 3 minutes old, else **Nobody is watching (last seen 14:02)**. When nobody watches, the hook tells a new session to arm the monitor `bin/watch-events.sh <session>`; it follows the two logs and sends a heartbeat every minute. When another session watches, the hook says `another session is watching (<session>) - do not arm` and tells it to run `bin/watch-events.sh --wait <session>` in the background instead: silent, no usage. When the owner closes, its heartbeat stops (a monitor left running by a session that was killed or whose terminal was closed stops by itself at its next beat); 3 minutes later the waiting session prints one line and arms the monitor. A monitor that takes the watch first prints the PRs waiting for a pass (the same list as the hook), so an event logged while nobody watched is not lost. A pass does its bookkeeping in two calls, so it spends fewer model turns on it: `bin/watch-prs.py start-pass <repo> <pr> <session>` claims the PR, posts the reviewing lock, starts its status loop and prints what the pass needs; `bin/watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve] [--note <file>]` pushes the finished status, takes the lock off, posts the verdict and the triage note, marks the head and releases the claim. A second session is refused (exit 3, with the holder) and skips the event. A claim expires after 2 hours; `bin/watch-prs.py release <repo> <pr> <session>` drops it on a stop before the lock (only its holder can); `claim`, `mark` and `release` stay as single steps. The finished lock stays on the PR, dismissed so it holds nothing: one line ("reviewed: all 6 steps done · Finished 18:59 UTC") with the steps and **What the review did** folded under it, per step what it read, searched, checked and posted ("done, 14 actions"). The release folds away (GitHub's Hide → Outdated) your older finished locks on that PR, so only the latest pass's stays shown, and a stopped pass's lock, while `gh` posts as `me`. The card of a running review shows who claimed it.

### Automatic review: on, off, or limited

Not everyone has a large usage plan. So you decide how much the coding agent does by itself:

| Setting | Effect |
|---|---|
| **Automatic review** switch (top bar) | Off: every event only notifies you. No session starts or is woken — zero usage. A background pass already running finishes; **Stop** on its card ends it. |
| **Auto review** switch per repo | The same, for one repo |
| Working hours (`auto_review.hours`), the two fields next to the switch | Local time, 24 h, 08:00–19:00 by default. Outside them, events only notify you, and the list of PRs waiting that a session reads says it is for reference only; next to the fields: **active now**, **paused until 08:00** or **paused until tomorrow 08:00**. A window across midnight works (22:00–06:00); the same time twice means all day. The Stale-main guard does not look at them: it runs around the clock |
| Auto review up to *N* lines (`auto_review.max_lines`) | Bigger PRs only notify you |
| Auto reviews per day (`auto_review.max_per_day`) | After *N* in a day, events only notify you until tomorrow. Under the **Automatic review** switch: "3 / 5 today" |

Every event says what happens next — in the log, the notification and the PR card: **review: auto**, or **notify only** with the reason (off · repo off · outside 08:00–19:00 · over 400 lines · daily limit 5 reached). A review starts only for `review: auto`; with background sessions an event outside the working hours also gets its pass when they start (then its size and the daily limit are checked, and it is counted). A card that waits for a background pass says **review: next in the background**, **review: at 08:00, in the background** or, after a pass stopped at its time limit, **review: once more in the background**; a later event of that PR that only notifies (over 400 lines, the daily limit) takes it out of the line. When automatic review is off, the session hook tells it not to follow events at all. The first check of a repo lists its open PRs as **notify only (first look)**: none is reviewed by itself, and none counts toward the daily limit.

**Permission rules.** If you do want a session to run the installer, the rules go in `permissions.allow` in `~/.claude/settings.json`: `launchctl`, `plutil`, this install's plist, `install.sh` and `pr-watch-ctl.sh`. **Add them for me** in ⚙ Settings → Permission rules puts them there: each rule once, the rest of the file as it was, the old file kept in `<state_dir>/backups/`; a file that is not valid JSON is left alone (the page and **Errors** say why). Or copy the ones `./install.sh --rules` prints.

## Troubleshooting

**The setup or `./install.sh` says gh is not logged in.**
Press **Log in** on the setup page (it shows a one-time code and the GitHub page to enter it), or run `gh auth login --hostname <host>`.

**"gh is logged in as X, not Y".**
`me` must be the account `gh` posts as. Fix `me` in ⚙ Settings, or log `gh` in as that account. Until then nothing is posted on that host.

**The chip says "Stopped" or "Paused".**
Press **Resume**. Still stuck? `launchctl print gui/$(id -u)/<label>` shows the job, and errors are in `<state_dir>/pr-watchd.out`.

**A card says "Lock stuck".**
A review session stopped without taking its lock off, so the PR cannot merge. Click the pill to open the lock on GitHub and dismiss it, or restart the review.

**I edited config.json by hand and nothing changed.**
The watcher reads it at every start, `check_interval` too. A new `label` or `state_dir`, or Manual (`0`) switched on or off, needs **Save** in Settings, or `./install.sh`.

**The banner says "GitHub unreachable" or a tab shows a red "!".**
`gh` cannot read that repo: check the name, your access, and `gh auth status --hostname <host>`. The cards stay, greyed, "as of" the last good check.

**No notifications appear.**
Check the **Notifications** switch, and allow notifications for *PR Watch* (or, from a checkout, *Script Editor* or *terminal-notifier*) in System Settings → Notifications. `bin/pr-watch-ctl.sh notify-test` sends one.

**"Update" never shows up, or "What's new" says the last look failed.**
It shows only for a release newer than yours: new commits on `main` without a release tag are no update. `bin/update.py check` runs the same fetch and prints the error, and `newVersion`, the newest release it found. The app reads the releases with `gh`: on an Enterprise host it must be logged in there (the setup page's **Log in**). The watcher fetches without a login shell, so an SSH remote needs a key that works without a passphrase prompt (`ssh -o BatchMode=yes -T git@<host>`); an https remote uses `gh` as its credential helper.

**The update was refused.**
The dialog says why: local changes (`git status`) or local commits the new release does not have. Fix that, then **Update now** again.

## Uninstall

The setup page has an **Uninstall** button (⚙ Settings → Re-run setup). It lists the PRs the guard still holds and can release them: nothing else will once the watcher is gone. Or in a terminal:

```bash
./uninstall.sh                  # removes the background job, the Desktop app and the skill links, stops the
                                # background review sessions; lists the guard's holds and asks "Release them now? [y/N]"
./uninstall.sh --release-holds  # releases them without asking (--keep-holds: keeps them, no question)
./uninstall.sh --dry-run        # says what it would remove and release
./uninstall.sh --purge          # also deletes the state folder
```

Without a terminal (a script) and without a flag it lists the holds and keeps them; `./uninstall.sh --release-holds` releases them later, as long as `config.json` is there. Only the guard's own holds are dismissed, after the watcher is removed.

The app: its **Uninstall** removes the background job and the skill links; then drag PR Watch from Applications to the Trash.

## Development

Nothing in the tests reaches GitHub or launchd, and nothing is left behind: `tests/run.sh` gives the tests their own temp folder and fails if anything is left in it. It runs them side by side: each test class in parts of a few tests, one job per part, as many jobs at once as the Mac has CPU cores minus one (`TEST_JOBS` sets another number); each job's output comes whole, in a fixed order, a failed one's at the end. `tests/fake-gh/` holds a fake `gh` (answers from the JSON in `tests/fixtures/`, and writes every change it would make — reviews, dismissals, logins, releases — to a log instead of sending it) and fake `launchctl`, `osascript`, `swiftc`, `lipo`, `terminal-notifier`, `open`, `brew`, `tmux` and `claude` (it plays a background review pass: done, hung, waiting at a question, or failed; or a Claude Code that is not logged in), and a `codesign` that is the real one, but can name a signing team; `tests/test_app.py` builds the real app with `/usr/bin/swiftc` (skipped without it). Each test runs in a new temporary HOME (`tests/sandbox.py`), with dashboard ports of its own.

```bash
tests/run.sh                      # everything: decisions, errors, server API, pages, installer, watcher, updates, reference repos, the app (about 2 min)
tests/run.sh test_server          # one module; also e.g. test_install.Installer.test_dry_run_changes_nothing
TEST_JOBS=1 tests/run.sh          # one job at a time (about 7 min)
```

Try the dashboard or the setup page by hand, against the fixtures:

```bash
tests/sandbox.py --keep -- /usr/bin/python3 dashboard/server.py                          # dashboard
tests/sandbox.py --keep --no-config -- /usr/bin/python3 dashboard/server.py --setup      # setup page
```

Each prints its URL; open it in a browser, stop with Ctrl-C. `--keep` leaves the temporary HOME (its path is printed first): the fake gh's log of would-be changes is `.fake-gh/mutations.log` there. The fixtures are described in `tests/fixtures/default/README.md`.

The page tests (`tests/test_pages.py`) run the dashboard pages in headless Google Chrome (its own profile
folder, a mock keychain); without Chrome they are skipped. The README pictures are taken the same way, from the
fixtures, and again at each release (`bin/release.sh`): `docs/make-theme-preview.sh` builds `docs/themes.png` (one
shot per theme, cut into diagonal slices by an HTML page), `docs/make-screenshots.sh` the other five, in the Dark
theme. Both show the version given in the header (default: the last release tag) and, for the same version,
give the same pictures again when nothing on the pages changed. By hand, after a change to the pages:

```bash
docs/make-theme-preview.sh --version v1.2.0          # docs/themes.png
docs/make-screenshots.sh --version v1.2.0            # the other five into docs/
```

> Working on pr-watch itself? Start with [`WORK.md`](WORK.md): status, queue and rules, so any session can pick up.

---

Like PR watch? **Buy me a coffee**: the button in the dashboard header, or the line on the setup page's last step,
shows how (the details live in [`support.json`](support.json)). The header shows the cup alone on a narrower window,
while an update waits, or in Manual.
