# Configuration

Every key of `config.json`, how ⚙ Settings edits them, and team presets. Back to the [README](../../README.md).

`config.json` is git-ignored; the app keeps it in `~/Library/Application Support/PR Watch`. The setup writes it.
`config.example.json` shows every key with a `_help` line. Your team's real values live only in your copy; the example
is made up.

## Settings on the dashboard

**Everything is editable on the dashboard: ⚙ Settings.**

- It is in sections, picked on the left: General, Checking, Reviews, Repos & rules, Jira & references, Updates,
  Claude Code, Phone, then Advanced. On a phone: the list of sections, then one section. The search at the top finds
  a field by its name or help in every section; Escape clears it.
- Each field has one line of help; **More** shows the rest.
- A section with unsaved changes has a dot (red: a problem there); the bar at the bottom says how many and where.
  **Discard** puts them back.
- A link opens a section or a field: `#settings/reviews`, `#settings/check_interval`.
- A key missing from `config.json` shows its default, and a field you empty goes back to it (in grey).
- **Save** shows once something differs from what is saved. Enter in a field saves too.
- A value out of range turns its field red with its rule as you type. One already wrong in `config.json` is red when
  Settings opens.
- A Save with a problem saves nothing, opens the section of the first field to fix with the cursor in it, and names
  them all at the top.
- It checks each value: every repo must be readable with `gh`, and `gh` must be logged in as `me`.
- It keeps the previous version as `config.json.bak` (**Undo last save**).
- A `config.json` edited by hand that does not parse does not take the dashboard down. Its red line says what is
  wrong ("config.json does not parse: line 12: …") and that nothing is checked until it reads again, with **Open
  Settings** and **Undo last save**; Errors has one critical record until then. Settings shows only that problem, no
  form. A save over it keeps the broken file as `config.json.broken`; updates wait until it reads.
- It reloads the watcher when Manual is switched on or off, or the state folder or label changes.
- The fields nobody needs day to day (**State folder**, **LaunchAgent name**, **Update from branch**) are in
  **Advanced**, the last section, each with when to change it. One that is not its default says what the default is.
  A Save with a problem there opens it.

![Settings](dashboard-settings.png)

## The keys

