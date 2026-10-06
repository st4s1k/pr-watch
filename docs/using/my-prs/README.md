# My PRs

Your own open PRs in the watched repos, each with a private review: find what to fix before a colleague does.
Nothing of it goes to GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![My PRs: your own PR with two findings, each with Copy as prompt and its mark](my-prs.png)

The **My PRs** tab, after the repo tabs. Its count is the PRs with findings still open.

## A card

- One colour, on its left edge and in a word on its first line: amber **2 findings** (*"2 findings · 1 critical"*
  when some are critical), red **Behind main** (or the
  base it lacks, by name: **Behind release**) or **Conflicts**, blue **Reviewing**, grey **Queued**, **Starts by
  itself**, **Base moved** or **Not reviewed yet**, green **Nothing found**.
- The ones that need you come first, open; the rest are one line each. Within each state, the PR that last moved
  is on top. A click on the first line (or its **›**) opens or folds a card; it stays so until the card's word
  changes.
- The line under **My PRs** counts them: *"2 need you · 1 reviewing · 1 queued · 2 clean"*.
- What the last push fixed and what is new: **Fixed since 1111111: 1** opens the list.

## The private review

- With automatic review on, every PR of yours is reviewed by itself (a draft too), and again after each push or
  edit of its title or description, once you stop. An edit alone gets a short pass on the title and description: it
  checks what they claim, and the code's findings stay as they are. It runs in the My PRs queue, its own number at
  once, within the size and daily limits.
- **Auto review**, next to **Auto-rebase** on the **My PRs** title (on by default; also in Settings → Reviews, and
  as **Auto-review my PRs** in the menu-bar panel), turns that off for your PRs alone: no private review starts by
  itself, the ones in the queue leave it at once, and a running one goes on. **Review now** on a card still runs one.
  On again, each PR of yours new or pushed meanwhile goes in the queue at the next check. Automatic review off stops
  them too.
- After the first review, a push gets a recheck, as others' PRs do: it reads what changed since the last review and
  the code around it, checks each earlier finding (fixed, still there, or no longer true), and raises a new one
  elsewhere only for a real defect (wrong behaviour, data loss, a race, security). A finding you marked Done or Not
  relevant is never raised again. The card says *"recheck since 3b57126: 1 fixed, 0 new"*. A full review comes back
  with **Review now** (not with **Go first**), and by itself when the PR changed a lot since its last full review
  (40 % of its lines or more; measured when a push adds commits, not across a rebase) or a merge commit came since
  the last review (Update branch: it can hold any edit).
- A rebase of yours that changes no patch needs no new review, as after **Auto-rebase**: when `git range-diff` finds
  each commit the same (and no merge commit), the review moves to the new head, findings and marks kept, their lines
  moved, and the card says *"carried over from 1a2b3c4 after a rebase on main a718468"*. A PR built on another one,
  rebased onto that PR's new head, too. A rebase that also changes a patch is a push as always.
- A new PR or a push is queued by the check that sees it: the same check that reads the cards, right after it.
  Until then the card says **Starts by itself**, with no Review now. In Manual only Check now finds it; while shut
  down nothing does.
- **Review now**, on every other card no review runs on or waits for, runs one now: a full review, the whole PR and the
  ticket's criteria again, also at a head reviewed before; findings you marked Done or Not relevant stay settled.
  **Go first** moves one ahead of your others. **Stop** ends one that runs.
- Its session may only read GitHub (`gh pr view`, `diff`, `checks`) and writes only its findings, and its steps
  into a status file on this Mac. No lock, no comment, no approval, no status on GitHub. Its card shows the steps as
  a reviewing card of others' PRs does: Lock, Comments and Verdict are skipped (*"a private review: no lock on
  GitHub"*), the others live with their action counts; when it ends, **Reviewed · 3 steps done, 3 skipped**.
