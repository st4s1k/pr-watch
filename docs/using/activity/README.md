# Activity

Everything pr-watch did under your name, newest first: check what it posted, approved or changed for you.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Activity: review passes, holds and releases, newest first](activity.png)

**Activity**, a button at the bottom of the left bar, opens the **Activity** panel. 50 a page, with
**Newer**, **Page N of M** and **Older** when there is more than one page; the foot says how many and **newest first**.

- **Review passes**: the last one marked on each PR, the ones running now, and each background review session
  started, finished, stopped or closed.
- **Updates** installed (the app's too, and those installed in Manual).
- **Settings changes**, with the keys they changed. A card's Auto-fix or Auto-push switch is one, from the card or a chat.
- **Your presses**: the card and ticket buttons pressed with `ticket-workflow press`. A line ends with who pressed, such as
  *"(you via chat)"* or *"(you)"*.
- **Learned rules**: rules PR Watch saved or updated from teammate PR comments. A row offers **Undo**, and **Move to Every repo** or **Dismiss** when a move is suggested; a reviewer comment on a saved rule shows as an amber **Repeat**.
- **Old Stale-main guard**: what the guard did before it left pr-watch, and the release of its holds.

**Models this week**, on top: a line per kind of session and the model it ran with (Settings › AI provider › Model per
kind), from the sessions of the last 7 days: its passes, new findings a pass (your private reviews only: a review of
someone else's PR posts its findings on GitHub), how many findings later passes raised on code it had read (missed:
a new finding on a file the PR did not change since), and its use in units, a pass and its share of these sessions'
use. It is how a cheaper model on a kind is judged against another. Units weigh tokens as the plan does,
so the shares compare. The Usage window (**View › Show Usage**) shows them in % of your plan, once you turn the read on.

Filter by **Kind** and **Repo**. A row opens what it is about: the review or comment on GitHub, the PR or Settings.
An update row opens nothing.

It is read from `actions.log` (each change on GitHub there ends with its link), `settings.log` and the review marks.
Each change to `config.json` adds one line to `settings.log`, e.g. `config changed: check_interval,
repos.web.auto_review`, with who wrote it and the old → new value: ⚙ Settings, the switches, the picker's menu, `ticket-workflow`, a team preset saved or deleted.

## Sessions

**Sessions** is a button at the bottom of the left bar. It lists every session PR Watch started, live or ended.
They are kept as long as the logs, set by [Keep logs for](../../configuration/general/README.md#keep-logs-for-days) (7 days unless you set it), live first.
A row has its name, its presses as words (such as **Stop** and **Export**), state and time, then what it does in grey.
A cut name or line shows whole on hover. The **Sessions** button counts the ones that run now (red with the rogue ones); the menu-bar panel's **Sessions** row shows no count.
More than a page: **Newer**, **Page N of M** and **Older**.

PR Watch watches every long session once a minute, for free. A live row's grey line ends with its watch log: a line every
10 minutes, such as `00:40 · Working · silent 3 min · build · ok ×4 since 00:00`, 20 lines at most. Each start of the
session writes its own line, such as `12:08 started`. A line of another day starts with its day, such as
`11-11 21:26`. No `ok ×` count crosses a start or a day. A PR's card shows
the newest line under the session's row. On a sign of trouble (no beat for 15 minutes, a refusal loop, the same call
again and again, a turn that ended with work open and no result) the session gets one message; 10 minutes later with no progress a fresh session using the configured **Watch** model (Sonnet on Claude Code, Gemini 4 Hydrogen on Antigravity, editable under Settings › AI provider › **Model per kind**) looks, at most 3
times in 12 hours, and asks the app to leave it, tell it, start it again or send it to Your call.
A session that sits idle with work open is told its open items after 2 minutes, on any model, and is not closed at 30
minutes before the watch looked.
A card past its time limit that the read of the world did not move gets one look too. The watch may close the PR Watch
session in its folder, give up a stopped rebase, or ask for one more review. Else the card goes to Your call with what
the read found. `ticket-workflow watch log <session or key>` prints the log, or the key's state, last moves and read. For a session
it lists each call with its time, only the calls since the session's start; with none it says "no call since its start".

One row per session. Its job reads review, fix session, conflict pass, check session, plan session, build session or chat.
Each row says its PR and its job, then what it is now: **running**,
**idle, open for questions until 18:27** (**idle, open until it answers your session** while it owes your session an
answer), or **ended**, which shows the time only. Head, model, actions and units are empty. The buttons that
apply: **Stop** or **End session**, **Export** (on the Mac itself).

Clicking a session row opens its view-only screen in a big dialog over the dimmed window. No key is sent unless you
turn on **Allow input**; to type in your own terminal, run `ticket-workflow attach`. The screen reads again every 2 s while it
shows. An ended session shows its last screen, greyed, with when it ended. **×**, **Esc** or a press on the dimmed
window closes it.

**End it** on a red row asks first and cannot be undone. A **rogue** session is one of these:

- a session host that no live record holds;
- a Claude Code or Antigravity process PR Watch started whose session no record holds;
- a record whose host is gone;
- a host older than its time limit plus its time open for questions (one you have open stays).

Each check looks for them; one found again at the next check is one warning in [Errors](../errors/README.md), marked
recovered once none is left.

It is read from the records in `pr-watch.db` and the session hosts.

## In the new window

**Activity**, a button at the bottom of the left bar, opens the **Activity** panel. One app process reads Activity in-process as it comes on screen, and again on the refresh icon, a filter or a page. Each read works out **Models this week** from the logs of the week's sessions.

- A row has its kind's icon and what PR Watch did, and under it when and how long ago. A click opens the PR on GitHub, or Settings for a settings change. An update row opens nothing. A **Learned rules** row shows **Undo**, and **Move to Every repo** or **Dismiss** when a move is offered; a repeat turns amber with **Repeat**.
- **Kind** and **Repo** filter the list and show its first page. Each kind says how many rows it has in all. The old Stale-main guard is listed only while it has rows.
- **Models this week** starts folded and opens one table row for each kind of session and model of the last 7 days, with columns for passes, use a pass, and share of the use. In a narrow panel each name stands over its figures. Its note reads **Last 7 days, in plan units** (or **Last 7 days, in units** when Claude is not active). It stays as you leave it through each read.
- **Newer**, **Page 2 of 3** and **Older** show only with more than one page. The foot counts every action, whatever the filters.
- **Refresh Activity**, the round arrow, reads it again. A read that failed says why in amber and keeps the last rows.

### Sessions in the new window

**Sessions**, a button at the bottom of the left bar, opens the **Sessions** panel. It lists every session as the **Sessions** sheet above does, a row each, live first, read in-process by the app. The panel reads when it comes on screen and every 5 seconds while it shows. While the panel is closed, the window reads the list every 30 seconds, for the button's badge and the status bar's count. The button's badge counts the sessions that run now in grey, and the rogue ones instead in red.

- A row has a dot (blue while it works, green while it is open for questions, grey when it ended or is yours, red for a rogue one), its name, how long it ran at the right, and under it what it is now, what it says it does and its watch lines.
- A click on a session of PR Watch's opens its screen in a big dialog, about 80 % of the window, over the dimmed window. It is view only, and no key is sent until you turn on **Allow input** in its foot. That switch is off each time the dialog opens, and turning it on asks first. While it is on, the keys you type in the dialog go to the session, **Esc** and **Tab** too, and the foot says "Keys are sent". A key can approve a tool or stop the review, so your own terminal (`ticket-workflow attach`) is the safe way. While it is open, the session's terminal is sized to the dialog's columns and rows, so the screen fills the dialog. The session gets its own size back when the dialog closes. A session started by an older PR Watch keeps its own size, and the dialog's foot says "Shown at the session's own size". It reads again every 2 seconds while the session lives. An ended session shows its last screen in grey, with when it ended, and is read once. **×**, **Escape** while input is off, and a press on the dimmed window close it.
- The screen is drawn in the theme's own colours. Bold text is drawn as plain text, as the window's monospace face has no bold cut.
- **Refresh Sessions**, the round arrow, reads the list again. A read that failed says why in amber and keeps the rows. **Newer**, **Page 2 of 3** and **Older** show only with more than one page.
- A session you opened yourself has a row, no screen to open and no press.
- A row's height fits its lines, and its presses stand in fixed slots on its first line, right of the name, as words. In a narrow panel they stand on a line of their own under the row's words, so the name shows whole. **Stop** (red) ends any open job PR Watch started and asks first, also when idle with work open. **End session** ends a session whose job is done, and asks nothing. Watch sessions only have **End session**. **Export** saves the session's history as one Markdown file, shown in Finder. **End it** (red) closes the window or process of a host no session owns, and asks first. A press goes once, and the list reads again when PR Watch answers. A press PR Watch refuses says why in its row and in the status bar. In the row, the reason stands left of the presses, or on a line of its own when it would leave the name too little room.
- **Open terminal** is on a started ticket's card, on a ticket's row while your own session runs, and on a review that runs. It brings the Sessions panel forward and opens that session's screen, for watching only. A session's row has no **Open terminal**, as a click on its name opens the screen. To type into a session, run `ticket-workflow attach` in your own terminal.

