# Configuration

What ⚙ Settings is, how it saves, and one page per section with its picture and every field. Back to the
[README](../../README.md).

`config.json` lives in `~/.pr-watch`, with the state files. Settings writes it.
`config.example.json` shows the main keys, each with a `_help` line; each section's page lists the rest. Your team's real values live only in your copy; the example
is made up.

## The sections

Settings has 8 sections in PR Watch Plus (6 in base PR Watch, where **My PRs** and **Tickets** are hidden).

| Section | What it holds |
| --- | --- |
| [General](general/README.md) | Appearance (**Mode**, **Dark theme**, **Light theme**, **Reduce animations**, **Chat tabs**), [checking interval, working hours, notifications](checking/README.md), [updates](updates/README.md); logs, merged-PR retention and checkout-only `Update from branch` under **Advanced**. |
| **Accounts** | [GitHub](github/README.md) sign-in and access check, [Jira](jira/README.md) sign-in (Plus only), and read-only Slack sign-in (browser OAuth PKCE or pasted token) and watched channels. |
| [Repos & rules](repos-and-rules/README.md) | Sub-tabs **Repos** (with folded **Reference repos**), **Rules** (with folded **Effective settings**), and **Groups & presets**. |
| [Reviews](reviews/README.md) | Teammates' PR switches (**Auto review**, **Approve when clear**), review level and line/day caps; workers, timeouts, conflicts and checks under **Advanced**. |
| [My PRs](my-prs/README.md) *(Plus)* | Switches for your PRs (**Private review**, **Auto-fix**, **Auto-push**, **Auto-rebase**, **Auto-merge**) and merge method; workers, replies and conflicts under **Advanced**. |
| [Tickets](tickets/README.md) *(Plus)* | Everyday switches (**Plan by itself**, **Build by itself**, **Fully automatic**), folded **Jira moves**, **Open groups up to**; limits, skill and folder under **Advanced**. |
| [AI provider](ai-provider/README.md) | Sign-ins, provider choice, usage fallback, provider rules, and **Your instructions** *(Plus)* on top; folded **Model per kind** (6 review and chat rows in base PR Watch, all 13 in Plus) and **Skills & hooks** (**Ticket-workflow skill** is Plus only) underneath. |
| [Shortcuts](shortcuts/README.md) | Every action of the window and its key. |

Usage is not a section: it is a docked panel on the right rail (**Usage** button on the right rail or **View › Show Usage**, see [Usage](usage/README.md)).

![Settings](general/settings-general.png)

## Settings in the window

**Everything is editable in the window: the gear in the top bar** (also **Settings…** in the menu-bar panel).

- It is in sections, picked on the left. **Search settings** at the top finds a field by its name, subtitle or tooltip, including fields inside folded sections.
- Each row puts its name and optional `(i)` info tooltip on one line with its control on the right; the short subtitle sits under both.

**Saving:**

- Each change saves at once. There is no Save button.
- **Esc** in a field that saves by itself shows its saved value again. A second **Esc** closes Settings.
- A field that is saving says "Saving…". A value PR Watch refuses turns red with its rule under it.
- **Check GitHub access**, in **Accounts**, says what it read ("GitHub access is fine. 3 repos read.") or each problem.
- **An empty field means its default.** A key missing from `config.json` shows its default, and a field you empty goes back to it. Only the repos are required, because your login comes from the GitHub token in your system's password store (Keychain on macOS, Credential Manager on Windows, or `~/.pr-watch/tokens/`).
- **Undo last save**, at the end of each section, lists only what the last save changed and asks before putting `config.json.bak` back.
- Manual changes take effect directly on the next check, with no separate watcher reload.

**A `config.json` that does not read** (a typo by hand, or no right to read the file) does not take the window down. Its red banner says what is
wrong ("config.json does not parse: line 12: …") and that the last good settings are used until it reads again, with **Open
Settings** and a note that **Undo last save** is inside Settings when a backup exists; Errors has one critical record until then. Undo last save keeps the broken file as
`config.json.broken`; updates wait until it reads, and with auto-update on the top bar says so beside the new version.

The sidebar ends with **Uninstall PR Watch**, a red link. One press opens a dialog that says what it stops and
removes, with **Keep my settings** in it.

## The keys

A dot in a key is a key inside another: `auto_review.max_lines` is `"auto_review": {"max_lines": …}`. Times are
in seconds.

| Key | In section |
| --- | --- |
| `check_interval`, `working_hours`, `after_hours_interval`, `notifications`, `errors`, `auto_update`, `update_beta`, `update_show_whats_new`, `update_check_interval`, `merged_keep`, `keep_logs_days`, `update_branch` | [General](general/README.md) |
| `jira_site`, `jira_team` | **Accounts** ([Jira](jira/README.md)) |
| `slack` (`on`, `channels`, `interval`, `client_id`) | **Accounts** (Slack) |
| `repos`, `reference_repos`, `rules`, `groups` | [Repos & rules](repos-and-rules/README.md) |
| `auto_review` (teammates' switch, limits, workers), `auto_approve`, `review_level`, `suggest_conflicts`, `investigate_checks` | [Reviews](reviews/README.md) |
| `auto_review.mine`, `auto_review.at_once.mine`, `auto_fix`, `auto_push`, `auto_rebase`, `auto_merge`, `post_every_reply`, `ask_again`, `solve_conflicts`, `tickets.ask_reviewers` | [My PRs](my-prs/README.md) |
| `tickets`, `tickets_dir` | [Tickets](tickets/README.md) |
| `sessions`, `session_list`, `auto_review.models` | [AI provider](ai-provider/README.md) |

Only in `config.json`:

- **`approval_skip_checks`**: no longer changes anything (the review waits for no check). A card's check pills follow
  GitHub's own required checks instead: red when required, amber when not.
- **`repos[].me`**: the login for a repo on another host, when it is not yours there.
- **`auto_review.hours`**: where a config from before kept the working hours; it is still read, and those hours stay
  on.