- The first review goes through the ticket criterion by criterion, before any detail: it fetches the ticket and its
  parent (the jira-ticket skill's fetch, which only prints them; nothing is written to `tickets_dir`) and judges each
  acceptance criterion met, partly, missed or out of scope, with where in the code and the test it is met. Each one
  partly met or missed is a critical finding. Then, critical too: wrong logic or flow, data loss, races, security, and
  a log line's format or a metric's name, type and labels that differ from the ticket's (character for character).
  Minor: a description that misstates the code, the tests or the merge risk. Style, formatting, naming and wording
  are not findings. A recheck after a push writes again only the criteria its change touches.
- A PR whose branch, title and description name no ticket (no Jira key) has no ticket to read: the review reads it
  against its description, and the card says **no ticket**.
- A review with nothing left to answer ends its session by itself: one that found nothing within a minute of its end,
  one with open findings when you mark the last one (else it stays open 30 min for your questions, as before). Not
  while you have its terminal open, nor while the PR's channel is open: it ends with the channel. The card then says
  *"session ended: nothing to answer"*, with **Reopen terminal**.

## Findings

- Per file: what is wrong, a small fix, a link to the line on GitHub. A long fix folds; **Show all** opens it.
- The critical ones come first, each with the word **critical**.
- Under them, folded, the ticket's criteria: *"AC 6 of 7 met · 1 partly"* opens the table, each criterion with its
  verdict, what the ticket asks, where the code meets it and its test.
- One about the PR's own text shows under **The PR description** (or **The PR title**), with the suggested text.
  Edit it on GitHub: the edit gets the next review, as a push does. Its **Copy as prompt** names the PR description
  in place of a file and line.
- Mark each **Open**, **Done** or **Not relevant**. **Fixed locally** shows when the review read your fix in your
  checkout and you have not pushed it yet (below); the push makes it **Done**.
- **Copy as prompt** on a finding, or **Copy all as prompt** for the open ones: the findings as text, to paste into a
  session already open in that repo. It says only what was found: *"Review finding"*, the place, the problem and the
  suggested fix (several: *"Review findings (2)"*, numbered). It tells the session nothing to do: no fix, test, commit
  or push steps; that is your session's and your call.
- **Send to channel** next to it, or **Send all to channel** at the card's foot: the finding (or the open ones not
  in the channel yet) goes into the PR's channel as one message from `review`, each by its id, in the words of **Copy
  as prompt**. With no channel open, the press opens one first, as **Open channel** does, with only what was sent,
  and copies its join line. The toast says *"Sent to api-199"*. A finding already in the channel, sent by a press, in
  the first message of a channel opened by itself or by **Open channel**, or posted by a later review, shows *"in
  api-199 since 20:58"*, muted, in place of Send, until the other side names its id or the channel closes; a press
  meanwhile sends nothing (*"Already in api-199 since 20:58"*). **Send all to channel** is gone while every open
  finding is in the channel unanswered. Only on the Mac itself.
- While findings are open the card ends with *"The next private review starts after a push."* (with the repo's Auto
  review off: *"After a push, Review now starts the next private review."*). The review reads GitHub, so a fix only
  on your Mac is one it cannot see.

## Findings reach your session by themselves, PR by PR

A private review that leaves open findings opens the PR's channel by itself (below: as **Open channel** does), and
the review that found them joins it once its pass has ended. Nothing to copy, and nobody watches the channel's file:
pr-watch carries each message to the side it is for.

- **Enable Auto-fix**, next to **Auto-rebase** on the **My PRs** title (off by default), sends nothing itself: on,
  each card with open findings gets its own **Auto-fix** switch, at its foot, off until you turn it on; one you
  turned on stays there, also with nothing open, until you turn it off. The **?** after each switch's name says
  what it does on and off, and its default.
- A card's **Auto-fix**, off (the default): pr-watch tells that PR's sessions nothing by itself (the channel box says
  *"Auto-fix off for this PR: nothing is sent by itself"*), so you read its findings and mark what you do not want
  first; **Send to channel** is yours and still tells the session on the branch, which lists the findings and asks
  you before it changes anything. Turned on: its open findings (none marked Done, Not relevant, Left as is or fixed
  locally) go to the session on the PR's branch now (while its review runs, or with nothing open, the next ones
  will), then each new review's findings by itself; the session fixes them in your checkout, runs the repo's tests,
  stages the change (`git add`) and says so in the channel with the staged diff. It never commits or pushes: both
  stay yours. Under the switch the card says *"sent to API-12 at 12:41 (f1, f3)"*. Each flip is a line in
  Activity. Enable Auto-fix off hides the switches and stops what they send; on again, each is as you left it.
