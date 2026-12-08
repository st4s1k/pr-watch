# My PRs

Your own open PRs in the watched repos, each with a private review: find what to fix before a colleague does.
Nothing of it goes to GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![My PRs: your own PR opened: where it stands, the Not ready fold with its two findings and who acts on each, one opened to its thread](my-prs.png)

The **My PRs** tab, after the repo tabs. Its count is the PRs that need you, as *N need you* in the header.

## The header

My PRs is one surface, its heading inside. The title and its count on one line, **Auto-rebase** at its right end
(below), its words then its switch, and the summary line under it (*"**2 need you** · 2 clean · private reviews"*).
Under that, across the surface under a faint line, the **flow**: what happens to your PRs, left to right, in four
equal columns: **Review**, **Fix**, **Push** and **Merge**. Each step is a small switch with its name under it, the
switches on one level. A line joins each switch to the next: green when both are on, dashed grey otherwise. **Push**
is greyed and cannot be turned while **Fix** is off; **Merge** does not depend on Push. Point at a step's name (or
focus it) for what it does on and off, and its default. In a window under 300 px the flow stacks, one step per
row, its name after its switch; every phone keeps the row.

## Grouped by ticket

Under the flow, your PRs are grouped by ticket. A group has a title line, *"[ABC-12] Cancel an order"*, the ticket's
Jira link (*"ABC-12 ↗"*) and, at the right, how many PRs it holds. Under the title comes its owner line: **You:** (amber)
and the first card's state word when a card needs you, else **Nothing for you now:** and the word. The cards are the
ones below, in their order, so the group that needs you is first. A PR counts under the first ticket key its branch
or title names.

- A ticket's PRs in two repos (its plan's `Also in:`, each built by a session of PR Watch's) are one group. When the
  plan says one merges first (`Merges first:`), the other's card says *"Waits for web #45 to merge"*, and the wait
  goes by itself once #45 merges ([Merge](#merge)).
- A ticket with one PR has a story head like any other ticket, with its one PR under it. The PR keeps the ticket key
  on its second line. There is no **Open in Jira**, because the key's link opens Jira.
- A story groups its PRs and subtasks in a tree joined by faint lines with round corners at the last child. Each
  subtask folds to its own PRs.
- A ticket has its group from **Start** until it is Done, before any PR: the card's
  status line, and *"No PR yet"* at the right. After the last merge it stays at *"Moving in Jira"* and says what it
  waits for. One that waits for you comes first; one that works comes after the
  groups that need you. Its count includes the merged PRs: *"1 open · 2 merged"*.
- A story built as itself leaves My PRs when it is Done, and shows on My tickets only, with *"3 PRs merged"*.
- PRs that name no ticket stay flat at the bottom, with no story head. Each row says *"no subtask"* on its second line.

### A ticket in progress

A ticket whose step is on and that holds no PR yet is a card, not a plain group. With one PR it is that PR's
card; with a story's PRs, the title line, each subtask's line and its PRs' cards under them, full width, no **PRs** label.
Its card has a soft wash of your theme's colour, so a ticket stands apart from its PRs' cards. It is drawn with the
parts of a PR's card, so its text sizes are the same.

![A ticket in progress, with its title, its steps from Read to PR, its plan and its buttons](my-prs-tickets.png)

- The title is *"[KEY] its title"* on one line, cut with *"…"* when long. Beside it, who is up, with a line under it: when a
  PR row under the card is amber, it says so, *"You"* and *"2 findings"* or *"Nothing for you now"* and *"Waits for Lena."*.
- Under the title, one line of plain links and words: the repo, the ticket's key (opens Jira), the **My tickets** button (a jump to the
  ticket's row there, it lights it), how many PRs it holds and *"fully automatic"* when that is on.
- With no PR yet, five steps: **Read**, **Plan**, **Build**, **Test**, **PR**. Once a PR is open the steps go: on the PR's
  card **Built** is its first step. A step done is green with *"done"* under it (**Plan** says how many criteria its
  plan has); the current one is amber with *"yours"* or blue with *"working"*.
- **Plan** is a line like a PR card's **Review**: with no PR yet it lists its criteria with their status. When Claude
  Code asks in its own window, **In its window** shows the question; answer it there. When its session asks you,
  **Question** shows the question with **Chat**, as on My tickets: you answer in the ticket's chat.
- At the bottom: **Chat** (the ticket's chat, below) and **Open terminal** (on the Mac, while its session runs) in blue, and **Stop**
  in red, which asks first. **Stop** shows only while it reads, plans, builds or tests. On a one-PR card **Chat** is first in its bar and the other two are in its **⋯** menu. **Stop** ends the
  session and keeps its branch, worktree and plan; **Resume** is on My tickets. The link says *Stopping…* at once, dim,
  until the answer comes.
- My tickets keeps the switches and the Jira comments; its row has **My PRs**.

### A ticket's chat

Every PR row, story row and subtask row of My PRs has a small chat icon at rest, and so has each repo in Repos. Its hover
says what it opens, such as *Chat about api#221*. A PR's chat starts on the PR and its ticket, a story's or a subtask's on
the ticket, and a repo's on the repo. On an opened card **Chat** is first in the bar, as an icon and the word. A row of
the Not ready fold shows **Ask ›** while the pointer is on it. It opens the PR's chat with the row quoted in the box.

The chat opens as a tab of the Chat panel. A second press on the same thing selects its tab and opens no second chat.

- Ask the session anything about the ticket. It answers in the chat. It is your own Claude session, the same as the one you
  start on a ticket: it runs any command and reads anything, and nothing in the chat is guarded or filtered. You are
  responsible for what you ask it to do.
- The session reads every page of the app (`prw read list` names them) and the history of any session, live or ended
  (`prw read session <id>`), not only the card's.
- A chat that starts on a PR or a ticket gets the card's whole text in its first message, with the time it was read. That
  is the Jira ticket, each PR as GitHub has it, PR Watch's own view of the card, why its review waits and the
  card's sessions with their state. It holds no diff and no comment text. `prw read card <KEY|repo#n>` gives the same
  text again, fresh.
- The chat has a session of its own. Your first message starts it, opening starts nothing, and after 30 idle minutes your
  next message starts it again in the same session. A new chat on the card starts clean, with no memory of an earlier
  chat's. A step the chat leaves for after a push waits with PR Watch: when the push lands or is refused, the chat
  hears it, also after its session ended.
  **Stop** on the ticket's card stays. The session is named `<ticket>-<repo>-ticket-chat`
  (`<ticket>-<repo>-<number>-pr-chat` on a PR), and no card counts it as a session on its ticket.
- What you paste in a message reaches the session as you typed it: nothing is cut out of it.
- Each chat is a tab of the Chat panel. A mark on a tab says it waits for you (amber), has news (blue) or works
  (three dots); a stopped or ended chat is dim. **×** hides the tab and its session runs on; the card's Chat brings it
  back. **+** opens a clean chat. With one chat, **+** sits in the chat's title. The eraser there (**Clear**) ends the tab's session and starts a clean chat in the same tab; the old
  thread stays kept but is no longer shown. The box's placeholder names the session it speaks to, and the box speaks
  only to that session.
- An empty thread offers **Why is it stuck?**, which sends itself.
- When a work session asks a question, tell the chat what you decide. The chat's own session passes it on; the box
  never answers the work session by itself.
- A session the chat messaged can ask you a question in the chat. Your next message goes to that session.
- Ask for what a button of the card does, in words: "rebase it now" or "pause the review". The chat presses that button for you
  with `prw press <button>`, and `prw press` alone lists the buttons. A press PR Watch refuses says why.
- An Auto-fix or Auto-push switch the chat flips shows in its thread, such as *"Auto-fix for web#7 on → off"*, with
  **Undo**. Activity says *"you via chat"* for it.
- Ask the chat to change a PR's title, description, base branch or reviewers, and it does so at once. A base or reviewer
  change shows in the thread with **Undo**, and Activity says *"you via chat"*. A title or description has no Undo.
- The chat can edit a comment or review body that PR Watch wrote, with **Undo**. It writes nothing to anyone else's
  comment, and it edits no inline comment. Ask it to use `gh` for those, with no Undo.
  After two edits, take back the later one first. **Undo** writes nothing when the comment changed since that edit.
- `prw switch <repo#n> auto_fix|auto_push on|off` on a PR with a card of yours is the same as the card's switch. It
  refuses what the card refuses. With no card yet it only keeps the switch.
- The session's plan shows as a card with **Build it**. A ticket it says is needed shows as a card with **Open a
  ticket…**, **Chat about it** and **Not needed**; the first two open My tickets, where the New ticket chat is. A
  button PR Watch refuses says why under the chat.
- **Ask ›** on a criterion of the opened Review, or on a row of the Not ready fold, opens the chat with that row quoted
  above your words. **×** removes the quote. It goes with your message.
- In a chat, point at the session's message for **Copy** and **Quote**. A right click on a message gives **Copy message**,
  **Quote message** and **Select message**; on words you selected, **Copy** and **Quote** of just those words. On a phone, press and hold a message.

#### Widgets in the chat

The session can put a widget in the thread, such as a set of buttons, a small form or a line saying what it changed.
A press of a widget's button goes back to the session, and the thread shows it as your message. What you typed in the
widget's fields goes with that press. Each widget closes by one button: **Chat about this** on one that offers a press,
**Dismiss** on one that only tells. Closing sends nothing, and you go on in the chat.
A Jira comment the chat drafted comes as a widget with its text and **Post it**. The session posts it on your press,
never before.

![A PR's chat beside the list, with a finding quoted in the box](my-prs-chat.png)

## A card

- Each PR is a card of two lines. Its number is a link to GitHub, in one column down the list, centred on the card
  with its mark and its state's words at the right. Line 1 is the title. Line 2 is muted: the subtask's key (or
  *"no subtask"*), the repo, the size and when it last moved. A card that needs you has an amber edge at its left, a
  failing one a red edge. A gap of 14 px stands between stories. A click on the card picks it and the Detail pane
  shows the PR in full, with the card's hint, such as *"On PR 184, answer Lena"*; the picked card stays tinted. A card
  lights up a little under the mouse. A title that is cut shows in full as a hover, and nothing else does.
- In a window wider than 1,240 px the page grows, up to 1,600 px, on every tab. Text that wraps (the review's summary,
  a criterion's words, a finding's details, the chat) stops at about 85 characters; one-line rows use the full width.
- The mark and the words carry the state's colour: amber **2 findings** (*"2 findings · 1 critical"*
  when some are critical), red **Behind main** (or the
  base it lacks, by name: **Behind release**) or **Conflicts**, blue **Reviewing**, grey **Queued**, **Starts by
  itself**, **Base moved** or **Not reviewed yet**, green **All handled** (every finding is handled) or **Nothing found**. The mark: an amber dot needs you, a red
  diamond is yours to fix, a blue dot is reviewing, a still blue dot is a check that runs, a hollow ring waits.
- A failing check gets its own line in the opened card's **Checks**: *"test failed · required · 19:42"*, its name
  opening the run on GitHub. When GitHub requires the check and no session has it, it is your move: the row says
  **Your move · 1 failing check** in amber, and the card opens with the ones that need you. When a session has it,
  the card's mark and word go red (the review's word stays, *"Nothing found"*). One GitHub does not require turns a
  green or grey card amber. A check
  green again leaves at the next check. The Stale main check keeps its own line.