| Key | What it does | Default |
|---|---|---|
| `title` | Name on the dashboard, notifications and Desktop app | `PR watch` |
| `github_host` | Default GitHub host: `github.com` or your Enterprise host | `github.com` |
| `me` | The login `gh` posts as. Checked on save | — |
| `repos` | The repos you watch, see below | — |
| `check_interval` | Seconds from the end of one check to the start of the next; `0` is Manual | `60` |
| `working_hours` | `{from, to}`, local time, 24 h: when checks run every interval and reviews run | 08:00–19:00 |
| `after_hours_interval` | Seconds between checks outside the working hours: 300 or more; `0`: none | `3600` (1 h) |
| `notifications` | macOS notifications for PR events and errors | `true` |
| `errors` | `{still_failing_minutes}`: when an error that goes on notifies again | `{"still_failing_minutes": 30}` |
| `review_level` | What a review may do: `full`, `comments` (never a lock, an approval or a change request) or `none` | `full` |
| `auto_approve` | Auto approve: a review that finds nothing outstanding approves by itself; off (manual approve): you approve from the dashboard | `false` |
| `groups` | `{name: [logins]}`: named lists of authors, used in rules | `{}` |
| `rules` | `[{repo?, author? or group?, review_level?, auto_approve?}]`: settings per repo and author, most specific wins ([Reviews](../reviews/README.md#what-a-review-may-do-per-repo-and-author)) | `[]` |
| `state_dir` | Logs, review state, switches, your own team presets | `~/.pr-watch` |
| `label` | Name of the background job | `local.pr-watch` |
| `auto_review` | Automatic reviews by a coding agent, see below | on, no limits |
| `auto_update` | Install a new release by itself when it is safe | `false` |
| `update_show_whats_new` | Open What's new by itself after an update; `false`: a short note instead | `true` |
| `update_check_interval` | Seconds between looks for a new release; `0`: none | `21600` (6 h) |
| `update_branch` | The branch whose releases this copy installs | — |
| `session_list` | Show waiting PRs when you start Claude in a watched repo | `false` |
| `phone_access` | Open on your phone, on the same Wi-Fi | `false` |
| `jira_site` · `jira_team` · `tickets_dir` | Used by the review skills | `tickets_dir`: `~/tickets` |
| `reference_repos` | Local git folders the review skills read, at their latest main | — |
| `approval_skip_checks` | No longer changes anything | `[]` |

More on each:

- **`me`**: your own PRs are skipped, and your reviews recognised.
- **`repos`**: `[{repo, name}]`.
  - A `blocker` key (the Stale-main guard pr-watch had before) is ignored and dropped on the next Save.
  - Add `host` / `me` for a repo on another host, and `folder` (your local clone) for where its background reviews run.
  - `"auto_review": false` keeps one repo notify-only.
- **`check_interval`**: 30 or more, counted from the end of the last check, so checks never overlap. A new value
  applies from the next check, with no reload. The header's presets set Manual or 1 min to 1 h.
  - `0` is **Manual**: the watcher checks only when you press **Check now**. The update check still runs by itself,
    every `update_check_interval`.
- **`working_hours`**: inside, checks every `check_interval`, notifications and automatic review. Outside, a check every
  `after_hours_interval` with no notifications but critical ones, and reviews wait
  for the morning. The same time twice means all day. A config from before reads `auto_review.hours`.
  `pr-watch-ctl.sh auto-review-hours 08:00 19:00` sets them.
- **`notifications`**: a critical error notifies also when this is off.
  See [Using → Errors](../using/README.md#errors).
- **`errors.still_failing_minutes`**: an error that goes on notifies again after this many minutes (`0`: only the first
  time and when it works again).
- **`state_dir`**: the app's is `~/Library/Application Support/PR Watch/state`.
- **`auto_review`**: `{enabled, max_lines, max_per_day, background, session_minutes, stay_open_minutes, quiet_minutes,
  max_wait, model, effort}`.
  - `enabled`: whether a coding agent reviews new events by itself, in the working hours (`working_hours`; a config
    from before kept them here, as `hours: {from, to}`).
  - `max_lines`, `max_per_day`: its limits (`null`: none).
  - `background`: the watcher starts that session itself, in tmux (default on).
  - `session_minutes`: the time limit of one pass (30). `stay_open_minutes`: how long a session stays open for
    questions after its pass (30).
  - `quiet_minutes`: while the author is working through your unanswered comments, how long a PR must have no new
    event before its pass starts, at most 3 times this long (5). A private review of your own PR (My PRs) after a push
    waits the same way until your pushes stop.
  - `max_wait`: seconds after which a PR in line goes ahead of smaller ones, oldest first, so they cannot keep a big
    one waiting (900, 15 min; 0: always smallest first). Its wait counts only while it could start.
  - `model` (`sonnet`, `opus`) and `effort` (`low` to `max`): what the background session runs with. Default: Claude
    Code's own.
  - Defaults: on, 08:00–19:00, no limits, in the background. More in [Reviews](../reviews/README.md).
- **`session_list`**: one hook in `~/.claude/settings.json`.
  See [Reviews](../reviews/README.md#the-list-of-waiting-prs-in-your-sessions).
- **`phone_access`**: see [Using → Open on your phone](../using/README.md#open-on-your-phone).
- **`update_check_interval`**: the watcher's looks for a new release of this tool, also while paused and in Manual;
  the dashboard also looks when it starts. Between two, a quick look every 5 min asks whether the release list changed.
  `0` turns all of them off. A value in `config.json` stays until you change it.
- **`update_branch`**: e.g. `main` or `origin/main`, whose tags like `v1.2.0` are the releases. Empty: the branch this
  copy tracks.
- **`reference_repos`**: e.g. an architecture repo or a shared library, for decisions and contracts.
  - Always at their latest main: `bin/refs.py sync` fetches them, and reads go to `origin/<default branch>` at the
    commit fetched, never to the folder's files. Nothing there is pulled, checked out or reset.
  - ⚙ Settings shows each one's last fetch ("fetched 5 min ago · main at abc1234") with **Fetch now**.
- **`approval_skip_checks`**: the review waits for no check, so this is not in ⚙ Settings. A card's check pills
  follow GitHub's own required checks instead: red when required, amber when not.

## Team presets

A team preset is a team's repos with their switch (automatic review), and optionally the
automatic-review hours, the check interval, the Jira team, and groups and rules (what a review may do per author).

**Where they live:**

- The built-in ones are in `presets/default-presets.json`: one per team, each repo with the evidence that it is the
  team's (CODEOWNERS, the Jira Team field of the tickets in its PRs). The file's `_help` describes the format.
- Your own are in `<state_dir>/presets.json` (`~/.pr-watch/presets.json`; the app:
  `~/Library/Application Support/PR Watch/state/presets.json`), in the same format. Each preset names its host; the
  evidence is optional.
- An update never touches your file (the app's swaps only the app), and `./uninstall.sh` keeps it unless `--purge`, as
  **Uninstall PR Watch…** does with **Keep my settings** ticked. The app's **Import its settings** keeps the checkout's state folder, so its presets
  come along.

**In the setup:** step 2's **Your team (optional)** box lists them, yours first.

- **Use it** ticks the team's repos in the list below, each tagged with the team's name (its evidence on hover), sets
  their switches and fills its hours and interval.
- A green line says what changed, with **Undo**. A second team adds on top of the first.
- You can still change every repo after; nothing is saved until **Install**.

**Later:** ⚙ Settings → **Apply a team preset…** (under Repos): the same list and changes.

- **Apply** saves the form through the normal Save, with any other edit you have not saved yet (the changes say so).
- It is checked with GitHub first.

**Your own:** ⚙ Settings → **Team presets…**, next to it, lists yours and the built-in ones (tagged "built-in").

- **New preset** starts an empty one. **New from your config** fills it with the repos you watch and their switches,
  your hours, interval and Jira team.
- **Edit** changes one of yours: its title, host, Jira team, hours, interval, and its repos with their switches and
  evidence. It is checked like Settings; no other preset may have its title.
- A built-in preset never changes. **Duplicate** makes one of yours from it. **Delete** only hides it on this Mac;
  **Restore built-ins** brings back every one you hid.
- Each change is saved at once. A preset another tab changed or deleted since you opened it is not saved over without
  asking.

**Applying adds; it never removes.** A repo you watch that the preset does not list stays, and the changes name it
("Not in this preset, kept"). A preset's Jira team fills yours only when it is empty.

**When there are none, or one is wrong:**

- Without any preset there is no **Your team** box and no **Apply a team preset…**. **Team presets…** is always there.
- A built-in file that is wrong: step 2 of the setup and Settings say what is wrong with it.
- Your own file that is wrong: **Team presets…** says so, and your next change there keeps it as
  `presets.json.broken` and starts a new one.
- Both also go to **Errors**.
