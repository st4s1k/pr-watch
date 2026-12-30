# Using the dashboard

What you see when you open PR Watch, and where each part lives. Back to the [README](../../README.md) · [How do I…](how-do-i/README.md) · [the ticket-workflow skill](ticket-workflow/README.md).

![PR Watch's window in the Spring Night theme showing My PRs cards on the left and details on the right](dashboard-all.png)

## What you see first

| Area | What it shows |
|---|---|
| **Top bar** | Check status, **Every** picker, **Check now**, **Update**, **Load**, **Status**, theme, notifications bell, Settings, and **Power**. |
| **Icon bars** | Left bar switches views (**PR reviews** in base, **My PRs** and **My tickets** in PR Watch Plus, and **Mentions** when Slack is enabled). Other buttons open 11 panels (**Repos**, **Detail**, **Review queue**, **Chat**, **Usage** on the right rail, **Sessions**, **Logs**, **Activity**, **Errors**, **Recent**, **Terminal**). |
| **Main view** | The active view in the center. **PR reviews** groups PRs into **Review requested**, **In review**, **Approved**, **Draft**, and **Not reviewed**. |
| **Status bar** | Left shows active waits or failures until cleared. Right shows the active CLI (`Sessions: ...`, hover for details) and version. |

## My tickets

**My tickets** lists your Jira tickets by section, including **Questions**, **Waiting for you**, active sprints, status folds, **Backlog**, and **Older sprints**. The header shows when Jira was last read (`as of 14:41`, `checking now`, or an amber fallback notice if Jira failed).

**Started, outside this sprint** starts open. It holds your open tickets outside an active sprint once work on them began: Jira says in progress, your PR is open, a session on it is live, you claimed it, or its step has begun, such as Planning or Building. A teammate's PR or a session that ended does not count. A story goes there with all its subtasks when work on one of yours began.

Each row shows a **You:** line in amber when you must act, or **Nothing for you now:** while work runs. Usage-gated tickets show **Waiting for gate** until the gate reopens. Open Jira **is blocked by** or **depends on** links show as a grey line underneath.

Fresh installs open with **Detail** closed and the right bar icon-only; saved layouts stay as left. Single-click a row or subtask to select it or toggle its fold. Double-click or press **Detail** on the row to open it in **Detail**.

![My tickets: a story with its subtasks and their PRs](my-tickets.png)

| Control | What it does |
|---|---|
| **Start** / **Start &lt;KEY&gt;** / **Build it** | Plans a ticket, starts the next unblocked subtask of a started story, or builds a ready plan. |
| **Resume** / **Stop** | Resumes an ended or **Waiting for gate** ticket, or stops the running session (asking first) while keeping branch, worktree, and plan. |
| **Move** / **Not now** | Confirms or dismisses a suggested Jira status transition. |
| **Claim** | Ends another session's hold on the ticket or PR after confirming. |
| **Start in my session** | Opens your own AI session on the ticket with your configured skill, keeping PR Watch hands-off. |
| **Open terminal** / **Chat** | Views the running session screen in **Sessions**, or opens the ticket's **Chat** tab (amber or blue dot marks updates). |
| **Refresh My tickets** | Reads Jira now and checks branches matching ticket keys. |

**Detail** shows the key, title, metadata, actions, **Needs your answer**, and steps right away, while **Description**, **Plan**, **Linked PRs**, **Decisions**, **Comments**, and **Automation** start folded. Press **Expand** for a full-width dialog, or **Stages** to view the ticket and subtask step map.

![A ticket's Stages: Reading, Planning, Building and Testing done, PR open now, two steps to go](my-tickets-map.png)

<details>
<summary>Steps, comments, Questions, and Decisions</summary>

- **Steps.** Plans list **Agent** and **You** steps. Pick **Agent** or **You** from the step's owner dropdown. When only **You** steps remain and all are ticked, **Done** moves the ticket in Jira.
- **Comments.** **Comments** shows the full Jira thread with clickable timestamps. A picture in a comment or in the description shows as a small preview, and a click opens it large. A new comment from a teammate turns the owner line amber (*"<Name> commented"*, *"<Name> asks you"*, or *"Someone ..."*) until answered or opened in **Chat**. On active or Testing tickets of yours, a new teammate comment starts a read-only triage in **Chat**. It posts clear choices without writing to Jira, GitHub, or your code until you confirm. Closed tickets stay amber until you open **Chat**, which wakes the session with the comment. A teammate's ask for a change is done only inside the ticket's scope; asks outside it become a question on the card.
- **Questions.** Blocking questions appear at the top of **My tickets** (**Blocks &lt;what&gt;** in amber) and pause only the named criterion. **Note** rows do not block work. Answer in **Chat**, or use **Accept recommended** and **Accept all recommended** on question cards in **My tickets** and **Detail**. In **Chat**, question rounds show **Accept recommended** for a single question, or **Accept** and **Accept all (N)** for multiple questions.
- **Decisions.** Answers save under **Decisions** with date and link, and private reviews read them alongside the ticket. Your own session can also record decisions there. Newer entries win when the ticket, architecture, and a decision disagree.

</details>

<details>
<summary>Starting tickets, subtasks, automation switches, and claims</summary>

- **Start modes.** **Start** asks whether to stop after opening the PR (**Build it, then I decide**) or turn on **Auto-fix** and **Auto-push** (**Fully automatic**). Each ticket also has its own **Fully automatic** switch in **Detail**.
- **Repo choice and multi-repo.** PR Watch picks the repo from existing PRs, `[Tag]`, component, or matching symbols, and asks if unsure. Plans spanning a second watched repo start a second session there automatically.
- **Subtasks and sorting.** Unassigned story subtasks sort into yours or teammates' automatically. Your subtasks run one at a time in dependency order and open draft PRs on `main` or a needed PR's branch. Once a story has started work, its button reads **Start &lt;KEY&gt;** for the next ready subtask, skipping Jira-blocked or Flagged subtasks. Ready subtasks also show **Start** directly, and held subtasks show a disabled **Start** with the reason in **Detail**. Work stops if Jira reassigns or closes the ticket.
- **Automation switches.** Settings › Tickets offers **Plan by itself**, **Build by itself**, and **Fully automatic** inside working hours, and sets **Sessions at once** (1 to 4). **Your instructions** in Settings › AI provider adds repo rules.
- **Claims.** Starting a ticket with **Start in my session** claims it and pauses PR Watch's automation until you take it back with **Claim**.

</details>

## Chat and New ticket

Open **Chat** from the sidebar, any row's chat icon, or **Ask** in search. Tabs stay separate with **×** to hide, **Clear this chat** to wipe the thread after you confirm, quick-prompt chips above the input, and a model and effort picker beside **Send**. The **Chat** header also has a **Chat tabs** switcher for **Top**, **Left**, or **Right** resizable vertical tabs.

Paste or drop text to draft a Jira ticket in **New ticket** or any chat. A draft bar appears above the input with **Open ›** to preview fields beside the chat. Press **Create it** to write to Jira, or **Update &lt;KEY&gt;** to rewrite an existing ticket.

![New ticket: the chat, and the preview above its box](new-ticket.png)

When a session finds work outside its ticket criteria or in an unwatched repo, it shows **A ticket is needed** under the story row. Pick **Open a ticket…** to draft immediately, **Chat about it** to discuss first, or **Not needed** to dismiss.

![A ticket is needed and its three action buttons](ticket-needed.png)

<details>
<summary>Attachments, duplicate checks, rewrites, and ask handoff</summary>

- **Attachments.** Press the **+** button (tooltip **Attach**) to pick **Picture or file…** or **Text…**, paste screenshots or Finder files, or paste text over 200 characters to attach rows instead of long inline text.
- **Duplicates and edits.** **New ticket** checks your board, open PRs, and code for matching tickets before creating. Rewriting an existing ticket reloads it first so teammate edits are never overwritten.
- **Ask handoff.** Creating a ticket from **A ticket is needed** notifies the asking session with the new key so it updates the story's status comment.

</details>

## Every part

| Page | Covers |
|---|---|
| [The header](header/README.md) | Status, **Every** picker, **Manual**, **Power**, **Check now**, and notifications bell. |
| [Cards](cards/README.md) | PR bands, rows, failing checks, **Stale main**, conflicts, and card actions. |
| [My PRs](my-prs/README.md) | Your own PRs, private reviews, findings, reviewer replies, and behind main. |
| [Review queue](review-queue/README.md) | Upcoming reviews, queue order, and custom ordering. |
| [Repos](repos/README.md) | Watched repos, read dots, and global or per-repo **Auto review** switches. |
| [Recent](recent/README.md) | Latest activity across your PRs. |
| [Errors](errors/README.md) | Deduplicated problems, recovery hints, and health checks. |
| [Activity](activity/README.md) | Actions taken under your name and all live, ended, or rogue **Sessions**. |
| [Logs](logs/README.md) | **Events** and **Errors** log tabs with filters and file access. |
| [The menu-bar panel](menu-bar-panel/README.md) | Menu-bar icon, popover states, and menu actions. |
| [On your phone](phone/README.md) | Notes on phone access (set aside for later). |
| [Themes](themes/README.md) | Light and dark themes, including GitHub colors. |
| [Updates](updates/README.md) | **Update**, **Check for updates**, auto-update, and **What's new**. |
| [Configuration](../configuration/README.md) | Every setting across all 8 Settings sections (6 in base PR Watch, 8 in PR Watch Plus). |

![The Repos list with one repo picked](dashboard-tab.png)

## The window and navigation

| Area | How it works |
|---|---|
| **Panels and layout** | Click panel buttons to toggle them, drag buttons between the four bar groups, drag edges to resize, or pick **View › Reset layout**. |
| **Repos** | Press **+** in **Repos** to add repos. Dots show `main` CI: green when passing, blue while running, red on failure, or a grey ring when unknown. |
| **Settings and Shortcuts** | Settings saves each field on Enter or blur. **Settings › Shortcuts** records custom keys and resets defaults. |
| **Welcome, Status, Load** | **Help › Welcome** checks setup prerequisites. **Status** opens errors and stuck sessions; **Load** shows Mac load and cores. |
| **Checks and stale data** | **Cmd+R** (**Ctrl+R**) runs **Check now**. Click the checking status for per-repo bars. Red banners show network or state errors with **Retry**. |
| **Search and keys** | **Cmd+Shift+P** (or double **Shift**) searches everything, **Cmd+Shift+F** searches PRs and tickets, and **Cmd+F** searches the active pane. **Ctrl+Tab** cycles panels, and **Cmd+1..9** jumps directly. |
| **Times** | Times format uniformly as `14:41`, `yesterday 14:41`, `Sat 14:41`, or `26 Sept 14:41`, and spans as `42 s`, `25 min`, `3 h`, `2 d`, or `18 w`. |

<details>
<summary>Activity, Logs, Sessions panels, and one window</summary>

- **Activity and Logs.** **Activity** filters actions by **Kind** and **Repo** and shows **Models this week**. **Logs** follows Events and Errors with **Show older** and **Show the file**.
- **Sessions.** Lists live, ended, and rogue sessions (red count on the button). Click a session row for a view-only screen dialog, or use **Stop**, **End session**, **Export**, and **End it**.
- **Terminal.** Opens local shell tabs. **+** opens a tab in the selected PR's folder. **New in folder** lists each PR checkout first, then repos configured in Settings, and **Home**. **Clear the screen** clears the output.
- **One window.** PR Watch runs one window per state folder inside `pr-watch-app`.

</details>

## The same in a terminal

PR Watch keeps its CLI tools off `PATH`. For scripts or headless control, run them from `"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/"` or from `bin/` in a git checkout.

| To | Run |
|---|---|
| Check now | `bin/ticket-workflow run` |
| Check status, version, and updates | `bin/ticket-workflow status` |
| Shut down or power on | `bin/ticket-workflow shutdown` / `bin/ticket-workflow power-on` |
| Quit or reopen the app | `bin/ticket-workflow quit` / `bin/ticket-workflow reopen` |
| Turn automatic review off | `bin/ticket-workflow auto-review-off [repo]` |
| Review a PR now | `bin/pr-watch review-now web 77` (`--auto` enables Auto review) |
| Review your own PR privately | `bin/pr-watch review-mine web 78` |
| Stop a background review | `bin/pr-watch review-stop web 77` |
| Follow logs | `bin/ticket-workflow events --follow` or `bin/ticket-workflow logs open events` |
| List or acknowledge errors | `bin/ticket-workflow errors` or `bin/ticket-workflow errors-ack <id> ...` |
| Run health check | `bin/ticket-workflow health` (`--json` for scripts) |

<details>
<summary>More terminal commands</summary>

| To | Run |
|---|---|
| Show state tables and limits | `bin/ticket-workflow tables [--json]` |
| Silence or test notifications | `bin/ticket-workflow notify-off` / `bin/ticket-workflow notify-test` |
| Set working hours | `bin/pr-watch auto-review-hours 08:00 19:00` |
| Show one PR's switches | `bin/ticket-workflow switches web 78 [--json]` |
| Set review queue order | `bin/ticket-workflow queue-order <repo>#<pr> ...` (`--auto` resets) |
| Report a PR Watch problem | `bin/pr-watch report "<what went wrong>" [--pr web 77] [--detail <text>]` |

</details>
