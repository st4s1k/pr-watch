# Reviews with Claude Code or Antigravity

PR Watch can review PRs in the background using Claude Code or Antigravity. Pick your provider in Settings › **AI provider**. Back to the [README](../../README.md).

Open Settings › **AI provider** › **Skills & hooks** to enable review skills, the waiting-PRs hook, and permission rules. **Welcome** covers only git, GitHub, AI provider sign-in, watched repos, and Jira.

## The skills

Bundled `prw-*` skills read your `config.json`, so nothing personal lives in them. Write your team rules in a plain-name skill that loads the `prw-` one. PR Watch never overwrites your plain-name skill.

| Skill | What it does |
|---|---|
| `prw-pr-review` | Reviews one PR, reads the ticket and code, comments problems, and posts a verdict. |
| `prw-jira-ticket` | Downloads a ticket and its parent into `tickets_dir`, and keeps `WORK.md` current. |
| `prw-tests` | Holds the test rules, such as red first, small edits, and mocked parts. |
| `prw-verify-changes` | Runs the smallest build and test check once and reads the log instead of the exit code. |
| `prw-diagnose` | Guides root-cause checks with failing commands, ranked hypotheses, and regression tests. |
| `prw-writing-std` | Holds the plain-English rules and the writing checker for messages and docs. |
| `prw-write-ticket` | Drafts a Jira ticket in a standard layout and creates or updates it on your word. |
| `prw-check-reference` | Answers questions from reference repos at latest main with commit links. |
| `prw-pr-fix` | Runs Auto-fix sessions that fix findings with tests and stage one commit for push. |
| `prw-pr-implement` | Plans ticket criteria, asks when unsure, builds the change, and opens a PR. |

Set up skills, hooks, and rules in Settings › **AI provider** › **Skills & hooks**.

- **Review skills** installs editable skills for your AI session.
- **Show waiting PRs when you start Claude** lists waiting PRs when a session starts in a watched repo.
- **Permission rules** › **Add them for me** writes Claude Code permission rules with this install's paths.

<details>
<summary>Local skill copies, merges, and guard hook limits</summary>

- **Local skill folder.** Turning on **Review skills** puts a copy of each skill in `<state_dir>/skills/`, linked from `~/.claude/skills/`. Plain-name folders (`pr-review`, `write-ticket`, `ticket-workflow`) are never touched.
- **Session-only skills.** PR Watch links `prw-chat-widgets`, `prw-local-work`, `prw-pr-check`, `prw-pr-conflict`, `prw-pr-fix`, `prw-pr-implement`, and `prw-session-watch` into `<state>/session-skills/skills/` for its own sessions. PR Watch also links any bundled skill missing from `~/.claude/skills/` into `<state>/session-skills/skills/` when a review starts.
- **Merging edits.** On each update, PR Watch merges your skill edits against `<state_dir>/skills-base/`. Unedited files take the release copy, and clean merges write automatically.
- **Clashes and backups.** If both changed the same lines, your copy stays active and the release copy saves as `<file>.new` with an **Errors** notice. Settings › AI provider › **How it works** notes edited skills.
- **Guard hook limits.** A guard hook judges each command by its effect, blocking merges, pushes, external writes, and Jira edits. It allows chained reads, own-folder writes, safe deletes, repo builds, and fixed `ticket-workflow` actions, and logs refused steps as info in **Errors**.

</details>

### The list of waiting PRs in your sessions

Turn on **Show waiting PRs when you start Claude** in Settings › **AI provider** › **Skills & hooks** to add the hook to `~/.claude/settings.json`. It backs up the old file to `<state_dir>/backups/` first.

The hook runs when your session starts and on each prompt, only inside a clone or worktree of a watched repo. On your own PR branch with **Auto-fix** on, it lists open findings once per review and links that session as the PR's owner. It never writes files into your repo. See [My PRs](../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr) and [Stages](../using/cards/README.md#stages).

## Background review sessions

With automatic review on, PR Watch starts one background session per PR in its own host process. Sessions survive dashboard restarts, and you can watch them in **Sessions** with **Open terminal**.