- **Which session.** pr-watch finds it itself, with nothing to set: a Claude session open on this Mac in a clone of
  the repo (its git origin) on the PR's branch, never one pr-watch started. One: with the PR's Auto-fix on, it is
  told the open findings with no press, then each new review's result, a mark you set on the card, and each message
  the review writes to it, through Claude Code's own session messaging. The box says *"Telling API-12 (idle) · told
  12:41 (f1, f2)"*, with **Stop telling API-12** (it is told so; **Tell API-12 again** sends the open findings once
  more). Several on the branch: the one with the most recent discussion is told, and the box lists only those, each
  with its latest request, to pick another. None: *"No Claude session on feature/retry: the next one you open there
  is told at its first prompt"*.
- A message Claude Code holds for your approval (the two sessions run in different permission modes) says
  *"waiting for your approval in API-12"* on the box, with one info in Errors; the next one still goes. One its
  session did not take within 2 min says *"not delivered"*, with **Tell API-12 again**; **Copy as prompt** stays.
- Your session answers in the channel's file (the message says where); pr-watch types each answer to the review
  into the review's window, and a review that left joins again to read it.
- At a prompt, with the PR's **Auto-fix** on and **Show waiting PRs when you start Claude** on (Settings → Claude
  Code: one hook in `~/.claude/settings.json`), a session on that branch not told yet hears it once: *"api #199: 2
  open findings of the private review in channel api-199; join it with /open-channel join api-199 api · auto-fix on:
  fix, test, stage; never commit or push; no watch: pr-watch brings each new message"*. A Claude Code without session
  messaging is told only this way. A session on another branch hears nothing.
- The debate settles in the channel. A finding the session calls irrelevant, with a reason: the review agrees (Not
  relevant, the reason under it) or answers once with its case; if the session still says no, the author's word wins:
  Not relevant, *"author's call: <reason>"*, never raised again. A finding it fixed is Done once the review sees the
  fix at a pushed head.
- **Review before the push.** Fix in your checkout and push once: when your session says *"fixed locally"* (or its
  Auto-fix had the fix staged), the review reads that work in your folder, against the head it reviewed, and answers
  per finding. It only reads there (`git status`, the commits since that head, `git diff`), and only in the folder
  the channel names: a clone of the repo on the PR's branch, the one a session the hook told sits in, or the repo's
  folder from Settings. Each finding it sees fixed is marked **Fixed locally**; a new finding only on a line your
  work changed. Once nothing is left open the channel says *"ready to push"* and closes, and the card says **Ready to
  push**. A push of exactly that change needs no new review: the review moves to the new head (*"reviewed before the
  push"*) and the findings fixed locally are Done. A push with anything else in it (more changes, other spacing, a
  rebase) is reviewed again. New files count once they are `git add`ed.
- The card's box stays for when you settle one yourself: a mark you set there is final. The review cannot change it,
  and pr-watch tells the channel.
- Off in Settings → Reviews (**Open a channel for findings by itself**): only **Open channel** opens one.

## Open channel

**Open channel**, next to **Copy all as prompt**, lets the session that fixes your PR talk to the review that found
the problems: it asks about a finding, or says what it did, and the review answers. It is how a channel opens when
none opened by itself (the setting off, or one closed since). Only on the Mac itself; the phone shows the channel,
without the button.

- A press writes the channel (the open-channel skill's file, in pr-watch's `channels` folder), named after the PR
  (`api-199`; taken: `api-199-2`). Its first message, from `review` to the repo, holds the PR, the head reviewed and
  every open finding by its id (*"f1 · src/retry.py:42 …"*) in the words of **Copy as prompt**, then *"Questions
  about a finding, or what was done about it, can go here."* No steps. The other side answers a finding by its id.
- The join line, `/open-channel join api-199 api`, is copied at once. Paste it in a Claude session open in that repo.
  The card keeps it, with **Copy**, while the channel is open.
- The review joins as the other side: typed into its session while that is still open; else its session reopened
  with its memory; else, when there is nothing to reopen, a new session with the review's findings and the PR's diff.
  The card says which: *"Channel api-199 open · joined by review"*, with the latest message and its time.
