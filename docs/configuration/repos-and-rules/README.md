# Settings → Repos & rules

The repos you watch, the ones reviews read for decisions and contracts, what a review may do per repo or author, and
team presets. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/repos`.

![Settings, Repos & rules](settings-repos-and-rules.png)

### Repos

The repos whose PRs you review. Add one by searching yours or typing `owner/name`; Save checks that `gh` can read
it. A search that finds nothing says so. Type `owner/name` in full and press **Add**. Each row has:

- **Auto review**: Claude reviews its PRs by itself. Off: that repo only notifies, also with automatic review on,
  but for the authors a more specific rule gives a review level (see [Rules](#rules): the switch is a built-in rule).
  Switching it off takes the PRs it decides out of the queue at once; a running pass finishes.
- **Click the row** (anywhere but the switch) to open its details:
  - **Short name**: on cards, tabs and notifications. Empty: the repo's name. A new name shows in its rules as you
    type, and Save writes it there too.
  - **Host**: only for a repo on another host than the one in GitHub.
  - **Local folder**: only if you want its background reviews to run in your own clone. Nothing is written in it.
    Empty: a copy pr-watch keeps in its state folder.
  - **Auto-rebase check**: a command Auto-rebase runs in the rebased branch before it pushes (`make test`); if it
    fails, nothing is pushed. Empty: none. Set only on the Mac, never from the phone.
  - **Stop watching <name>**: the red button under the fields. It asks nothing and takes the repo off the list at the next
    Save; **Undo** brings it back.

Key `repos`, default `[]`. Each repo is `{repo, name, host?, folder?, auto_review?, auto_rebase?}`; `"auto_review": false` keeps
it notify-only; `"auto_rebase": {"check": "make test"}` is its Auto-rebase check (Auto-rebase itself is **Auto-rebase**, one switch in
Settings › Automation; an `"on"` there from an earlier version is ignored and dropped on the next Save). Also by hand: `me` for a repo on another host with another login. A `blocker` key (from the Stale-main
guard pr-watch had before) is ignored and dropped on the next Save. Your login and at least one repo are required.

### Reference repos

Last on the page, in the Advanced fold after Groups: local git folders the review skills read for decisions and contracts, e.g. an architecture repo or a shared
library, one per line. They are read at their latest main, fetched just before each pass, never from the files in
the folder: your files and branches there are never changed. Each one shows its last fetch ("fetched 5 min ago ·
main at abc1234") with **Fetch now**. A failed fetch does not stop a review; it says "as of" the last good one.

A folder with no git is read as it is on disk, so your own edits count, and shows "docs 3fa91c2": the short hash of
its files (hidden files and folders left out). Settings refuses a folder inside a git repo, and one it cannot read,
when you save.

Key `reference_repos`, default `[]`.

### Team presets

A team's repos with their switches, and optionally its hours, check interval, Jira team, groups and rules: a quick
start for someone new on a team. It comes right after Repos. **Team presets** lists each preset with **Use**, **Edit**
(your own), **Duplicate**, **Hide** or **Delete**, plus **New preset**, **New from your config** and **Restore
built-ins**. **Use** saves at once. **Undo last save** puts it back.

See [How team presets work](#how-team-presets-work) below.

### Rules

For PRs you may not approve, or authors whose PRs you do not review, e.g. another team's PRs in a shared repo. A
rule on a repo, an author (a login or a group) or both answers one question, **how these PRs are reviewed**:

| Answer | What happens |
|---|---|
| Full review | PR Watch starts a review by itself: comments, the short lock while it reviews, and its verdict. |
| Comments only | The same, but it leaves only comments: never an approval or a change request. |
| Only when you ask | No review starts by itself; Review now runs a full one. Under a switch off it runs at the level the switch gives when on, so Comments only stays Comments only. |
| Not reviewed | No review by itself; Review now runs Comments only (no approval, no change request). The PR shows folded under Not reviewed. A switch off changes nothing here. |

A rule may also set the approval (auto or manual), the conflict suggestions (on or off) and the failing checks'
investigation (on or off).

**The most specific rule wins.** The rules sit in four groups, the most specific on top:

| Group | Holds | Wins over |
|---|---|---|
| Repo + author | a rule on a repo and a login, then on a repo and a group | everything below |
| Authors | a rule on a login, then on a group | Each repo and Everyone |
| Each repo | a rule on a repo, then each repo's Auto review switch, last | Everyone |
| Everyone | one line: the Automatic review switch and the settings in [Reviews](../reviews/README.md) | nothing: the fallback |

A login's rule beats a group's, wherever it sits. Within one kind the higher rule wins: drag it by its grip (or Alt+↑
and Alt+↓ on the grip). A rule never moves into another group; a drop there is refused, in red, with the reason. To
make a rule more or less specific, change its repo or its author: it moves to its group by itself, at the top.

**Each rule reads as a sentence**, its words are its dropdowns: "In auth, PRs by dotnet get Comments only · conflicts
default (on)". A setting the rule leaves alone reads "default (…)", muted, with the value the rules below give; its
hover says where that comes from. The approval shows only where a review can approve; Not reviewed reads "… are Not
reviewed" and sets nothing more; Only when you ask reads "… are reviewed only when you ask". × removes a rule; **+ Add rule** adds one under the list, where it waits until it
names a repo or an author.

**The switches are the defaults: the lowest line of their kind**, with a lock: they cannot be removed or dragged.
Each repo's Auto review is the last line of Each repo: on, "In platform, PRs get Comments only"; off, "In trading,
PRs are reviewed only when you ask". The Automatic review switch (in Automation) and What a review may do (in Reviews) are one line, the very
last of Everyone: by default "PRs get Comments only · …"; picking Only when you ask there turns the switch off.
Picking Full review there lets reviews approve every PR no rule above answers.
A locked line only shows what its switches give. Change a repo's line at its Auto review, and the last line in
Automation and Reviews. Every rule you write wins over them:
with platform's Auto review off, "In platform, PRs by anyone get Full review" still reviews its PRs by themselves;
with it on, "In platform, PRs by anyone are Not reviewed" stops them. A locked line that never decides says so in
amber: "the rule above wins for every platform PR". While Automatic review is off, the repos' switches are greyed
and every PR no rule answers is reviewed only when you ask. To stop every review, use Shut down or Manual.

**A check reads the rules as you edit them**, and says what it finds under each, in amber; it never blocks Save:

- **Never applies**: more specific or higher rules decide every PR it matches, or it matches no PR (its repo is not
  watched, its group has no members).
- **Disagrees with … for …: the higher wins**: two rules of the same kind overlap (a person in two groups, two rules
  on one repo) and give different values.
- **Changes nothing**: it gives what the rules below give anyway.

Plain grey under a rule: "wins over … for …", the rule it overrides and for whom.

**Effective settings**, under the rules: what each PR gets, repos down and authors across (each group with rules, a
login named in a rule or in two such groups, and anyone else). Full review is green, Comments only blue; grey are Not
reviewed and Only when you ask. Pointing at a cell, or focusing it, names the rule that
decided it and why it won. It follows your edits before you save.

Key `rules`, default `[]`. Each rule is `{repo?, author? or group?, review_level?, auto_approve?, suggest_conflicts?,
investigate_checks?}`; `repo` is its short name (an `owner/name` written by hand stays as written). Of two rules of
the same kind, the later in `config.json` wins: the list shows it higher. An approval on a Comments only or Not
reviewed rule is dropped on Save. A rule keeps its repo when you rename the repo; a rule on a repo you no longer watch
reads, for example, "web (no longer watched)" in red and applies to no PR until you pick another repo or remove it.
Each rule is checked as you type: one that names nobody or sets nothing, or a login GitHub would not take, says so
under its own row, with the word to fix in red; a rule left blank is dropped on Save.

![Settings, a rule being made](settings-new-rule.png)

### Groups

A name for a list of authors, used in any rule, e.g. the members of another team. One line per group: its name, its
members, **Edit** and a red **Remove** (it drops the whole group). Edit opens its list: type a login under it and press Enter (a paste with commas or spaces
adds several), × takes one out; **Done** closes it. **+ Add group** adds one. A group with no login, or a name with a
comma or starting with @, says so under its own line.

Key `groups`, default `{}`. Each group is `{name: [logins]}`.

## How team presets work

**Where they live:**

- The built-in ones are in `presets/default-presets.json`: one per team, each repo with the evidence that it is the
  team's (CODEOWNERS, the Jira Team field of the tickets in its PRs). The file's `_help` describes the format.
- Your own are in `<state_dir>/presets.json` (`~/.pr-watch/presets.json`), in the same format. Each preset names its host; the
  evidence is optional.
- An update never touches your file (the app's swaps only the app), and `prw uninstall --keep` keeps it,
  as **Uninstall PR Watch…** does with **Keep my settings** ticked.

**In the setup:** step 2's **Your team (optional)** box lists them, yours first.

- **Use it** ticks the team's repos in the list below, each tagged with the team's name (its evidence on hover), sets
  their switches and fills its hours and interval.
- A green line says what changed, with **Undo**. A second team adds on top of the first.
- You can still change every repo after; nothing is saved until **Start watching**.

**Later:** ⚙ Settings → **Team presets**, **Use** on a preset: the same changes.

- **Use** refuses with unsaved changes (*Save your changes first*) and saves only the preset's merge.
- It is checked with GitHub first.

**Your own:** ⚙ Settings → **Team presets** lists yours and the built-in ones (tagged "built-in").

- **New preset** starts an empty one. **New from your config** fills it with the repos you watch and their switches,
  your hours, interval and Jira team.
- **Edit** changes one of yours: its title, host, Jira team, hours, interval, and its repos with their switches and
  evidence. It is checked like Settings; no other preset may have its title.
- A built-in preset never changes. **Duplicate** makes one of yours from it. **Hide** (on a built-in) only hides it on this Mac, and
  **Restore built-ins** brings back every one you hid. **Delete** (on one of yours) removes it for good. Both ask first.
- Each change is saved at once. A preset another tab changed or deleted since you opened it is not saved over without
  asking.

**Applying adds; it never removes.** A repo you watch that the preset does not list stays, and the changes name it
("Not in this preset, kept"). A preset's Jira team fills yours only when it is empty.

**When there are none, or one is wrong:**

- Without any preset there is no **Your team** box. **Team presets** is always there.
- A built-in file that is wrong: step 2 of the setup and Settings say what is wrong with it.
- Your own file that is wrong: **Team presets** says so, and your next change there keeps it as
  `presets.json.broken` and starts a new one.
- Both also go to **Errors**.
