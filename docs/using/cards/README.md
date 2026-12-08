# Cards

Each open PR is a row in a band that says who has the next move; each band is one surface. Read it to know what
to do next without opening GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![PR reviews with each PR's row in its band, and the Review queue beside them](cards.png)

## The bands

From the top, each section lists its PRs newest first (and **In review** puts cards that need you first). Repos mix on **All**. On a repo tab, only that repo shows.

Each section folds at its heading. Click the heading or **Fold** at the right to close it. A folded section says how many PRs it holds. **In review** shows **N need you** in amber while any card inside needs you. Other sections show *"· nothing needs you"* or *"· no review yet"* while empty of needs. Each band stays as you left it across restarts.

A teammate's PR sits in the first section it matches:

- **Review requested**: GitHub asks you or your team for a review. An **Auto review** tag marks PRs queued for automatic review. Cards without it open by themselves.
- **In review**: a PR Watch review pass or a review by you exists. **Asks you**, **Stopped**, and **Ready to approve** cards need you and open by themselves. Other tags are **Reviewing**, **Queued**, **Asked again**, **New commits**, **Changes asked**, **All handled** (every finding is handled), and **Nothing found**.
- **Approved**, folded at first: your last own review on GitHub (`DISMISSED` ignored) is an approval.
- **Draft**, folded at first: the PR is a draft on GitHub.
- **Not reviewed**, folded at first: you moved the PR there with **Move to Not reviewed**, or no rule and no review ask takes it.
- **Merged today**, last: PRs merged within the kept day.

A review pass that stops at a time limit or because its session closed is tried once more by itself. If the second try stops too, the card shows **Stopped** in red, **Resume**, and why each try stopped.

Each row has one state tag at most on the right of its title line. **Reviewing** shows live steps, **What it did**, and **Stop**. **Ready to approve** shows **Approve**. **Stopped** shows **Resume** and both stop reasons. **Move to Not reviewed** sits beside **Review now** on open cards in **Review requested** and **In review**. The PR stays in **Not reviewed** until GitHub asks you again or you press **Review now**.

## The review's stages

No PR row draws them. They show in **Reviewing now**, as one bar of four equal sections under the step written large
(**Get ready**: Next check, Queue, Get code; **Read**: Lock, Ticket, Code; **Find**: Find, Comments; **Finish**:
Verdict, Result), and on a row of your own PRs while its review runs ([My PRs](../my-prs/README.md#a-card)). A section
fills in proportion to its done steps, green; the running step is blue, the rest grey. Each section has one label, the
running one blue. The words of the stages below are on the card's line of facts, not under the bar.

An opened card in **Review requested** or **In review** is calm: one surface, its tags and pills, its result line, and one row of links.

- The result line says how the last review ended: *"Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions"*. Findings are amber, *"Nothing found"* and *"Approved"* green, and a stopped review is red, *"Stopped early"*.
- A Comments-only PR says *"comments only"* here once with its rule on hover. With no review yet it reads *"Not reviewed yet · comments only"*.
- The row of links holds **Review now**, **Approve**, **Resume**, **Move to Not reviewed**, and **What it did ›**.

| Stage | Current | Done |
|---|---|---|
| **Next check** | none: the stages start once a check has seen the PR | *"seen 15:10"* |
| **Queue** | where it waits: *"2nd · 2 workers, both busy"*, *"starts next"*, *"starts at 08:00"* | *"waited 3 min"* |
| **Get code** | *"cloning the repo"*, *"fetching 05cea1e"*, then *"starting the reviewer"*, until its Lock step | the head it read |
| **Review** | *"Find"*, its six steps listed under the bar | |
| **Result** | waits while the review runs; then its result joins the line under the row (above) | |

## A card

- Line 1: a mark, the title, and a green tick or a red cross when its checks passed or failed. An amber dot needs you,
  a blue one is being reviewed, a red diamond waits for the author to fix, a hollow ring waits. The ⋯ menu is at the
  right.
- Line 2, grey: the repo, the number (a click opens the PR on GitHub), the author, how long ago it last moved ("48
  min"), then the sentence that says why it is here ("James Okafor replied"), or "as of 14:01" when GitHub could not
  be read.
- Under them, in the card's body: the review's state ("review: auto", "review: next in the background") and its facts
  in plain words (below).

## Stages

![A teammate's PR you review: Stages, at Author's turn, with what is done, where it waits and what is left](cards-map.png)

- **Stages** sits at the right end of a teammate's PR row, on its second line, in every band. It opens **Stages**, the same popup as on [My PRs](../my-prs/README.md#stages). The address `#api/209/map` opens it too.
- The head says the repo, the number and the author. One line sums it up: *"3 done · now **Approved** since 11:37: the
  author merges · 1 to go"*.
- **Done** has each state once, with its count and its latest time (*"Reviewing now · 5 rounds"*). Each round is a
  grey line under it: when, review or recheck, and how it ended (*"reviewed"*, *"stopped"*, *"hung"* or *"dropped"*). **Now** is amber while it waits and blue while a review runs.
  **To go** is the way to merged. Tap a row for its when, who and why.
- The diagram draws the review pass as four boxes in a row: **Queued**, **Running**, **Paused** and **Ended**.
- Now is always the card's band, with its owner and since when (*"Author's turn since yesterday 20:27 · the author"*). The history comes from the moves prw keeps; a PR
  that PR Watch met late shows *"Kept from Oct 22"*.
- On a phone the list stands alone; **The diagram** opens under it.

## A merged PR

A PR that merged stays on the page for a day (**Merged PRs stay for**, in [Settings, General](../../configuration/general/README.md#merged-prs-stay-for)),
in **Merged today**, the list at the end of All (and of a repo's tab, its own): a band like the others, its merge
icon in GitHub's merged violet. One line each, newest first: the title (it opens the PR on GitHub), then *"web #75 ·
sam · 14:41"*: the repo in bold, its number, who merged it (**you** for you) and when. What merged before today folds
under *"2 more from yesterday"*. No Review now, no queue, no channel: a merged PR never starts a review and never
notifies. The same repos as the open cards; your own go to the same list instead, as the last part of My PRs, under a
thin line. Each list's buttons act on its own lines only.

A merged PR of yours whose description holds steps to check by hand gets a second line, *"Left for you · 3 steps"*,
with a fold of tick boxes, one line each, in the order of the description. A tick is kept across a restart. With every
step ticked the line reads *"Checked by hand"* and the fold closes. A PR still open shows the same steps in its Detail,
under *"After the merge"*, with no tick boxes. PR Watch reads three forms in the description, a heading with *"by hand"*
and a list under it, a line starting *"By hand:"* with the list right under it, and a list item that says *"checked by
hand"* or *"check by hand"*. A step that the ticket's Local work step did is left out. Nothing is written to GitHub.

Each line ends in ×; pointing at it (or tabbing to it) shows Delete branch too:

- **×** takes it off this page at once and for good, also after a restart. Nothing changes on GitHub.
- **Delete branch**, red, on the Mac only: asks first, *"Delete
  feature/export on GitHub?"*, Cancel focused. It deletes the branch on GitHub only; your local branch and the PR
  stay. Commits pushed to the branch after the merge are named in the question, and the button says so (*"Delete
  branch · 2 new commits"*). Done, its buttons say **branch deleted** instead; so does
  a branch deleted elsewhere. Not offered for a fork's branch, nor while an open PR
  is on it, based on it or opened from it (GitHub would close that PR): the button is greyed and its hover names
  that PR, and Delete asks GitHub again before it deletes. GitHub refusing (no
  right, a protected branch) is said in red under it and is one record in the Errors panel.

The list's heading:

- **Clear all** takes every line off this page at once, also after a restart; nothing changes on GitHub. Only a new
  merge shows in the list again.
- **Delete merged branches…**, on the Mac only, when a line's branch can go: one question first, *"Delete 4 merged
  branches on GitHub?"*, Cancel focused. It lists each branch it deletes (and commits pushed after the merge) and
  each it keeps and why: *"Kept: feature/retry, an open PR is on it."*, or a fork's. Then it deletes them one after
  another, each as Delete branch does, and says how many went (and why one did not).

The check reads them: one GitHub search per check for the watched repos' PRs merged in that window, none when it is
Off.

## Its facts

Each fact is a few plain words under the row's sentence. One with ↗ opens what GitHub opens for it.

- **A failing check**, named as on GitHub (**test**, **PR Size Labeler**). Only failing checks GitHub requires are read and listed, all red: they block the
  merge, and the card says *"Author must fix: test red"*. A check that is not required is skipped. A click
  opens what GitHub's **Details** opens. Past 3: **+2 more**: a click shows them all, **Show less** folds them back.
  A short pass investigates each failing check GitHub requires and puts what failed, why and a suggested fix in the PR's triage note (a "Failing
  checks" section). On a card of yours, a check that is a GitHub Actions run has **Re-run**: it runs that run's
  failed jobs again (`gh run rerun <run> --failed`), and the row says *"re-running · started 01:20"* until the check
  reports.
- **Stale main**, red: the repo's own Stale main check says the branch must take main's newest commits. The card
  says *"Author must update the branch"*. A click opens the PR's page, where GitHub's **Update branch**
  is; its hover is the check's words (*"main moved to 4343fdb: update this branch so the checks run on it"*). Never
  the check's own link: the workflow on main posts it, so it opens a run of main, nothing about this PR. It is the
  repo's workflow, not pr-watch's: pr-watch holds no PR, and reviews never wait for it, but a
  teammate's PR stays in **In review** with a **Changes asked** tag while it is red.
- **Changes requested**: a change request on GitHub; a click opens it.
- **Conflicts**, red: the branch conflicts with main.
- **Checks running**: its checks still run; a click opens them.
- **→ release** (the base branch's name): the PR goes into another branch than main.
- **Comments only** or **Not reviewed**: a rule in ⚙ Settings sets what a review may do on it; its reason on hover.

## Its buttons

A card's buttons are blue links on one line under its row, above its folds, with no box around them. Its main
button comes first: **Review now**, **Queued**, **Go first**, **Approve** or **Stop**. The rare ones are in **⋯** at
that line's right end: **Open
terminal**, **Reopen terminal**, **Export** and **End session**. The menu floats over the card and opens upward near
the window's bottom. Escape or a click outside closes it, and the arrow keys move in it. On a phone the buttons go
under the switches.

- **Review now**, on every card no review runs on or waits for: a full review in the background now, also at a head reviewed before with nothing new since. Earlier comments keep their rules: a resolved thread is never raised again. It goes ahead of PRs that only came in, starts at once when a worker is free, and runs at any hour. Over the size or daily limit it does not start and says why on the card. On a held **Not reviewed** PR, **Review now** brings it back into **In review**.
- **Queued**: the card waits for the review you asked for; the line under it says when it starts ("Review queued ·
  2nd · starts after api #209", or "Review starting…").
- **Go first**, on a card already queued while every worker of its queue is busy: sends it to the front of the
  [Review queue](../review-queue/README.md) and asks how: pause the review that started by itself and start this
  one, add a worker, or wait at the front (unless you kept an answer with Do this every time). With a worker free
  there is none: the check (or, between two checks, the next 10 s tick) starts it at once.
- **Paused · goes on next**, on a card whose review you paused (or one paused for another): its session waits with
  its work, its lock stays on GitHub. **Go first** puts it first again (it asks how while every worker is busy);
  **Stop** ends it.
- **Approve**, on a card tagged **Ready to approve**: posts your approval at the head its review checked. A new push takes it away. The link says *Approving…* at once, dim, until the answer comes. A failure puts the link back and says why beside it.
- **Approve again**, on a card whose review left findings that stand and dropped your approval of that commit. An
  amber line says so: "Your approval of 2150000 was dropped by this review: its findings stand". It posts your
  approval at that commit, only when you press it. A new push takes it away, and so does an approval of yours there.
- **Already there**, a tag on a finding of the review whose defect main has without the PR: it holds neither Ready to
  merge nor your approval. A defect the PR makes reachable or worse holds, even on a line the PR did not change.
- A card of your own PR lists every found finding in the **Review** part of the **Detail** pane. Each row has the
  severity mark, the title, and the file and line. The header and the Review step count them all. The Fix step counts
  only the ones that hold.
- **Next ›**, on the first card of Ready for your approval (or of Your turn), and on a card a notification opened:
  takes you through the PRs that wait for you, one at a time. With one PR waiting there is no round: no Next and no
  "1 of 1". The order is Ready for your approval, then Your turn,
  each oldest first, counted when you start. The card you are on is lit and says where you are: **2 of 5 · then Your
  turn**. A PR that leaves the list on the way is passed over, and a new one joins the end. After the last comes
  **All seen**, with how many you approved, reviewed and skipped, and **Back to the list**; it says **Nothing left**
  only when Ready for your approval and Your turn are both empty. Choosing another tab ends the round.
  A PR a finished round has passed is seen, and so is one you mark with its green **New** label. Under the pointer
  that label reads **Mark seen**. Next walks only the PRs not seen, and shows again for two or more of them. Before
  the first round, a PR is new when it was opened in the last 24 hours.
- **Skip**, on Next's card: goes to the next PR and leaves this one as it is. Nothing changes on GitHub.
- **Open on GitHub**, on Next's card: opens the PR on GitHub.
- **Open terminal**, while its review runs in the background (on the Mac only): shows that Claude session in the page.
  Type into it, answer its questions; Esc and Tab go to the session; Close leaves it running.
- **Reopen terminal**, once that session has closed (on the Mac only): starts the PR's latest review session again,
  with its memory, so you can ask it about what it reviewed. The terminal's top line says when the PR moved since
  ("Review of 1a2b3c4 · the PR is now at 5d6e7f8 (2 pushes since)"). A new head always gets a new review: while a
  newer one runs or waits, the reopened session changes nothing, and the terminal says so with **Reopen** (opens the
  newer one). It closes by itself as long after your last input as a review's window stays open; **End session**
  ends it now. When it cannot be reopened, the card says why ("Nothing to reopen: Claude Code no longer has its session").
- **Export**, in the card's ⋯ and in the terminal: saves the session's whole history as one Markdown file in
  `<state_dir>/exports/` and shows it in Finder.
- **Stop**: ends the review pass now; its claim and lock come off.
- **End session**, once the review is done (its session stays open for your questions): ends that session early.
  Nothing changes on GitHub. The terminal has it too, next to its Close (which only closes the terminal).

The tooltip of a background review has `tmux -L pr-watch attach -t review-web-77`, which opens it in a terminal.
More: [Reviews → Background review sessions](../../reviews/README.md#background-review-sessions).

## In the new window

**PR reviews** on the left bar of `prw window`, or **View › Show PR reviews**, opens the **PR reviews** view. It reads
`prw serve` (`/api/reviews`) when it comes on screen, every 10 seconds, and again after **Check now**.

- The header shows how many PRs of others are open. **Refresh PR reviews**, the round arrow at the right, reads again.
- The sections stand in the order above: **Review requested**, **In review**, **Approved**, **Draft**, **Not reviewed**, and **Merged today**. Empty sections are left out, except **Review requested**, which says *"Nothing needs you right now"*. Each section sorts newest first, and **In review** puts cards that need you first.
- A section folds at its heading. The window keeps it as you left it across restarts. **In review** shows **N need you** while any card needs you. **Approved**, **Draft**, and **Not reviewed** start folded.
- Each PR is two lines. Line 1 holds the mark, the title, the checks mark, and any state tag pill at the right. Line 2 in grey holds the repo, `#N ↗`, line count, author, age (amber after 3 h), and status reason. Titles or reasons that do not fit end in `"…"` and show in full on hover.
- The mark says whose move it is. An amber ring needs you. A blue ring runs a review. A red diamond waits on a fix or a stopped review. A hollow ring waits.
- A running review says *"Reviewing"*. After 5 quiet minutes it says *"Reviewing · no update 6 min"* in amber. After 10 it says *"Lock stuck: no update for 12 min"* in red. A paused one says *"Paused · goes on next"* in amber.
- When PR Watch cannot reach GitHub, a red cover with **Retry** sits over the list, as on My PRs. The last rows stay underneath.
- A click on a row tints it and shows its PR in the **Detail** panel on the right. Nothing opens under a row, also for a PR that needs you.
- **Detail** takes the place of the **Review queue** panel. The **Review queue** button on the right bar brings the queue back. With nothing picked, **Detail** says *"Pick a pull request in PR reviews"*.
- **Detail** shows the title, the repo and number link, the author, the size and the row's tag. Under them come what the background does next, the pills and the review session's facts. Then come how the last review ended, stop reasons and action links.
- The pills are **Stale main**, **Changes requested**, **Conflicts**, each failing check, **Checks running**, the base branch, and the level. Past three checks, **+N more** shows all and **Show less** folds them back.
- The review line reads *"Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions"*. A pass that stopped with no steps says *"Stopped early"* in red.
- **Approve** stands in the **Detail** of a **Ready to approve** PR. **Approve again** stands when a review dropped your prior approval. Both post your approval at that commit.
- A running review shows its actions and nine steps with a progress bar, **Pause**, **Stop**, and **Open terminal**.
- When a pass stops early on its own, PR Watch tries it once more automatically. When the second try stops too, the row gets a **Stopped** tag. **Detail** gets **Resume** and lines saying why each try stopped (`Try 1 stopped · ...`, `Try 2 stopped · ...`).
- **Move to Not reviewed** stands in the **Detail** of PRs in **Review requested** and **In review**. The PR stays in **Not reviewed** until GitHub asks you again or you press **Review now**. The link says *Moving…* until PR Watch answers.
- Each PR has its own **Auto review** switch in **Detail**, on a teammate's PR above the action links. On your own PR it is a row under **Auto-fix** and **Auto-push**.
- A line under the switch names where its value comes from: *From the repo rule*, *From the team rule*, *From the author rule*, *From the Everyone rule* or *Set by you*.
- The switch follows the [rules](../../configuration/repos-and-rules/README.md#rules) until you set it. Then your setting stays. Off takes a waiting review out of the queue; a running one finishes.
- While the switch is off, **Review now** asks first. **Review once** runs one full review. **Review and turn Auto review on** also turns the switch on. **Cancel** starts nothing.
- While the switch is on, **Review now** starts a full review at once.
- Also in the window: **What it did**, **Stages**, repo tabs, and **Merged today**.