- Typed into an open session, the join line goes in as one paste, then Enter, and counts only once the session's
  input line is empty again (or its log has it) within 10 s; if not, Enter once more. Still not sent: the card says
  *"the review was not told to join: Open terminal and press Enter"*, never joined, and Errors has one warning. Once
  you press Enter in that terminal, the card says joined within a minute.
- Under it, each side as Claude Code's own session list shows it: *"review: idle · api: busy"*, or
  *"api: gone since 18:40"* once no Claude session is open in the repo's folder any more (*"api: no session open
  there"* when none was). pr-watch brings the review each message, so it needs no watch; on a channel opened before
  that, it listens only while its watch of the channel's file runs, and idle without it the card says *"review:
  idle, not watching"*. The review's side is its own session; the repo's side is every Claude session open in the
  repo's folder that pr-watch did not start (the hover names them). Without that list (an older Claude Code) the card
  shows no sides.
- That session stays open while the channel is, and closes with it. Its window is `pr-watch-<repo>-<PR>-channel`, so
  a push starts the next private review as always, in a session of its own, and leaves it alone; **Open terminal**
  on the card reaches it once no pass runs. Each new private review posts its result in the channel: what is new
  (in the words of **Copy as prompt**), fixed and still open, by id.
- The review's session may only edit that channel's file and its own findings file, and read; it changes nothing in
  the repo. It marks each finding the other side answers, as the card's box does: Done for a fix it sees at a pushed
  head, Not relevant for one left as is (the card shows *"left as is: <their reason>"* under it, and later reviews
  never raise it again).
