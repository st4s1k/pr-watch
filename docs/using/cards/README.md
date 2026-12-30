# Cards

Each open PR is a row in a band that says who has the next move; each band is one surface. Read it to know what
to do next without opening GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![PR reviews with each PR's row in its band, and the Review queue beside them](cards.png)

## The bands

From the top, each section lists its PRs newest first (and **In review** puts cards that need you first). Repos mix in each band.

Each section folds at its heading. Click the heading, with its caret, to close it. A folded section says how many PRs it holds. **In review** shows **N need you** in amber while any card inside needs you. Other sections show *"· nothing needs you"* or *"· no review yet"* while empty of needs. Each band stays as you left it across restarts.

The sections stand in this order on screen. PR Watch matches a teammate's PR in the order **Draft**, **Approved**, **Not reviewed**, **In review**, then **Review requested**:

- **Review requested**: GitHub asks you or your team for a review. An **Auto review** tag marks PRs queued for automatic review. Single-click selects a row; double-click or the row's **Detail** button opens its **Detail** pane.
- **In review**: a PR Watch review pass or a review by you exists. **Asks you**, **Stopped**, and **Ready to approve** cards need you. Other tags are **Reviewing**, **Queued**, **Asked again**, **New commits**, **Changes asked**, **All handled** (every finding is handled), and **Nothing found**. **Asked again** with nothing new since your review starts no review by itself. It waits for your **Review now**.
- **Approved**, folded at first: your last own review on GitHub (`DISMISSED` ignored) is an approval.
- **Draft**, folded at first: the PR is a draft on GitHub.
- **Not reviewed**, folded at first: you moved the PR there with **Move to Not reviewed**, or no rule and no review ask takes it.
- **Merged today**, last: PRs merged within the kept day.

A review pass that stops at a time limit or because its session closed is tried once more by itself. If the second try stops too, the card shows **Stopped** in red, **Resume**, and why each try stopped.

A review whose PR is merged or closed ends at the next check and is not tried again. If the PR is reopened, it is reviewed like any other.

Each row has one state tag at most on the right of its title line. **Reviewing** shows live steps, **What it did**, and **Stop**. **Ready to approve** shows **Approve**. **Stopped** shows **Resume** and both stop reasons. **Move to Not reviewed** sits beside **Review now** on open cards in **Review requested** and **In review**. The PR stays in **Not reviewed** until GitHub asks you again or you press **Review now**.

## The review's stages

No PR row draws them. They show in **Detail**, starting with review stages (**Queued**, **Review**, **Changes asked** or **Approved**, and **Merge**) and any running nine-step progress bar. A row of your own PRs shows its four steps (**Review**, **Fix**, **Push**, **Merge**) in **Detail** ([My PRs](../my-prs/README.md#a-card)). A part
fills once its step is done, green; the running step is blue, the rest grey.

In **Detail**, a PR in **Review requested** or **In review** leads with its review stages, verdict pill, action links, and open blockers. **Description**, **Reviewers**, **Settled**, and **Auto review** start folded until you expand them. A **Slack threads** fold also appears when linked Slack threads exist.

- The result line says how the last review ended: *"Approved · c75bcf5 · yesterday 11:17 · 3 min, 4 steps, 26 actions"*. Findings are amber, *"Nothing found"* and *"Approved"* green. Stopped passes show the **Stopped** tag and `Try N stopped` lines in **Detail**.
- A Comments-only PR says *"comments only"* here once with its rule on hover. With no review yet it reads *"Not reviewed yet · comments only"*.
- The row of links holds **Review now**, **Approve**, **Resume**, **Move to Not reviewed**, and **What it did ›**.

| Stage | Current | Done |
|---|---|---|
| **Next check** | none: the stages start once a check has seen the PR | *"seen 15:10"* |
| **Queue** | where it waits: *"2nd · 2 workers, both busy"*, *"starts next"*, *"starts at 08:00"* | *"waited 3 min"* |
| **Get code** | *"starting the reviewer"*, until its Lock step | the head it read |
| **Lock** to **Verdict** | the running step and what it does | done, or skipped with why |

## A card

- Line 1: a mark, the title, a green tick or red cross when checks pass or fail, one status pill, and a **Detail** button. An amber dot needs you,
  a blue one is being reviewed, a red diamond waits for the author to fix, a hollow ring waits.
- Line 2, grey: the repo, the number (a click opens the PR on GitHub), the author, how long ago it last moved ("48
  min"), and at most one blocker badge (**Conflict** or **CI failed**). Line counts and status notes sit on hover and in **Detail**. When a repo does not answer in time, the line ends with how old its cards are ("read 12 min ago").
- In **Detail**: open blockers first, plus folds for description, reviewers, settled history, auto-review, and linked Slack threads when present.

## Stages

![A teammate's PR you review: Stages, at Author's turn, with what is done, where it waits and what is left](cards-map.png)

- **Stages** sits in **Detail**, beside **What it did**, for every teammate's PR. It opens **Stages**, the same popup as on [My PRs](../my-prs/README.md#stages).
- The head says the repo, the number and the author. One line sums it up: *"3 done · now **Approved** since 11:37: the
  author merges · 1 to go"*.
- **Done** has each state once, with its count and its latest time (*"Reviewing now · 5 rounds"*). Each round is a
  grey line under it: when, review or recheck, and how it ended (*"reviewed"*, *"stopped"*, *"hung"* or *"dropped"*). **Now** is amber while it waits and blue while a review runs.
  **To go** is the way to merged. Tap a row for its when, who and why.
- The diagram shows the PR's full review states, from **Draft** through **Merged**.
- Now is always the card's band, with its owner and since when (*"Author's turn since yesterday 20:27 · the author"*). The history comes from the moves PR Watch keeps; a PR
  that PR Watch met late shows *"Kept from Oct 22"*.

## A merged PR

A PR that merged stays on the page for a day (**Merged PRs stay for**, in [Settings, General](../../configuration/general/README.md#merged-prs-stay-for)),
in **Merged today**, a foldable band at the end of **PR reviews** with a violet merge icon. Click its heading to fold or open the band. Each row shows the plain title newest first, and line two shows the repo and number link (which opens the PR on GitHub), `by <author>`, `merged by <merger>` when someone else merged it, and the time. Your own PRs show **you** as the author. For example, *"web #75 · by sam · merged by lena · 14:41"*. What merged before today folds
under *"2 more from yesterday"*. No Review now, no queue, no channel: a merged PR never starts a review and never
notifies. The same repos as the open cards; your own go to the same list instead, as the last part of My PRs, under a
thin line. Each list's buttons act on its own lines only.

A merged PR of yours with steps to check by hand gets an indented line under it, such as *"#89 · Left for you · 3 steps"*.
It opens a fold of tick boxes, one line each, in the order of the description. A tick is kept across a restart. With every
step ticked the line reads *"Checked by hand"* and the fold closes. A PR still open shows the same steps in its Detail,
under *"After the merge"*, with no tick boxes. PR Watch reads three forms in the description, a heading with *"by hand"*
and a list under it, a line starting *"By hand:"* with the list right under it, and a list item that says *"checked by
hand"* or *"check by hand"*. A step that the ticket's Local work step did is left out. Nothing is written to GitHub.

Each line ends in ×; pointing at it (or tabbing to it) shows Delete branch too:

- **×** takes it off this page at once and for good, also after a restart. Nothing changes on GitHub.
- **Delete branch**, red: asks first, *"Delete
  feature/export on GitHub?"*, Cancel focused. It deletes the branch on GitHub only; your local branch and the PR
  stay. Commits pushed to the branch after the merge are named in the question, and the button says so (*"Delete
  branch · 2 new commits"*). Done, its buttons say **branch deleted** instead; so does
  a branch deleted elsewhere. Not offered for a fork's branch, nor while an open PR
  is on it, based on it or opened from it (GitHub would close that PR): the button is greyed and its hover names
  that PR, and Delete asks GitHub again before it deletes. When commits were pushed since the last check, or
  while the question was open, the branch stays and PR Watch says so; the question names them once a check has read
  them. GitHub refusing (no
  right, a protected branch) is said in red under it and is one record in the Errors panel.

The list's heading:

- **Clear all** takes every line off this page at once, also after a restart; nothing changes on GitHub. Only a new
  merge shows in the list again.
- **Delete merged branches…**, when a line's branch can go: one question first, *"Delete 4 merged
  branches on GitHub?"*, Cancel focused. It lists each branch it deletes (and commits pushed after the merge) and
  each it keeps and why: *"Kept: feature/retry, an open PR is on it."*, or a fork's. Then it deletes them one after
  another, each as Delete branch does, and says how many went (and why one did not).

The check reads them: one GitHub search per check for the watched repos' PRs merged in that window, none when it is
Off.

## Its facts

Each fact is a few plain words in **Detail**. One with ↗ opens what GitHub opens for it.

- **A failing check**, named as on GitHub (**test**, **PR Size Labeler**). Every failing check is listed as a pill: required checks are red because they block merge, and non-required checks are amber. A click
  opens what GitHub's **Details** opens. Past 3: **+2 more**: a click shows them all, **Show less** folds them back.
  A short pass investigates each failing check GitHub requires and puts what failed, why and a suggested fix in the PR's triage note (a "Failing
  checks" section). On an open PR of yours, any failing GitHub Actions check has **Re-run**, required or optional and on drafts too. It runs that run's
  failed jobs again over GitHub's API, and the row says *"re-running · started 01:20"* until the check
  reports.
- **Stale main**, red: the repo's own Stale main check says the branch must take main's newest commits. The card
  says *"Author must update the branch"*. A click opens the PR's page, where GitHub's **Update branch**
  is; its hover is the check's words (*"main moved to 3d025ac: update this branch so the checks run on it"*). Never
  the check's own link: the workflow on main posts it, so it opens a run of main, nothing about this PR. It is the
  repo's workflow, not pr-watch's: pr-watch holds no PR, and reviews never wait for it, but a
  teammate's PR stays in **In review** with a **Changes asked** tag while it is red.
- **Changes asked**: a change request on GitHub; a click opens it.
- **Conflicts**, red: the branch conflicts with main.
- **Checks running**: its checks still run; a click opens them.
- **→ release** (the base branch's name): the PR goes into another branch than main.
- **Comments only** or **Not reviewed**: a rule in ⚙ Settings sets what a review may do on it; its reason on hover.

## Its buttons

A PR's buttons are blue links on one line in **Detail**, with no box around them. Its main
button comes first: **Review now**, **Queued**, **Go first**, **Approve** or **Stop**. **Export** and **End session** are
on the session's row in the **Sessions** panel.

- **Review now**, on every card no review runs on or waits for: a full review in the background now, also at a head reviewed before with nothing new since. Earlier comments keep their rules: a resolved thread is never raised again. It goes ahead of PRs that only came in, starts at once when a worker is free, and runs at any hour. Over the size or daily limit it does not start and says why on the card. A short look at a failing check or a conflict that waits is no review: the press replaces it. On a held **Not reviewed** PR, **Review now** brings it back into **In review**.
- **Queued**: the card waits for the review you asked for; the line under it says when it starts ("Review queued ·
  2nd · starts after api #209", or "Review starting…").
- **Go first**, on a card already queued while every worker of its queue is busy: sends it to the front of the
  [Review queue](../review-queue/README.md) and asks how: pause the review that started by itself and start this
  one, add a worker, or wait at the front (unless you kept an answer with Do this every time). With a worker free
  there is none: the check or a button press starts it at once. On your own PR it only moves the waiting pass ahead: a
  recheck stays a recheck.
- **Paused · goes on next**, on a card whose review you paused (or one paused for another): its session waits with
  its work, its lock stays on GitHub. **Go first** puts it first again (it asks how while every worker is busy);
  **Stop** ends it.
- **Approve**, on a card tagged **Ready to approve**: posts your approval at the head its review checked. A new push takes it away. The link says *Approving…* at once, dim, until the answer comes. A failure puts the link back and says why beside it.
- **Approve again**, on a card whose review left findings that stand and dropped your approval of that commit. An
  amber line says so: "Your approval of 2150000 was dropped by this review: its findings stand". It posts your
  approval at that commit, only when you press it. A new push takes it away, and so does an approval of yours there.
  A clean re-review on the same commit restores a dropped approval automatically.
- **Already there**, a tag on a finding of the review whose defect main has without the PR: it holds neither Ready to
  merge nor your approval. A defect the PR makes reachable or worse holds, even on a line the PR did not change.
- A card of your own PR lists every found finding in the **Review** part of the **Detail** pane. Each row has the
  severity mark, the title, and the file and line. The header and the Review step count them all. The Fix step counts
  only the ones that hold.
- **Open terminal**, while its review runs in the background: shows that Claude session's screen in
  the window. It opens **View only**; press **Allow input** to type into it and answer its questions.
- **Export**, on the session's row in **Sessions**: saves the session's whole history as one Markdown file in
  `<state_dir>/exports/` and shows it in Finder.
- **Stop**: ends the review pass now; its claim and lock come off.
- **End session**, on the session's row in **Sessions**, once the review is done (its session stays open for your
  questions): ends that session early. Nothing changes on GitHub.

Press **Open terminal** to watch a background review in **Sessions**, or run `bin/ticket-workflow attach <id>` from the app's `bin/` folder.
More: [Reviews → Background review sessions](../../reviews/README.md#background-review-sessions).

## In the new window

**PR reviews** on the left bar of the app window, or **View › Show PR reviews**, opens the **PR reviews** view. The single app process reads PR reviews in-process with no separate server when it comes on screen, every 10 seconds, and again after **Check now**.

- The header shows how many PRs of others are open. **Refresh PR reviews**, the round arrow at the right, reads again.
- The sections stand in the order above: **Review requested**, **In review**, **Approved**, **Draft**, **Not reviewed**, and **Merged today**. Empty sections are left out, except **Review requested**, which says *"Nobody asks you for a review right now"*. Each section sorts newest first, and **In review** puts cards that need you first.
- A section folds at its heading. The window keeps it as you left it across restarts. **In review** shows **N need you** while any card needs you. **Approved**, **Draft**, and **Not reviewed** start folded.
- Each PR is two lines. Line 1 holds the mark, the title, the checks mark, and any state tag pill at the right. Line 2 in grey holds the repo, `#N ↗`, author, age (amber after 3 h), and at most one **Conflict** or **CI failed** badge. Line count and status note sit on hover and in **Detail**. Titles that do not fit end in `"…"` and show in full on hover. If a repo was slow or failed to read, line 2 ends with how old its data is ("read 12 min ago").
- The mark says whose move it is. An amber dot needs you. A blue dot runs a review. A red diamond waits on a fix or a stopped review. A hollow ring waits.
- A running review says *"Reviewing"*. After 5 quiet minutes it says *"Reviewing · no update 6 min"* in amber. After 10 it says *"Lock stuck: no update for 12 min"* in red. A paused one says *"Paused · goes on next"* in amber.
- When PR Watch cannot reach GitHub, a red cover with **Retry** sits over the list, as on My PRs. The last rows stay underneath.
- Single-click on a row selects and tints it. Double-click or the row's **Detail** button shows its PR in the **Detail** panel on the right. Nothing opens under a row, also for a PR that needs you.
- **Detail** takes the place of the **Review queue** panel. The **Review queue** button on the right bar brings the queue back. With nothing picked, **Detail** says *"Pick a pull request in PR reviews"*.
- **Detail** shows the title, the repo and number link, the author, the size, and the row's tag. Under them come the review stages, action links, **Open blockers**, and any running session. **Description**, **Reviewers**, **Settled**, and **Auto review** sit below and start folded, followed by a **Slack threads** fold when linked threads exist.
- The pills are **Stale main**, **Changes asked**, **Conflicts**, each failing check, **Checks running**, the base branch, and the level. Past three checks, **+N more** shows all and **Show less** folds them back.
- The review line reads *"Approved · c75bcf5 · yesterday 11:17 · 3 min, 4 steps, 26 actions"*.
- **Approve** stands in the **Detail** of a **Ready to approve** PR. **Approve again** stands when a review dropped your prior approval. Both post your approval at that commit.
- A running review shows its actions and nine steps with a progress bar, **Pause**, **Stop**, and **Open terminal**.
- When a pass stops early on its own, PR Watch tries it once more automatically. When the second try stops too, the row gets a **Stopped** tag. **Detail** gets **Resume** and lines saying why each try stopped (`Try 1 stopped · ...`, `Try 2 stopped · ...`).
- **Move to Not reviewed** stands in the **Detail** of PRs in **Review requested** and **In review**. The PR stays in **Not reviewed** until GitHub asks you again or you press **Review now**. The link says *Moving…* until PR Watch answers.
- Each PR has its own **Auto review** switch in **Detail**. On a teammate's PR it sits inside the folded **Auto review** section. On your own PR it sits inside the folded **Automation** section under **Auto-fix** and **Auto-push**.
- A line under the switch names where its value comes from: *From the repo rule*, *From the team rule*, *From the author rule*, *From the Everyone rule* or *Set by you*.
- The switch follows the [rules](../../configuration/repos-and-rules/README.md#rules) until you set it. Then your setting stays. Off takes a waiting review out of the queue; a running one finishes.
- While the switch is off, **Review now** asks first. **Review once** runs one full review. **Review and turn Auto review on** also turns the switch on. **Cancel** starts nothing.
- While the switch is on, **Review now** starts a full review at once.
- Also in the window: **What it did**, **Stages** and **Merged today**. My PRs cards have **Review now** and **Go first** too.
