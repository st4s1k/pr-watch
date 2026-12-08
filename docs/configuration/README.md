# Configuration

What ⚙ Settings is, how it saves, and one page per section with its picture and every field. Back to the
[README](../../README.md).

`config.json` lives in `~/.pr-watch`, with the state files. Settings writes it.
`config.example.json` shows the main keys, each with a `_help` line; each section's page lists the rest. Your team's real values live only in your copy; the example
is made up.

## The sections

Each page shows its section and every field in the order it shows: what it gives and when you need it, then its
key in `config.json`, its default and its rule.

- [General](general/README.md): the title, how long merged PRs and logs stay.
- [GitHub](github/README.md): your GitHub host and login, and a check that each repo can be read.
- [Checking](checking/README.md): how often it checks, the working hours, notifications.
- [Automation](automation/README.md): every step PR Watch takes by itself, in the order it happens, each with its
  switch.
- [Reviews](reviews/README.md): what a review may do, its limits, the model and effort per kind of review.
- [My PRs](my-prs/README.md): how Auto-merge merges your PRs.
- [Tickets](tickets/README.md): Jira moves, testing statuses, sessions at once, your session's skill, and the tickets
  folder (under Advanced).
- [Repos & rules](repos-and-rules/README.md): the repos you watch, reference repos, rules per repo or author, groups,
  team presets.
- [Jira](jira/README.md): the Jira site, your login and your team.
- [Updates](updates/README.md): automatic updates, What's new, how often it looks.
- [AI provider](ai-provider/README.md): the provider, provider rules, usage fallback, the review skills, waiting PRs, the ticket-workflow
  skill, your instructions, permission rules.
- [Phone](phone/README.md): open the dashboard on your phone, on the same Wi-Fi.
- [Advanced](advanced/README.md): the update branch.
- **Shortcuts**: every action of the window and its key.
- **Appearance**: **Mode**, **Dark theme** and **Light theme** ([Themes](../using/themes/README.md)).

Usage is not a section: it is a window of its own, **View › Show Usage** ([Usage](usage/README.md)).

![Settings](general/settings-general.png)

## Settings in the window

**Everything is editable in the window: the gear in the top bar** (also **Settings…** in the menu-bar panel).

- It is in sections, picked on the left. **Search settings** at the top finds a field by its name or help.
- Each field has its help under it. A field under the **Advanced** fold is for rarer needs.

**Saving:**

- Each change saves at once. There is no Save button.
- A field that is saving says "Saving…". A value `prw` refuses turns red with its rule under it.
- **Check GitHub access**, on the [GitHub](github/README.md) section, says what it read ("GitHub access is fine. 3 repos
  read.") or each problem.
- **An empty field means its default.** A key missing from `config.json` shows its default, and a field you empty
  goes back to it. Only your login and the repos are required.
- It keeps the previous version as `config.json.bak`: **Undo last save**, at the end of each section, lists only what it
  would change back and which save it undoes. It changes nothing until you press **Undo these changes**.
- It reloads the watcher only when Manual is switched on or off.

**A `config.json` that does not read** (a typo by hand) does not take the window down. Its red line says what is
wrong ("config.json does not parse: line 12: …") and that nothing is checked until it reads again, with **Open
Settings** and **Undo last save**; Errors has one critical record until then. Settings shows only that problem, no
form. A save over it keeps the broken file as `config.json.broken`; updates wait until it reads.

The sidebar ends with **Uninstall PR Watch**, a red link. One press opens a dialog that says what it stops and
removes, with **Keep my settings** in it.

## The keys

A dot in a key is a key inside another: `auto_review.max_lines` is `"auto_review": {"max_lines": …}`. Times are
in seconds.

| Key | In section |
|---|---|
| `title`, `merged_keep` | [General](general/README.md) |
| `check_interval`, `working_hours`, `after_hours_interval`, `notifications`, `errors` | [Checking](checking/README.md) |
| `auto_review` (limits and workers), `review_level` | [Reviews](reviews/README.md) |
| `auto_approve`, `auto_rebase`, `auto_fix`, `auto_push`, `ask_again`, `post_every_reply`, `solve_conflicts`, `suggest_conflicts`, `investigate_checks`, and the switches inside `auto_review`, `auto_merge` and `tickets` | [Automation](automation/README.md) |
| `auto_merge` (the method) | [My PRs](my-prs/README.md) |
| `tickets`, `tickets_dir` | [Tickets](tickets/README.md) |
| `repos`, `reference_repos`, `rules`, `groups` | [Repos & rules](repos-and-rules/README.md) |
| `jira_site`, `jira_team` | [Jira](jira/README.md) |
| `auto_update`, `update_beta`, `update_show_whats_new`, `update_check_interval` | [Updates](updates/README.md) |
| `sessions`, `session_list` | [AI provider](ai-provider/README.md) |
| `phone_access` | [Phone](phone/README.md) |
| `update_branch` | [Advanced](advanced/README.md) |

Only in `config.json`:

- **`approval_skip_checks`**: no longer changes anything (the review waits for no check). A card's check pills follow
  GitHub's own required checks instead: red when required, amber when not.
- **`repos[].me`**: the login for a repo on another host, when it is not yours there.
- **`auto_review.hours`**: where a config from before kept the working hours; it is still read, and those hours stay
  on.