- **A push the other side announces, the review reads, and that reading is the head's review.** It records what the
  push fixed, what is new and what is still open, as a private review does, and posts that result in the channel; the
  private review queued for that head leaves the queue (Activity: *"already read in channel api-199"*), so the head
  is not reviewed twice. While it reads (a review's time limit at most, and only while its session runs), no
  private review of the PR starts and **Review now** says so; a reading stopped before its end records nothing, and
  the queued review runs as before.
- **Nobody is left waiting.** Leaving and closing are said in the channel and acknowledged (`<side> → <them>: ack`).
  If the review's session ends (killed, crashed, its window closed), pr-watch writes its leave line for it and the
  card says *"the review left · Open channel brings it back"*; **Open channel** then joins it again. A message to the
  review with no answer for 5 minutes gets one line from pr-watch, *"no answer from review since 16:23: <why>"*, in
  amber on the card.
- The channel closes with **Close** on the card, when the PR is merged or closed, when no finding is left open (all
  fixed at a pushed head, or marked; not while a review of it runs or is queued), or after **Channel closes after (h)** (Settings → Reviews, 24 h) with no new
  message: a close message first, then its file goes once every side acked it (30 s at most). The card keeps a note:
  *"Channel api-199 closed: all fixed at 6bc7a0c"*, and who did not ack.

## Behind main, or conflicts

A branch behind its base says so in red: *"Behind main (a718468): 3 commits of main are not in this branch."* (the
repo's Stale main check is red, or the base's head is not in the branch), or *"Conflicts with main."* (with the files,
once Auto-rebase or the conflict check has tried it). A PR built on another open PR stays quiet when that PR moves
and nothing conflicts: grey **Base moved**, folded with the others, its line muted: *"Base moved: 1 commit of
feature/x (#72) is not in this branch."* Rebasing it on every push of that PR is churn; the rebase that counts comes
when that PR merges, and Auto-rebase does it. A conflict with it is red **Conflicts**; a rebase of it that skipped
stays red. A base branch no open PR has is named in red: **Behind release** (a long name cut, whole in its hover).

- **Suggested resolution**: when main moves and the branch conflicts with it, a short pass reads both sides and
  writes, per file, what each changed and a suggested resolution, under the red line (Settings → Reviews: Suggest
  how to resolve conflicts with main, on by default). Only here: nothing goes to GitHub. Once per conflict; it goes
  when the conflict does. Copy as prompt adds it.

- Its **Copy as prompt** copies the branch's state only: *"Branch behind main: main is at a718468; the branch's base
  is 3f2c1d0."*, and *"Conflicts with main in: ..."* when there are, with the suggested resolution when there is
  one. No fetch, rebase or push steps.
- The line goes at the next read once the branch has its base's head.

## Auto-rebase

The **Auto-rebase** switch next to the **My PRs** title (off by default; also in Settings → Reviews, and as
**Auto-rebase my PRs** in the menu-bar panel) rebases a PR of yours that is behind main and pushes it, by itself, at
each check: when main moves, and also one that was behind already. The cost first: every push reruns CI, and where
the repo dismisses approvals on push, it drops them. Each repo has its own **Auto-rebase** switch too, in Repos and in
Settings → Repos & rules (on unless you turn it off there).

- Only your own PRs whose base is main, from a branch of the repo (not a fork); never while its private review runs;
  inside the working hours, not while shut down.
- It works in a copy pr-watch keeps, never your checkout. It runs the repo's **Auto-rebase check** (its **⋯** in
  Settings → Repos & rules) before it pushes, then pushes with `--force-with-lease`: a push made meanwhile is never
  overwritten.
- Each push leaves one comment on the PR, with only what its readers need: what it was rebased on and why, the new
  head and the old one, whether the changes stayed the same (or the files whose patches changed: worth a second
  look), and the check, when one ran:

  > Rebased on main a718468 after #72 merged: new head 9f8e7d6 (was 1a2b3c4).<br>
  > The changes are the same; only the base moved.<br>
  > `mvn -q verify` passed after the rebase.

  Nothing about pr-watch or its settings. The card says *"Rebased on main a718468, patches unchanged, check
  passed · 14:41"*.
- Its private review follows it. Patches unchanged: no new review; the findings, with your marks, move to the new
  head (their lines moved with main's changes), and the card says *"carried over from 1a2b3c4 after a rebase on main
  a718468"*. Patches changed: one private review, after the quiet wait, that reads only what changed.
- It skips, in red on the card, with **Copy as prompt** next to it: conflicts (the files named), a failed check (its
  last lines under **details**), commits by someone else, your local branch with commits not on GitHub, or your
  checkout of it with uncommitted changes. One warning in Errors, one line in the actions log. It tries again only
  once main or the branch moves.
- Your own branch follows: when the repo has a **Local folder** and your branch there sits at the head that was
  rebased, with nothing uncommitted in its checkout, it moves to the new head (fetched from GitHub, as a fetch of
  yours would). Anywhere else it is left alone.
- The PRs of yours built on it follow it, so none is left in conflict with the rebased commits. A PR whose base is
  the rebased PR's branch and that still holds its old head gets only its own commits moved onto the new head
  (`git rebase --onto`), then the PRs built on that one, in order: the same skips, push with lease, one comment
  (*"Rebased on feature/x 472b1ff after #149 was rebased on main"*), its review carried over when its patches did not
  change. One that waited (its private review ran) is moved at a later check, or now by **Rebase now** on its own
  card. A PR whose base someone else rebased is left alone.

## Rebase now

**Rebase now** on a card behind main (and on its row in the menu-bar panel) runs the same steps once, now, whatever
the switches, the working hours or Manual say. It asks first, with what it will do:

```
Rebase api #199 on main?
Pushes   feature/x 4f1a2b3 → (new head) with --force-with-lease
Main     302518f (3 commits ahead of the branch)
Then     CI reruns · approvals by lena may be dismissed
Check    make test before the push
Follows  api #200 feature/x-part-2: built on it, moved onto the new head
```

**Follows** names the PRs of yours built on it: they are moved after it, in the same run. One whose private review
runs is passed over and named in the run's line; once that review is done, its own card has **Rebase now** (*"Move
its own commits onto #199's rebased head"*), whose question says **Base** in place of **Main**.

**Rebase all behind (3)**, next to the title (and in the panel's my PRs caption), shows while two or more of your PRs
are behind main: one question lists them all, then they are rebased one after another. The card says **Rebasing…**
while it runs, then what it did or why not; a line under the title sums the run up for an hour ("1 rebased, 1 not:
conflicts with main in a.txt (api #147)"). Not for a PR whose private review runs now, a fork's branch or another
base. Only one Rebase now runs at a time; the automatic one waits for it.
