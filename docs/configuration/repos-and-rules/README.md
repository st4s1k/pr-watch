# Settings → Repos & rules

The repos you watch, what a review may do per repo or author, and team presets. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/repos`.

![Settings, Repos & rules](settings-repos-and-rules.png)

### Repos

The repos whose PRs you review. Add one by searching yours or typing `owner/name`; Save checks that `gh` can read
it. Each row has:

- **Auto review**: Claude reviews its PRs by itself. Off: that repo only notifies, also with automatic review on.
  Switching it off takes its PRs out of the queue at once; a running pass finishes.
- **⋯** opens its details:
  - **Short name**: on cards, tabs and notifications. Empty: the repo's name. A new name shows in its rules as you
    type, and Save writes it there too.
  - **Host**: only for a repo on another host than the one in General.
  - **Local folder**: only if you want its background reviews to run in your own clone. Nothing is written in it.
    Empty: a copy pr-watch keeps in its state folder.
  - **Auto-rebase check**: a command Auto-rebase runs in the rebased branch before it pushes (`make test`); if it
    fails, nothing is pushed. Empty: none. Set only on the Mac, never from the phone.
  - **Stop watching**: takes it off the list at the next Save; **Undo** brings it back.

Key `repos`, default `[]`. Each repo is `{repo, name, host?, folder?, auto_review?, auto_rebase?}`; `"auto_review": false` keeps
it notify-only; `"auto_rebase": {"check": "make test"}` is its Auto-rebase check (Auto-rebase itself is one switch for every repo, in
Reviews; an `"on"` there from an earlier version is ignored and dropped on the next Save). Also by hand: `me` for a repo on another host with another login. A `blocker` key (from the Stale-main
guard pr-watch had before) is ignored and dropped on the next Save. Your login and at least one repo are required.

### Team presets

A team's repos with their switches, and optionally its hours, check interval, Jira team, groups and rules: a quick
start for someone new on a team. **Apply a team preset…** (there only when presets exist) adds them; **Team
presets…** makes your own.

See [How team presets work](#how-team-presets-work) below.

### Rules

For PRs you may not approve, or authors whose PRs you do not review, e.g. another team's PRs in a shared repo. A
rule on a repo, an author (a login or a group) or both sets **what a review may do** (Full review, Comments only,
Not reviewed), the approval (auto approve, manual approve, or as above), the conflict suggestions (suggest
conflict fixes, no conflict fixes, or as above) and the failing checks' investigation (investigate failing checks, no
check investigation, or as above). The approval box shows only where a review can approve; the conflicts and checks
boxes not on Not reviewed. The most specific rule wins: repo and author, then author, then repo, then the settings in
[Reviews](../reviews/README.md); of two at the same level, the lower one. A login in two groups whose rules clash
is named under the rules.

Key `rules`, default `[]`. Each rule is `{repo?, author? or group?, review_level?, auto_approve?, suggest_conflicts?, investigate_checks?}`; `repo` is its
short name (an `owner/name` written by hand stays as written). An approval on a Comments only or Not reviewed rule is
dropped on Save. A rule keeps its repo when you rename the repo; a rule on a repo you no longer watch reads, for
example, "web (no longer watched)" in red and applies to no PR until you pick another repo or remove the rule.

Making one: **Add rule**, pick the repo (or Any repo), type a login or a group (empty: anyone), pick the level.
The Save bar counts the change. Each rule is checked as you type: one that names nobody or sets nothing, or a login
GitHub would not take, says so under its own row, with the box to fix in red; a rule left blank is dropped on Save.

![Settings, a rule being made](settings-new-rule.png)

### Groups

A name for a list of authors, used in any rule, e.g. the members of another team. Add logins with **+**, take one
out with ×. A group with no login, or a name with a comma or starting with @, says so under its own row.

Key `groups`, default `{}`. Each group is `{name: [logins]}`.

## How team presets work

**Where they live:**

- The built-in ones are in `presets/default-presets.json`: one per team, each repo with the evidence that it is the
  team's (CODEOWNERS, the Jira Team field of the tickets in its PRs). The file's `_help` describes the format.
- Your own are in `<state_dir>/presets.json` (`~/.pr-watch/presets.json`; the app:
  `~/Library/Application Support/PR Watch/state/presets.json`), in the same format. Each preset names its host; the
  evidence is optional.
- An update never touches your file (the app's swaps only the app), and `./uninstall.sh` keeps it unless `--purge`,
  as **Uninstall PR Watch…** does with **Keep my settings** ticked. The app's **Import its settings** keeps the
  checkout's state folder, so its presets come along.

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
