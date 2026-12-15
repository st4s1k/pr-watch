# Using the dashboard

What you see when you open PR Watch, and where each part is explained, with its picture.
Back to the [README](../../README.md). One task in a line or two: [How do I…](how-do-i/README.md). One optional extra: [the ticket-workflow skill](ticket-workflow/README.md).

![PR Watch's window in the Spring Night theme: the My PRs cards on the left, the selected PR's details on the right](dashboard-all.png)

## What you see first

From the top:

1. **The top bar**: the status, the **Every** picker and **Check now**, with **Update** when a release waits. At the
   right are **Load**, **Status**, the theme, the bell (notifications), Settings (a cog) and **Power**.
2. **The two icon bars**: **PR reviews**, **My PRs** and **My tickets** at the top of the left one pick the view in the
   middle. The other buttons open panels, such as **Repos**, **Detail** and **Review queue** on the right one.
3. **The view** in the middle. **PR reviews** lists the PRs in bands: **Review requested**, **In review**,
   **Approved**, **Draft** and **Not reviewed**.
4. **The status bar** at the bottom, with the version at its right.

**My tickets** lists your Jira tickets, done ones too, in two lines each. The tab opens on
the last list at once; the title says, muted, what it is as of (*"as of 14:41"*), *"checking now"* while Jira is read
again (the list then changes in place), or *"Jira did not answer 14:46 · as of 14:41"* in amber, the list kept.
*"Reading your tickets…"* shows only before the first read. The first line has the key,
the title and, at the right, the row's button. The second is the **owner line**: a dot, then *"You:"* in amber when
the ticket waits for you, else *"Nothing for you now:"*, and what is going on (*"You: answer its question before it
plans the build."*, *"Nothing for you now: it builds the change, 1 of 3 criteria."*). The tickets that wait for you stand
in a **Waiting for you** section above the first sprint, in sprint order, and leave their sprint, whose count drops. With none
waiting there is no such section. Who is on a
ticket without a PR Watch session is your PR, your Claude session, your claim or your `WORK.md` in the tickets folder,
a teammate's PR or a branch on origin with the key. When no session is on it, only a teammate's PR, a branch on origin or a Queued place shows.
A ticket with an open **is blocked by** or **depends on** link in Jira gets one grey line under its state line,
such as *"Jira: blocked by ABC-7043 · Blocked"*. The blocker's key opens it in Jira; its Jira status follows. With
several, the line reads *"Jira: blocked by ABC-8205 and 3 more"*, and its hover lists each with its status. A Done
blocker shows nothing. A subtask whose state line already says it waits for that ticket gets no second line. The line
only tells: Plan, Start and a subtask's wait act as before.
Every section is a fold with the same header and caret: **Questions**, **Waiting for you**, each sprint and the rest.
Questions, Waiting for you, the active sprints and *"Started, outside this sprint"* start open, the others closed. Each
active sprint has a header such as *"Sprint 42  9  ends Wed 14 Oct"*. Inside it, status groups are smaller folds,
22 px rows with 12 px muted headings indented one step, in the board's column order. The folds up to Pending start open
(Settings › Tickets › Open groups up to). Then come *"Started, outside this sprint"*, the next sprints soonest first, the **Backlog**, and the newest
ended sprint. All older ended sprints fold into one *"Older sprints  N"* section above *"Done, no sprint"*, with each
sprint a smaller fold inside it. A ticket someone else has is grey and says whose it is. The key, *"API-7 ↗"*, opens the ticket in Jira. A click
anywhere else on a row, Enter or Space too, opens its one **card** under it. A second click folds it. Every ticket row
is 26 px tall, indented one step under its group or section. Sub-lines sit under the ticket's key in 12 px text on 22 px
rows. Tree guides join tickets to their status group, and sub-lines or subtasks to their ticket. The last child has a
round corner. Sections draw no guide under their chevron, so tickets directly under a section have none. A subtask with PRs
opens to a row per PR, open ones first, such as *"storage #194"* and *"storage #197 · merged"*. Status, points and priority stand
in columns at the right: the priority as its mark, its word on hover; the points as a number in a small tag; the status only
when it differs from its fold. A line PR Watch's session holds
also has a small line under the owner line: working or idle, what the session waits for, and its runs
(*"Implementing · idle · waits for Fixing #108's test run"*), and *"reminded 17:05"* once a wait for you ran long. While its session asks you, the row says *"You: answer its question …"*. The card of a ticket PR Watch's session runs on keeps active questions visible and folds its steps, plan, **Build it**, **Fully automatic** switch, **Open terminal**, and **Stop** behind one clickable **Plan · N items** line above subtasks. A question Claude Code opens in the session's window shows on that card, with a button for each choice. A ticket
whose delivery is done sits in its sprint's **Done** fold, and the fold counts the
rows it shows. A ticket Jira reopens after its PR merged goes back to Plan and shows **Start**; its Ticket chat reopens a
ticket in Jira, starts its fix, moves its status or edits its story's status comment when you ask. You can also ask the chat for what a row's button does,
such as *"start it"* or *"build it"*. It presses with `ticket-workflow press <word> <KEY>`. It can also tell any session something,
your own included. Only a plan, build or chat session answers it. A new Jira comment by someone else on any ticket of yours, done ones too, turns its second line amber: *"Ana commented"*, or *"Ana asks you"* when it mentions you, with a link to the comment. Answering on Jira, pressing the link or opening the ticket's **Chat** clears it, and a newer comment brings it back. It reminds once after **Remind after**. The Chat names the comment and says whether it needs an action. The card of a ticket without a session of PR Watch's has its subtasks. The key on the row
opens the ticket in Jira. The card of a To Do ticket in a future sprint starts with one muted line: *"Starts by itself
when Sprint 22 begins, Wed 28 Oct. Start does it now, the sprint stays."* **Start** on a story starts it now and leaves its
sprint as it is: the sprint is never moved.
![My tickets: a story with its subtasks and their PRs](my-tickets.png)
Fresh installs open with **Detail** closed and the right bar icon-only; saved layouts stay as left. Single-click on a row or subtask selects it (or toggles its fold), and its row turns light blue (a row that is open keeps its look). Double-click or the row's **Detail** button opens its ticket in the **Detail** pane.
Detail leads with the key, title, status, priority, assignee, sprint, primary actions, **Needs your answer**, and pipeline steps. **Expand** sits in its top-right corner, and **Description**, **Plan**, **Linked PRs**, **Decisions**, **Comments**, and **Automation** start folded below.
Headings, lists and tables in the description and comments draw as headings, lists and tables.
Until you click a ticket, Detail says *"Pick a ticket in My tickets"*. On My tickets it never shows a PR.
**Steps.** A ticket's plan is a list of steps, each Agent or You. Detail lists them under the head, and the head holds
the ticket's one PR link. An Agent step shows a check mark when its PR merged and a spinner while its session works. A
You step has a tick box; a tick is kept across a restart and across a new plan whose step keeps its words. On a ticket
with both kinds, each step shows **Agent** or **You**; a press hands that step to the other owner, and the next plan
or build is told. A ticket with no Agent step left is your own task: its row says *"Yours · 2 of 3 steps left"*, or
*"Yours · 1 step left: <the step>"*. When every You step of your own task is ticked, **Done** is on. One press
moves the ticket to its next status by its row in Jira moves, and the *"You:"* line goes. A ticket whose PR opens ends
as an own task does, with no Done. A long *"You:"* line wraps under its row and is never cut.
**Expand** opens the whole ticket in a big dialog, so a wide table has room. The **×**, Esc or a press on the dim area close it.
When Jira has no way to the status a move asks, the owner line says so in amber (*"You: Jira has no way from Pending
to Ready to Test."*); its hover lists what Jira offers.
**Stages**, in the Detail of a ticket that has a step kept, opens **Stages** for the ticket: its steps only, Reading to Done, as *"3 done · now Building · 4 to go"*,
with the list and the picture of the steps. A tap on a row says when, by whom and why. The row **PR open** lists the
ticket's PRs, each a link that opens that PR's map in the same window, with **‹** back. A story's **Stages** lists its subtasks,
each with its step and since when (*"not started"* when it has none); a tap opens that subtask's map. The picture puts each
subtask's key under the step it is in.
![A ticket's Stages: Reading, Planning, Building and Testing done, PR open now, two steps to go](my-tickets-map.png)
Subtasks sit as tree rows under the story row, not in a separate card section. A subtask never opens: double-click or its **Detail** button shows it
in Detail. A Jira move asked of you shows **Move** and **Not now** right after its words. The chat icon is on every ticket and subtask row, at rest. It opens the ticket's chat, and your message starts its session. A blue dot on it says the chat wrote since you last opened the row. A ticket with
nothing in its card (no subtasks, no session of PR Watch's before the handover) has no chevron, and double-click or its **Detail** button shows it in
Detail. The card of a ticket shows its session's question with **Chat**, which opens the ticket's chat: you
answer there, in words. Replying in the chat answers it, in a story's chat the newest one; it also clears once the session moves on. A round of
questions shows each one with its recommended answer: **Accept**, **Accept all** or a one-line answer per question
sends it, and the round folds to a short summary once answered. A reply typed in the chat takes the answers you
already accepted with it. A question that names a draft, such as a `jira-comment-*.md` in the ticket's folder, names it by its file
name and shows it in a fold under it, *"Draft · <name>"*: open, its text and **Copy**. A story's session that works its subtasks asks under each subtask's key: the
card shows each question under its key with its own **Chat**, and the row says *"You: answer its 2 questions."* in amber. When
the session asks in Claude Code's own question dialog,
in its window, the card shows that question with a button per choice, and a click answers it there. The card also
shows the steps, the repo and why, and the criteria; each part has its name as a small muted heading above it.
Detail ends with **Comments · N**, open: everyone's comments on the ticket you picked (a subtask's when you
pick a subtask) as a thread, newest last, scrolling with the pane: who wrote it, how long ago (the time is a link to the comment in Jira; hover for the day and time, and the
edit's day), and the text as Jira shows it, with lists, tables, code and links. Every comment shows whole.
A reply sits under its thread's first comment, indented with a thin line at the left, oldest reply first; a reply whose first
comment was deleted shows as a comment of its own. With none, it says *"No comments yet."*; when Jira cannot be read,
*"Can't read Jira comments: …"* and why. It reads Jira when you open a ticket and writes nothing there.
A running ticket's card has **Stop** and **Open terminal** (on the Mac).
Stop (it asks first) keeps the branch, the worktree and the plan for **Resume**. The card keeps **Resume** or **Build it**, and
**Start** when no session runs. PR Watch reads Jira at each check, without making the check wait, and when you open the
tab. It needs the Jira login of Settings, **Jira**; without it the tab says *"Connect Jira to see your
tickets."* The check after each read looks for branches with the tickets' keys. `ticket-workflow claims` lists every claim, who holds it, since when and whether that session still runs. `ticket-workflow claim-ticket <KEY>`
says you are on a ticket, for any tool. PR Watch's own session on it then stops before its next
step, and PR Watch starts no rebase, conflict, fix or check session on the ticket's PRs (a story's claim covers its
subtasks'); `unclaim-ticket <KEY>` lets it go. On a PR a session of yours holds, a conflict with main is told to that session once; it rebases and runs `ticket-workflow fixes-staged`, and PR Watch pushes with a lease. A fall Behind main is told to it once in each stay: it rebases and pushes. A claimed row on My tickets names who holds it, such as *"Claimed by ORD-734-orders · idle"*, *"· working"* or *"· not running"*; a claim by a tool names the tool, and one by a terminal says *"Claimed by a terminal"*. A claim made in your own Claude session names that session. The row has a red **Claim** button unless `ticket-workflow yield` made the claim. **Claim** asks first, naming the session, its state, and its open PRs. When you confirm, PR Watch ends that session's hold at once. If a session runs, it gets one message, keeps running, and sees `"is taken"` on PR commands. With an open PR, PR Watch looks after it again; with none, PR Watch plans the ticket again. A teammate's PR or a branch on origin still refuses. On **My PRs**, a PR on a claimed ticket shows `"claimed by <session>"` on its row. Opening that card shows who holds it above the bar. Its switches and **Review now** stay grey, its fold hides acts, and red **Claim** sits at the right. Private reviews on new pushes still run and tell that session. A claim on a PR alone keeps the normal card.

**Ask**, an action of the search, opens a clean chat with its box ready. **Chat** in the side bar opens the chat pane,
where **New chat** or **+** opens one too. Common quick-prompt chips stay above the message box even in active chats,
such as **Stand-up**, **What waits on whom**, **Overnight**, **Sprint end** and **Jira vs reality**. An empty chat can
also offer extra chips from its session. Click any chip to send its prompt, or type anything else.

The message box has a model and effort picker left of **Send**, such as *"Opus · medium"*. A new chat takes both from
⚙ Settings → Reviews → **Model per kind of session**. A pick restarts that chat's session in the same conversation.
While the session works on a reply, the pick applies from the next reply.

The **New ticket** chat opens from **A ticket is needed** (below), in the chat dock. Each chat is a tab: **×** hides it, and the eraser (**Clear**) ends its session and starts a clean chat in the tab. Paste or attach anything with **+ Attach**: a thread, Jira comments, notes, a log. A pasted text over 200 characters becomes a row; shorter text is typed. A pasted screenshot and a file copied in Finder become rows too. **Picture or file…** shows the system's file dialog. A click on a picture's thumbnail shows it large. Its own session reads
it, your board, the open PRs and the code they touch, then names a ticket that may be the same, asks what it is unsure
of, and drafts. It fills the ticket from the newest ticket of the epic, a Task with no assignee and no sprint. Tell it
what to change in the chat, such as *"make it a story, in the current sprint, assigned to me"*; each answer shows one
*"Changed: …"* line with **Undo**. The draft shows as one row above the box: *"Create in Jira · Task under PRJ-1 · <title>"* with **Open ›** and **Create it**. **Open ›** shows it where the list was, beside the chat, which stays usable: the fields at the left (the title you can edit, the rest you change in the chat), the body in the middle as Jira will show it, with headings, bold, lists, code and tables. A change in the chat redraws it and says *"Updated … · Undo"* at its top. **Esc**, **Close** or **×** closes it. An assignee you name is looked up in Jira; when nobody or two people have that name, the chat asks you. **Create it** writes the ticket to Jira.
The chat's running session then hears the new key and goes on. If it does not take it, the chat says so and
PR Watch sends it again. The row says *"<KEY> created"* with **Open in Jira**, until a newer draft
brings its own **Create it**. The row shows in every chat, a PR's, a ticket's or a clean one. Typing *"create it"* or
*"update it"* in the chat does what the press does, and the row says the same. The row hides only while the session edits the draft. A web address, a Jira key and a
watched repo's `repo#n` in a message open on click.
A ticket that may be the same asks *"Create anyway?"*, a field Jira needs is asked in the chat, and a Jira that
refuses keeps the draft and says why. *"Rewrite ABC-12 with this"* shows the summary before and after, and **Update**
changes that ticket, after it reads it again: one someone changed meanwhile is shown again, never overwritten. What you
paste reaches the session as you typed it: nothing is cut. A ticket made here is not started by My tickets' flow: Start is yours.

![New ticket: the chat, and the preview above its box](new-ticket.png)

**A ticket is needed** shows under a story's row (and under its last subtask when the story is open) when its session finds work outside the ticket's criteria, or in a
repo PR Watch does not watch. The session only says so (`ticket-workflow ticket-needed <KEY> --what "<line>" --why "<line>"`) and goes on
with its own work; it never drafts or opens a ticket. **Open a ticket…** opens the New ticket chat, which drafts at
once. **Chat about it** opens the same chat, which talks first and drafts when you say. Either way the draft is a
subtask of the story (a Task under an epic is its own story), assigned to you, and names the ask it answers (shown as *"Answers: …"* on the draft row); change any of it in the chat. Any chat can set `answers=<ask id>` on its draft so **Create it** closes that ask from there too. The same
buttons on the card a ticket's chat shows do the same: the New ticket chat opens in its own tab and is shown. Once its
chat has started, the ask's line says so, **open the chat** opens it again, and **Not needed** drops it. A second press reaches the chat that is open
already, and a session that asks twice shows *asked again* on one card. **Not needed** drops it. Once **Create it** makes
the ticket, the asking session hears its key in one line (when it has ended, the story's running session hears it, at the next check if none runs) and puts it in the story's status comment. The card's last
line stays until you press **hide**. A session that puts the work in a PR of its own ticket takes the ask back; it leaves the card.

![A ticket is needed: its three buttons](ticket-needed.png)

**Questions** lists, at the top of My tickets, what a ticket's session needs decided: a rule that contradicts another,
a gap only the architect can close. Each row shows the ticket, the question, **Blocks <what>** in amber or **Note** in
grey, and the chat icon. The icon opens the chat with the question's parts and its card as the first message: the
case, each rule with its link, what the code does today, the choices, the session's pick and what it checked. There is
no answer box: you decide in the chat, in words. The chat's session runs what you decide: it answers the asking session
with `ticket-workflow press question`, keeps a decision, turns the question into a note or asks the session to ask again. A
decision made in the chat needs no link. Once the session has said what it read, the question leaves the list (the
ticket's chat and history keep it). Only a question that blocks stops its ticket, and only the criterion it names: the
row says *"Waits for a decision · the architect"*, and the PR's Ready line counts it at point 5. A **Note** is a pick the
session made because the code already does what the ticket asks. It blocks nothing, and the ticket never waits for it.
A tab opened by a question is amber while the question is open.

Each answer is kept as a **decision** of the story, with its link when it has one. The ticket's Detail lists them under
**Decisions**, newest first, each with its date and link. The private review of each PR of the story reads every
decision as it reads the ticket, and a new one starts a recheck. When the ticket, the architecture and a decision
disagree, the newest wins. A decision newer than the architecture keeps the PR ready. An architecture change newer than a decision and against it makes the PR
not ready, and asks the architect here which holds.

A session of yours keeps a decision with `ticket-workflow decision <KEY> "<decision>" [--link <url>]`; one with no link shows without ↗.

**Start** on a story, or on a To Do ticket that is no story, asks how far PR Watch goes, then starts PR Watch's own
Claude session for it, when nobody is on it. **Build it, then I decide** plans, builds and opens the PR; its PRs wait
for you in My PRs. **Fully automatic** is the same, and its PRs get **Auto-fix** and **Auto-push** from their first
push. The dialog opens on the **Fully automatic** switch of Settings › Automation, and a ticket Plan by itself starts follows
that switch. A pick unlike the switch, or the opened ticket's **Fully automatic** switch, is the ticket's own: it stays
when the switch changes. The row says *"· fully automatic"*, and the card's switch changes it later, for the PRs it has
open too. There is one per story, in PR Watch's own clone, never your checkout. It follows PR Watch's skill `pr-implement`:
it reads the ticket and the reference repos, checks the repo and plans one test per acceptance criterion. PR Watch
picks the repo where the parent's other PRs are. Without those, it takes the repo the title's `[Tag]` or the Jira
component names. Then the one repo holding a file the title names, such as `OrderServiceTest`. With several repos watched, then the one where
the parent's and linked tickets are merged, then the one whose code holds the most names the ticket uses, such as
`order_tags`. Else your first repo,
and the session asks. Your answer steers it. A PR comment your answer asks for, it posts. A Jira comment, it writes to
the ticket's folder for you to post: PR Watch writes nothing to Jira but its moves. Name another repo PR
Watch watches in your answer, and the session moves there. When the plan needs a change in a second repo PR Watch
watches (its `Also in:` line), PR Watch starts its own session there too, same ticket, named *"ABC-12-web-plan"* (its build, *"ABC-12-web-build"*); Build it, Stop and Resume act on both. PR Watch ends
it and starts a new one in that repo, with its notes, and answers *"Moved to web: its session starts there."*. Its row says where it is: *"Nothing for you now: it writes the plan."*, *"You: answer its question before it plans the build."* in amber, then *"You: its plan is ready, 4 criteria. Build it starts the build."* with
**Build it**. PR Watch moves the ticket in Jira at each point Settings › Tickets › **Jira moves** names (its session started, its PR
opened, its PR merged, a story's last subtask merged), by itself or asked first; with **Fully automatic** on, no move
is asked and each is made by itself. After the last merge the ticket stands at *"Moving in Jira"* until Jira is at its
status, then it is Done. A move asked is the row's owner line, *"You: its last subtask merged. Move it to Ready to
Test?"*, with **Move** and **Not now** at its right. Build it tells the session to build. On a ticket with no ready plan, Build it is refused and says the ticket's step. The session picks its
base itself, never asking you: an open PR's branch whose code the work needs, else main. PR Watch puts the ticket's folder on that base when the build starts, and again when the base moves. A folder with a change that is not committed stays, and its session hears why. The session opens its
PR as a draft, *"Nothing for you now: PR #201 is open, on My PRs."*, and My PRs takes over. PR Watch reviews it privately, marks it ready once nothing is left, and asks reviewers then. One that could
not start says why, with Start; one whose session ended has **Resume**. Its model is Settings › Reviews › Model per
kind of session, **Planning a ticket**; at Build it it goes on in the same conversation on **Building a ticket**'s model
(its window starts again when the two differ). It runs in Claude Code's auto mode, so it does not stop to ask at each step.

A story of yours that nobody has worked on gets its subtasks with no assignee sorted at once, by one look at each, kept: a subtask for you is assigned to you in Jira (its status stays), one for someone else says *"For devops"*, and one PR Watch is unsure of says *"Unsure if yours: assign it in Jira if it is"*; until then it says *"Sorting · yours or someone else's"*. Your Instructions give the team's rules for this. A subtask with an assignee, or a story with a PR, claim or branch, is left alone.

A story's subtasks go one at a time, in its one session. **Start** sits on the story's row only: one press moves the story to In Progress and starts its first subtask. A subtask's line has no Start; it says its place in the order (*"1st"*, *"2nd"*, *"next"*, *"Waits for ABC-11"*) and, once it runs, what its session does. **Resume** stays on a subtask's line. **Stop** on the story's card halts the chain: the running subtask stops and no later one starts. The story's line shows its subtask in work.
The first subtask of yours starts: the one the others need first (a tests subtask comes after the code it tests), then the one that blocks others, then Jira's order. The others wait: *"Waits for
ABC-11's PR"*. Once that PR is open, the next one starts by itself, in a worktree of its own: on that PR's branch when
it needs that PR's code (a Jira "depends on" or "is blocked by" link, or code only that PR has), else on main. When
that PR merges, PR Watch's rebase moves the next one's PR onto main. Subtasks someone else has are skipped. A
story with no subtask of yours open is built as itself, and its session may push a branch of any of its subtasks.
Before it pushes its PR, PR Watch asks Jira whether the
ticket is still yours. Reassigned, Done or out of its sprint: the session stops, keeps its work, and its row says
*"Stopped before the push: …"*.

The ticket switches are in Settings › Automation: **Plan by itself**, **Build by itself** and **Fully automatic**.
All three are off by default; each runs only inside the working hours. A ticket's card has its own **Fully automatic**.

- **Plan by itself** starts PR Watch's session by itself on each story, and each ticket that is no story, with a To Do ticket
  of your active sprints that nobody is on and nothing blocks, in the order of the rows. A story counts as one
  session. The ones it starts next say *"Queued · 1st"*. A session that ended by itself (a crash) is started again
  once; a second crash, or one you stopped, is yours to **Resume**. After the Mac restarts, every session the restart
  ended is started again, once per restart.
- **Build by itself** presses Build it for you on a ready plan, whatever its points; only a ticket you claimed waits.
  While Build takes a plan, its row has no Build it: *"Builds by itself · waiting since 20:31"*. After 10 minutes
  inside the working hours it turns amber, *"Builds by itself · waiting 12 min, longer than usual"*, and the Errors
  panel says which ticket waits and why. That record goes once the build starts.
- **Fully automatic** is every ticket's default for what happens to its PRs: on, the PRs of the tickets PR Watch
  starts get **Auto-fix** and **Auto-push** from their first push, and a fix session each. Off, they wait for you in
  My PRs. A ticket whose own choice you set (Start's dialog, or its card's **Fully automatic** switch) keeps it. Turning the
  switch changes the PRs of the tickets that follow it, not the others.

At the check after PR Watch marks the PR ready, when GitHub asked nobody to review (no code owners), PR Watch asks the whole
reviewer group at once when one is set, or one recent reviewer of the repo in turn with no group
([Ask for reviewers](../configuration/automation/README.md#ask-for-reviewers)).
The session lists a test CI does not run in the PR under "Not run by CI".

Settings › [Tickets](../configuration/tickets/README.md) holds how many sessions work at
once (1 to 4, default 1). **Your instructions**, in Settings ›
[AI provider](../configuration/ai-provider/README.md#your-instructions), add your own rules on top of PR Watch's skill:
a file on your Mac, an installed skill, or text, for every repo or one repo. Tickets' **Start in my session** names
your own skill: the row's **Start in my session** button then opens your own session on it with that skill, and PR Watch keeps off the ticket.

## Every part

Each has its own page, with its picture:

- [The header](header/README.md): the status, the picker, Manual, power, Check now, the bell (notifications).
- [Cards](cards/README.md): the bands, a PR's row, its facts (failing checks, Stale main, conflicts) and its
  buttons (Review now, Go first, Approve, Stop).
- [My PRs](my-prs/README.md): your own PRs, their private review, its findings and prompts, behind main.
- [Review queue](review-queue/README.md): what reviews next, in which order, and your own order.
- [Repos](repos/README.md): the repos you watch, a dot before each that shows whether it reads, their Auto review
  switch, and the one for all on the heading.
- [Recent](recent/README.md): what happened lately on your PRs.
- [Errors](errors/README.md): every problem once, what to do, and the health check.
- [Activity](activity/README.md): everything pr-watch did under your name, and Sessions: every Claude session it
  started, live or ended, and any rogue one.
- [Logs](logs/README.md): one panel with the Events and Errors tabs: what the watcher saw and every error as it
  happened (Activity has its own button and panel).
- [The menu-bar panel](menu-bar-panel/README.md): the icon, its panel in every state, the plain menu.
- [On your phone](phone/README.md): set aside for later.
- [Themes](themes/README.md): the dark and light themes, GitHub's own colours among them.
- [Updates](updates/README.md): Update, Check for updates, auto-update, the restart, What's new.

What each setting does: [Configuration](../configuration/README.md).

![The Repos list with one repo picked](dashboard-tab.png)

## When the data is old

The cards are what the watcher's last check read: the window never reads GitHub for them, and they redraw the moment
a check ends. A check that runs never greys them: the state in the top bar says **Checking**. In Manual the cards are
as of the last **Check now**.

When something is wrong, a red line over the list says why:

- **Can't reach github.com · VPN or network?** (or another reason the check could read no repo), with when the cards
  were last read and **Retry**, which is Check now.
- **PR Watch's state is unknown**, with the reason and **Retry**, which reads again.

It goes the moment fresh data comes. Before the first check there are no cards: **PR reviews** says **No cards yet**.

## Times

Every time in the window reads the same way: **14:41** today, **yesterday 14:41**, **Sat 14:41** within a week, then
**26 Sept 14:41**. Spans read **42 s**, **25 min**, **3 h**, **2 d**, then weeks (**18 w**).

## The window

The PR Watch app is a native window. Run `ticket-workflow window` in a terminal for a second one without the app's menu-bar icon,
login item and Quit.

![The window: views on the left, Detail on the right](window.png)

- Three buttons on the left bar pick the view that fills the middle.
  They are **PR reviews**, **My PRs** and **My tickets**.
- **Repos**, **Detail**, **Review queue** and **Chat** are on the right bar. **Sessions**, **Logs**, **Activity**,
  **Errors** and **Recent** are at the bottom of the left bar.
- A press on one of these buttons shows its panel, and a second press hides it. Each group of buttons shows one panel
  at a time. Drag a button to any of the four groups, at the top or bottom of either bar. Drag a panel's edge to resize it.
  The window keeps both for next time. **View › Reset layout** in the Mac menu bar gives the first layout back.
- The window and its Dock icon show PR Watch's app icon.
- **Repos** is the first button on the right icon bar, and its side bar starts closed. A press shows it in place of
  **Detail** or **Review queue**, and a second press hides it. A layout you saved keeps the button where you had it.
- **+** on the sidebar's Repos line opens **Add repo**: your GitHub repos, a filter, and a click watches one with the defaults.
  A repo you watch already is greyed. Cancel, Escape or a click outside closes it. The Repos list shows the repos you
  watch, a repo you add at once. Its dot is green when it reads well, amber before its first read and red when the read
  failed (hover says why). With **Auto review** off on that line, each repo's switch is grey, and its hover says "Auto
  review is off for every repo".
- The **PR reviews** and **My PRs** buttons show in amber how many PRs wait on you. With none, they show no number.
- The gear in the top bar opens **Settings**, with 14 sections on the left, from **General** to **Appearance** ([Configuration](../configuration/README.md)). A field saves when you press Enter or leave it. Tickets stay hidden until Jira is signed in.
- **Settings › Shortcuts** lists every action with its key. Click a key to record a new one. Press it with Cmd, Ctrl or Alt held,
  or press Escape to stop. A key another action holds asks before it moves. **Reset** puts a default back, and **Reset all to
  default** puts them all back. PR Watch keeps the changed keys, so they come back after a restart.
- The **Welcome** window opens at start while PR Watch lacks git, GitHub's sign-in, a watched
  repo or a Jira login. Each row says what to do, and its button leads to the fix. It closes once nothing is missing, and
  **Help › Welcome** opens it again. With no network it shows no sign-in row, as GitHub cannot say whether you are signed in.
- **Status** in the top bar counts open errors, stuck sessions, and Jira not answering, and a click opens them. **Load** beside it shows the Mac's load and cores, and opens the load panel.
- **Check now** in the top bar checks everything now. **Cmd+R** (**Ctrl+R** on Windows and Linux)
  does the same. The state in the top bar says **Checking** and its step. The status bar says "Checking…" at its left until the answer. A check that fails says why in red at
  the left of the status bar. The words stay until their **×**, or until a check works. A press that works says
  nothing there. A press that fails says why there too, until its **×** or until the same press works.
  A click on the state shows the check's steps. Under **Read GitHub**, each repo's line has a bar where its read ran,
  on one time axis. Amber marks a slow or failed read.
  At the right of the status bar, left of the version, PR Watch shows which CLI a session would start on, including after usage fallback (`Sessions: Claude Code`, `Sessions: Antigravity`, or `Sessions: Claude Code + Antigravity` when a provider rule splits session kinds). Hover to see each session kind with its CLI and model. With Dev tools on in the developer edition, a `Builds:` label beside it shows the active runner source, and its hover lists each lane and job.
- The search popup finds as you type, in groups: actions, Settings sections, your PRs and your tickets (tickets only while
  Jira is signed in). **Cmd+Shift+P** (**Ctrl+Shift+P** on Windows and Linux) or a double tap of **Shift** opens it on
  everything, **Cmd+Shift+F** on PRs and tickets only, and **Cmd+F** on what the pane you used last holds (PRs in My PRs,
  settings in Settings, else everything). Up and Down move the pick, and Enter or a click runs the action, opens the
  Settings section, shows the PR in the Detail pane, or shows the ticket's row in **My tickets**. Escape closes it. The
  three keys can be changed in **Settings › Shortcuts**.
- **My tickets** on the left bar, or **View › Show My tickets**, opens the **My tickets** view. It is there only while
  Jira is signed in. When Jira is signed out, the window goes back to My PRs. It shows your tickets sprint by sprint. A sprint has a
  heading, then a fold for each status. Future sprints and Backlog are folds too. Press a fold to open or close it; a new
  list keeps what you pressed. A row has the ticket's key (a link to Jira), its title, status, points and priority, and who
  it waits for now. A row in a status fold leaves out the fold's status. The priority most rows share is left out, so
  only a different one shows. A ticket with an open PR says the PR once. A click on a story shows its subtasks. **Refresh My tickets**, the round arrow in the header, reads Jira
  now. The header says when the list was read, and in amber when Jira did not answer. The tickets that wait for you stand
  in a **Waiting for you** section above the first sprint. The view's button shows how many in amber.
  A ticket you started with no PR yet has a caret too. It opens to its five steps (Read, Plan, Build, Test, PR), its plan and
  **Stop**, which asks first. A started story's card holds only its **Stop**: the subtask being worked shows its steps in its own row. The
  story's **Stop** ends the subtask that runs and drops the ones waiting, so none starts.
  A row's buttons stand at the right of its first line. One is a green box at most: **Start**, **Resume**, **Move** or
  **Write the note**. The rest are blue words, such as **Start in my session** and **Not now**, plus red **Claim**. **Start**
  first asks how far PR Watch goes: **Build it, then I decide**, or **Fully automatic**, where its PRs get Auto-fix and
  Auto-push from their first push. An opened ticket shows its buttons at its foot, beside **Stop**, under a **Fully
  automatic** switch that sets the same for the ticket's PRs. **Open terminal** stands beside **Stop** while PR Watch's session
  runs on the ticket, and on the row while your own session runs. It shows the session's screen in the **Sessions** pane.
  A press shows its word at once, dim, until the answer comes. The word is *Starting…*, *Resuming…*, *Claiming…*,
  *Moving…*, *Building…*, *Sending…* or *Stopping…*. A press that PR Watch refuses puts the button back and says why
  beside it and in the status bar.
- **PR reviews** on the left bar, or **View › Show PR reviews**, opens the view. It lists the open PRs of
  others in its bands, two lines for each PR. A band folds at its heading, and the window keeps it as you left it, with its layout. **Refresh PR reviews**, the round arrow in the
  header, reads again. See [Cards](cards/README.md#in-the-new-window).
- The **Activity** button opens the **Activity** panel. It lists what PR Watch did under your
  name, newest first. It has **Kind** and **Repo** filters, **Models this week** and pages. A click on a row opens its PR, or Settings for a settings change. The
  **Logs** panel follows the events log and the errors log, newest first under their day. It has **Show older**,
  filters and **Show the file**. See [Activity](activity/README.md) and [Logs](logs/README.md).
- The **Sessions** button opens the **Sessions** panel. It lists every session PR Watch
  started, live or ended, live first. It also lists the hosts no session owns (in red) and the sessions you opened. A click on a session of PR Watch's opens its screen in a big
  dialog, for watching only. A row has **Stop**, **End session**, **Export** or **End it** where they apply. A press says
  *Stopping…*, *Ending…* or *Exporting…* at once, dim, until the answer comes. **Open terminal**,
  on a started ticket's card, a running review and a ticket's row, shows that session's screen here. Its button counts the
  sessions that run now. With rogue ones, it counts those instead, in red. See [Activity](activity/README.md#sessions-in-the-new-window).
- **Ctrl+Tab** shows the next panel of the group you used last, and wraps round. With a view in use, or a group of one
  button, it shows the next view. **Cmd+1** to **Cmd+9** (**Ctrl+1** to **Ctrl+9**) count the views first, then the
  buttons group by group.

## The same in a terminal

| To | Run |
|---|---|
| Check now | `ticket-workflow run` |
| See the status, the version and any update | `ticket-workflow status` |
| Shut down / power on | `ticket-workflow shutdown` / `power-on` |
| Stop everything, as the app's Quit | `ticket-workflow quit` (`reopen` powers it on again) |
| See every state table, its time limits and next steps | `ticket-workflow tables [--json]` |
| Silence notifications | `ticket-workflow notify-off` |
| Send a test notification | `ticket-workflow notify-test` |
| Turn automatic review off | `ticket-workflow auto-review-off [repo]` |
| Set the working hours | `pr-watch auto-review-hours 08:00 19:00` |
| Review one PR now | `pr-watch review-now web 77` (`--auto`: turns the PR's Auto review on too) |
| Review your own PR in private | `pr-watch review-mine web 78` |
| See one PR's switches | `ticket-workflow switches web 78` (`--json`: one object for a script) |
| Put the review queue in your order | `ticket-workflow queue-order <repo>#<pr> ...` (`--auto`: the automatic order) |
| Stop a background review | `pr-watch review-stop web 77` |
| Read the logs | `ticket-workflow events --follow`, `ticket-workflow logs open events` or `actions` |
| List the open errors | `ticket-workflow errors` (`--all`: every one; `--json`: one list for a script) |
| Acknowledge errors | `ticket-workflow errors-ack <id> ...` (`--all`: every one); prints how many |
| Report a PR Watch problem | `pr-watch report "<what went wrong>" [--pr web 77] [--detail <text>]`; prints its id |
| Ask PR Watch if it is healthy | `ticket-workflow health` (`--json`: one answer for a script): "PR Watch: green", or one line per problem with its time, owner and rule; exit 1 when not green |
