# Settings → Repos & rules

The repos you watch, the ones reviews read for decisions and contracts, what a review may do per repo or author, and
team presets. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **Repos & rules**.

![Settings, Repos & rules](settings-repos-and-rules.png)

### Repos

The repos whose PRs you review. Add one by searching yours or typing `owner/name` (or `host/owner/name` for another GitHub host). When you are signed in to that host, PR Watch checks that your token can read it. For an unsigned-in GitHub host, PR Watch saves the repo with a sign-in note. A search that finds nothing says so. Type `owner/name` or `host/owner/name` in full and press **Add**. Each row has:

- **Auto review**: Claude reviews others' PRs in that repo by itself. Off: others' PRs only notify, also with automatic review on,
  but for the authors a more specific rule gives a review level (see [Rules](#rules): the checkbox is a built-in rule).
  Your own PRs still get automatic private reviews.
  Unticking it takes the PRs it decides out of the queue at once; a running pass finishes.
- **Details**, a link on the row, opens its details:
  - **Short name**: on cards, tabs and notifications. Empty: the repo's name. A new name is written in its rules too.
  - **Host**: only for a repo on another host than the one in GitHub.
  - **Local folder**: only if you want its background reviews to run in your own clone. Nothing is written in it.
    Empty: a copy pr-watch keeps in its state folder.
    On a Mac, a clone in Documents, Desktop or Downloads makes macOS ask for access in the name of `pr-watch-session`, the
    program each session runs in; a yes given to PR Watch does not cover it.
  - **Auto-rebase check**: a command Auto-rebase runs in the rebased branch before it pushes (`make test`); if it
    fails, nothing is pushed. Empty: none.
  - **Environments**: one a line, `name | GitOps repo | file | pattern`, where the merged PRs of that repo are deployed.
    The pattern is a regular expression with exactly one capture: the deployed tag or commit in that file. PR Watch
    reads each file on GitHub at every check, while a merged PR of yours of that repo is on the page, and compares
    its merge commit with the revision. Your merged PR then reads `dev ✓` (deployed), `dev ·` (an older revision runs)
    or `dev ?` (not readable; hover for the reason), in the order of the lines. Empty: no marks, no reads. A line
    that does not parse is refused with its number.
  - **Stop watching <name>**: the red button under the fields. It asks first, with **Stop watching for good**, and takes the repo off the
    list at once.

Key `repos`, default `[]`. Each repo is `{repo, name, host?, folder?, auto_review?, auto_rebase?, environments?}`; `"auto_review": false` keeps
others' PRs notify-only while your own PRs still get automatic private reviews; `"environments": [{"name": "dev", "repo": "team-rocket/deploys", "file": "launch-api/dev.yaml", "pattern": "tag: *\"?([\\w.-]+)"}]` names where its merged PRs are deployed (a GitOps repo on the same host); `"auto_rebase": {"check": "make test"}` is its Auto-rebase check (Auto-rebase itself is **Auto-rebase**, one checkbox in
Settings › **My PRs**; an `"on"` there from an earlier version is ignored and dropped at the next save). Also by hand: `me` for a repo on another host with another login. A `blocker` key (from the Stale-main
guard pr-watch had before) is ignored and dropped at the next save. At least one repo is required.

### Reference repos

Right after Repos: the repos, folders and Confluence pages the review skills read for decisions and contracts, e.g. an architecture
repo or a shared library. Each reference is one row with its name, its last fetch ("fetched 5 min ago · main at
abc1234") and **×**. **×** removes it and saves at once; **Undo last save** puts it back.

**Pick from GitHub…** lists your GitHub repos, with a Filter. A pick saves that repo's clone folder on this Mac. A repo
that is already a reference shows "listed". A repo with no clone shows "no clone at ~/Workspace/<name>". You cannot
pick either. The field under the list takes any folder path (such as a docs folder or a repo cloned elsewhere) or a
Confluence page URL (`/wiki/...`), read with your Jira login; press **Add**.

Git folders are read at their latest main, fetched just before each pass, never from the files in the folder: your
files and branches there are never changed. **Fetch now** fetches them all. A failed fetch does not stop a review; it
shows "<error> · reading <branch> at <sha>" (and "reading …" in review notes).

A folder with no git is read as it is on disk, so your own edits count, and shows "docs 3fa91c2": the short hash of
its files (hidden files and folders left out). Settings refuses a folder inside a git repo, and one it cannot read,
when it saves.

Key `reference_repos`, default `[]`.

### Team presets

Under the **Groups & presets** sub-tab of **Repos & rules** (alongside **Groups**). A team's repos with their switches, and optionally its hours, check interval, Jira team, groups and rules: a quick
start for someone new on a team. **Team presets** lists the presets you added, each with
**Use**, **Edit**, **Duplicate** and **Remove** at its right, and **+ Add preset** and **+ Add from your config** under
the list. PR Watch ships no preset. **Use** saves at once. **Undo last save** puts it back.

See [How team presets work](#how-team-presets-work) below.

### Rules

For PRs you may not approve, or authors whose PRs you do not review, e.g. another team's PRs in a shared repo. A
rule on a repo, an author (a login or a group) or both answers one question, **how these PRs are reviewed**:

| Answer | What happens |
|---|---|
| Full review | PR Watch starts a review by itself: comments, the short lock while it reviews, and its verdict. |
| Comments only | The same, but it leaves only comments: never an approval or a change request. |
| Only when you ask | No review starts by itself; Review now runs a full one. With the checkbox off it runs at the level the checkbox gives when on, so Comments only stays Comments only. |
| Not reviewed | No review by itself; Review now runs Comments only (no approval, no change request). The PR shows folded under Not reviewed. Turning the checkbox off changes nothing here. |

A rule may also set the approval (auto or manual), the conflict suggestions (on or off) and the failing checks'
investigation (on or off).

**The most specific rule wins.** The rules sit in four groups, the most specific on top:

| Group | Holds | Wins over |
|---|---|---|
| Repo + author | a rule on a repo and a login, then on a repo and a group | everything below |
| Authors | a rule on a login, then on a group | Each repo and Everyone |
| Each repo | a rule on a repo, then each repo's Auto review checkbox, last | Everyone |
| Everyone | one line: the Auto review checkbox and the settings in [Reviews](../reviews/README.md) | nothing: the fallback |

A login's rule beats a group's, wherever it sits. Within one kind the higher rule wins: move it with its **Up** and **Down** buttons. A rule never moves into another
group. To
make a rule more or less specific, change its repo or its author: it moves to its group by itself, at the top.

**The rules are a table**, with the columns **Repo**, **Author**, **Review**, **Approval**, **Conflicts** and
**Checks**; each cell is a dropdown. A grey value is the default: it comes from the rules below; press it to set it.
The approval shows only where a review can approve. × removes a rule; **+ Add rule** adds a row marked **New** until a
pick saves it. In a narrow window a rule takes two lines, so its Up, Down and × stay in view.

**The checkboxes are the defaults: the lowest rows of their kind.** They show as read-only tables that cannot be removed
or moved, in the same columns as the rules. Each repo's row under Each repo lists **Repo**, **Auto review**, **Review**
and **From**. The **Everyone** row lists **Repo** (any repo), **Author** (anyone), **Review**, **Approval**,
**Conflicts**, **Checks** and **From**. Change them in Settings › **Reviews** and **Repos**. Every rule you write wins over them:
with platform's Auto review off, a rule on platform with Full review still reviews its PRs by themselves;
with it on, a rule on platform with Not reviewed stops them. Built-in rows carry no amber warning when a rule above
wins over them. While Auto review is off, the repos' checkboxes are greyed
and every PR no rule answers is reviewed only when you ask. To stop every review, use Shut down or Manual.

**A PR's own setting beats every rule.** Each PR has an **Auto review** switch in **Detail** ([Cards](../../using/cards/README.md#in-the-new-window)).
Until you set it, it follows the rules above. Once set, it stays, also with Auto review off. Shut down and Manual
still stop every review. On your own PR the value before you set it is that of private review.

**A check reads the rules as you edit them**, and says what it finds on each, in amber:

- **Never applies**: more specific or higher rules decide every PR it matches, or it matches no PR (its repo is not
  watched, its group has no members).
- **Disagrees with … for …: the higher wins**: two rules of the same kind overlap (a person in two groups, two rules
  on one repo) and give different values.
- **Changes nothing**: it gives what the rules below give anyway.

Plain grey on a rule: "wins over 2"; its hover names the rules it overrides and for whom.

**Effective settings**, under the rules: what each PR gets, repos down and authors across (each group with rules, a
login named in a rule or in two such groups, and anyone else). Full review is green, Comments only blue; grey are Not
reviewed and Only when you ask. Pointing at a cell, or focusing it, names the rule that
decided it and why it won. It follows your edits.

Key `rules`, default `[]`. Each rule is `{repo?, author? or group?, review_level?, auto_approve?, suggest_conflicts?,
investigate_checks?}`; `repo` is its short name (an `owner/name` written by hand stays as written). Of two rules of
the same kind, the later in `config.json` wins: the list shows it higher. An approval on a Comments only or Not
reviewed rule is dropped at the next save. A rule keeps its repo when you rename the repo. A rule on a repo you no longer watch shows the repo name with an amber **never applies** tag (hover says "Never applies: `<repo>` is not watched.") and applies to no PR until you pick another repo or remove it.
Each rule is checked as you type: one that names nobody or sets nothing, or a login GitHub would not take, says so
under its own row, with the word to fix in red; a rule left blank is dropped at the next save.

![Settings, a rule being made](settings-new-rule.png)

### Groups

A name for a list of GitHub logins. A rule takes it as its author, and
[Ask for reviewers](../my-prs/README.md#ask-for-reviewers) asks its logins. One line per group: its name, its
members, the repos it is asked for, **Default** on the default group, **Edit** and a red **Remove** (it drops the whole
group). **Remove** asks first. **+ Add group** adds one. A group with no login, or a name with a comma or starting with
@, says so under its own line.

**Edit** opens the group:

- Type a login in **+ add a GitHub login** and press Enter. **×** takes one out.
- **+ add a repo** names a repo this group is asked for. Each repo is in one group only. **×** takes it out.
- **Default group** makes it the group for every repo that names none.

**Save group** saves it and **Cancel** drops the change. If you open another group first, PR Watch asks under the
open one. **Discard them** drops your changes and opens the other. **Cancel** there keeps your changes.

Key `groups`, default `{}`. Each group is `{name: [logins]}`. A repo names its group in `reviewer_group`, and
`default_reviewer_group` names the default.

## How team presets work

**Where they live:** only in `<state_dir>/presets.json` (`~/.pr-watch/presets.json`). PR Watch ships no preset, so
there are none until you add one. Each preset names its host; the evidence of a repo is optional. For example:

```json
{
  "presets": [
    {
      "title": "Team Alpha",
      "host": "git.acme-corp.example",
      "jira_team": "Team Alpha",
      "check_interval": 120,
      "repos": [
        {"repo": "acme-org/api", "name": "api", "auto_review": true},
        {"repo": "acme-org/web", "name": "web", "auto_review": true}
      ]
    }
  ]
}
```

- An update never touches your file because it replaces only the app. **Uninstall PR Watch…** keeps it when **Keep my settings** is ticked.

**Use** on a preset in ⚙ Settings › **Repos & rules** › **Groups & presets** adds its repos, sets their switches and fills its hours and
interval.

- It saves only the preset's merge, and is checked with GitHub first.

**Your own:** ⚙ Settings › **Repos & rules** › **Groups & presets** lists the ones you added.

- **+ Add preset** starts an empty one. **+ Add from your config** fills it with the repos you watch and their switches,
  your hours, interval and Jira team.
- **Edit** changes one of yours: its title, host, Jira team, hours, interval, and its repos with their switches and
  evidence. It is checked like Settings; no other preset may have its title.
- **Duplicate** makes a new one from one of yours. **Remove** takes it away for good, after asking.
- If you open another preset before you save, PR Watch asks first, as it does for a group.
- Each change is saved at once. A preset another tab changed or deleted since you opened it is not saved over without
  asking.

**Applying adds; it never removes.** A repo you watch that the preset does not list stays. **Use** saves at once with a
one-line summary of added or changed repos and settings, with no preview listing kept repos. A preset's Jira team fills yours only when it is empty.

**When there are none, or one is wrong:**

- **Team presets** is there even with none.
- Your file that is wrong: **Team presets** says so, and your next change there keeps it as
  `presets.json.broken` and starts a new one.