| Area | How it works |
|---|---|
| **Queues** | Base PR Watch runs the **PR reviews** queue (`auto_review.at_once.prs`, 1 to 8, smallest PR first). PR Watch Plus adds the separate **My PRs** queue (`auto_review.at_once.mine`) for private reviews. |
| **Starvation limit** | A queued PR waiting 15 minutes (`max_wait`) moves to the front. **Review now** and **Go first** still go ahead. |
| **Author wait** | Passes wait `quiet_minutes` (5 by default, max 3x) while your comments are open and unanswered. Set `0` to skip waiting. |
| **Models** | Settings › AI provider › **Model per kind** sets model and effort per pass. Activity › **Models this week** tracks usage. |
| **Time limits** | Passes stop after 30 awake minutes (`session_minutes`) and stay open 30 minutes (`stay_open_minutes`) for questions. Private reviews *(PR Watch Plus)* close automatically once clear. |
| **Review now** | Runs a full review anytime on any PR, even at an already reviewed head, while keeping resolved threads settled. |
| **Stop vs End session** | **Stop** ends a running pass, drops its lock, and restores prior approval. **End session** in [Sessions](../using/activity/README.md#sessions) closes a finished idle session. |

<details>
<summary>Prerequisites, startup failures, network and limit pauses, sandbox rules, and Export</summary>

- **Prerequisites.** Background reviews require your selected AI provider and `prw-pr-review`, with **Review in the background** enabled.
- **Sign-in and startup.** If your AI provider (Claude Code or Antigravity) is not signed in, queued PRs wait and show one notice. After 30 seconds for Claude Code or 20 for Antigravity, PR Watch reports that the CLI did not answer without asking to sign in again.
- **Folder trust and failures.** If a new folder asks for trust, PR Watch answers it once per session start and restarts the session once if the prompt stays. Repo or PR start errors record once in **Errors** and recover automatically once a pass works.
- **Network pauses.** If GitHub or the AI provider drops, running passes pause with their lock kept. The card shows **Paused · goes on first**, logs say `waits for the network`, and the panel shows `paused: can't reach GitHub or the AI provider since <time>`. PR Watch resumes them with `continue` once reachable.
- **Plan limits.** When your plan hits its limit, running passes stop, remove their lock, wait until reset (or 1 hour), and log one **Errors** entry per reset. A session that plans, builds, fixes, solves a conflict or mends a failing check stays open instead and goes on by itself after the reset; its PR waits with it. When the limit names no reset, such as a spend limit, PR Watch tries twice, an hour apart.
- **Sandbox and permissions.** Background sessions run non-interactively with web search disabled, read `tickets_dir`, and write only inside their own job folder or scratchpad. They read code at `origin/main` in PR Watch's clone, require a reason per command, and log any refused step as info in **Errors**. Antigravity review sessions also run with `--sandbox` enabled.
- **Export.** Press **Export** in **Sessions** to save a session's log to `<state_dir>/exports/` as Markdown without using tokens.

</details>

<details>
<summary>Private review details (PR Watch Plus): rechecks, text-only edits, criteria, settle rounds, and decisions</summary>

- **Local only (PR Watch Plus).** Private reviews on **My PRs** never claim, lock, comment on, or approve on GitHub. Findings save to your local workspace only.
- **Rechecks.** After the first private review, pushes trigger a diff or range-diff recheck that skips settled findings. An edited ticket or a new Jira comment triggers a recheck of every criterion and the open findings, not of the whole PR. A changed reference file triggers a short pass on that change.
- **Text-only edits.** Editing only a PR's title or description triggers a short text pass instead of a full code review.
- **Criteria and settles.** Reviews score every acceptance criterion (`acs`) and settle findings with your session across up to three rounds before escalating to **Your call**.
- **Repo rules and decisions.** Reviews check saved repo rules and story decisions (`agree`, `doc lag`, or `against`). An `against` verdict asks the architect on the ticket.
- **Problem reports.** A private review that calls `pr-watch report` sends a one-line notice to the story's session.

</details>

### Conflict passes: a suggested resolution

When `main` moves, PR Watch tests each open PR with a trial merge in its own clone without touching your folders or spending tokens.

If **Suggest conflict fixes** is on in Settings › Reviews, PR Watch runs a short conflict pass after full reviews. It posts one PR comment per conflicting head and file set with each side's changes and a suggested fix, then deletes it once resolved. Your own PRs get a local conflict session instead of a GitHub comment.

### Failing-check passes: what failed, why, a suggested fix

When a required GitHub check fails on someone else's PR, PR Watch can check why. With **Look into failing checks** on, it runs one short pass per commit and check after full reviews. Optional checks are skipped.

The session reads the failing logs and code in PR Watch's clone. It posts one folded comment (**Failing checks**) with a verdict and fix, never suggesting splitting the PR or dropping the test. The comment stays until no failing required checks remain, and your own PRs skip this pass.

## Auto review: on, off, or limited

Control how much PR Watch reviews automatically from Settings and the Repos header.

| Setting | Effect |
|---|---|
| **Auto review** on Repos heading | Off, PR Watch only notifies you, with zero token cost. A [rule you wrote](../configuration/repos-and-rules/README.md#rules) or a PR's own **Auto review** switch still starts reviews. |
| **Auto review** per repo | Turns automatic review on or off for teammates' PRs in that repo. Turning it off still lets your own PRs get automatic private reviews. |
| Working hours (Settings › General) | Outside these hours, new passes wait until the window opens. |
| Auto review up to *N* lines (`auto_review.max_lines`) | Larger PRs skip automatic review and reject **Review now**. |
| Auto reviews per day (`auto_review.max_per_day`) | Extra passes wait until midnight and reject **Review now**. |

Events record plain PR event lines without a `review: auto` or `notify only` tag. On a repo's first check, open teammate PRs are held as `from the next push (repo just added)` without counting toward daily limits. Active passes show nine-step progress on the card.

<details>
<summary>Working hours, manual sessions, and review lock rules</summary>

- **Working hours.** Windows use 24-hour local time (default `08:00-19:00` when enabled) and support overnight ranges such as `22:00-06:00`. Outside hours, a slower `after_hours_interval` check runs if configured ([Configuration](../configuration/README.md#the-keys)).
- **Manual sessions.** Turning off **Review in the background** lets you run reviews manually. Cards show red if a lock stalls for 10 minutes.
- **No approval on stale or conflicting PRs.** PR Watch never approves or marks ready if a PR conflicts with `main` or fails **Stale main**. After the author updates cleanly, a short pass checks the rebase and approves.
- **Review lock and notes.** Others' PR descriptions are not reviewed unless code creates a merge risk. `pr-watch merge-after` marks merge order in amber without blocking, and title asks never post a change request.
- **GitHub lock comment.** Passes post a six-step progress comment while running, dismiss it when done, and hide older finished locks as outdated. A stopped review keeps its lock while its second try waits for a free worker. The lock comes off while the try waits for the usage reset, your working hours or the next day. It also comes off when the try has not started for 10 minutes because its start fails, or while its PR cannot be read.

</details>

## What a review may do, per repo and author

Set per-repo and per-author review permissions in Settings › **Repos & rules**.

| Setting | Effect |
|---|---|
| **Full review** | Posts comments, holds the reviewing lock, and posts a verdict. |
| **Comments only** (default) | Holds the reviewing lock while running, leaves comments and a summary, and never approves or requests changes. |
| **Only when you ask** | Skips automatic passes; **Review now** runs a full review. |
| **Not reviewed** | Skips automatic passes and notifications, folds under **Not reviewed**, and limits **Review now** to comments only. |
| **Approve when clear** / **Approval** (`auto` / `manual`) | Set globally with **Approve when clear** in Settings › **Reviews**, or per rule in the **Approval** column of Settings › **Repos & rules**. Manual (default) marks clean PRs **Ready to approve** with **Approve**. Auto approves clean PRs directly. |

<details>
<summary>Rule priority, groups, presets, Approve again, and Already there</summary>

- **Rule priority.** Most specific wins: repo + login, repo + group, login, group, repo, then global defaults. Higher rows win ties, and **Auto review** switches act as the lowest rules.
- **Groups and presets.** Author groups let one rule match a team ([Repos & rules](../configuration/repos-and-rules/README.md#rules)). Team presets add groups and rules without removing yours.
- **Approve and Approve again.** **Approve** signs off only at the reviewed head. If findings drop your prior approval, **Approve again** stays available until a clean re-review restores it automatically.
- **Already there findings.** Pre-existing defects on `main` are tagged **Already there** and never block approval or **Ready to merge**.

</details>

## Permission rules

Permission rules live in `permissions.allow` inside `~/.claude/settings.json` for `pr-watch` and `ticket-workflow`.

Press **Add them for me** in Settings › **AI provider** › **Skills & hooks** › **Permission rules** to add each rule once after backing up to `<state_dir>/backups/`. Invalid JSON files stay untouched and log in **Errors**. You can also select and copy the rule lines there.
