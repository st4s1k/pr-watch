# PR watch

**Your team's pull requests, watched from your Mac — so reviews start on time and nothing merges on stale checks.**

![The dashboard in each theme: Light, GitHub Light, Ocean Breeze, Spring, Spring Night, Steampunk, GitHub Dark, Dark and Cosmic](docs/using/themes/themes.png)

- **Watches** every repo you list, every minute (or only when you press **Check now**), even with no app open.
- **Tells you** with a macOS notification when a PR is opened, pushed or answered; a click opens its card in the
  dashboard, lit, with **Open on GitHub** one click away.
- **Puts your turn first**: one list, **Your turn** on top, each card with its reason and how long ago its PR last
  moved; every band newest first. Each band folds at its heading; a long one shows one line per PR.
- **Takes you through them one at a time**: **Next ›** walks Ready for your approval, then Your turn, oldest first.
- **Shows the repo's own Stale main check** on a card (red, "the author must update the branch"), apart from CI; a
  click opens the PR, where Update branch is.
- **Shows each review as it runs**: a reviewing card lists the six steps, live, as its status on GitHub does; your
  own PRs' private reviews too. After the review, its card says the result ("2 findings"), and **What it did**
  opens every step. Turning Auto review on checks at once. [More](docs/using/cards/README.md#the-bands).
- **Keeps itself current**: a new version shows up with its changelog; one click installs it, or it installs itself.
- **Waits out a lost network**: no VPN or no Wi-Fi is one line, "Paused · can't reach GitHub since 12:36", not a
  pile of errors. It goes on by itself once GitHub and Claude answer, and a review cut off goes on where it stopped.
- **Looks the way you like**: nine themes in six families, GitHub's own colours among them; Auto follows macOS.

## Install

**The app** (for most people):

1. Download `PR-Watch-vX.Y.Z.dmg` from the release marked Latest (a Pre-release is a beta, before its full tests).
2. Open it, drag **PR Watch** onto **Applications**, and open it from Applications.
3. macOS blocks the first launch once, because the app is not signed: click **Done**, then **Open Anyway** in
   System Settings → Privacy & Security. Step by step:
   [The app is not signed](docs/install/README.md#the-app-is-not-signed).

The first launch opens the setup. It checks what your Mac needs (`gh` and its login, Python 3, Claude Code), each with
a **Fix** button, then asks for your repos.

A new release shows an **Update** button (or installs by itself with auto-update on). It swaps the files only between
two PR checks, never under one. The app then restarts by itself within seconds; the page says so first. Each version
is a beta until its full tests pass; ⚙ Settings → Updates → **Beta updates** (off by default) gets it at once.

**From a git checkout** (to change the code): `git clone <this repo> ~/pr-watch`, then double-click
**`Install PR Watch.command`** in that folder. The setup opens in your browser.

**What macOS will ask:**

- **Notifications** for *PR Watch* (from a checkout: *Script Editor* or *terminal-notifier*): allow them.
- **Background Items Added**: the watcher, and the app at login. Keep them allowed in Login Items.
- **Open Anyway**, once, for the app, as above.
- **Desktop access**, once, when a checkout builds its Desktop app.

The setup in full, what it needs and how to uninstall: [docs/install](docs/install/README.md).

## Daily use

<p>
  <img src="docs/using/dashboard-all.png" alt="The dashboard: your turn first, then reviews running, then the author's turn" width="520">
  <img src="docs/using/menu-bar-panel/menu-bar-panel.png" alt="The menu-bar panel: the watcher, four count tiles, your turn, the switches and the menu" width="260">
</p>

The app is the dashboard in a window, and a menu-bar icon with the number of PRs waiting for you. A click on the icon
opens a small panel: the controls, four counts and their PRs, each with its buttons, and the switches. The **?**
after a switch's name, here and on the dashboard, says what it does on and off, and its default.

| To | Do this |
|---|---|
| Check right now | **Check now**. It says what it found ("api #209: reply from james", "nothing new"). |
| Check more or less often | **every 1m** in the header, after Check now: **manual** (only Check now checks), 1 min to 1 hour, or any interval. |
| Check slower at night | The same menu: **Working hours** on, their times, and how often inside and outside them. |
| Stop the PR checks for a while | Pick **manual** in the interval's menu: only **Check now** checks. Updates still run. |
| Turn the watcher off | The red power button (**Shut down**, it asks first): no checks, reviews or updates, also after a restart, until the green one (**Power on**). Quitting the app stops everything too; opening it again powers it on. |
| Review one PR now | **Review now** on its card's line of buttons, on every card no review runs on: a full review in the background, the whole PR and its ticket, also of a PR reviewed at its head. A queued card has **Go first** while every worker of its queue is busy (it asks: pause the review that started by itself, add a worker, or wait); with one free it starts at once. **Pause** on a running row of the Review queue frees its worker; the paused review goes on next in its own session. The rare buttons, such as **Export**, are in the bar's **⋯**. |
| See what reviews next | **Review queue**, above Repos: PR reviews and My PRs, each with the passes running now, then the PRs in the order they start, and why. |
| Run more reviews at once | The workers on each queue's head: **−** the number **+**, 1 to 8: more done in the same time, more usage. **+** asks first; past 4 every time, with the memory each review took on this Mac. |
| Choose what reviews next | Drag a queued row by its handle (⋮⋮), or **Move up** / **Move down**: your order wins; **Reset to automatic order** goes back. |
| Check your own PR against its ticket | Its first private review, on **My PRs**, fetches the ticket and its parent and goes through each of its criteria before any detail: a criterion partly met or missed is a critical finding; critical ones come first (*"2 findings · 1 critical"*), and the criteria fold under the findings as the ticket names them (*"AC 6 of 7 met · 1 partly"*, *"Definition of done: 2 of 2 met"*), each in the ticket's words, with where the code meets it and its test; numbers only when the ticket has them. A ticket with none says so (*"ABC-1 has no acceptance criteria · checked against the description"*): nothing is made up. Style, naming and wording are not findings. After it, a push gets a recheck of what changed, as others' PRs do (*"recheck since 3b57126"*): earlier findings checked, one marked Done or Not relevant never raised again; **Review now**, or a PR that changed 40 % of its lines since, gets a full review again. |
| Have PR Watch build a ticket of yours | **My tickets**, after My PRs: your Jira tickets, one line each, grouped by where the work is: each active sprint, then the started ones outside it, then folds for the next sprints, the backlog, and your Done tickets by past sprint. **Start** on a To Do ticket nobody is on starts PR Watch's own Claude session in its own clone: it reads the ticket, writes a plan per acceptance criterion, and asks you when unsure (the row turns amber, *"Asks you: …"*). Click the row to open its card: the question with an answer box and **Send** (from the phone too), the steps, the repo and why, the criteria, **Open terminal** (on the Mac), **Open in Jira** and **Stop**, which keeps its branch, worktree and plan for **Resume**. **Build it** moves the ticket to In Progress and the session builds it, with a test per criterion, into a draft PR; My PRs takes it from there. The flow at the top, **Plan**, **Build** and **Ready**, does each step by itself while its switch is on. Settings › Tickets › **Your instructions** adds your own rules on top of PR Watch's skill: a file on your Mac, an installed skill, or text, for every repo or one repo. To work a ticket yourself, pick your skill in Settings › Tickets › **Start in my session**: a row's **⋯** then opens your own Claude session on it, with that skill, and PR Watch keeps off the ticket. |
| Get the findings into your session | Turn on **Fix** in the flow under the **My PRs** title, read a PR's findings and mark what you do not want, then turn on that card's own **Auto-fix**: pr-watch tells the PR's ticket's Claude session its open findings and each new one, through Claude Code's own messaging: one session per ticket, the same for all its PRs, the first one that works on it (on a branch of the ticket, or with its key in its name; a subtask counts for its story, read from your tickets folder or Jira with no Claude session; a PR with no ticket key has its own). One named for the story (its key, the PR's key, or its label from its ticket folder's `WORK.md` title) goes first; one named for another story is never picked. Another session on the ticket gets nothing, and its card says so; the session's name on every telling line of the card is a menu (*"API-12 ▾ is on it"*): it lists all your running sessions, the ticket's first, and picks the one told. Two of one name each show their folder (*"API-12 · api-2"*), and when each opened if the folder is the same too; a closed window's session left exiting is not listed. When it ends the card asks which is next. A session you rename or resume stays the ticket's, under its new name; a message that did not reach it says so on the card, and goes again once it runs in a new window, once you pick another session, or on **Tell again** in that menu. A session claims its PR with `pr-watch-ctl.sh claim <repo> <pr>`, and PR Watch tells it and only it; it answers each message with `ack`, `not-mine "<why>"` or a reply. The first message about a PR says why the PR is its own: its story, and whether it claimed it, you gave it on the card, or PR Watch picked it. A session whose checkout is on another branch, or in a folder of another repo, is told to fix the PR in a worktree of the PR's branch and leave its checkout as it is. An answer or a claim on a PR merged or closed changes nothing: the command says where the ticket's open items are. No answer in 10 min gets one reminder; in 20 the items turn red and you get a notification. A session held by a prompt in its window gets no reminder and is not taken over: its items say *"Waits for your approval in its window"*, and the card needs your call. Its 10 and 20 min count again once you answer the prompt. **Open terminal** shows the prompt of a session PR Watch started. PR Watch's own sessions may always run `pr-watch-ctl.sh`, so its answers never wait on a prompt. With the PR's Auto-fix on, PR Watch's own session takes the PR at 10 min instead (below). Every open finding and failing check says who is on it and since when; a failing check judged flaky PR Watch runs again once. With none on the ticket for 10 min, Auto-fix starts one itself: a Claude session in a worktree of the PR's branch of its own (of PR Watch's own clone, never your checkout), in its own window, named with the story's label, told the findings; the card says *"Auto-fix: started ABC-123's session · fixing f1, f2"* with **Open terminal** to watch it, and it becomes the ticket's session. Told about another PR of the story, it gets a worktree of that PR's branch too, and the message names it first. A guard holds it to its limits, whatever a comment says. It never merges or writes to Jira, pushes only to the branches of the PRs it was told about, and overwrites only with a lease. It writes only in their worktrees and the temp folder. One it cannot start (no clone of the repo, 3 of them running, the branch gone) says why in amber and needs your call; it is tried again 10 min later. A session you open on the ticket first is used instead; Auto-fix off starts nothing. Auto-fix also gives the PR to PR Watch's own session when yours ended 10 min ago or has not answered for 10 min. The card then says *"PR Watch's own session fixes this: no session of yours answered in 10 min"*. Your session, if it claims or answers later, is told the PR is taken; picking it in the name's menu gives it back. It and the review settle each finding together, the better fix wins; what both agree it builds, tests and stages, and what they cannot agree on in 3 rounds is your call, both positions on the card. Once every finding is settled, **Auto-push** (beside the card's Auto-fix, on unless you turn it off, shown while **Enable Auto-push**, beside Enable Auto-fix and on by default, is on) tells the session to push the fixes, folded into the PR's one commit and force-pushed with a lease on the old head, not added as a second commit (any PR comment follows its own rules; PR Watch never commits or pushes). The switch is your yes: the session pushes without asking you, unless what is staged is not what the review read, or a test fails. A PR of yours with more than one commit says so on its card: *"2 commits: fold them into one"*. A push of exactly the change the review read counts as reviewed, also folded into the PR's commit and force-pushed: *"pushed 4a1b2c3 · fixes f1, f3"* in the card's **Session** part, or why your session was not told; off, the fixes stay staged, *"all agreed · ready to push"*. What waits for your decision shows an amber *"needs your call"* under the card's state, puts the card first, shows as **Needs you · 2** at the top of the page and in the menu bar's count, and notifies you once. Off, nothing is sent by itself; **Send to my session** still tells it. After **Stop telling**, nothing goes to that session, not even a Send, until you pick it again: **Tell again**, the last row of its name's menu, or pick it back there. The review reads your fixes in your checkout before you push, so you push once. With no folder of yours holding them, it reads the diff your session sent with its reply (`--diff`). A push of exactly what it read, each open finding answered, needs no new review. |
| Ask the review about its findings | Your session answers a finding with one command, `pr-watch-ctl.sh reply <repo> <pr> <id> "<text>"` (every message pr-watch sends it says so): pr-watch types it into the review's window (its session reopened with its memory when it has ended), and the review's answer comes back the same way, to the session that sent the reply, named under it on the card. It comes back also when a newer pass has meanwhile recorded the finding as fixed. When your session fixed a teammate's comment locally, the review reads that work and answers by the comment's id (`c14628`), "ready to push" included; your session's own word on a comment goes with `pr-watch-ctl.sh comment`. A review's window stays open while it owes your session an answer. If it closed anyway (Claude Code quit, the Mac slept), PR Watch reopens it at the next check with that question. A new pass of the PR answers it first. Each finding's replies are its thread, shown under it on its card as written (its lines, lists and code blocks; one past 6 lines folds with Show all); a diff goes as a file, `--diff <file>`, and shows as one line, "staged diff · 2 files, +6 −0 · Show"; a question with no answer says why. The review runs the reply and its marks itself and never asks in its own window, which nobody reads; if it does, the card shows its question at once ("the review asks: …"): Open terminal answers it. |
| Conflicts with main | When main moves, pr-watch tries each open PR's merge itself (no usage); only a PR in conflict gets a short pass that comments a suggested resolution per file (your own PRs: on the My PRs card). Once per conflict; the comment goes when the conflict does. On by default. |
| Failing checks | A check that fails on a PR gets a short pass that reads its log, its attempts and main's last runs, and says what failed, why (the PR, a timing test slower since a commit, a flaky test, or infra) and a suggested fix: one fold per check in the triage note (your own PRs: under the check on the My PRs card). Once per check and head; a check that turns green leaves it. On your own PRs a red required check is yours to fix, whoever broke it: its verdict names the fix, in this PR or its own small PR, never only a re-run, and each new failure on the same head gets a new pass. On by default. [More](docs/reviews/README.md#failing-check-passes-what-failed-why-a-suggested-fix). |
| Hold the reviews of your own PRs | **Review**, the first switch of the flow under the **My PRs** title, off: none of yours starts by itself and the queued ones leave; **Review now** on a card still runs one. On by default. |
| See when your PR's checks fail or still run | Each card on **My PRs** gets a line per failing check in its **Checks** part, *"test failed · required · 19:42"*, its name opening the run: red when GitHub requires the check, and the card goes red (the review's word stays); amber when it does not. It goes at the next check after the check is green again. While a required check still runs and nothing else is open, the row says *"Waits for test"* with a blue mark, *"running since 17:24"* under it, and *"then Merge merges it"* when that is all Merge waits for. Nothing goes to GitHub. |
| See your teammates' comments on your PRs | Each open review thread a teammate started on a PR of yours shows on its **My PRs** card under **From reviewers**: *"from lena"*, its line opening the thread on GitHub, its last 3 comments, **Copy as prompt**, and a status menu that marks it here only. Answered by you, it waits for them, muted; resolved on GitHub, it says *"resolved"*, muted, within 10 minutes. A change request turns the card amber, *"Changes requested by sam"*, until sam approves. With the PR's own **Auto-fix** on, each new comment goes to the PR's ticket's Claude session (with none there for 10 min, Auto-fix starts one for it), which says under the comment what it did: *fixed, staged*, *your call* (amber, **needs your call**) or *not changed*, each with why; **Auto-push** waits for the comments as for the findings, and your session pushes their fixes with them. A reply the session drafted waits under the comment with **Post** (for a fix, once it is pushed) until a reply of yours is in the thread on GitHub: one click posts it there in your name, once. With **Auto-push** on, your session posts a fix's reply itself after that push (*"fixed, pushed 4a1b2c3 · replied"*); a *not changed* reply waits for your click. After the push your session follows its own rules: it replies, resolves the threads that are fixed, and keeps open, with a reply saying why, the ones it disagrees with or that wait on something. PR Watch itself never resolves a thread. |
| See what merged today | A PR that merged stays a day: others' in **Merged today** at the end of **All**, one line each (the title, then *"web #75 · sam · 14:41"*), yours in the same list as the last part of **My PRs**. **×** takes one off the page and **Clear all** its whole list (nothing on GitHub); **Delete branch**, on the Mac, deletes its branch on GitHub after it asks, never one an open PR is on, and **Delete merged branches…** does it for all of them in one question. How long: **Merged PRs stay for**, in Settings, General (Off: none). [More](docs/using/cards/README.md#a-merged-pr). |
| Merge your PRs by themselves | **Merge**, the last switch of the flow under the **My PRs** title (Review, Fix, Push, Merge): a PR of yours into main that is approved, current with main, every check green and nothing open on its card is merged at a check, with `gh pr merge` (squash, or the method in Settings, **My PRs**); GitHub's branch rules still decide. Never a PR into another branch (*"not merged: its base is feature/x"*). While it is on, each card says *"merges when approved and green"* or what it waits for; a refused merge says why and is tried again at the next check, once. Each merge is in **Activity** (*"merged #73 · squash"*) and notifies once. Off by default. [More](docs/using/my-prs/README.md) |
| Keep your PRs on main | **Auto-rebase** at the right of the **My PRs** title: a PR of yours behind main is rebased and pushed by itself (with lease, after the repo's check); a skip stays red on its card; a rebase that changes no patch keeps its private review, yours by hand too. Off by default, one switch for every repo; each push reruns CI. **Rebase now** on a card (or **Rebase all behind**) does it once, asking first. |
| Report a PR Watch problem from any session | `pr-watch-ctl.sh report "<what went wrong>" [--pr <repo> <pr>]`: one warning in **Errors**, "reported by" the session that ran it (else "a terminal"), never a notification. The review sessions and the pr-review and jira-ticket skills report what goes wrong in PR Watch this way, with no question to anyone. |
| Watch a review that runs | **Open terminal** on its card: the Claude session, in the page. |
| Ask a finished review about what it found | **Reopen terminal** on its card: its session again, with its memory. |
| Set how PRs are reviewed per repo or author | ⚙ Settings → Repos & rules → **Rules**: each rule answers one question, with Full review, Comments only, Only when you ask (Review now runs a full one) or Not reviewed. Four groups, the most specific on top (Repo + author, Authors, Each repo, Everyone); the higher rule wins, a login's over a group's. Each rule is a sentence whose words you click to change; drag one by its grip within its group. The Auto review switches are the locked lowest line of their group, so any rule you write wins over them, on or off. A check marks a rule that never applies, disagrees with another or changes nothing, and **Effective settings** shows what each PR gets, the deciding rule on hover. [More](docs/configuration/repos-and-rules/README.md#rules) |
| Pick the model per kind of review | ⚙ Settings → Reviews → **Model per review**: a model and an effort for each kind of session (full review, recheck, your first private review, your private recheck, description-only, conflict, failing-check, answering your session). Opus by default; your private recheck tries Sonnet, judged by Activity's **Models this week**. Default says what it is: "Default (Opus 5.5)", "Default (high)". [More](docs/configuration/reviews/README.md#model-per-review). |
| See every session it started, and any rogue one | **Sessions**, next to Activity: each Claude session PR Watch started, live or ended, with its job, its model, why it ended, its actions and its use of your usage; a rogue one is red, with **End it**. [More](docs/using/activity/README.md#sessions). |
| Read the logs | **Logs**, at the top of the side column: one sheet with **Events** (what the watcher saw on GitHub, by day, new lines as they come), **Activity** (what pr-watch did under your name) and **Errors** (every error as it happened), each newest on top. [More](docs/using/logs/README.md). |
| Know when main breaks | A dot before each repo on the **Repos** list shows main's own checks. Dim green: they passed. Red with a halo: one failed. Blue: they run. A grey ring: not read yet, or main has none. Its hover (a tap on a phone) says why: *"main red since 14:02 · build (ubuntu-latest) failed"*. A click on a red dot opens the failing check. A notification says *"trading: main went red"* with the check and the time. Another says *"trading: main is green again"* with how long it was red. Both follow the Notifications switch. [More](docs/using/repos/README.md#mains-ci). |
| Change a setting | ⚙ **Settings**: every setting, checked as you type. |
| Use the keyboard | **⌘R** Check now, **⌘1** the dashboard, **⌘L** the Logs sheet, **⌘,** Settings, **⌘F** find; the **PR** menu sets the interval. All of them: [the app's menus](docs/install/README.md#its-menus-and-keys). |

Every part of the dashboard, each with its picture: [docs/using](docs/using/README.md).

## Why PR Watch is light

A native Mac app on the system's own WebKit, not a web page with a browser packed in (Electron). Measured 2026-10-03:

| | PR Watch | Its budget (a test) |
|---|---|---|
| Download (the DMG) | 1.4 MB | 5 MB |
| The app on disk | 3.5 MB | — |
| Memory with the window open | about 140 MB: the app 77, its page 45, the dashboard server 18 | the server 60 MB, the page's code 20 MB |
| First paint of the page | under 300 ms | 300 ms |
| A hidden window | nothing runs: no timers, no stream, no reads of GitHub for it | nothing |
| A check that finds nothing new | its REST reads come back as 304s: tiny, not counted against your API limit; the CI checks of up to 10 PRs in one GraphQL query | — |

An Electron app downloads about 100 MB and carries its own Chromium.

## More

All of them in [docs](docs/README.md):

- [Install](docs/install/README.md): the setup step by step, what it needs, the unsigned app, updating, uninstall.
- [Using the dashboard](docs/using/README.md): one page per part with its picture: the header, cards, My PRs, the
  queue, Errors, the logs, the menu-bar panel, the phone, themes, updates, the tour.
- [Configuration](docs/configuration/README.md): ⚙ Settings, one page per section with its picture, team presets.
- [Reviews with Claude Code](docs/reviews/README.md): automatic reviews, background sessions, limits, permissions.
- [How it works](docs/how-it-works/README.md): the watcher, the dashboard, and where each file lives.
- [Troubleshooting](docs/troubleshooting/README.md): not logged in, no notifications, no update, a stuck lock.
- [Development](docs/development/README.md): the tests, the pictures, building the app, releases.

---

Like PR watch? **Buy me a coffee**: the button in the dashboard header, or the line on the setup page's last step,
shows how (the details live in [`support.json`](support.json)).
