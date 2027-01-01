# My PRs

Review your own open PRs before your team sees them. Nothing here posts to GitHub. Back to [Using the dashboard](../README.md) · [README](../../../README.md).

![My PRs overview with a PR card opened to its Not ready fold and thread](my-prs.png)

## At a glance

| Control | What it does |
|---|---|
| Left bar **My PRs** | Opens your PRs. An amber count shows how many need you. |
| **Refresh My PRs** | Reloads your open PRs from GitHub. |
| **Rebase all behind** | Appears when two or more PRs are behind main. Rebases them one by one after you confirm. |
| Click, double-click, **Detail** | Fresh installs start with **Detail** closed and an icon-only right bar; saved layouts stay as left. Double-click or press **Detail** to open the **Detail** pane. |
| Settings › **My PRs** | Holds the global **Private review**, **Auto-fix**, **Auto-push**, **Auto-rebase**, and **Auto-merge** switches. |

## Grouped by ticket

PRs group under the first Jira ticket key found in their branch or title. Groups that need you appear first, marked **You:** in amber. Quiet groups read **Nothing for you now:**. PRs stacked across repos stay under one story group and show merge waits like `Waits for web #45 to merge`. PRs with no ticket key stay flat at the bottom. Started tickets with no PR yet live on **My tickets** with their plan and **Stop** or **Open terminal** controls.

![A started ticket on My tickets with its steps, plan, Stop, and Open terminal buttons](my-prs-tickets.png)

## A card

Each PR row shows its mark, title, repo link, size, age, and current state word. Required checks that are running show **Waits for check - test** with a hollow ring. Failing required checks show **Check failed - \<name\>** or **N checks failed** with a red dot. Open a card in **Detail** to see its compact horizontal four-stage strip with hover details and open **Not ready** items first. **Review** starts open when it has findings and folded when empty, while **Reviewers**, **Plan**, and **Automation** start folded. When a repo did not answer at the last check, the row ends with how old its cards are ("read 12 min ago").

| Mark and color | Meaning |
|---|---|
| Amber dot | Needs your call, approval, failing optional check, or open findings. |
| Red dot | Behind main, conflicts, stuck session, or a failing required check. |
| Blue dot | A private review or check runs now. |
| Hollow ring | Queued, **Waiting for gate** during a usage gate, waits on a base change, running required checks, or all clear (**All handled** or **Nothing found**). |

Point at any stage in the compact horizontal strip to see its full details.

| Stage | What its summary and hover details show |
|---|---|
| **Review** | Private review time and findings found, or live nine-step progress while running. |
| **Fix** | How many findings are settled, or which session owns the PR. |
| **Push** | Pushed commit hash, or what holds the push. |
| **Merge** | What still blocks merge, or when it merges. |

![A card showing the live progress line under the step strip while a session works](my-prs-live-line.png)

