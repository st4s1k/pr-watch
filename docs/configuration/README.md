# Configuration

What ⚙ Settings is, how it saves, and one page per section with its picture and every field. Back to the
[README](../../README.md).

`config.json` lives in `~/.pr-watch`, with the state files. The setup writes it.
`config.example.json` shows the main keys, each with a `_help` line; each section's page lists the rest. Your team's real values live only in your copy; the example
is made up.

## The sections

Each page shows its section and every field in the order it shows: what it gives and when you need it, then its
key in `config.json`, its default and its rule.

- [General](general/README.md): the title, the theme, how long a merged PR stays.
- [GitHub](github/README.md): your GitHub host and login, and a check that each repo can be read.
- [Checking](checking/README.md): how often it checks, the working hours, notifications.
- [Automation](automation/README.md): every step PR Watch takes by itself, in the order it happens, each with its
  switch.
- [Reviews](reviews/README.md): what a review may do, its limits, the model and effort per kind of review.
- [Usage](usage/README.md): your plan's numbers, PR Watch's share of them by kind, and the switch that reads them.
- [My PRs](my-prs/README.md): how Auto-merge merges your PRs.
- [Tickets](tickets/README.md): the Jira moves, the testing statuses, how many sessions work at once, and the skill
  your own session starts with.
- [Repos & rules](repos-and-rules/README.md): the repos you watch, reference repos, rules per repo or author, groups,
  team presets.
- [Jira](jira/README.md): the Jira site, your login and your team.
- [Updates](updates/README.md): automatic updates, What's new, how often it looks.
- [AI provider](ai-provider/README.md): the provider, provider rules, usage fallback, the review skills, waiting PRs, the ticket-workflow
  skill, your instructions, permission rules.
- [Phone](phone/README.md): open the dashboard on your phone, on the same Wi-Fi.
- [Advanced](advanced/README.md): the update branch.

![Settings](general/settings-general.png)

## Settings on the dashboard

**Everything is editable on the dashboard: ⚙ Settings** (also from the menu-bar panel).

- It is in sections, picked on the left; Advanced stands apart at the end. A typed field has a thin solid line and a
  pick a dotted one. Under the pointer either gets the faint wash the rows have, and its line stays grey. While you type,
  its line is thicker and in the theme's accent. A toggle is a checkbox with a thin grey line and a
  green tick. The row under the pointer gets a faint wash and a hand. A click on its label flips it. A box that turns
  other fields on (Read my plan's usage, Working hours, Resume) greys them while it is off. They are at half strength and
  take no click, and More under each still opens. The path of `config.json` ends every section.
  The search at the top finds a field by its name or help in every section; Escape clears it.
- Each field has one dim line of help under it; **More** shows the rest in place, where the docs say more.
- A link opens a section or a field: `#settings/reviews`, `#settings/check_interval`.
- **On a phone** (below 700 px): the list of sections, each with a line of what it holds; a tap opens one, with
  **‹ Settings** to go back.

**Saving:**

- **Save** shows only once something differs from what is saved. Enter in a field saves too. Settings stays open
  after it: the bar says "Saved at 14:05" and what applied, until the next change.
- The bar holds only what saves: **Undo last save** on the left, then the count of changes, **Discard** and **Save**.
- A section with unsaved changes has a dot (red: a problem there). The bar at the bottom stays in reach and says how
  many changes and where; **Discard** puts them back. Leaving Settings with changes asks Save, Discard or Keep
  editing.
- Each field is checked as you type, with the same rules Save uses (each section's page quotes them). A value out of
  range turns red with its rule under it, also one already wrong when Settings opens.
- So is each row of a list (a repo, a rule, a group). One mistake marks only its own field or row, and its red goes
  the moment it is fixed, with the section's red dot and the "Not saved" line at the top. What only Save can check
  (a repo's local folder, what `gh` reads) stays red on its own row until that row changes.
- A Save with a problem saves nothing: it opens the section of the first field to fix, with the cursor in it, and
  names them all at the top.
- Save also checks GitHub: every repo must be readable with `gh`, and `gh` must be logged in as your login.
  **Check GitHub access**, on the [GitHub](github/README.md) tab, does the same without saving. It says what it
  read ("3 repos and your login read: all good") or the first problem.
- Save still saves when GitHub does not answer, for example with no internet. Each repo row then says in grey
  "not checked, GitHub does not answer". A wrong login or a repo `gh` cannot read still refuses the save.
- **An empty field means its default.** A key missing from `config.json` shows its default, and a field you empty
  goes back to it (in grey). Only your login and the repos are required.
- It keeps the previous version as `config.json.bak`: **Undo last save** lists only what it would change back, each
  setting as Settings names it with its value now → the one it goes back to ("Checking · Check PRs every: 1 min →
  5 min", "Repos: + web, − auth"), and which save it undoes; it changes nothing until you press the red **Undo these
  changes**. Settings stays open, with the form showing what it put back. With nothing to undo it is greyed, and its
  hover says why.
- It reloads the watcher only when Manual is switched on or off.

**A `config.json` that does not read** (a typo by hand) does not take the dashboard down. Its red line says what is
wrong ("config.json does not parse: line 12: …") and that nothing is checked until it reads again, with **Open
Settings** and **Undo last save**; Errors has one critical record until then. Settings shows only that problem, no
form. A save over it keeps the broken file as `config.json.broken`; updates wait until it reads.

The sidebar ends with **Take the tour** (the menu of the tour's chapters), **Re-run setup**, a line, then
**Uninstall PR Watch** (on the Mac only), a red button in view. One press opens a dialog that says what it stops and
removes, with **Keep my settings** in it. On a phone they end the list of sections.

## The keys

A dot in a key is a key inside another: `auto_review.max_lines` is `"auto_review": {"max_lines": …}`. Times are
in seconds.

| Key | In section |
|---|---|
| `title`, `merged_keep` | [General](general/README.md) |
| `github_host`, `me` | [GitHub](github/README.md) |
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
