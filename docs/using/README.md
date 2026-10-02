# Using the dashboard

Every action on the dashboard, the health chip, Errors, Activity, the logs, the menu-bar panel and the phone.
Back to the [README](../../README.md).

![Dashboard: your turn first, then reviews running, then the author's turn](dashboard-all.png)

**Take the tour.** After the first setup the dashboard walks you through itself: the page dims, one part stays lit,
and a small card says what it is. The essentials first, then Settings: it opens by itself and stops at each section,
its key field lit, then Search and the Save bar; it closes again and saves nothing. Then an optional **More**. **Next** / **Back** or the arrow
keys; **Skip tour** or Escape ends it. A stop with nothing to show yet (no PR in Your turn, nothing queued, nothing
lately) shows an example tagged **Example**, for that stop only. Again any time from ⚙ Settings → **Take the tour**, or the app's menu.

## Everyday actions

**See what needs you.** Glance at the menu bar, or open the app.

- **Your turn** is on top, smallest first. One colour per card; each says why, and how long ago that happened (amber
  after 3 h).

**Jump to a PR.** Click the card title, a pill (a failing check, Stale main, a change request) or a row in **Recent**.

- Each failing check has its own pill, named as on GitHub; a click opens what GitHub's **Details** opens. Red: GitHub
  requires the check, so it blocks the merge, and the card says *"Author must fix: test red"*. Amber: not required
  (a size labeler, a notification); the PR stays where it was.

- **Recent** shows 5 a page, newest first, with **Previous** / **Next**.
- A notification link like `#api/209` opens that card on the dashboard.

**Check right now.** **Check now**. It says what it found ("api #209: reply from james", "nothing new").

- Pressed while a check runs, it checks again right after that one; the chip says **checking now · again right after**.

**Check more or less often.** The small **every 1m ▾** at the end of the chip: its menu has **manual** (only Check
now checks) and 1 min to 1 hour. It says the interval in force, also one set in ⚙ Settings ("every 2m").

**Check slower outside your working hours.** The same menu, at its top: the **Working hours** switch and their times
(Enter or leaving the field saves; a wrong time is refused). On, it has two lists, **inside: check every** and
**outside: check every**, each with its own in force lit, and the pill says the hours too (**every 1m · 08–19**).
Off: **off: the same at any hour** and one **check every** list.

- It saves `check_interval`, like ⚙ Settings. The next check counts from the end of the last one, with no reload.
  Switching Manual on or off reloads the watcher.
- **Manual**: no PR check by itself, not even at login. Only **Check now** checks, and **Pause** turns that off too.
  Updates still run on their own schedule.

**Turn the watcher off.** The power button, first in the controls row, is red while PR Watch runs: a click asks
first, then shuts it down: no PR checks, no reviews, no updates, also after a restart. Shut down, the button is
green: a click powers it on, without asking.

**Quit the app.** Quit (⌘Q, the menus, the panel) stops everything as Shut down does, then quits: the watcher, the
review sessions and the dashboard. A running review is named first (Quit / Cancel). Opening the app again, by hand
or at login, powers the watcher on, unless you had pressed Shut down before you quit: then it stays off until
**Power on**.

- It always asks first; with a review running, whether to let it finish or stop it.
- The dashboard stays open.

**Stop the PR checks for a while.** The pause icon → *1 hour* or *until I resume*: no PR checks or PR
notifications. While paused it shows a play icon: a click resumes.

- It stays paused after a restart and after an update. Updates still run.

**Silence notifications.** The **Notifications** switch. A critical error still notifies.

**Stop, or limit, automatic reviews.** The **Automatic review** switch, per repo **Auto review**, the working
hours in the chip's menu, and the limits in ⚙ Settings. Outside the hours the line under the switch says **waits
until 08:00**. See [Reviews → On, off, or limited](../reviews/README.md#automatic-review-on-off-or-limited).

**Watch, stop or close a review running in the background.** On its card:

- **Open terminal** shows that Claude session in the page. Type into it, answer its questions and permission
  prompts; Esc and Tab go to the session; Close leaves it running.
- **Stop** ends the pass. **Close** closes a finished one's window.
- The tooltip has `tmux -L pr-watch attach -t pr-watch-web-77`, which opens it in a terminal.
- More: [Reviews → Background review sessions](../reviews/README.md#background-review-sessions).

**Review one PR now, in the background.** **Review now** on its card in **Your turn**, also after a pass that was
stopped or failed.

- It goes ahead of the PRs that only came in (several cards: in the order you press them), and starts at once when no
  other review runs. Each card says its place.
- It starts at any hour: the working hours pace only what runs by itself. The button reads **Queued** until it starts.
- A card already queued has **Go first** instead: it sends that PR to the front, as Review now would, and its card
  says **you sent it to the front**. The review that runs goes on. On **My PRs** it moves yours ahead of your others.
- With nothing new since its last pass (main that moved after your approval is not new), or over the size or the daily
  limit, it does not start, and the card says why at once.

**See what reviews next.** The **Review queue** panel, above Repos. Reviews run one at a time.

- First the pass running now: its step and since when. Then the PRs in the order they start, numbered, each with why
  it is there or what it waits for ("Review now", "waits for its author until 15:40", "starts at 08:00", "private").
- A click on a row goes to its card, on its repo's tab or My PRs when the tab you are on does not show it.
- **Your own order.** Drag a queued row by its handle (⋮⋮, on hover), or use its **Move up** / **Move down** (Tab
  reaches them; on a phone they always show). The running pass does not move, and a private review stays among yours.
  The next pass is the first of your order. A PR that comes in later goes after the ones you placed; **Review now**
  and **Go first** still go to the very front. A row that cannot start yet (it waits for its author) shows "–" in
  place of its number. **Reset to automatic order**, under the queue, goes back. The menu-bar panel's queued list
  has the same handle and buttons. In a terminal: `pr-watch-ctl.sh queue-order <repo> <pr> ... | reset`.
- Under it, with a daily limit set: "4 of 10 passes today". With nothing running or waiting: "Nothing queued".

**Review your own PR, in private.** The **My PRs** tab, after the repo tabs: your open PRs in the watched repos.

- Each card has one colour, on its left edge and in a word on its first line: amber *"2 findings"*, red *"Behind
  main"* or *"Conflicts"*, blue *"Reviewing"*, grey *"Queued"* or *"Not reviewed yet"*, green *"Nothing found"*. The
  ones that need you come first, open; the rest are one line each. A click on a card's first line (or its **›**)
  opens or folds it; the page keeps that until the card's word changes. The line under **My PRs** counts them:
  *"2 need you · 1 reviewing · 1 queued · 2 clean"*.
- **Review now** on one runs the same review as for others' PRs, but nothing goes to GitHub: no lock, no comment, no
  approval, no status. It starts after the others' reviews in the queue (the card says so), never before
  them. Its session may only read GitHub (`gh pr view`, `diff`, `checks`) and writes only its findings.
- The findings show per file: what is wrong, a small fix, a link to the line on GitHub; a long fix folds, **Show
  all** opens it. Mark each **Done** or **Not relevant**; the tab's count is the PRs with findings still open.
- **Copy as prompt** on a finding, or **Copy all as prompt** for the open ones: a prompt to paste into a coding
  assistant session already open in that repo. It fixes only that, adds or fixes the test, runs the tests, then
  commits and pushes: the next review reads GitHub, so a fix only on your Mac is one it cannot see. While findings
  are open at the reviewed head the card ends with *"Fixed them? Commit and push: the next review starts by itself."*
  (with the repo's Auto review off: *"..., then Review now."*).
- A branch behind main says so in red under the card's first lines: *"Behind main (a718468): rebase on main and force-push, so
  the checks run on it."* (the repo's Stale main check is red, or, without that workflow, main's head is not in the
  branch), or *"Conflicts with main: ..."*. Its **Copy as prompt** rebases on `origin/main`, runs the tests and pushes
  with `git push --force-with-lease`: a rebase only on your Mac changes nothing on GitHub. Nothing goes to GitHub from
  the page. The line goes at the next read once the branch has main's head.
- With automatic review on, every PR of yours gets a private review by itself (a draft too), and again after each
  push, in the working hours, within the size and daily limits. The card then says what the push fixed and what is
  new. **Review now** is there for a PR you want sooner.
- It counts toward the daily limit, and runs one at a time with the other reviews, after the ones waiting in the queue.

**Change the look.** The theme button next to ⚙ Settings, or ⚙ Settings → **Theme**, in two groups:

- **Default**: Auto, Light, Dark. Auto follows macOS and is the default.
- **Colour themes**: Ocean Breeze, Cosmic, Steampunk, Spring, Spring Night.
- This browser keeps your choice.

![The dashboard in each theme](themes.png)

**Read the logs.** **Events log** / **Actions log** open the Logs window: by day, filtered, new lines live, and
**Show the file in Finder**.

**See what went wrong.** **Errors**, at the end of the tabs row, with the health check on top. See [Errors](#errors).

**See what pr-watch did under your name.** **Activity**, next to **Errors**. See [Activity](#activity).

**Get the newest version.** **Update** in the top bar. See [Install → Updating](../install/README.md#updating).

![One repo's tab](dashboard-tab.png)

### The same in a terminal

| To | Run |
|---|---|
| Check now | `bin/pr-watch-ctl.sh run` |
| See the status, the version and any update | `bin/pr-watch-ctl.sh status` |
| Shut down / power on | `pr-watch-ctl.sh shutdown` / `power-on` |
| Stop everything, as the app's Quit | `pr-watch-ctl.sh quit` (`reopen` powers it on again) |
| Pause / resume | `pr-watch-ctl.sh pause [seconds]` / `resume` |
| Silence notifications | `pr-watch-ctl.sh notify-off` |
| Send a test notification | `bin/pr-watch-ctl.sh notify-test` |
| Turn automatic review off | `pr-watch-ctl.sh auto-review-off [repo]` |
| Set the working hours | `pr-watch-ctl.sh auto-review-hours 08:00 19:00` |
| Review one PR now | `pr-watch-ctl.sh review-now web 77` |
| Review your own PR in private | `pr-watch-ctl.sh review-mine web 78` |
| Stop a background review | `pr-watch-ctl.sh review-stop web 77` |
| Read the logs | `pr-watch-ctl.sh events` / `log` |
| List the errors | `bin/prwatch.py errors` (`all`: the acknowledged ones too) |
| Run the health check | `bin/prwatch.py health` |

## The health chip

The chip next to the title is the watcher's health.

- Green **OK · 30 s ago**: counted from the end of the last check, as is the countdown to the next one. **checking
  now** alone while a check runs.
- In Manual: **manual · last check Sat 14:41**, with a still hand instead of the countdown. Outside the working
  hours: **after hours**, with a moon.
- Amber: **Can't reach GitHub · VPN?** (this Mac cannot reach the host: no network, or the VPN is off), **GitHub down
  since 14:02** (GitHub answers 502–504), **Checking… slow** (a check that runs long), **GitHub error in api, web**,
  **api: repo not found or no access** (renamed, deleted, or not visible to this login) or **api: watch failed** (from
  the first failed check).
- Red: **Stopped**, **gh not logged in** or **Not installed**. Grey: **Paused since Sat 03:11**, or **Off since Sat
  03:11** after **Shut down**.

When something fails:

- The actions log gets a failure once, a "still failing" line at most every 30 minutes while it goes on, and one
  "recovered" line when it works again. **Errors** counts it every time; a step that works again closes all its
  records, also one from an earlier, different failure.
- An update that cannot load the watcher again says **Updated, not finished**, and **Errors** has a critical record
  with launchctl's own error: press **Resume**.
- When GitHub fails, the cards stay as they were, greyed, "as of 14:01", also after the dashboard restarts.
- When the page's data is old, the PRs, Repos and Recent blur, and the chip keeps its state and adds **data from
  12:04**, or **page not updated since 12:04** when the dashboard server stopped. A line over them says why: **Reading
  GitHub…** (and **GitHub is slow to answer** after a minute), **Can't reach github.com · VPN or network?** with
  **Retry**, or **The dashboard is restarting…** (after 30 s, **The dashboard stopped**; in the app, **Open the log**).
  It goes the moment fresh data comes; the header, the controls and the tabs stay usable meanwhile.

**Times** on the page and the setup page read the same way: **14:41** today, **yesterday 14:41**, **Sat 14:41** within
a week, then **26 Sept 14:41**.

## Notifications

- A PR opened, pushed or answered, or one of your comments on it that someone else resolves, is a macOS notification.
  A click opens the PR.
- When something of pr-watch's own breaks, it tells you too, and again when it works. See [Errors](#errors).
- In the desktop app they come in its name. Turned off for PR Watch in System Settings, they are off: nothing else
  sends them.

## Stale main

Whether a PR's checks ran on the latest main is the repo's own business: a **Stale main** workflow in the repo sets a
commit status of that name on the PR's head. pr-watch holds no PR.

- A card shows that status when it is red: a red **Stale main** pill (a click opens the run, as GitHub's Details
  does) and *"Author must update the branch: main moved"*. It is not among the check pills.
- Your own PR behind main says so on **My PRs**, with a prompt to rebase (see there).
- Reviews never wait for it, as for CI. A required check blocks the merge by itself.
- pr-watch had its own Stale-main guard before. The first check after the update releases the holds it left standing
  (only its own requests, never a finding of yours, never one on top of your own change request) and folds away its
  old notes, once.

## Errors

Every error pr-watch runs into goes to `<state_dir>/errors.log`, once per distinct error. The same error again only
counts up. What goes there:

- A check that failed, GitHub down, `gh` logged in as someone else.
- An update check, an update or a reference-repo fetch that failed. In the desktop app also its download, or a DMG that
  fails its checks or cannot be swapped in. An automatic update that was refused.
- A Settings save or a watcher that would not load; **Run it from here** or **Import its settings** that failed.
- A release whose DMG did not build or attach.
- A background review that did not start, was stopped at its time limit, whose session died or whose lock stayed on the
  PR; a step a background review was refused (once per command); a finished lock that could not be folded away.
- tmux, Claude Code or the review skill missing while background reviews are on.
- As Info: an upstream branch with no release to update to yet.

**The panel.** **Errors** shows a count while some are open, red when one is an error or critical.

- It lists them newest first: how bad (Critical, Error, Warning, Info), where from, how often and when, what to do, and
  a link. Filter by severity and source.
- **Copy details** puts the whole record on the clipboard.
- **Acknowledge** (one, all, or the ones a filter shows) takes it off the count.
- An acknowledged error comes back when it happens again after it stopped: a check step, a reference repo, an update
  check or a background review that worked in between; any other error after an hour without it.
- Tokens and passwords are blanked out before anything is written. Above 256 KB the oldest records move to
  `errors.log.1`.

**Notifications.** An Error or a Critical one is also a macOS notification.

- The first time; then **Still failing since 14:02** every 30 minutes while it goes on, until you acknowledge it
  (⚙ Settings → **Still failing after (min)**, `errors.still_failing_minutes`; `0`: only the first time).
- Once it has worked again for 10 minutes: **web watch works again**, or **Fixed: …**. An error that comes and goes in
  between stays one notification, and an acknowledged one stays acknowledged.
- A warning or an info shows only in the panel. So does an automatic update that failed: it is tried again by itself
  30 minutes later.
- A critical error always notifies, also with the **Notifications** switch off. **Pause** stops them all.
- The watcher and the dashboard never announce the same event twice. Errors with one cause at once (`gh` logged out
  fails every repo, the same failure in two repos) are one notification.
- While the dashboard is open, the same words show there as a toast.

**Health.** On top of the panel: one line per part, green, amber or red, with the fix under a problem.

- **The watcher**: loaded, and its last finished check no older than three intervals or than the end of a timed pause,
  or one running now. Paused says so, and whether updates go on. Manual says so, and is late only when a **Check now**
  started no check (its start every 5 minutes for updates checks no PR). One that runs another copy, e.g. the app next
  to a checkout, is amber with **Run it from here**.
- **Each repo's last good check**: amber once it is older than three intervals.
- **The login of `gh` on each host**: asked every 5 minutes; **Check again** asks now. Amber **cannot reach
  github.com** while GitHub or the network is out of reach.
- **Background reviews**, while they are on: whether one can start (tmux, Claude Code and the pr-review skill there,
  and no start that fails for every PR, such as Claude Code logged out) and which one runs.
- **The state folder**: can it be written, also on a full disk.
- **The installed skills**: the files you edited, kept on updates; amber while one is kept in two versions.
- **`config.json`**: checked as ⚙ Settings checks it, without asking GitHub.
- **The last look for updates.**

The dashboard runs the same check every 5 minutes while it runs.

- A watcher that is not loaded or no longer checks, `gh` logged out or as someone else, and a `config.json` Settings
  would refuse go to **Errors** (and, the critical ones, a notification).
- A state folder it cannot write to is a notification only (**Errors** lives in that folder).
- A failing repo or look for updates is there already.

## Activity

**Activity**, next to **Errors**, lists everything pr-watch did under your name, newest first, 20 a page:

- Review passes: the last one marked on each PR, the ones running now, and each background review session started,
  finished, stopped or closed.
- Updates installed (the app's too, and those installed while paused or in Manual).
- Settings changes, with the keys they changed.
- **Old Stale-main guard**: what the guard did before it left pr-watch, and the release of its holds after the update.

Filter by kind and repo. A row opens what it is about: the review or comment on GitHub, the PR, ⚙ Settings or
**What's new**.

It is read from `actions.log` (each change on GitHub there ends with its link), `settings.log` and the review marks.
Each change to `config.json` adds one line to `settings.log`, e.g. `config changed: check_interval, repos.web.auto_review`:

- From ⚙ Settings, the Automatic review switch, the working hours, a repo's switches, the check presets, the setup page and
  `pr-watch-ctl.sh`.
- So does each team preset of yours saved, deleted, hidden or shown again (`team preset saved: Payments`), **Import its
  settings** and **Run it from here** (`watcher moved here from /Applications/PR Watch.app`).

## The menu-bar panel

<img src="menubar-panel.png" alt="The menu-bar panel: the watcher, four count tiles, your turn, the switches and the menu" width="300">

**The icon** shows the count: the PRs waiting for your review pass at the watcher's last check, less the ones being
reviewed now.

- Paused: dimmed, with an amber pause badge in its bottom right corner. Shut down: dimmed, with a red power badge.
- Manual: dimmed, no badge. A red dot top right means a critical error, also next to a badge.
- It follows your menu bar (dark glyph on a light bar), never the dashboard's theme. Its tooltip says the state:
  "PR Watch: paused since 21:50".

**A click** opens its panel, in your theme. It is small (300 px) and does its work in place:

- **The first line:** the red power button (it asks first, inside the panel), the state ("2 min ago", "Checking",
  "Paused since 21:50") with the interval pill (**every 1m ▾**, its menu, a moon after hours), and **Check now**.
  Paused: Check now is grey and does nothing.
- **Four counts:** your turn, reviewing, queued, my PRs (blue while some have open findings). A click on one shows
  its PRs under it; it opens nothing.
- **One line a PR:** repo, title, and its number, failing check, step ("step 3/6"), place ("next", "2nd") or the
  state of its private review ("2 findings", "behind main"). On hover, its card's buttons: **Review now**, **Go
  first**, **Approve**, **Stop**, **Copy prompt**, and **GitHub ↗**. A click on the row opens the PR on GitHub.
  Past 5, "+3 more" opens the dashboard.
- A new release, with **Update**.
- **Switches:** **Pause checks** (on: paused until you switch it off; a pause for an hour is on the dashboard),
  **Automatic review**, **Notifications**. A click anywhere on the row flips it.
- **Menu:** **Open the dashboard** (⌘D), **Logs**, **Errors** (the open ones, inside the panel: **Acknowledge**,
  **Copy details**, **‹ Back**), **Settings…** (⌘,), and a red **Quit** (⌘Q).
- Shut down: only the state, the green power button and the menu.

**A right click** (or Control-click) opens the plain menu: **Open Dashboard**, **Check Now**, **Pause** / **Resume**,
**Settings…** and **Open at Login** (on from the first launch).

Closing the window keeps the app in the menu bar. Quitting it stops everything (see **Quit the app** above); opening it
again powers the watcher on.

## Open on your phone

⚙ Settings → **Open on your phone**: see your PRs and press the buttons from your phone, on the same Wi-Fi as the
Mac. Nothing is opened to the internet.

- On, the dashboard also listens on the Mac's Wi-Fi address and shows it (`http://192.168.1.20:<port>/?t=…`) with
  Copy and a QR code to scan. Off stops it.
- Plain http on your Wi-Fi: fine at home, not on public Wi-Fi.
- It remembers the network it was turned on in. On another network it stops by itself; back home it starts again.
  With no network, or the port used by another app, Settings says so in one line.
- Only devices of that network get in (a private address in its range), and the token is still needed.
- If macOS asks whether Python may accept incoming connections, choose Allow.
- The setup, updates, Undo last save and a review's terminal open only on the Mac. A Settings save from the phone
  cannot change your login, GitHub host, folders, reference repos, Jira site, update branch, auto-update or the
  session list.
- Uninstall switches it off.