- The failing check's line, opened, says what PR Watch tried: *"PR Watch ran it again at 12:29 · failed again"*, then
  *"Check session ORD-5-orders-167-check looked at 12:47 and told you"*; the session's name opens its screen, view
  only. After your own **Re-run** it says *"re-running · started 23:38"* until the check reports. When the check
  session gave the PR to you, the call row reads **The check session could not fix test** and starts open on the
  session's reason (a conflict session's call reads the same way). The check session's call row has one act, **Try the
  fix again**: the same session is taken up again and the PR is back in Check failing. When the check turns green at
  the head, the card leaves Your call by itself.
- A card the app sent to Your call for a conflict, Behind main or a red check leaves by itself too: after two checks
  in a row without that fact, it goes where the picture sends it.
- A check GitHub requires that still runs, on a card with nothing else open: the row says **Waits for test** (two or
  more: **Waits for 2 checks**) with a still blue dot, *"running since 17:24"* under it, then *"then Merge merges
  it"* when that is all Merge waits for, or *"approved"*. Opened, each such check has a line in **Checks**: its name,
  which opens its page on GitHub, since when it runs, and *"required · 8 other checks passed"*. A running check
  GitHub does not require says nothing. With every check green, **Checks** says *"all 9 checks passed"* in green.
- Under a failing check, once its short pass has read it (Look into failing checks in Settings › Automation, on by default): the verdict
  (the PR, a flaky test, or infra) as a fold's line, with what failed, why and a suggested fix inside, and **Copy as
  prompt**: the investigation as text for a session in the repo. Nothing goes to GitHub; it goes when the check is
  green again or the PR moves to a new head.
- A card whose findings or comments a session fixes stays amber, but it is not counted in *N need you* and does not
  open by itself. With Auto-fix off, it needs you.
- The ones that need you come first, open; the rest are one line each. Within each state, the PR that last moved
  is on top. A click on the row shows it in the Detail pane.
- Under the row's state words, *"ready"* (*"ready · waits for an approval"* while it has none) or the first thing
  missing with who acts: *"2 findings · API-12"*, *"test failed · API-12"*, *"Conflicts with main · you"*, *"Behind main · you claimed API-12"* (a ticket you claimed). A thing a
  session is on names that session, never you.