When **Not ready** reaches zero, the card turns green and reads **Ready to merge · all clear**. If something still holds the merge of an approved PR, such as a rule on GitHub, the card stays at **Not ready** and says what. When only a teammate approval remains, it reads **Ready for review** in blue with who was asked under **Reviewers**. PRs merged in the last day move to **Merged today** at the bottom. PRs with manual checks show **Left for you** tick boxes there ([a merged PR](../cards/README.md#a-merged-pr)).

<details>
<summary>Card controls, ready checks, failing checks, and stopped sessions</summary>

- **Seven ready checks.** A PR is ready when its latest commit passed private review, teammate comments are answered, and ticket criteria are met. Nothing may wait on people or another PR, block on a ticket question, fail checks, fall behind main, or wait for **Your call**.
- **Card switches and actions.** An opened card keeps **Auto-fix**, **Auto-push**, and **Auto review** inside the folded **Automation** section. Under the steps sit **Review now**, **Go first**, **Pause**, **Resume**, and **Stop**, alongside **Send all to my session** (across every open finding on the card), **Wait for someone**, **What it did**, **Stages**, and **Open terminal**.
- **Hovering the live line.** Point at the live action line under the steps to read the full action and open **Sessions** in view-only mode.

![Pointer hovering the live progress line under the step strip](my-prs-live-line-hover.png)

- **Failing checks.** PR Watch reruns a failing required check once per commit. If it fails again, PR Watch starts a check session to fix it, regardless of **Look into failing checks**. If that session cannot fix it, the card goes to **Your call** with **Try the fix again**.
- **Multi-commit warning.** If a PR has more than one commit, the **Behind main** or **Conflicts** row under **Not ready** warns you to fold them into one.
- **Paused or stopped work.** Stopping a fix, conflict, or check session moves the PR to **Stopped by you** and pauses **Auto-fix** until you press **Resume**. Settled items fold into **Settled** at the bottom of **Review**.
- **Failing network.** If GitHub is unreachable, a red cover with **Retry** sits over the list while stale rows stay visible underneath.

</details>

## Chat

PR, story, and subtask rows show their **Chat** and **Detail** buttons on hover, selection, or focus. Repo rows also have a chat icon, and opened cards put **Chat** first. Click **Ask ›** on any finding or comment row to open the chat with that row quoted. Your first message starts the session, and opening the panel starts nothing.

![A PR chat opened beside the card with a finding quoted in the message box](my-prs-chat.png)

Ask the chat in plain words to press card buttons like rebase or pause, or toggle **Auto-fix** and **Auto-push**. You can also ask it to edit PR metadata, draft a Jira comment, or propose a ticket.

<details>
<summary>Chat tabs, widgets, and Undo</summary>

- **Tabs and quick prompts.** Chats open as tabs on the right dock, with **+** for a clean session and **Clear this chat** to wipe the thread after you confirm. Quick chips send **Why is it stuck?** and **What is next?**.
- **Interactive widgets.** Plans appear with **Build it**. Ticket suggestions show **Open a ticket…**, **Chat about it**, and **Not needed**, and Jira drafts wait for **Post it**.
- **Safe Undo.** Switch flips, reviewer edits, base branch updates, and edits to PR Watch comments appear in the thread with **Undo**.
- **Copy and quote.** Hover or right-click any message or selected words to **Copy** or **Quote** them into your reply box.

</details>

## Stages

![Stages popup showing completed, current, and remaining PR states alongside the diagram](my-prs-map.png)

Press **Stages** on an opened card to inspect **Done**, **Now**, and **To go** beside the PR's state diagram. Green steps finished, amber waits on a person or GitHub, blue runs now, and grey steps remain.

## The private review

When automatic review and **Private review** are on, PR Watch reviews every new PR, draft, push, or edited description locally. It only reads GitHub and writes findings to your local workspace, with no lock, comment, or verdict on GitHub.

It checks every ticket acceptance criterion first and marks each met, partly met, missed, or out of scope. Then it checks logic, data safety, races, and security. After the first review, pushes get a focused recheck, and clean rebases carry existing findings over automatically.

<details>
<summary>Full review triggers, staleness, and session lifetime</summary>

- **Full review triggers.** Press **Review now** for a full review anytime, also when a shorter pass already waits. PR Watch also runs a full review automatically when a push changes 40 percent or more of the PR's lines or adds a merge commit.
- **Stale ticket or reference docs.** Editing the Jira ticket, adding a Jira comment, or changing an inspected reference file marks the review out of date. PR Watch then starts a recheck automatically.
- **What stays a finding.** Missed criteria, wrong logic, data loss, races, security bugs, and exact log or metric mismatches are critical. Inaccurate PR text is minor. Style and naming are not findings.
- **Session close.** Reviews with nothing left to answer close automatically, unless you open their terminal window. Open findings keep the review session available for questions.

</details>

## Your teammates' comments

Reviewer threads and substantive PR comments appear in the **Not ready** fold, ignoring bots and plain approvals. When the PR's **Auto-fix** switch is on, PR Watch sends each new comment once to your session.

If your session fixes a comment locally, the review checks the local diff and **Auto-push** commits and pushes the fix. Drafted replies show under the comment with **Post** so you control GitHub posts. They post after the push when **Post every reply** is on.

When a fixed collaborator comment settles or your PR merges, PR Watch saves reusable rules for that repo. Plan and build, Private review, and Fix load those rules on later runs. If a reviewer repeats a saved rule, Activity highlights the repeat in amber with **Undo**. Edit or remove learned rules in Settings › AI provider › **Your instructions**.

<details>
<summary>Comment states, replies, and thread resolution</summary>

- **Comment owners.** Resolved threads and replied comments clear from your open count. Change requests stay amber until the reviewer approves or dismisses them.
- **Fact-first answers.** Sessions answer teammate questions from the code and git history first, and escalate to **Your call** only when you need to decide.
- **Thread cleanup.** PR Watch never resolves GitHub review threads by itself. After fixes push, your session resolves fixed threads and explains any open disagreement.

</details>

## Findings reach your session by themselves, PR by PR

PR Watch routes open findings and teammate comments directly to one session per ticket and repo, with nothing to copy by hand.

| Mode | What happens |
|---|---|
| **Auto-fix** off | New PRs start here so you review findings first and mark **Not relevant** before using row-level **Send to my session**. |
| **Auto-fix** on | PR Watch sends open findings right away, settles fixes with the review, stages them locally, and stops before committing unless **Auto-push** is on. |
| **Fully automatic** | Tickets started from **My tickets** with **Fully automatic** turn both **Auto-fix** and **Auto-push** on for every PR they open. |

If you already have an interactive session open on the ticket, PR Watch picks it automatically. Otherwise, when **Auto-fix** is on, PR Watch starts its own isolated fix session in a dedicated worktree so your local checkout stays untouched.

<details>
<summary>Session claims, timeouts, and changes handed between sessions</summary>

- **Reminders and stuck clocks.** Every open item names its owner and start time. If a session stays silent for 10 minutes, PR Watch nudges it or starts its own fixer when **Auto-fix** is on. Past 20 minutes, the card turns red and sends a notification.
- **Prompt holds.** A session waiting on a permission prompt in its terminal pauses the timeout clock until you answer it.
- **Claude Code startup hook.** When **Show waiting PRs when you start Claude** is enabled, starting a Claude session on a branch shows its waiting findings right away.
- **Handed changes.** One ticket session can hand a requested change to a PR's fix session. It tracks under open items and holds **Auto-push** until staged and checked.

</details>

<a id="your-session-and-the-review-a-thread-under-each-finding"></a>
## How your session and the review settle findings

Your session and the private review discuss each finding in its thread until both agree on the fix. After three rounds without agreement, it moves to **Your call**.

When your session fixes items in your local worktree, the review inspects that local diff before anything is pushed and marks passing items **Fixed locally**. Once all open items are settled and staged, **Auto-push** folds them into one commit and force-pushes with lease. It then posts drafted replies and avoids triggering a duplicate review.

<details>
<summary>Debate rules, pre-push review, and Auto-push guards</summary>

- **Evidence wins.** Both sessions verify fixes against tests, edge cases, and reference repos. When a finding reaches **Your call**, pick either proposal directly in the box.
- **Protecting your local work.** **Auto-push** waits if your local branch has unpushed commits, uncommitted edits, or an active rebase, and never overwrites a push someone else made on GitHub.
- **Clean branch sync.** If your local folder sat cleanly at the old head when **Auto-push** pushed, PR Watch fast-forwards your local branch to match.
- **Diffs and long threads.** Attached diffs fold behind **Show** / **Hide**, and threads past 3 replies fold older replies.

</details>

## Auto-rebase

**Auto-rebase** in Settings › **My PRs** starts off by default because every rebase push reruns CI and may dismiss approvals.

| Situation | What happens |
|---|---|
| **Behind main** | Shows in red when main moves ahead of your branch. |
| **Base moved** | Shows in grey when a parent PR you stacked on moves with no conflicts. |
| **Conflicts** | Lists conflicting files in red. **Solve** appears in **Conflicts with main** on non-fork PRs and starts a conflict session. |
| **Rebase now** | Appears on a behind non-fork PR when no fix, push, conflict, or merge blocks it. It asks first, then rebases. |
| **Auto-rebase** on | Rebases behind PRs cleanly in an isolated worktree during working hours, pushes with lease, and carries the private review over if patches stayed identical. |

<details>
<summary>Stacked PRs, squash-merged parents, and rebase skips</summary>

- **Stacked PRs follow.** PR Watch rebases your PRs stacked on a PR in order after a rebase, fix, or conflict push, or at a later check. It leaves a stacked PR that your own Claude session holds to that session, and tells it that the base moved. It also leaves a stacked PR alone until its own work there ends, such as a session that fixes findings or solves a conflict, or its private review. After **Rebase now** on the parent, that stacked PR moves once its work ends, also with **Auto-rebase** off. A stacked PR in **Your call** waits there for your answer. When you rebase the middle one of three stacked PRs yourself, the top one moves without the old commits of the lowest. When a parent PR merges, PR Watch updates the stacked PR's base to main and moves only its own commits onto main.
- **Leftover files or skips.** Rebase skips if your local checkout has unpushed commits or unsaved edits, or if someone else pushed commits. It also skips if **Auto-rebase check** fails or conflicts stop it, and **Keep in a fix session** or **Set aside** clears leftover files.
- **Clean handoff.** PR Watch drops any broken rebase in its own clone automatically and notifies your active session after a rebase push so it knows to pull.

</details>

## Waits for someone

Use **Wait for someone** on an opened card when a PR or story is blocked outside GitHub, such as a Slack question. Held PRs turn amber, keep reviews running, and block **Merge** until you click **Clear**. Setting the wait on **you** turns it into **Your go**, with optional checklist lines whose PR states update live until you click **Mark met**.

Sessions can also tag a PR with **Merge after** a Jira ticket to show a deploy dependency without blocking merges. The line clears once Jira reaches Done or deployed.

## Merge

**Auto-merge** in Settings › **My PRs** starts off by default. When enabled, PR Watch merges one ready PR per repo per check during working hours, using your chosen merge method without admin bypass.

<details>
<summary>Merge waits, GitHub blocks, and retries</summary>

- **When Auto-merge is off.** Ready PRs show **Merge on GitHub** in **Merge**.
- **Why Merge waits.** The **Merge** step names the first blocker, such as draft status, open findings, teammate comments, **Waits for someone**, or another PR ordered first. It also waits on missing approvals, running checks, or behind main. The merge uses the same list as the card, so a PR merges only when the card names no blocker.
- **A new push needs a new approval.** An approval counts for the commit it was given on. It still counts after a rebase that changes nothing. After a push with new code the card says **waits for an approval of the new commit**.
- **A PR with no checks.** If other open PRs of the repo have checks, PR Watch waits up to 30 minutes for this PR's first one. The card names that time. In a repo without checks it does not wait.
- **Asked again.** If a code push dismisses an approval, PR Watch re-requests that reviewer once after their comments are answered.
- **GitHub blocks and retries.** Missing required checks or unknown repo rules stop **Auto-merge** with an amber message. If GitHub refuses a merge, PR Watch retries once at the next check and then offers **Try the merge again**. That press merges at once, also outside your working hours.

</details>

## History

Open the **History** fold at the bottom of **My PRs** to see merged and closed PRs grouped by active sprint, past sprints, and **No sprint**. While **History** stays open, PR Watch searches GitHub for your ended PRs once per check and keeps sprint links locally even after logs age out.
