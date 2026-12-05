# Cards

Each open PR is a row in a band that says who has the next move; each band is one surface. Read it to know what
to do next without opening GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The PR column with background reviews on: Queued with Go first, a review running, the author's turn with its pills](cards.png)

## The bands

From the top. Each band lists its PRs newest first (Queued keeps the queue's order), the repos mixed, on **All** and on a repo's tab: the PR that
last moved is on top (a push, a comment or review, a resolve, a title or description edit, a check that turned red,
its opening).

Each band folds at its heading: a click on it, or on **Fold** at the right, leaves only the heading. A folded band
says how many PRs it has, *"· nothing needs you"* where that is true, and **Show 9** to open it again. Each band stays
as you left it, also after a reload. A link or a notification to a card in a folded band opens it, until the next
reload.

Your turn and Ready for your approval show each PR open. The other bands show each PR as two lines: the title with
the checks mark (a green tick or a red cross) and the ⋯ menu, then, in grey, the repo, the number, the author, the age
and the state. A row lights up a little under the mouse. A click on it opens its card in place; a click on that card's
row makes it a row again. There is no switch for this.

- **Your turn**: the PRs that wait for you. An amber dot before the title; the grey line under it says why it is here and how long ago
  the PR last moved (amber after 3 h). Another reviewer's approval with no text and no comments does
  not put a PR here; one with text or comments does. A review that found nothing new takes the card out again.
- **Ready for your approval**: its review found nothing outstanding and Approve by itself is off. The card has
  **Approve**. A red Stale main keeps it in Author's turn, with *"Author must update the branch"*, until the check
  is green; then it comes back by itself.
- **Reviewing now**: a review pass runs. The byline says **Reviewing**; under it one line of facts (the actions so far,
  the model, the session, when it was seen, how long it waited, the head, a check that runs), then **What it did** and
  **Stop**. What it does now is written large (*"Looking for problems in 12 files"*) over one bar of four sections:
  **Get ready**, **Read**, **Find** and **Finish**. A section fills as its steps are done (green), the running step is
  blue, the rest grey; the running section's name is blue; what it waits for is on the last line. A PR whose
  branch, title and description name no ticket says **no ticket**: its review skips the Ticket step. Under that line
  a pass run on this Mac lists the six steps, live, as its status on GitHub does: each one ✓ done, working (a
  spinner), · waiting or – skipped (with why: *"no ticket named in the branch, title or description"*), what it does
  and, once done, its action count (*"done · 3 actions"*; the running one says *"working"*). **What it did** opens the same panel as a finished
  review's, titled **What the review is doing**: the running step lit blue, the steps to come grey, and the rows
  so far, which grow while it is open. In the bar a skipped step is grey. When the review ends the card keeps one
  result line (see below) until the PR's next pass. A pass of this Mac that has ended leaves Reviewing now at once,
  before the next check. A pass that is ending (posting its verdict) shows **Finish** running, with the verdict written large. **What it did ›**, in the card's row of links, opens the panel
  (**What the review did**) over the page: every step on the left, the picked step's
  every action on the right, in the order they ran, with why under each. PR Watch's own bookkeeping is faint, never
  hidden. Only the right side scrolls. Click a step, or press ↑ ↓, to pick it; Esc closes the panel. The header's dropdown
  lists every run of the PR (time, head, outcome; amber when it found something) and shows the one you pick; it opens
  on the newest run with findings, or on **now · running** while a review runs. On a phone it is a plain select.
- **Queued**: the PRs the app reviews next, in queue order: Auto review took them (outside the working hours too:
  *starts at 09:00*), or a Review now waits for a worker. Each says its place (*Queued · 2nd*); **Go first** puts
  one at the front. Your turn keeps only what you move on.
- **Author's turn**: waiting for the author: a change request, a red check, conflicts, or nothing new since your last
  look.
- **Quiet**, folded at first: approved on GitHub with nothing owed by the author, drafts, and a Comments-only review that left nothing open
  (*Reviewed · comments only · nothing open*).
  A teammate's PR you moved there by hand says "Quiet by you" and stays until you bring it back, or it is merged or closed. "Move to Quiet" is a link beside Review now; "Back to Your turn" is in the ⋯ menu of the Quiet row.
- **Not reviewed**, folded at first: a rule in ⚙ Settings leaves them out of automatic review. Review now on one runs Comments only. Never hidden.
- **Merged today**, last: the PRs merged within the last day, one line each (below).

## The review's stages

No PR row draws them. They show in **Reviewing now**, as one bar of four equal sections under the step written large
(**Get ready**: Next check, Queue, Get code; **Read**: Lock, Ticket, Code; **Find**: Find, Comments; **Finish**:
Verdict, Result), and on a row of your own PRs while its review runs ([My PRs](../my-prs/README.md#a-card)). A section
fills in proportion to its done steps, green; the running step is blue, the rest grey. Each section has one label, the
running one blue. The words of the stages below are on the card's line of facts, not under the bar.

An opened card in **Reviewing now**, **Queued**, **Author's turn** and **Not reviewed** is calm: one rounded
surface, the title in full, then one faint line and the body under the title text. It opens
on the same spot, its chevron and title where the row's were. The body has one result line and one row of links:

- The result line says how the last review ended, in its tone: *"Approved · eae8a23 · yesterday 11:17 · 3 min, 4
  steps, 26 actions"*. Findings are amber (*"2 findings"*), *"Nothing found"* and *"Approved"* green, and a review
  that stopped before its end is red, *"Stopped early"*. A Comments only PR says *"comments only"* here, once; its
  why is on hover. With no review yet it reads *"Not reviewed yet · comments only"*, or there is no line.
- The row of links has **Review now**, **What it did ›** and ⋯ at the right, in normal weight.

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

![A teammate's PR you review: Stages, a PR at Approved, with what is done, where it waits now and what is left](cards-map.png)

- **Stages** sits at the right end of a teammate's PR row, on its second line, in every band, right under **⋯**. It is the same small button everywhere, blue on a soft blue fill with a blue edge, and never wraps. A row with nothing else in its card (a PR in Quiet) has no chevron and does not open. It opens **Stages**, the same popup as on [My PRs](../my-prs/README.md#stages). The address
  `#api/209/map` opens it too.
- The head says the repo, the number and the author. One line sums it up: *"3 done · now **Approved** since 11:37: the
  author merges · 1 to go"*.
- **Done** has each state once, with its count and its latest time (*"Reviewing now · 5 rounds"*). Each round is a
  grey line under it: when, review or recheck, and how it ended (*"reviewed"*, *"stopped"*, *"hung"* or *"dropped"*). **Now** is amber while it waits and blue while a review runs.
  **To go** is the way to merged. Tap a row for its when, who and why.
- The diagram draws the ten states of a reviewed PR: **Draft**, **Queued**, **Your turn**, **Reviewing now**, **Ready for
  your approval**, **Author's turn**, **Approved**, **Not reviewed**, **Merged** and **Closed**. **Queued** (the app
  starts it) and **Your turn** (you start it) are two boxes in one frame, **Waits for a review**. The frame **After a
  review** holds **Ready for your approval**, **Author's turn**, **Approved** and the box **Reviewed, nothing open**
  (a Comments-only review that left nothing open). **Reviewing now** is one plain box; its six steps stay on the card.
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
  teammate's PR waits in Author's turn while it is red.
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

- **Review now**, on every card no review runs on or waits for (Your turn, Ready for your approval, Author's turn): a full review in the background now, the whole PR and its ticket as a first review, also at a head reviewed
  before with nothing new since. Earlier comments keep their rules: a resolved thread is never raised again. It goes
  ahead of the PRs that only came in (several: in the order you press them), starts at once when no other review
  runs, and runs at any hour. The daily limit counts it; over the size or the daily limit it does not start, and the
  card says why at once. On a Comments only PR the card's result line says *"comments only"*; the button stays **Review now**. The passes that start by
  themselves stay rechecks of what came since.
- **Queued**: the card waits for the review you asked for; the line under it says when it starts ("Review queued ·
  2nd · starts after api #209", or "Review starting…").
- **Go first**, on a card already queued while every worker of its queue is busy: sends it to the front of the
  [Review queue](../review-queue/README.md) and asks how: pause the review that started by itself and start this
  one, add a worker, or wait at the front (unless you kept an answer with Do this every time). With a worker free
  there is none: the check (or, between two checks, the next 10 s tick) starts it at once.
- **Paused · goes on next**, on a card whose review you paused (or one paused for another): its session waits with
  its work, its lock stays on GitHub. **Go first** puts it first again (it asks how while every worker is busy);
  **Stop** ends it.
- **Approve**, on a card in Ready for your approval: posts your approval, only at the head its review checked. A new
  push takes it away. The link says *Approving…* at once, dim, until the answer comes. A failure puts the link back
  and says why beside it.
- **Approve again**, on a card whose review left findings that stand and dropped your approval of that commit. An
  amber line says so: "Your approval of 2150000 was dropped by this review: its findings stand". It posts your
  approval at that commit, only when you press it. A new push takes it away, and so does an approval of yours there.
- **Already there**, a tag on a finding of the review that sits on a line the PR did not change: it holds neither
  Ready to merge nor your approval.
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
- The bands stand in the order above: Your turn, Ready for your approval, Reviewing now, Queued, Author's turn, Quiet and Not
  reviewed. A band with no PR is left out. Your turn stays and says *"Nothing needs you right now"*. Each band lists its PRs
  newest first, and Queued keeps the queue's order.
- A band folds at its heading. The window keeps it as you left it, with its layout, so it stays so after a restart. A folded band says how many PRs it
  has, and *"· nothing needs you"* where that is true. Quiet and Not reviewed start folded.
- Each PR is two lines. The first has the mark, the title and the checks mark (a green tick or a red cross). The second, in
  grey, has the repo, `#N ↗`, the size in lines, who wrote it (the login on hover), how long ago the PR last moved (amber
  after 3 h) and the state's words in the mark's colour. A Quiet row shows no time, as a PR may sit there for days. A title or
  words that do not fit end in "…", and only those show whole on hover.
- The mark says whose move it is. An amber ring is yours. A blue ring is a review that runs. A red diamond is the author's, who
  has something to fix. A hollow ring is nobody's now.
- A running review says *"Reviewing"*. After 5 quiet minutes it says *"Reviewing · no update 6 min"* in amber. After 10 it says
  *"Lock stuck: no update for 12 min"* in red. A paused one says *"Paused · goes on next"* in amber.
- When PR Watch cannot reach GitHub, a red cover with **Retry** sits over the list, as on My PRs. The last rows stay underneath.
- A click on a row opens its card under it, and a second click folds it. A caret before the mark shows that a row opens. Your
  turn and Ready for your approval show their cards always. A Quiet row has no card.
- The card lists what the background does next, the pills, the facts of its review session, how the last review ended and
  **Approve**. A note reads, for example, *"waits: 2 of your 3 comments unanswered · starts by 10:52 at the latest"*.
- The pills are **Stale main**, **Changes requested**, **Conflicts**, each failing check, **Checks running**, the base branch
  and the level. A failing check is red where GitHub requires it and amber where it does not. Past the third, **+2 more** shows
  them all and **Show less** folds them back. A pill with a page opens it on GitHub.
- The review line reads *"Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions"*. These are the result, the head
  the review read, when it ended and its numbers. *"comments only"* shows its why on hover. A pass with no step says
  *"Stopped early"* in red.
- **Approve** stands on a card that is ready for your approval. **Approve again** stands on one whose approval a review's lock
  dropped, with a line in amber that says so. Both post your approval at the head the review read.
- A running review shows its actions and the nine steps with a bar over them. It has **Pause** (**Resume** once paused),
  **Stop**, which asks first, and **Open terminal**, as a My PRs card does. Pause and Stop work with no network.
  A lock that only GitHub shows has its actions and who claimed it, and no steps.
  When you **Stop** a teammate's review, its card shows **Resume**. **Resume** continues in the same conversation while the head matches, or starts fresh if it moved. If someone claimed the PR meanwhile, **Resume** asks first.
- The card's bar is one line of blue words: **Approve**, **Review now** and **Move to Quiet**. **Review now** starts a full
  review at the front of the queue. It says *"Queuing…"* while `prw` answers, then **Queued** (grey, it only says what is so).
  While no free worker takes the PR, the word is **Go first**, which sends it to the front. A press that did not start a
  review says why in red on the card. The line stays until a push, a pass or a new limit changes the card.
- A PR that was put in line has a line under its pills. It says when the pass starts, for example *"Review queued · 2nd ·
  starts after api #90 · 2 workers, both busy"*. It also says a limit (*"Waits: week budget · Tue 23:30"*), a folder that
  one review at a time holds, or why a start fails. With nothing to wait for it says *"Review starting…"*. A pass that a limit
  holds has **Copy as prompt** and **Open in my session**.
- When every worker is busy, **Review now** asks how, as the dashboard does. **Pause** the review that started last and start
  this one, **Add another worker**, or **Wait at the front**. **Do this every time** keeps the answer in Settings. Cancel and
  Escape leave the PR at the front and change nothing else.
- **Move to Quiet** stands on a PR of others in Your turn, Ready for your approval or Author's turn. The PR stays in Quiet
  until you bring it back, or it is merged or closed. On its Quiet row, **Back to Your turn** brings it back.
  The link says *Moving…* at once, dim, until the answer comes.
- Not here yet: the ⋯ menu, **What it did**, the *"Reviewed in 6 min"* line of Your turn and Ready for your approval,
  **Stages**, the repo filter and the Merged list. **Review now** and **Go first** on a My PRs card are not in the window yet.