- The row says whose move it is, as the opened card's fold does. A session stuck: red **4 findings · stuck 49
  min**, *"waits for API-12"* under it (*"waits for the review"* when the review is stuck). Your move: amber **Your
  move · 1 failing check** (or your calls, an approval, the open items), with who is on the rest under it (*"API-7 on
  2 items"*), else why (*"test failed"*, *"pick a session"*).
- While its private review runs, the step it is at is written large under the row, over one bar of four sections
  (**Get ready**, **Read**, **Find**, **Finish**); the byline says **Reviewing**. As in
  [Reviewing now](../cards/README.md#the-reviews-stages). Open or folded; gone when the review ends.
- Closed, a card is its row and one line: **Not ready · 3 left before merge** (**Not ready** amber) or **Ready to
  merge · all clear** (green, nothing to open). When only a teammate's approval is left it says
  **Ready for review · waits for a teammate's approval** in blue; with checks still running it reads **waits for checks
  and a teammate's approval**.
- An opened card sits on a darker surface of its own, a little in from the band's sides. In it, in this order: the
  row; where the PR stands, its steps joined by a line (**Built** first) on the card's own surface; the **Not ready**
  fold (below); the **Review** row (below); the ticket's chat; the buttons last. Every fold is a **›** with words saying
  what it opens.
- The **Not ready · N left before merge** fold is open with the card. It has one row for each thing that is not
  green, and **N** counts them, the approval's row too. Each row has a mark, its words and, at the right, who acts: a
  session's name (a link to its screen, view only; its menu is a small **⌄** beside it, with what it does now and when it was told in its hover), **GitHub**, a teammate, or
  **You** (its hover says what you do). A finding is one row each, a teammate's comment one row, a required check that
  fails one row, a conflict one row, your calls one row each, a change a session handed to the fix session one row,
  and a merge GitHub refused or blocks one row. A criterion a finding names is that finding's row only. A green dot
  is never shown: a red diamond is critical, an amber one major, a ring minor; a finding's row has no severity word,
  its mark says it on hover, on focus or when you tap it. A **›** opens the row to the item in full. A change a
  session handed with a finding (`--finding f1`, or naming its AC) is not a row of its own. It shows in that
  finding's details as *"Asked by <session>, with this fix"*. Under the rows one muted line names the points with nothing open, *"Comments, criteria, waits, questions,
  your call: clear"*, then **2 optional checks failed · 7 passed** as a fold of the checks nothing requires, each
  with its details and **Re-run**. With no row left it reads **Ready to merge · all clear**, in green.
- A PR is **ready** when seven things hold on its head: the private review read it and nothing of it is open or
  unpushed; every teammate comment is answered and read; every criterion of the ticket is met (out of scope does not
  count); nothing is waited for (no wait mark, the PR it builds on is merged); no question for others blocks the ticket (it
  shows **Waits for a decision**, with who decides); every required check is green and it is not behind main or in conflict; nothing waits for
  your call. The **Approval** row waits for a teammate until one approves; a push that dismisses an approval is
  not a missing point.
  A row that is yours says what you do after "you": *Send to my session*, *Push*, *Re-run*, *Rebase now* or *Mark it
  ready on GitHub*. A criterion whose findings are all fixed reads *"AC 9 fixed in aa8e194 ·
  the next review confirms"*, grey: it is nobody's move.
- A session's name in the fold opens its screen, view only. Its menu is the small **⌄** beside it: pick another session there, or **Stop telling** or **Tell again**. Its hover
  says when it was told and what it does now (*"Fixing #107 · working · 2 runs going"*, what the session set with
  `prw now`, each check read, never guessed). **You** says in its hover what you do, *"you stopped telling
  API-12."* What Auto-push did sits in the **Push** step (*"pushed 4a1b2c3 · fixed 3 ⌄"*; on a phone *"pushed ⌄"*): the ⌄ opens a small panel hanging from the step, a row for each fix with the session's own words for it; a click on a row shows the teammate's comment, then the fix, code as the chat shows it. No hover box.
- Where it stands: **Review**, **Fix**, **Push** and **Merge** in four columns, a dot each with one fact under it
  (*"17:23 · 4 found"*, *"0 of 4 · stuck"*, *"0 of 2 · idle 12 min"*, *"pushed a03f047"*, *"checks, an approval"*). The row's second line says the same commit: *"pushed a03f047"*. Green is done; the stage now has
  a halo: red when stuck, blue only while something runs on it, amber while it waits (on you, on a teammate, on checks); a hollow ring is ahead. While
  a session works on a step, its dot breathes and the connector to the next step drifts; under the fact a muted line says
  what it does now (*"running tests · 2 min"*, *"waits for a build slot"*, *"pushing"*, *"rebasing"*, *"editing
  notes.md"*, *"reading the code"*). A session that is idle leaves the step still. A step that waits on a teammate
  (an approval, changes asked) is a still hollow amber dot. The "on it" times tick each second, with no redraw. With
  reduced motion on, nothing moves and the times still tick. On a
  phone the four columns stay and each fact is one word: *"done"*, *"stuck"*, *"running"*, *"yours"*, *"ahead"*.
  A PR in Your call reads *"3 of 4 · your call"* in **Fix**; its Not ready row says *"2 fix sessions ended, 1 comment
  still open"* once, opens to the comment, and carries **Start a fix session** beside the ›. While your own session
  holds the ticket, **Fix** reads *"3 of 5 · with ORD-712-orders"*, your session's full name; hover on it names the fix
  session that waits for the hold to end.
  A step's fact is never cut with "…": it wraps. While the card is **Not ready**, **Merge** is amber and names the
  first open point (*"after #109"*, then *"an approval"* once #109 has merged); the fold has a row for every open
  point (*"Waits for #109 to merge"*, then *"an approval"*).
- **Settled · 12** is the last fold of the opened Review, closed, one count for every finding, comment and change
  settled. Opened, a heading per kind (**Finding**, **Comments**, **Change handed to the session**) and a row each,
  always one line, at any width: a green ✓, the title cut with "…", and what settled it at the end (*"fixed"*,
  *"resolved"*, *"done"*). A finding opens to **What it found**, **How it was settled** (green when
  fixed), **Where**, its replies behind **› 3 replies**, and **Copy as prompt**.
- The **Review** row: **Review**, then the criteria's count, *"AC 8 of 10 met · 1 out of scope"* (it names no partly or
  missed one: each is a row of its own above), with a **⌄** that opens the review (**Summary** when no criteria were
  read), and **What it did ›** at the right, which opens the review's steps and actions in a panel, whose header picks
  any earlier run of the PR (it opens on the newest with findings; on a phone a plain select). Opened: the review's
  summary, each criterion (its **Ask ›** under its verdict), what the last push fixed, what starts the next review, **✓ Reviewed in 6 min · 6 steps**
  with the review's facts after it (*"at 4f1c2a0 · Opus · questions until 14:41"*), and last **Settled · N**. While a
  review runs, its steps show here instead of the count.
- The buttons: first **Auto-fix** and **Auto-push**, each its words then its switch (a switch you press shows its new
  state at once, dim, until `prw` answers; a failure puts it back and says why under it), then **Review now** (or **Go
  first**, **Stop**) and **Copy all as prompt** as blue links, and **⋯** at the right end, which holds its review
  session's **Open terminal** or **Reopen terminal**, **Export** and **End session**. A folded card shows no
  buttons: a click on its row opens it.
- With the PR's **Auto-fix** off, its Fixing is yours: the card says *"Fixing · you"*, it is not read again at 70 minutes, and it reminds after 4 hours.
- A PR past its state's time limit is read again from its sessions, its folder and GitHub, once a stay. When they say another state, it moves there. It is never parked for the time. A PR whose fix, conflict, check or rework session never started goes to Your call, with what the read found as the reason. Before PR Watch itself puts a PR in Your call, it reads the PR again the same way. When another state is true, the PR goes there. Else the reason says what the read found.
- **The open items.** The review's findings, your teammates' comments, the failing
  checks and a conflict with main, one row each: its mark (◆ critical red, ◆ major amber, ○ minor, ☐ a comment, ✕ a
  required check in red, a grey ✕ a check not required, a hollow red ◆ the conflict, a green ✓ a settled one), its
  title (a comment: *"lena: first words"*), **new** in small words after it, then at the end where
  it is (*"limits.ts:25"*, *"description"*), its own time when it has one, or what settled it, and a caret.
- The title: a finding's own, which the review writes in up to 8 words (*"AC 3 not met: empty cap still
  refused"*); an older finding's first sentence; a comment's first line; a check's name and the test that failed
  (*"build failed: CardUsageIT"*). A long one is cut to one line with "…"; open the row for the full text.
- The rows are grouped by who has them, each group under its name with a coloured line at its left: *"API-12 ·
  told 23:10 · no answer"* in red when stuck, *"API-7 ⌄ · on it 3 min"* in blue, **You** in amber (your
  calls, and a conflict nobody was handed; with none, no heading). A session that has the work heads its group with
  what it does now: *"ABC-39-api-201-fix · rebased · running tests · 6 min"*; a conflict handed to it is one row
  there. A failing check that is not required is no one's: a grey row of its
  own under the groups. An item whose send to the session failed stays under that session, which says when PR Watch
  sends again. Red groups come first, then amber, then blue. A row whose time
  differs from its group's says its own at its end (*"stuck 22 min"*).
- The session told heads its group with how it got the PR and when it was told; behind a fold, the other sessions
  on the ticket, which get nothing. Its name there is the session's menu when the sentence does not hold it.
- A click on a row opens it under itself; with the keys, Tab to its caret and press Enter. Opened: what is wrong in
  full, who is on it, the newest 3 replies (older ones behind *"2 earlier replies"*), then one row: where (a link to
  the line on GitHub) and **Send to my session** at the left, its mark and **Copy as prompt** at the right. Its fix
  comes last, behind **› The fix** (*"The suggested words"* for the PR's description). It stays open or folded as
  you left it; one that waits for your call opens by itself, its fix open.
- On a phone its state goes under the title, as a muted second line.
- The line under **My PRs** counts them: *"2 need you · 1 reviewing · 1 queued · 2 clean"*.
- What the last push fixed and what is new: **Fixed since 1111111: 1** opens the list.
- A PR of yours keeps one commit. With more, an amber line in **Branch** says so: *"2 commits: fold them into
  one"*. PR Watch adds no commit to a PR of yours.
- Your PRs merged within the last day wait in **Merged today**, the band's last part under a thin line: the same
  one-line list as on All ([a merged PR](../cards/README.md#a-merged-pr)), the title, then *"api #89 · you · 17:39"*,
  with its own **Clear all** and **Delete merged branches…**. No private review.
  A PR with steps to check by hand in its description adds *"Left for you · 3 steps"* and a fold of tick boxes under its
  line ([the steps](../cards/README.md#a-merged-pr)).

## Stages

![A card's Stages: Stages, a PR that waits for GitHub, with what is done, where it waits now and what is still to go, and the PR's states lit for it](my-prs-map.png)

- **Stages** is the small blue button (blue word, soft blue fill and edge) at the end of an opened card's row of buttons, after **Review now**. It opens **Stages**, a popup that
  fills the window, the same gap on every side (the page under it stays still). **Close**, Esc or a
  click beside it shuts it. The address `#my-prs/api/199/map` opens it too, for a link from a notification or a phone.
- The head says the ticket and the repo (*"API-13 · subtask of API-12 · api"* for a subtask). When the ticket has
  more than one PR, a plain **PR #109** menu picks which one the list is about.
- One line sums it up: *"9 done · now **Waits for GitHub**: checks run, then an approval · 4 to go"*. The words after
  *now* are the same open points as the card's top line and its **Merge** step.
- **Done** has a row per state the PR went through, in the order first reached, with the latest time at
  the right. A state reached again is one row with its count (*"3 rounds · 1 finding"*, *"rebased 7 times"*); two
  steps the app does in a row are one (*"Staged, Pushing"*). **Now** is the state it is in, with *"since 22:43"*.
  **To go** is the way to merged, with who does each step: an Auto switch's name while it is on (*"Merging ·
  Auto-merge"*), else *"you"*. A merged PR's **Now** is *Merged*, and nothing is left to go.
- **Done** also lists the steps the card shows done before the kept states (the review, the fix, the push), as *"from the
  card, before the kept states"*, so the count matches the card. The state it is in now is never also done.
- Tap or click a done or now row to open its when, who moved it and why under it.
- **Now** is amber while it waits (on you, on a teammate, on GitHub's checks, on an Auto switch that is off) and blue
  only while a session or PR Watch works on it. The card's **Merge** step uses the same colours.
- *"Kept from Oct 22"* tops the list when PR Watch began keeping the PR's states after it was opened: nothing before
  that day is shown. A PR with no ticket says *"No PR Watch session: its steps are not kept"*. A PR with nothing kept
  yet says so: the next check keeps it.
- Beside the list is the PR's own part of the picture in [A ticket's states](../../how-it-works/ticket-states/README.md),
  filling its side, centred, lit for this PR: the boxes it went through and the arrows it took are green with a ✓, the box it is in is amber with
  *"now"* while it waits (blue while a session or PR Watch works on it), the boxes still to go and their arrows are
  grey and dashed, and every other box and arrow is faint. Rest on a box for half a second to read its when, who moved it and why (*"3
  times"* when it came round again), or for a faint box its owner; click a box to open its row in the list.
  It shows the PR's states only: the ticket has its own map. Under 560 px
  the diagram sits in **› The diagram** under the list and scrolls sideways inside its own frame.
- The legend is one line at the bottom. **−**, the percent, **+** and **Fit** sit at the top right. Pinch or **⌘** + scroll
  zooms around the pointer, up to 400 %. Zoomed in, scroll or drag to move the picture, and **Fit** goes back. Each opening
  starts at **Fit**.
- It is read when it opens and when you pick another PR, not on a timer.

## The private review

- With automatic review on, every PR of yours is reviewed by itself (a draft too), and again after each push or
  edit of its title or description, once you stop. An edit alone gets a short pass on the title and description: it
  checks what they claim, and the code's findings stay as they are. It runs in the My PRs queue, its own number at
  once, within the size and daily limits. An edit gets its pass whatever state the PR is in, once no session works
  on it.
- **Review**, the flow's first step (Private review; on by default; also in Settings → Automation, and
  in the menu-bar panel), turns that off for your PRs alone: no private review starts by
  itself, the ones in the queue leave it at once, and a running one goes on. **Review now** on a card still runs one.
  On again, each PR of yours new or pushed meanwhile goes in the queue at the next check. Automatic review off stops
  them too.
- After the first review, a push gets a recheck, as others' PRs do: it reads what changed since the last review and
  the code around it, checks each earlier finding (fixed, still there, or no longer true), and raises a new one
  elsewhere only for a real defect (wrong behaviour, data loss, a race, security). A finding you marked Done or Not
  relevant is never raised again. The card says *"recheck since 984cff9: 1 fixed, 0 new"*. A full review comes back
  with **Review now** (not with **Go first**), and by itself when the PR changed a lot since its last full review
  (40 % of its lines or more; measured when a push adds commits, not across a rebase) or a merge commit came since
  the last review (Update branch: it can hold any edit).
  A fix the review read while it was staged, pushed as it was read, gets no recheck: the new head counts as reviewed and
  the findings it fixed are Done at the push. One more change after the read, or a fix to a teammate's comment alone,
  gets its recheck as before.
- The review keeps what it read of the ticket and its story. An edit of either, or a new Jira comment on either,
  makes the review out of date. The card says *"Changed since its private review: ABC-123 edited"*. A recheck then
  starts by itself, with no wait for your pushes. It reads the ticket again first and checks each criterion again.
  This needs My tickets' Jira login.
- The review also keeps which files of your reference repos it read. A change on their main to one of those files makes
  the review out of date. The card says *"Changed since its private review: architecture changed"*. A short pass then
  checks only that change against the PR. A change to other files changes nothing. With no reference repos, nothing is
  kept.
- A rebase of yours that changes no patch needs no new review, as after **Auto-rebase**: when `git range-diff` finds
  each commit the same (and no merge commit), the review moves to the new head, findings and marks kept, their lines
  moved, and the card says *"carried over from 1a2b3c4 after a rebase on main 20abf1d"*. A PR built on another one,
  rebased onto that PR's new head, too. A rebase that also changes a patch is a push as always.
- A new PR or a push is queued by the check that sees it: the same check that reads the cards, right after it.
  Until then the card says **Starts by itself**, with no Review now. In Manual only Check now finds it; while shut
  down nothing does.
- **Review now**, on every other card no review runs on or waits for, runs one now: a full review, the whole PR and the
  ticket's criteria again, also at a head reviewed before; findings you marked Done or Not relevant stay settled.
  **Go first** moves one ahead of your others (with every My PRs worker busy it asks how, as on others' PRs). **Stop**
  ends one that runs. A private review you paused from the Review queue says *Paused · goes on next*, with **Go
  first** and **Stop**.
- Its session may only read GitHub (`gh pr view`, `diff`, `checks` and `list`, `gh run view` and `list`) and
  writes only its findings, and its steps into a status file on this Mac. No lock, no comment, no approval, no
  status on GitHub. Its card shows the steps as a reviewing card of others' PRs does: Lock, Comments and Verdict
  are skipped (*"a private review: no lock on GitHub"*), the others live with their action counts; when it ends,
  the Review row's last line, **✓ Reviewed in 4 min · 3 steps done, 3 skipped**.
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
  while you have its terminal open; a question your session asks later opens it again with its memory. The card shows no
  ended text; only the action log says *"closed: nothing to answer"*.

## Findings

- Each: what is wrong, where (a link to the line on GitHub), a small fix in its fold **› The fix**. A long fix
  folds; **Show all** opens it.
- The critical ones come first, each with the word **critical**.
- Under them, folded, the ticket's criteria, named as the ticket names them: *"AC 6 of 7 met · 1 out of scope"*, or
  *"Definition of done: 2 of 2 met"* for another heading. Each row is in the ticket's own words, with its verdict
  on the right (amber when partly or missed), and under it the file's name and line in blue (the full path on hover)
  and the test's name, cut where its line ends. The ticket's numbers show only when it has
  them, else a bullet. Criteria out of scope are rows of their own at the end of the list, in full, with
  *"out of scope"* at the right in the muted tone; then where the criteria came from: *"From ABC-12 · Acceptance criteria"*.
- A ticket with no criteria, nor its parent: *"ABC-12 has no acceptance criteria · checked against the
  description"*. The review never makes some up.
- One about the PR's own text says *"description"* (or *"title"*) where a file would be, its fold the suggested text.
  Edit it on GitHub: the edit gets the next review, as a push does. Its **Copy as prompt** names the PR description
  in place of a file and line.
- Mark each **Open**, **Done**, **Not relevant** or **Left as is** (a smaller fix taken, settled but not fixed).
  **Fixed locally** shows when the review read your fix in your checkout and you have not pushed it yet (below); the
  push makes it **Done**, and so does a later review pass that reads a head without the problem while nothing is staged.
- **Copy as prompt** on a finding, or **Copy all as prompt** for the open ones: the findings as text, to paste into a
  session already open in that repo. It says only what was found: *"Review finding"*, the place, the problem and the
  suggested fix (several: *"Review findings (2)"*, numbered). It tells the session nothing to do: no fix, test, commit
  or push steps; that is your session's and your call.
- **Send to my session** at the left of its row, or **Send all to my session** in the card's bar: the finding (or the open ones)
  goes to the PR's ticket's Claude session (below) at once, each by its id, in the words of **Copy as prompt**, with the
  command that answers it (below); also with the PR's Auto-fix off, as a press is yours. The toast says who is told
  (*"api #199: f1 to your session; telling API-12"*). With the PR's Auto-fix on, a finding told by itself shows
  *"sent to API-12 at 20:58"*, muted, in place of Send, until your session answers it; a press meanwhile sends nothing
  (*"Already with your session since 20:58"*), and **Send all to my session** is gone while every open finding waits
  so. Only on the Mac itself.
- Under each finding, what your session and the review said about it, one plain line each: *"API-12 · 22:31 ·
  fixed locally"*, *"review · 22:33 · read it: f1 fixed locally against 3ecfc7d"*, newest last; past 3 the older ones fold
  (*"2 earlier replies"*).
- While findings are open the card ends with *"The next private review starts after a push."* (with the repo's Auto
  review off: *"After a push, Review now starts the next private review."*). The review reads GitHub, so a fix only
  on your Mac is one it cannot see. With the PR's Auto-fix on and no session on its ticket, the note of what waits
  for one (below) stands there instead.

## Your teammates' comments

- Each review thread a teammate started on a PR of yours is a finding of its own group, **From
  reviewers**, under the private review's. Opened: its first comment in full (*"lena · 14:05 · …"*), *"outdated"*
  when GitHub says so, its replies (the newest 3; older ones fold, *"2 earlier replies"*), then one row: its place
  (*"src/db.js:42"*) opening the thread on GitHub, a status box (reads **Mark**; **Open**, **Done**, **Not relevant**, **Left as
  is**) that marks it here only (nothing changes on GitHub) and **Copy as prompt**. One you started yourself does
  not show.
- A teammate's comment in the PR's conversation shows the same way, and so does a review's own text when it says more
  than a few words. In place of a file and line it says *"in the conversation"* or *"in a review"*, and its link opens the
  comment. Its text shows whole; past 6 lines it folds. GitHub cannot resolve one, so **Done** or **Not relevant**
  closes it here. A comment of yours after it answers it, and **Post** puts its reply in the conversation. Bots,
  hidden comments, PR Watch's own notes and a review that says only *"LGTM"* do not show.
- Your reply last: *"answered, waits for lena"*, muted, not counted. Their next comment opens it again. Resolved on
  GitHub: *"resolved"* at the next check, muted, not counted.
- A review's note that your session left as it is, with no reply: *"not changed"* with its why, muted, not counted.
  **Merge** does not wait on it. GitHub cannot resolve such a note, and no reply goes under it. A reply your session
  drafted still waits with **Post**.
- An approval whose inline comments are all answered or resolved does not show. Its text alone holds nothing.
- The card's word counts them with the private review's open findings (*"2 findings"*). A change request outranks
  it: amber *"Changes requested by sam"*, until sam approves or the review is dismissed. A review's lock (*"Reviewing ·
  …"*) is no change request.
- **Copy all as prompt** takes the open ones too, each with its place and its link.
- With the PR's own **Auto-fix** on, each new comment goes to the PR's ticket's session (below), once: who, where,
  what it says and its link. Nothing goes for your own comments, a thread you answered or one you marked. With no
  session on the ticket PR Watch starts its own for it at once, as for a finding (below).
- Your session then says what it did with each comment, as with a finding: under the comment, *"fixed, staged"*
  (green; *"fixed, pushed 4a1b2c3"* once the push **Auto-push** asked for carried it, *"· replied"* once its reply is
  up), *"your call"* (amber: the card shows **needs your call**, and it counts in **Needs you**, the panel and the
  menu bar) or *"not changed"*, each with why. A fix goes to the review, which reads your local work again;
  **Auto-push** waits for every open comment as for every finding, then PR Watch pushes their fixes together.
- A comment left to you is settled by you: mark it in its status menu, post a reply, or answer it on GitHub; or tell
  your session what to do, and its next word replaces the call. A teammate's comment your session had not seen when
  it spoke opens the comment again, and it waits for your session's next word.
- A reply your session drafted (its `--reply`, optional) waits under its comment with **Post** (for a fix, once the fix
  is pushed): one click posts it on GitHub in your name, in the comment's thread, once. With **Auto-push** on, your
  session posts a fix's reply itself once its push is seen, by the same path (`prw post-replies <repo>
  <pr>`). `prw waiting <repo> <pr>` lists what a PR still has to post or push, one line each. With **Post every reply** on (Settings → Automation, on by default) a *"not changed"* reply goes up the same way:
  after the push, or at once when no push is due. That comment then shows *"waits for lena to read your reply"*, and
  **Merge** waits until lena replies, resolves the thread or approves after your reply; an approving review's note holds
  nothing. Off, a *"not changed"* reply goes up only on your click. A reply of yours in the thread on GitHub, or the
  thread resolved, takes the draft and **Post** away. Before each post PR Watch reads the thread on GitHub again, so a
  reply your session already posted itself is never posted a second time. A post that timed out may have landed: it is
  not posted again until the next read settles it (your reply there, or **Post** comes back).
- After the push, your session follows its own rules, as PR Watch's messages ask: it replies, resolves the threads
  that are fixed, and keeps open, with a reply saying why, the ones it disagrees with or that wait on something. PR
  Watch itself never resolves a thread.
  With **Private review**, PR Watch reopens the fix session after the push to resolve the fixed threads.
- Read at every check, every open PR of yours, one GitHub query per 10 PRs.

## A change handed to the fix session

When the ticket's session (or any session) gets an answer a PR needs, such as an architect's call, it hands that PR's
fix session the change through PR Watch, never as its own message: `prw change <repo> <pr> "<what>"
[--why <link>]`. It prints the change's id (`h1`).

- **On the card** it is an open item under the session it went to, *"h1 Drop the lock's timer · handed"*: opened, what
  to change, who handed it, the link, and what the fix session did. It counts in **Open**. With no session to take it
  yet, it is under **Nobody yet**.
- **The fix session** is told it at once, with Auto-fix on or off. It makes the change, runs the tests, stages it,
  then says it is done in its worktree: `prw settled <repo> <pr> <h-id> fixed "<what it did>"
  [--folder <path> | --diff <file>]` (`no-code` when it stages nothing, `no-change` to leave it as it is). The review reads that local work again, as it does a teammate's comment fixed.
- **Auto-push** waits for every handed change as for every finding: one not done holds the push (*"h1 waits for the
  fix session to say it is done"*). Once it is done and read, and the fix session said its fixes are staged, PR Watch pushes it, also with
  no finding fixed, and the push names it: *"h1: handed by ABC-10 · Implementing: Drop the lock's timer"*. The
  card then says *"pushed"* for it.
- **A change that moves the branch** (*"… onto 4a1b2c3"*) needs no answer once a newer change is handed or the PR's head
  is that commit. The card says *"replaced by h3"* or *"done in 4a1b2c3"*, and the change no longer holds the push or
  the merge.

## Findings reach your session by themselves, PR by PR

pr-watch tells your PR's ticket's Claude session its findings, and carries what that session and the review say
to each other: nothing to copy, nothing to join, nobody watches a file.

- **Fix**, the flow's second step (Auto-fix; on by default; `auto_fix.on`), sends nothing
  itself: on, each card gets its own **Auto-fix** switch, at the left of its bar, with **Auto-push** beside it, also
  with nothing open. A new PR of yours starts with both off, so you read its findings and decide. The PR of a ticket you
  started **Fully automatic** (My tickets, Start) starts with both on, the moment PR Watch first sees it: it is fixed
  and pushed with nobody pressing anything. A PR you turn off stays off (kept in the state folder, `autofix.json`).
  **Auto-push** is greyed while the PR's Auto-fix is off. The **?** after Auto-fix, Auto-push or Auto-rebase, says
  what it does on and off, and its default.
- A card's **Auto-fix**, off: pr-watch tells that PR's sessions nothing by itself, so you read its
  findings and mark what you do not want first; **Send to my session** is yours and still tells the ticket's
  session, which lists the findings and asks you before it changes anything. Turned on: its open findings (none
  marked Done, Not relevant, Left as is or fixed locally) go to the ticket's session now (while its review
  runs, or with nothing open, the next ones will), then each new review's result by itself; the session and the
  review settle each one together (below), and what both agree the session builds in your checkout, runs the repo's
  tests, stages (`git add`) and says so to the review with the staged diff. It does not commit or push yet:
  **Auto-push** tells it to once everything is settled (below); turned off, both stay yours. Under the card's
  sentence, small: *"told 12:41"*. Each
  flip is a line in Activity. Fix off hides the switches and stops what they send; on again, each is as you left
  it.
- **Which session: one per ticket and repo.** Every PR of a ticket in a repo tells the same Claude session, chosen once,
  with nothing to set. A story with PRs in several repos has one session per repo. The PR's ticket is the story of the
  Jira key in its branch, title or description: a subtask counts for its story, read from your tickets folder (where the
  jira-ticket skill files each subtask under its story) or, with a Jira site set, from Jira in the background, with no
  Claude session; with no Jira login, the key itself. A PR with no key is its own ticket. The first of your Claude
  sessions open on this Mac that works on the ticket (in a clone of the repo on the PR's branch, on another branch of
  the ticket, or with its key in its name; never one pr-watch started; one in a clone of the PR's repo first) becomes
  its session, and keeps it also on another branch or after `/clear`. A session named for the story goes next: named
  with its key, the PR's key, or its label (the name after the key in its ticket folder's `WORK.md` title, as `UPL-752`
  in `# ABC-120 — UPL-752: Retry the upload`). A session named for another story is never picked, even on the PR's
  branch, and such a pick made before goes at the next send. So does a pick of a session outside the PR's repo, once one
  in a clone of it is on the ticket. A session that claimed the PR, or one you gave it, stays. With the PR's Auto-fix
  on, it is told the open findings with no press, then each new review's result, a mark you set on the card, and each
  answer of the review, through Claude Code's own session messaging, sent to that session's own socket, never to a
  name. The card's sentence names it, *"**API-12** **⌄** was told 2 findings at 22:32"* with *"picked by PR Watch"*
  under it, the session's latest request in its name's hover. Another session on the ticket gets nothing, and the
  card says so behind a fold under the sentence: *"1 other on this ticket gets nothing"*. The session's name opens its
  screen, view only, wherever a card names it. Its menu is the small **⌄** beside it (**API-12 ⌄**, **ABC-123's session ⌄**,
  or **a session ⌄** while nobody is told) when you have another session to switch to. Under **Switch to:** it lists only your own sessions in a clone of the PR's repo, the ticket's first, then
  the others, the most recent first. A session PR Watch started is never listed, nor one in another repo. With none, there is
  no **⌄**, and **Stop telling**, **Tell again** and **Start a new fix session** are in the card's **⋯** menu.
  A pick asks first: *"Send #199's 2 findings to API-7 instead of API-12?"*, **Send** or **Cancel**. The one you pick is
  told by every PR of the ticket in that repo from now on (*"API-12 is on 2 findings"*, *"given #199 at 14:52"* under
  it). The menu's last row is **Stop telling** (or **Tell again** once stopped). After Stop telling, nothing goes to
  that session, not even **Send to my session**, until you pick it again. When the ticket's session ends, PR Watch says
  so once (in actions.log) and the card asks which one is next; nothing is told meanwhile, and one that comes back is
  the ticket's again.
- **Two of one name.** Two sessions with the same name each show their folder in the menu (*"API-12 · api-2"*). With
  the same folder too, each also shows when it opened. A closed window's session, left exiting, is not listed. A
  session you rename or resume stays the ticket's, under its new name.
- **A session claims its PR.** PR Watch's own pick only proposes. The session that works on the PR runs
  `prw claim api 199` (`unclaim` lets it go): from then on the sentence says *"API-12 is on 2 findings"*
  (*"claimed #199 at 14:52"* under it), PR Watch tells it and only it, and never picks another over it. PR Watch takes the claimer to be the
  session of yours that holds the PR's ticket (by its folder, branch or name), else "a terminal". Every message says how to claim and how to answer. The claim lasts until `unclaim`, until the PR closes or merges, or until the session ends.
- **The first message says why.** It tells the session why the PR is its own. It names the story, and says whether
  the session claimed the PR, you gave it, or PR Watch picked it. A session on another branch, or in another repo's
  folder, is told to fix the PR in a worktree of its branch. Its checkout stays as it is. An answer or a
  claim on a PR merged or closed changes nothing, and the command says where the ticket's open items are.
- **Every message gets an answer, or turns red.** A session answers with one command: `prw ack api 199`
  (taking it: *"API-12 is on it · 3 min"*), `prw settled api 199 f1 not-mine "<why>"` or another outcome; only the
  session told, or the ticket's own, may answer. An ack with no id takes only what is still open; a finding already
  settled keeps its answer. A teammate's comment told to it counts too, by its label (`c14701`), and its owner line
  shows under the comment; the 20 min stuck clock below covers findings and teammates' comments, not checks. No answer in 10 min: one reminder,
  or, with the PR's Auto-fix on, PR Watch's own session takes the PR (below). In 20 min: the item says *"Stuck 22
  min: API-12 has not answered · nudged at 15:02 · switch the session above"* in red, the card turns red (*"2
  findings · stuck 22 min"*), its sentence says *"**API-12 ⌄** has not answered 2 findings for 22 min"*, and you get
  one notification, by your notification settings. Each item gets these once; a finding marked or a check turned
  green owes nothing. The session's name in the card's sentence is the one place to switch: pick another session
  there, and the stuck items go to it at once.
  **Open its window** shows a session PR Watch started. The same clock runs for the review: your session's question
  it has not answered.
- **A session held by a prompt.** A session that waits at a prompt in its window gets no reminder, and PR Watch does
  not take its PR. Its items say *"Waits for your approval in its window"*, and the card needs your call. Its 10 and
  20 min count again once you answer the prompt. **Open terminal** shows the prompt of a session PR Watch started.
  PR Watch's own sessions may always run `prw`, so their answers never wait on a prompt. Its own fixer
  runs only the words pr-fix answers with, such as `ack`, `reply` and `report`: a comment cannot make it turn on
  Auto-merge.
- **Not mine.** The session's words go on its items in amber: *"API-12 says not mine, 12:39: "#199 is API-7's
  PR""*. Nothing more goes to the session that said no, and PR Watch never picks it for the PR again.
- **Nobody claimed it.** The card's sentence says *"Your move: 2 findings wait for a session ⌄"*, each open finding
  *"Waits for a session"*, and the Not ready row offers **Start a fix session**, or says *"<name> holds it"* while your own session
  holds the ticket. With nothing open, the row is gone. The note under the sentence gives the claim command. With the PR's Auto-fix on and no session on the ticket, PR Watch starts one itself at once, named by its job,
  ticket, repo and PR (`UPL-752-api-199-fix`; started again, `-2`). It follows PR Watch's own fix skill, `pr-fix`, never your own
  skills or workflow. Without that skill installed it does not start, and the card says why. Its first prompt carries the story's decisions and names the session it answers to. Told about another PR
  of the story, it gets a worktree of that PR's branch first (`<state_dir>/checkouts/.dev/<repo>-<PR>`), and the
  message names it; that worktree goes when the PR is merged or closed. With the PR's Auto-fix off the row shows
  only once something was sent, and there is no note.
- **PR Watch's own session.** It works in a worktree of the PR's branch in PR Watch's own clone, never your
  checkout, in its own window. The card says *"Auto-fix: started ABC-123's session · fixing f1, f2"*, with **Open
  terminal** to watch it, and it becomes the ticket's session. A guard holds it to its limits, whatever a comment
  says ([Reviews with Claude Code](../../reviews/README.md#the-skills)). One that cannot start says why in amber and
  needs your call. A failed start is retried at each check, and the 3rd in a row is your call, with what the read found.
  A session you open on the ticket first is used instead, and with Auto-fix off nothing starts.
- **Your session is gone or silent.** With the PR's Auto-fix on, PR Watch's own session can take the PR from the
  ticket's session of yours. It does so when findings or comments wait and yours has not answered what it was told
  for 10 min.
  The row says *"PR Watch's own session fixes this: no session of yours answered in 10 min"* (or *"API-12 ended"*),
  with **Open terminal**. It gets what yours was told and has not answered: findings, failing checks and teammates'
  comments, on every PR of the ticket. Your session, if it claims or answers for the PR later, is told it is taken;
  picking it in the session's name menu on the card gives it back. A session PR Watch started is never taken from. A fix
  session that ended with work waiting is started once more, a third never.
- **Your own work comes first.** When the repo has a **Local folder** and your branch there has commits not on
  GitHub, or its checkout has uncommitted changes, PR Watch's own session does not start and does not push. This
  holds for every PR of the ticket. The card needs your call: *"Not fixed by PR Watch: your local branch … has
  commits not on GitHub. Its own session starts once that is cleared"*. Push it or put it away, and it starts at the
  next check. A branch that is only behind, after a force-push, holds nothing.
- **After its push.** A session of yours that opens on the branch later hears once: *"PR Watch pushed 4a1b2c3 on
  feature/…: pull before you work"*. PR Watch's own session ends once nothing is left for it: no finding, comment or
  failing check, no fix waiting for its push, and its replies posted. It closes when it next pauses (10 min at most).
  Giving the PR to a session of yours on the card ends it too: it is told the PR is no longer its, and its claims
  and answers are refused. A new finding or comment later starts one again.
- **Every open item has an owner.** Under each open finding and failing check, who is on it and since when:
  *"Sent to API-12 at 14:52"*, *"API-12 is on it · 3 min"*, *"API-12 is idle · 12 min"*, *"Waits for a session"*. A failing check of your PR,
  once its short pass read it, is a red required check: PR Watch runs it again once per head (`gh run rerun <run>
  --failed`): *"PR Watch ran it again at 14:50 · running"*. Still red after that, it gets its own session, named
  `API-12-api-199-check` (Check pass on), which fixes it, stages the fix and says so; PR Watch pushes it. That line then
  reads *"API-12-api-199-check is on it"*. Nothing is told to a session that is already working. If the session cannot
  fix it (the runner, a secret, another repo), the card says *"needs your call"* with its reason.
- A reply on the card names the session that ran the reply command, never the one PR Watch told.
- A message Claude Code holds for your approval (the two sessions run in different permission modes) says
  *"waiting for your approval in API-12"* on that line, with one info in Errors; the next one still goes. One its
  session did not take within 2 min says *"not delivered"*, with **Tell again** in its name's menu; **Copy as prompt** stays.
  A message that did not reach the session goes again when it runs in a new window, when you pick another, or on
  **Tell again**.
- At a prompt, with the PR's **Auto-fix** on and **Show waiting PRs when you start Claude** on (Settings → Claude
  Code: one hook in `~/.claude/settings.json`), a session on that branch not told yet hears the open findings once
  per review, with the command that answers them, when it is the ticket's session or the ticket has none yet (then
  it becomes it). A Claude Code without session messaging is told only this way. A session on another branch, or
  another one on the ticket, hears nothing.

## Your session and the review: a thread under each finding

- **Your session answers with one command**, named in every message pr-watch sends it:
  `prw settled api 199 f1 fixed "fixed locally"` (the outcomes: `fixed`, `no-code`, `no-change`, `not-mine`; several findings: `f1,f3`; every open one: `all`). pr-watch
  keeps it in the finding's thread, under it, and types it into the review's window: the window of its pass while it
  is open for questions, else its session reopened with its memory, else a new session with the review's findings and
  the PR's diff. While a pass of the PR runs, it waits: that pass answers once it ends. The review answers with the same
  command, and pr-watch brings the answer to your session (also with the PR's Auto-fix off: your session asked).
  The answer comes back even when a newer pass has since recorded the finding as fixed.
- **A teammate's comment your session fixed locally**: the review reads that work and answers by the comment's id
  (`c14628`), *"ready to push"* included. Your session's own word on a comment goes with `prw settled` (or `prw your-call`),
  and a fix names its folder or diff as a reply does.
- **The review never asks in its own window**, because nobody reads it: it runs the reply and its marks itself. If
  it asks anyway, the card shows the question at once (*"the review asks: …"*), and **Open terminal** answers it.
- **A reply reads as written**: its lines, its lists, its code as code blocks. One longer than 6 lines shows its first
  6 and **Show all**. A diff goes as a file, never in the text: `prw settled api 199 f1 fixed
  "fixed locally" --diff <file>`. The card shows it as one line, *"staged diff · 2 files, +6 −0 ·
  Show"*, that opens to it; the review gets it whole with the reply. A diff pasted in the text folds the same way.
- **A failing check takes your session's word too.** `prw settled api 199 check:labeler no-change
  "not required"` keeps it under the check in its **Open** row, as a finding's thread. It goes to no review, since none
  answers a check, so it waits for nobody. The session's ack and the check's owner line stay as they are. A check
  that does not fail now is refused, and the command lists the ones that do.
- **Waiting means a question.** A reply that asks something (a question, a request, *"fixed locally"*) waits for the
  review's answer, and its finding says *"waiting for the review's answer since 22:27"* in amber, with why when there
  is one: *"it reaches the review once its pass ends"*, *"nobody answers: …"* (with one warning in Errors), *"typed into
  its window but not sent: Open terminal and press Enter"*, and after 5 minutes *"the review's session runs but did not
  answer (busy): Open terminal shows it"*. *"noted, ready to push"* asks nothing: nobody waits. While a question waits,
  the review's window stays open, its time open for questions counting from your session's last message. While the
  review owes an answer on a finding still open, its window does not close at all. If it closed anyway (Claude Code
  quit, the Mac slept), PR Watch reopens it at the next check with that question. A new pass answers it first.
- **The review and your session settle each finding together; the better fix wins.** The review offers its best
  fix, checked to close the problem (its other instances, transactions at the same moment, retries, ordering, the
  ticket's promise); a fix that only narrows it is never offered as the fix, and a fallback (*"name it in the
  CHANGELOG"*) only beside the full fix, saying what it leaves open. Your session takes the fix, or answers with a
  better one or with evidence; it may read the code, run the tests, the ticket and the reference repos first. The
  review checks that answer as it checked the code and gives in only to evidence. Each round must bring something
  new: a repeated position, or 3 rounds without agreement, make the finding **your call**, with both positions under
  it, one line each; pick **The review's fix** or your session's in its box (final: your session is told to build
  it, also with the PR's Auto-fix off), or mark it yourself. A better fix both agree on replaces the review's on the
  card. Under each finding: *"debating · round 2"*, *"agreed: <the fix> · your session builds it"*, then
  *"agreed: <the fix> · fixed, checked by the review"* once the review read the staged change, *"agreed: not a problem
  (<why>)"*, *"left as is: <what stays open>"*, or *"your call"*. The card's state says what is left for you:
  *"all agreed · ready to push"* (*"all agreed · PR Watch pushes it"* with Auto-push on) once a fix is staged, *"Not ready · 1 left"* while a finding is
  fixed locally and nothing is staged; a finding gone to
  you adds the amber *"needs your call"* under it; a settled finding waits for nobody's answer. A finding fixed is
  Done once the review sees the fix at a pushed head. A mark you set in the box is final: the review cannot change
  it, and your session is told.
- **Auto-push.** A switch beside a card's Auto-fix, on unless you turn it off. Once every finding is settled, and
  every teammate's open comment (your session said it fixed, read by the review since, or not changed), and your
  session said its fixes are staged (`fixes-staged`) and the review read them, PR Watch pushes them: folded into the
  PR's one commit in its own clone and force-pushed with a lease on the head the review read, not added as a second
  commit. A message your session staged replaces the commit's message in that fold. It posts the session's push note
  and its replies to the comments fixed. No session is told to push, and none commits or pushes. A push made meanwhile by someone else is never overwritten: the PR goes back to review. One job
  holds a PR's branch at a time (conflict, rebase, fixes, check, push, in that order); a push that waits says *"waits:
  the rebase job holds the branch"*. A session that sent its change under another PR's comment ids is not stopped:
  the card names the ids in one line and the change is read as it is. A push's change over the head reviewed that is the
  change the review read counts as reviewed. The Push step says *"pushed 4a1b2c3 · fixed 3 ⌄"*
  and the ⌄ lists each fix (a handed change and another PR's comments too); under the card's sentence, why PR Watch did not push: your checkout is off the PR's branch, or has changes the
  review did not read (put them away and it pushes). The push also waits while your own branch of the repo (its
  folder in Settings) has commits that are not on GitHub, its checkout has uncommitted changes, or you are rebasing it:
  the Push line says *"the push waits: your local branch … has commits not on GitHub"*, and the next check pushes once
  that is gone. After the push, your branch moves to the pushed head when it sat at the old head in a clean checkout;
  otherwise it is left alone. Your session settles the threads by its own rules (`prw threads`, `prw resolve`): PR
  Watch resolves none, and the note and the replies are posted for it. A note from the session's file is kept with the
  staged fixes and posted once, after a push that lands. With Private review on, the review reads fixes of its own
  findings before the push (the card is *In review* meanwhile). A fix that is no commit (files outside the repo, or
  only the description, which PR Watch edits when your session says `prw pr-edit <repo#number> --body-file <file>`; no
  session runs `gh pr edit`, the guard refuses it): nothing is staged, PR Watch posts the replies your session wrote and pushes nothing, and the
  findings fixed that way are done. A fix that is already in the pushed head (the review agreed on the finding, and the
  fix came with a rebase or your own push) is settled the same way, `prw settled <id> fixed` with nothing staged in a
  clean worktree at that head: the review reads the head again. With nothing staged, a reply that speaks of a change is refused until its change is
  staged in the PR's worktree; a branch that diverged from origin is refused with "rebase onto origin/<branch>". Off: the fixes stay staged for your push, into the PR's one commit.
- **Push**, the flow's step after Fix (Auto-push; on by default, greyed while Fix is off; `auto_push.on`,
  each flip a line in Activity). Off: no card shows its Auto-push, the settled fixes stay staged for your push
  (*"all agreed · ready to push"*), and PR Watch pushes nothing. On again, each card's Auto-push is as you
  left it.
- **What needs your call.** A finding gone to you, a teammate's comment your session left to you, or a push only you
  can clear: under the card's state, an
  amber *"needs your call"* (*"· 2"* for more), the card opens and comes first, the top of the page shows **Needs you
  · 2** (a click opens the first), the menu-bar panel and the icon's count show it too, and each new one notifies
  you once.
- **Review before the push.** Fix in your checkout and push once: when your session says *"fixed locally"* (or its
  Auto-fix had the fix staged), the review reads that work, against the head it reviewed, and answers per finding.
  It reads only the fix your session's reply names: `--folder <path>`, `--diff <file>`, or, for a reply that says
  fixed with neither, the folder the reply runs in. A teammate's comment your session says it fixed names its fix
  the same way. That folder must be a clone or worktree of the repo on the PR's
  branch; else the reply is refused at once in your session: *"Say where the fix is: --folder <your worktree> or
  --diff <file>"*. It only reads there (`git status`, the commits since that head, `git diff`). Each finding it
  sees fixed is marked **Fixed locally**, each one still there is said open again; a new finding only on a line your
  work changed. Once nothing is left open it says *"ready to push"*, and, once the fix is staged, the card says **all agreed · ready to push**.
  A push of exactly that change needs no new review: the review moves to the new head (*"reviewed before the push"*,
  its summary *"At 3ecfc7d, before the push: …"*, the head it was written at) and the findings fixed locally are
  Done. A push with anything else in it (more changes, other spacing, a rebase), or with a finding the review left
  without a word after its read, is reviewed again. New files count once they are `git add`ed.
- **A push your session announces, the review reads, and that reading is the head's review.** It records what the
  push fixed, what is new and what is still open, as a private review does; the private review queued for that head
  leaves the queue (Activity: *"already read by the review answering your session"*), so the head is not reviewed
  twice. While it reads (a review's time limit at most, and only while its session runs), no private review of the
  PR starts and **Review now** says so; a reading stopped before its end records nothing, and the queued review runs
  as before.
- The threads of a PR go when it is merged or closed. Channels are gone: the first update without them closed each one
  an older version had opened, with a last message in it saying why.

## Behind main, or conflicts

A branch behind its base says so in red: *"Behind main (20abf1d): 3 commits of main are not in this branch."* (the
repo's Stale main check is red, or the base's head is not in the branch), or *"Conflicts with main."* (with the
files, once Auto-rebase or the conflict check has tried it). When the Stale main check is red, **Behind main**
opens the PR, where **Update branch** is; its hover is the check's words. A PR built on another open PR stays
quiet when that PR moves and nothing conflicts: grey **Base moved**, folded with the others, its line muted: *"Base
moved: 1 commit of feature/x (#72) is not in this branch."* Rebasing it on every push of that PR is churn; the
rebase that counts comes when that PR merges, and Auto-rebase does it. A conflict with it is red **Conflicts**; a
rebase of it that skipped stays red. A base branch no open PR has is named in red: **Behind release** (a long name
cut, whole in its hover). A card moves to Behind main or Conflicts with main one check after GitHub first says so:
GitHub is wrong for about a minute after a push, so one read is not enough.

- **Solve** on the conflict's row starts a conflict session for it: PR Watch rebases the branch in its own clone, replays
  a resolution it has seen before (no session then), or starts `conflict-<ticket>-<repo>-<pr>`, which solves the files
  and stages them. PR Watch pushes with a lease. The row says who is on it; if the session cannot tell which side
  should win, or the branch moved on GitHub, the card shows a call. Nothing is sent to a session working on something
  else, and your own PRs get no separate suggestion. With **Solve conflicts by itself** on (Settings → Automation, on by
  default) PR Watch presses it for you, once per main and PR head.
- A PR whose folder holds a stopped rebase of its head stays in **Conflicts with main**, whatever main does next.
  Its row has no **Rebase now**. A **Rebase now** refused there names the session that holds the PR. With none, it
  says that no conflict session runs and that **Solve** starts one.
- A stopped rebase left in a PR's folder never stops a session from starting. PR Watch gives it up first, unless a
  session works in the folder, and no card says "Unsaved changes" for it. A PR that sat in **Your call** for it goes
  back to **Fixing** at the next check. Real leftover files still wait for **Keep** or **Set aside**.
- PR Watch's own fix session never blocks the conflict session. PR Watch closes it and the conflict session takes
  the PR. Auto-fix takes its conversation up again later.
- A rebase or a conflict session refused at two checks in a row is listed in **Health**, with the PR and the reason.

- Its **Copy as prompt** copies the branch's state only: *"Branch behind main: main is at 20abf1d; the branch's base
  is 3f2c1d0."*, and *"Conflicts with main in: ..."* when there are, with the suggested resolution when there is
  one. No fetch, rebase or push steps.
- The line goes at the next read once the branch has its base's head.

## Auto-rebase

The **Auto-rebase** switch at the right of the **My PRs** title (off by default; also in Settings → Automation, and in the
menu-bar panel) rebases a PR of yours that is behind main and pushes it, by itself, at
each check: when main moves, and also one that was behind already. The cost first: every push reruns CI, and where
the repo dismisses approvals on push, it drops them. It is one switch for every repo, with none per repo: it only
ever rebases your own PRs. Turning it on asks first. Turning it off does not.

- Only your own PRs whose base is main, from a branch of the repo (not a fork); never while its private review runs;
  inside the working hours, not while shut down.
- It works in a copy pr-watch keeps, never your checkout. It runs the repo's **Auto-rebase check** (its **⋯** in
  Settings → Repos & rules) before it pushes, then pushes with `--force-with-lease`: a push made meanwhile is never
  overwritten.
- A PR PR Watch's own session is fixing: its worktree moves to the new head, its changes kept, and the session is
  told. That session never stops the rebase: a rebase stopped in the folder is given up and run again, unless the
  session has a file of its own staged or unsaved there. A conflict is the conflict session's to solve. A session of
  yours in the folder still stops the rebase.
- Each push leaves one comment on the PR, with only what its readers need: what it was rebased on and why, the new
  head and the old one, whether the changes stayed the same (or the files whose patches changed: worth a second
  look), and the check, when one ran:

  > Rebased on main 20abf1d after #72 merged: new head 9f8e7d6 (was 1a2b3c4).<br>
  > The changes are the same; only the base moved.<br>
  > `make test` passed after the rebase.

  Nothing about pr-watch or its settings. The card says *"Rebased on main 20abf1d, patches unchanged, check
  passed · 14:41"*.
- Its private review follows it. Patches unchanged: no new review; the findings, with your marks, move to the new
  head (their lines moved with main's changes), and the card says *"carried over from 1a2b3c4 after a rebase on main
  20abf1d"*. Patches changed: one private review, after the quiet wait, that reads only what changed.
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
  (*"Rebased on #149 `d4caaa5`, which is now on main `b8c1d0d`. This PR's diff is unchanged."*), its review carried
  over when its patches did not change. One that waited (its private review ran) is moved at a later check, or now
  by **Rebase now** on its own card. A PR whose base someone else rebased is left alone.
- When your PR that another one of yours is built on merges, the one above moves onto main. GitHub Enterprise
  deletes the merged branch but leaves the PR above it on that branch, so it gets no CI. Auto-rebase first sets the
  PR's base to main (`gh pr edit <n> --base main`). Then it moves only the PR's own commits onto main, with the same
  skips and one comment: *"#152 merged; rebased on main `b8c1d0d`. This PR's diff is unchanged."* A PR already on
  main only gets the new base. A PR on someone else's open PR is left alone. A PR stacked on a PR that merged gets main as its
  base, even if the merged PR's branch lives on.
  A PR on main whose history holds a squash-merged PR of yours (GitHub calls it conflicting) keeps its base:
  Auto-rebase, or **Rebase now** when you press it, moves only its own commits onto main. After your yes the card says
  *Rebasing…*, dim, in the button's place until the answer. Its head and its row in the list say it too. A failure
  puts the button back and says why there.
  A session PR Watch started never sets that base, rebases or pushes then: it hears the result in one line.
- The PR's ticket's Claude session hears each push or skip in one line, so it never rebases the same branch at
  once. A push: *"pr-watch, api #199 (feature/retry): rebased onto main 20abf1d, new head 9f8e7d6, patches
  unchanged"*. A skip says why and whose it is: *"not rebased: conflicts with main in app.txt, yours to do"*. It goes
  only with the PR's **Auto-fix** on, once per head of main and of the PR, and asks no answer. **Rebase now** tells
  it too. PR Watch's own session hears no skip: its skill never rebases on main.

## Rebase now

**Rebase now** on a card behind main (and on its row in the menu-bar panel) runs the same steps once, now, whatever
the switches, the working hours or Manual say. It asks first, with what it will do:

```
Rebase api #199 on main?
Pushes   feature/x 4f1a2b3 → (new head) with --force-with-lease
Main     a2f10b0 (3 commits ahead of the branch)
Then     CI reruns · approvals by lena may be dismissed
Check    make test before the push
Follows  api #200 feature/x-part-2: built on it, moved onto the new head
```

**Follows** names the PRs of yours built on it: they are moved after it, in the same run. One whose private review
runs is passed over and named in the run's line; once that review is done, its own card has **Rebase now** (*"Move
its own commits onto #199's rebased head"*), whose question says **Base** in place of **Main**.

A press that meets a conflict with main starts the conflict session at once, with **Solve conflicts** on or off. That
session solves the files, and PR Watch finishes the rebase and pushes. A rebase that stopped earlier in the PR's copy
is given up and run again. A press on a PR with leftover files is refused in red, with no question: *"Leftover files
block the rebase: Set aside or Keep, in the ⋯ menu"*.

**Rebase all behind (3)**, next to the title (and in the panel's my PRs caption), shows while two or more of your PRs
are behind main: one question lists them all, then they are rebased one after another. The card says **Rebasing…**
while it runs, then what it did or why not; a line under the title sums the run up for an hour ("1 rebased, 1 not:
conflicts with main in a.txt (api #147)"). Not for a PR whose private review runs now, a fork's branch or another
base. Only one Rebase now runs at a time; the automatic one waits for it.

## Waits for someone

When a PR waits for an answer from someone outside GitHub, such as a question on Slack, mark it. The PR and every
open PR of yours stacked on it turn amber, or every PR of yours on the story when you mark the whole story. The
story's other PRs go on. A held PR is amber: *"Waits for Lena"*, with what for and the link under it (*"which orders count as
gifts? · Slack ↗"*). The opened card says it first and has a **Waits** part with **Clear**. The menu-bar panel says
*"waits for Lena"*. Merge never merges these PRs while the mark is set (*"held: waits for Lena"*). Review, Fix and
Push go on.

- **On the card**: its **⋯** menu, **Waits for someone…**, opens a small form: who, what, a link (optional), and
  what it holds: **This PR and the ones on it** (the default) or **The whole story**. The
  form is on the Mac only; **Clear** works from the phone too.
- **From a session or a tool**: `prw wait <repo> <pr> "<who>" "<what>" [--link <url>] [--story]`, and
  `prw unwait <repo> <pr>`. Without `--story` it holds that PR and the PRs on it. PR Watch's messages to your session name both commands. Each one is a line
  in Activity.
- **The story** is the PR's ticket, the same one a dev session takes. A PR with no ticket is its own. A story has one
  mark: a new one replaces it. A mark kept from an earlier version holds the whole story.
- **It goes** when you clear it, once no open PR of yours is on the story, or once the PR it was set on closes.
- **A wait on you** is your move: who is *"you"*, your GitHub login or your GitHub name. The row and the Merge step
  say **Your go**, with what you do under the row: *"In session api-ops-77, say push. When that ops PR merges, press
  Clear."*. Opened, the card says it once, *"Yours: …"*, and the **Waits** part keeps the link and **Clear**. Merge
  says *"held: your go"*. A session that waits on you writes what this way: where, what to do, then what happens.

## Merge

**Merge**, the flow's last step (off by default; `auto_merge.on`, each flip a line in Activity), merges a PR of yours
by itself at a check, inside the working hours, once it is ready: its base is the repo's main branch, it is
approved (GitHub's review decision), every check is green, GitHub says it merges cleanly, it is not a draft, and
nothing is open on its card (no open finding, teammate's comment or call, no private review running or queued).
PR Watch runs `gh pr merge` with the method set in Settings → **My PRs** (**Squash** by default, or **Merge commit**
or **Rebase**; the repo must allow it) and the head it read, so a push made since is never merged unread. It never
uses `--admin` or GitHub's own auto-merge: the repo's branch rules still decide.

- **Only into main.** A PR into another branch is never merged; its card says *"not merged: its base is
  feature/x"*.
- **Only when current with main.** Where the repo has a Stale main check, that check says it. Where it has none, a PR
  behind main waits (*"waits: behind main"*) until its branch is updated, then for green checks on the new head. A
  PR that removes a method can break main with no conflict, when a PR merged before it still calls that method. So
  one PR merges per repo at a check; the others wait for the next one.
- **What the card says**, while Merge is on: a green *"merges when approved and green"* when nothing waits, or the first
  thing it waits for: *"waits: it is a draft"*, *"waits for its private review"*, *"waits for 2 open findings"*, *"waits
  for your call"*, *"waits for 1 open comment"*, *"waits for your push of the fixes"*, *"waits: changes requested"*,
  *"waits for an approval"*, *"waits: it conflicts with main"*, *"waits: behind main"*, *"waits: a check failed"*, *"waits for test (running since 17:24)"* (a required check that runs),
  *"waits for checks"* (also right after Auto-rebase pushed it), *"waits for the next check"* (GitHub has not said yet
  that it merges).
- **Merge off**, or the card's own switch off: an approved, green PR with nothing left needs you. Its Merge step says
  *"Merge on GitHub ↗"*, which opens the PR.
- **Asked again.** A push that loses someone's approval or change request asks them to review again on GitHub,
  once per push, after their comments are answered ([Ask again after fixes](../../configuration/automation/README.md#ask-again-after-fixes)).
  A push that only rebased loses nothing.
- **Held.** While its story waits for someone ([above](#waits-for-someone)), the card says *"held: waits for
  Lena"*, in amber, before anything else.
- **After another PR.** A PR of a ticket whose plan says another repo's PR merges first says *"held: waits for web #45
  to merge"*, and merges at a check after #45 merged. #45 closed unmerged: *"held: web #45 closed unmerged"*, and
  the card's **Waits** part has **Clear**.
- **Blocked by GitHub.** When GitHub blocks the merge while nothing on the card holds it, the card says why, in
  amber, and PR Watch does not try it. An open PR into the same base ran checks this one never ran: *"GitHub blocks
  the merge: test, Code Quality never ran on this PR"*. This happens to a PR opened into a feature branch and moved
  to main later. Else: *"GitHub blocks the merge: a rule of the repo PR Watch cannot read"*.
- **Refused.** A merge GitHub refuses says why on the card (*"Not merged: … · tried again at the next check"*), and
  the next check whose picture is ready tries it once more. A second refusal at the same head is yours: *"Merge
  refused: … · you"*, with **Try the merge again**. A new head starts the count again.
- **Merged.** One line in Activity (*"merged #73 · squash"*) and one notification; the PR moves to **Merged**.

## In the new window

The **My PRs** pane in `prw window` reads your open PRs from `prw serve` (`/api/my-prs`) at start, after **Check now**, and every 10 seconds.

- The header shows the count, the state summary, and *"private reviews"*, with a **Refresh My PRs** button at the right.
- Each PR is one row with its mark, title, `#N ↗`, repo, line count, draft tag, age, state word, and *"needs your call"* badge. Point at a row to read its fact.
- Click a row to open its card in the **Detail** pane.
- A story, a ticket with two PRs or more and *"No ticket"* fold at a title line. It shows the PR count and who acts first, such as *"You: 2 findings"*, with *"You:"* in amber when a PR needs you. A PR with a finding that holds it back needs you. One whose findings are all already there does not, and its line says so. A long title is cut with "…" to keep these and the ticket link readable. A story lists its own PRs, then a line for each subtask, such as *"API-8 ↗ · Pay its refunds"*, with its PRs under it.
- The window keeps what is open, so a fold stays as you left it, also after a restart. A ticket with one PR is a plain card with no title line.
- A started ticket with no PR yet has no card here and shows on **My tickets**. While Jira is signed out, the PRs are one plain list.
- The card bar shows the **Auto-fix** and **Auto-push** switches. **Auto-push** stays grey and disabled while **Auto-fix** is off.
- **Push** and **Mark it ready on GitHub** are blue words in the owner cell of the **Not ready** row that asks for them, "Fixes not pushed" and "It is a draft". `prw` decides when a row has one, and the window sends the press back.
- After a press the next read shows what `prw` says. The row loses its blue word, and the **Push** step reads "pushed" with the head.
- A call row has **Start a fix session** in its owner cell. While a session holds the PR, the cell says "<name> holds it" instead.
- An opened finding or comment shows its replies. The earlier ones sit behind "N earlier replies", and a reply's list, code and diff parts show with it.
- Under the bar sit the step strip, the foldable **Not ready** list with item bodies, the **Plan** row, and the **Review** row.
- The **Plan** row shows each criterion with backticked code in monospace on one line unless it is wider than the pane.
- While a review of your PR runs, its **Review** row has no fold. One thin bar of nine equal parts shows it: green done, blue running, amber when paused, grey to come, and a dim part for a step a private review skips.
- Under the bar the nine steps are listed: Next check, Queue, Get code, Lock, Ticket, Code, Find, Comments and Verdict. The first three carry their facts, such as *"seen 11:15"*, *"waited 0 s"* and the short head. The running step says its own words and *"working"*, or *"paused"*.
- **Pause** sits beside **Stop**. Once paused, **Resume** takes the place of **Pause**. **Stop** asks first, *"Stop the review of api #230?"*, and **Cancel** sends nothing. All three work with no network, since they press `prw` and not GitHub. A press says *Pausing…*, *Resuming…* or *Stopping…* at once, dim, until the answer comes.
- **Open terminal** is a blue word after **Stop** while the review has a session. It shows the session's screen in the **Sessions** pane, for watching only. To type into it, run `prw attach` in your own terminal.
- Stopping a PR's fix, conflict, check, or rework session moves the PR to **Stopped**. The card opens by itself until you fold it. It says *"Stopped by you"*, the state it left, and what stays on disk. Auto-fix starts nothing on a **Stopped** PR. **Resume** sits first in blue on the opened card's bar and returns to that state in the same conversation. If **Resume** cannot go on, the card says why and stays **Stopped**.
- A private review puts nothing on GitHub, so its Lock, Comments and Verdict steps read as skipped, and Lock no longer shows as done.
- A draft PR of your own gets a private review too, so **Pause**, **Resume** and **Review now** work on it.
- When PR Watch cannot reach GitHub or cannot read its state, a red cover with **Retry** sits over the list. The last rows stay underneath.

## History

The **History** fold sits at the bottom of the **My PRs** pane, closed by default. It also shows when you have no open PRs.

- **Sprints and tickets.** Opening **History** shows the active sprint open at the top with its end day and PR count. Past sprints follow newest first, closed by default, and **No sprint** sits last.
- **Stories and PRs.** Stories fold with their key, title, Jira link and count. Parentless tickets and subtasks are plain rows with a Jira link. Each PR under a ticket shows `merged` in violet or `closed` in grey, its title, day, repo and number. In a narrow pane, the day and GitHub link wrap to a second line.
- **GitHub search.** While **History** stays open, PR Watch searches each GitHub host once per check for `is:pr author:@me is:closed`. The first search reads all your ended PRs. Later checks ask for those closed since a day before the previous search, because GitHub's search can list a close late. Closing **History** stops the search.
- **Branches.** The list shows as soon as the search answers. PR Watch then reads each new PR's branch, and until then the PR sits under **No sprint**. A branch that cannot be read at 3 checks is not asked for again.
- **Link table and Merged today.** A small `pr_links` table keeps each PR's ticket, story and sprint past `keep_logs_days`. **Merged today** and **Clear all** do not hide PRs from **History**, and PRs that are still open are left out.
- **Fold memory.** The window keeps which **History**, sprint and story folds are open in its layout file.

