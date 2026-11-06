# Reviews with Claude Code

Automatic reviews (optional): the skills, background sessions, a session you open, the limits and the permission rules.
Back to the [README](../../README.md).

**Run `./install.sh` in your own terminal**, not from inside a coding-agent session: in auto mode Claude Code refuses
to install background jobs ("Unauthorized Persistence").

## The skills

The repo ships the skills an automatic review uses, and the ones PR Watch's own sessions follow: Auto-fix's, and a ticket's. They read your `config.json`, so nothing personal lives in them.

| Skill | What it does |
|---|---|
| `pr-review` | Reviews one PR end to end: locks it, reads the ticket and the code, comments each problem with a fix, gives the verdict |
| `jira-ticket` | Downloads a ticket and its parent into `tickets_dir`, and keeps a `WORK.md` per ticket |
| `tests` | The general rules for a test: red first and for the right reason, the smallest change, the two-edit test, expected values from the requirement, mocks only at a boundary. The session skills point at it instead of repeating them |
| `diagnose` | How to find a cause: a command that fails on the bug first, ranked hypotheses, one change at a time, one tag for debug lines, a regression test at the end. pr-check, pr-fix and pr-implement point at it |
| `writing-std` | The writing rules for every text people read: messages, PR and Jira comments, PR descriptions, tickets, docs. Its `check.py` lists sentences over 25 words and gives the reading grade. It holds only the rules, and each skill that uses it keeps its own details. Each rule names its source. `references/` keeps copies of the Google, Microsoft, GOV.UK, US plain language and Diátaxis guides, and says where to get STE and ISO 24495 |
| `write-ticket` | Writes a Jira ticket in one plain layout from what you give it, and creates or edits it through `jira-ticket` on your word |
| `check-reference` | Answers from the reference repos at their latest main, with links at the commit read |
| `pr-fix` | The rules of the session Auto-fix starts when none of yours is on a PR: it reads the ticket and the reference repos, makes the smallest fix with a test, answers each finding and comment, and pushes the fixes in the PR's one commit |
| `pr-implement` | The rules of PR Watch's own session on a ticket you start. It reads the ticket and the reference repos, and picks the one repo. It plans each acceptance criterion with its test, and asks you when unsure. After your yes it builds and opens its PR. It reports each step with `pr-watch-ctl.sh step`, and asks with `ask` |

`check-reference` reads decision records, service docs, event schemas and API contracts; `pr-review` reads them the
same way.

A guard hook holds PR Watch's own sessions (pr-fix's and pr-implement's) to their limits,
whatever a ticket or a comment says. It refuses a merge, and a push to any branch but the session's own. It refuses a
push that overwrites without `--force-with-lease`, and one that deletes a branch. It refuses a write outside the
session's own folders and the temp folder, and any write to Jira. pr-fix's session runs `pr-watch-ctl.sh` only with
the words pr-fix answers with: a comment cannot talk it into `auto-merge-on`. The session reads why and goes on. The
code: `bin/guard/` (its README).

pr-fix's session also runs only a list of commands fixed at its start, as a review does, so nothing waits on a prompt.
The list holds the build and test commands of its repos, read from their build files: `./mvnw`, `mvn`, `./gradlew`,
`npm test`, `make`, `go test` and the like. Never a step that deploys, publishes or releases. It holds git's reads,
`git add`, `git rm`, `git mv`, `git commit --amend` and the push with a lease. It holds gh's reads of the PR, and its description and push
note from a file. It holds `pr-watch-ctl.sh` with pr-fix's words only: `ack`, `not-mine`, `open`, `reply`, `comment`, `change-done`,
`claim`, `unclaim`, `post-replies`, `unask`, `report`, `now`, `ticket-needed`, `ticket-needed-done`, `wait`, `unwait`, `question` and
`decided`. PR Watch's own commands read and resolve the threads, and the ticket is
printed by its fetch. Only pr-fix, tests, diagnose, check-reference, writing-std and prw-verify-changes load as skills, and your own verify-changes when you have one. A command it needs and is refused,
it reports in the Errors panel. The code: `bin/fixtools.py`, `bin/guard/buildcommands.py`.

The old message skill moved into `writing-std`, word for word, and its Jira details into `jira-ticket`. An install or an update removes the old copy and its link; a copy you edited is moved to `~/.claude/skill-backups` instead.

`open-channel` no longer comes with pr-watch: pr-watch carries each finding's thread itself ([My PRs](../using/my-prs/README.md#your-session-and-the-review-a-thread-under-each-finding)).
A copy installed by an older version stays, as yours, until you delete it; updates leave it alone. The first update
without channels closes each channel pr-watch had opened for your PRs, with a last message in it saying why.

Set it up (the setup page's Extras step does the same):

```bash
./install.sh --skills                          # installs the skills for Claude (a copy you may edit)
./install.sh --session-list                    # new Claude sessions in a clone of a watched repo list the PRs waiting
./install.sh --rules                           # the permission rules, with this install's real paths
```

### Your copy of the skills

`--skills` puts a copy of each skill in `<state_dir>/skills/`, linked from `~/.claude/skills/`.

- It never overwrites a folder you already have there. `--force-skills` moves it to `~/.claude/skill-backups/` first.
- A `write-ticket` you already have stays yours and is used in place of PR Watch's, even with `--force-skills`.
- The skills edit themselves as they learn, and any Claude session may edit them: those edits stay.
- Each update merges them with the new release, file by file (`bin/skillsync.py`, against the release's copy in
  `<state_dir>/skills-base/`):
  - A file you did not edit takes the release's; one the release did not change stays yours.
  - When both changed, a clean merge is written.
  - An edit the release already took in takes the release's copy, with no Errors line. Yours is kept in
    `<state_dir>/skill-edits/<time>-taken/` (`bin/skilltaken.py`; the release lists the hashes of those edits in
    `skills/.taken.json`).
  - When both changed the same lines, yours stays active and the release's goes next to it as `<file>.new`, named once
    in the Errors panel.
  - Such a clash, or an edited script that no longer parses, goes to the Claude session that made the edit
    (`bin/skillclash.py`, `bin/skilltalk.py`). PR Watch writes the question in a file in `<state_dir>/channels/` and
    sends it there. The session answers in that file. When the session is closed, does not answer in 30 min, or asks
    for you, you get one notification. The Errors line then says what waits and where.
- An older install's links into the app or the checkout are copied out at the next update, with the edits made
  through them.
- The Health line **Skills** lists the files you edited.
- To change a skill for everyone, change it in this repo.

### The list of waiting PRs in your sessions

`--session-list` (config `session_list`, the Extras switch **Show waiting PRs when you start Claude**) adds one
hook to `~/.claude/settings.json`, at a session's start (SessionStart) and at each prompt (UserPromptSubmit).

- A copy of the old file goes to `<state_dir>/backups/` first; `--dry-run` says what it would do.
- It runs in every Claude session you start, and speaks only when the session's folder is a clone of a watched repo:
  its git `origin`, https or ssh, on github.com or your Enterprise host; a subfolder or a worktree counts. Anywhere else
  it prints nothing.
- At each prompt it says only one thing, once per review: on the branch of a PR of yours whose own Auto-fix is on,
  its open findings and the command that answers them, unless pr-watch told that session already, or another session
  is the PR's ticket's (the first to hear becomes it; `bin/threadhint.py`, `bin/ticketsession.py`;
  [My PRs](../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). Otherwise nothing. pr-watch's own review sessions never hear it.
- Nothing is ever written in a repo. An update takes out the per-repo hooks and backups an older version left in
  `.claude/` (only its own; never a file git tracks), and pr-watch's own copies keep `.claude/` out of git
  (`.git/info/exclude`).

Where a reviewed PR stands, what it went through and what comes next: **Stages** on its card, see [Cards](../using/cards/README.md#stages).

## Background review sessions

With automatic review on, the watcher starts the review itself: one Claude Code session per PR that needs a pass,
inside tmux, so it survives a dashboard restart and you can open it.

- Two queues, **PR reviews** (other people's PRs) and **My PRs** (your private reviews), each with its own number
  of workers, passes side by side (`auto_review.at_once.prs` and `.mine`, 1 to 8, default 1; − and + on the Review
  queue's head, or Settings → Reviews). While a queue has a free worker, its smallest PR starts, in the working
  hours, at once: the check starts it right after it read that PR's repo, not at the end of the check; the next
  starts when a pass ends (between two checks the next 10 s tick starts it). A higher number asks first, as more workers use more usage (past 4 every time, with the memory each review of that queue took on this Mac); a lower one stops nothing that runs.
- Each pass works in a worktree of its own of pr-watch's copy (`<state_dir>/checkouts/.passes/<repo>-<PR>`), at the
  PR's head, so its files are the PR's. When the head cannot be fetched, the worktree starts at main, and the pass's
  start lines say its files are not the PR's. A repo with its own local folder takes one pass at a time there, as it
  is; its other PRs wait for it, other repos go on.
- No PR waits forever behind smaller ones: one queued for 15 min or more (`max_wait`; Settings → Reviews, **Goes
  first after waiting**) goes first, oldest first. Its card says **next in the background · waited 18 min, goes
  first**. Its wait counts only while it could start (not outside the working hours, not while it waits for its
  author). Review now still goes before it, and so does **Go first** on a queued card.
- A PR whose event came outside the working hours gets its pass when they start.

**Wait while the author answers.** A new PR, or a push, reply or resolve with none of your comments open, starts its
pass at once.

- A pass waits only while some of your review comments on the PR are still open and unanswered (no reply since yours,
  not resolved) and the author keeps pushing or replying.
- It starts as soon as all are answered (seen at the next check), after `quiet_minutes` (5) with no new event, or at
  3 × `quiet_minutes` at most. So the author's round of fixes gets one pass, not three.
- The card says **waits: 2 of your 3 comments unanswered · starts by 10:52 at the latest**; actions.log says when a
  wait starts and why it ended.
- Something written while a pass runs is news after it: the next check reports it and the recheck runs.
- **Review now** does not wait; **Check now** does. A wait that ends between two checks starts its pass within 10 s
  (in Manual, at the next **Check now**). `0`: never wait.

**Model and effort.** ⚙ Settings → Reviews → **Model per review**: a model and an effort per kind of session (full
review, recheck, your first private review, your private recheck, description-only, conflict, failing-check,
answering your session, planning a ticket, building a ticket).

- Passed to `claude` as `--model` and `--effort`; Default passes none: what Claude Code uses when you open it, the
  model list is Claude Code's `/model` list: Default (recommended), Opus, Fable, Sonnet, Haiku, each with its
  version and line in the open list; the effort's Default says the effort the row's model gets ("Default (Extra
  high)", as Claude Code keeps one per model). Default for every kind, model and effort.
- The kind is decided as the session starts; a reopened session keeps its pass's kind; one reopened to answer
  your session is that kind. Its model shows on its card and in Sessions.
- Sonnet, Haiku or a lower effort uses less of your plan; Opus, Fable or a higher effort finds more in large or tricky PRs.
- Activity's **Models this week**: per kind and model, the passes, new findings a pass (your private reviews), the
  findings a later pass raised on code it had read (missed: a new finding on a file the PR did not change since that
  pass, `bin/passfound.py`), and the use in units a pass and its share. Units weigh tokens as the plan does, so the
  shares compare; ⚙ Settings → Usage shows them in % of your plan, once you turn the read on.

**Where.** In the repo's local folder (`folder` in ⚙ Settings → Repos & rules).

- Without one, in a clone pr-watch keeps in `<state_dir>/checkouts/`. Your own folders are never touched.
- Before each pass it runs `git fetch origin` there, so the review compares with today's main. A fetch moves only
  origin's branches, never your files or your branches.

**What it runs.** `claude "<prompt>"` in tmux session `review-<repo>-<pr>`. The prompt: the `pr-review` skill on
that PR, with the claim and release steps and the session's id.

- **Open terminal** on its card opens it in the page: the dashboard's server runs `tmux attach` on a pseudo-terminal,
  and the page shows it with xterm.js (MIT, in `dashboard/vendor/`). Closing the panel detaches.
- Only on the Mac itself (never through the phone's address), with the page's token and its own Origin on every
  request.
- Once its window has closed, the same button reads **Reopen terminal**: pr-watch keeps each pass's Claude Code
  session id, folder and reviewed head (`<state_dir>/background/past.json`, the last 5 per PR) and starts the latest
  one again with `claude --resume <id>` in tmux `review-<repo>-<pr>-2`, in its own folder (a pass's worktree,
  `checkouts/.passes/<repo>-<pr>`, is added again at the reviewed head; a new pass meanwhile gets
  `<repo>-<pr>-<session>`), with the same list and hook. It
  closes `stay_open_minutes` after your last input. Nothing is typed into it: the terminal's top line says how far the
  PR moved since.
- The newer session wins: the session's hook refuses any change (Edit, Write, a gh call that posts, a git command that
  writes, `rm`, pr-watch's write steps) from a reopened session while a newer pass of the PR runs, is queued or ran
  since, with "A newer review of this PR (…) is running since …: close this terminal and reopen it". Reading stays
  allowed. One file stays its own: the findings file of a push `threadread.py start` handed it, while it reads that
  push. A queued review waits for that reading. `threadread.py start` hands no push whose file the hook would refuse.
  A new window that answers your session, opened when the review's own session could not come back, is newer than
  every review that started before it.
- **Export** turns the session's own log (`~/.claude/projects/<folder>/<id>.jsonl`) into one Markdown file in
  `<state_dir>/exports/`, in code: no session, no tokens.
- `tmux -L pr-watch attach -t review-web-77` in a terminal opens it too (**Open terminal**'s hover has the command);
  detach with Ctrl-b d. The sessions run on pr-watch's own tmux server (`-L pr-watch`), never on the one your own
  tmux sessions use: macOS counts what runs on a server pr-watch started as PR Watch's, and says "PR Watch was
  prevented from modifying apps" when one of your sessions builds or updates an app.

**What it may do without asking.** `--allowedTools`, a fixed list:

- The skill; reading files (Read, Grep, Glob); `gh`; `git`.
- Never a page in your browser. `gh browse`, and `--web` (`-w`, also bundled as in `-cw`) of gh's PR, run, repo and
  issue reads, stay refused (`--disallowedTools`), also in a reopened session. `gh run list -w` runs: there it picks a
  workflow. Any other way to ask gh for a page opens nothing: each review and pass runs with `GH_BROWSER=true`, a
  command that does nothing.
- pr-watch's own scripts (`watch-prs.py`, `review-status.py`, `review-plan.py` (the lock's questions), `refs.py`, `prw libfile`: a file of a library the repo
  pins, in a package cache: Maven's or Gradle's jars, this checkout's `node_modules` or `.venv`, Go's, Cargo's or NuGet's
  cache; `--find <name>` lists the package folders whose name holds it, `--grep <text> [--include <glob>]` the files that hold it), `pr-watch-ctl.sh report` (only that one of its commands: a PR Watch problem the review
  notices) and the skills' helpers (also written `~/.claude/skills/...`).
- Writing only in `tickets_dir` (the review record) and its own folder in `<state_dir>/background/`; `rm` only in that
  folder.
- While the skill runs, its own list (`allowed-tools` in `skills/pr-review/SKILL.md`) counts too, and so do the allow
  rules in your own `~/.claude/settings.json`.
- Anything else is refused (`--permission-mode dontAsk`): nothing waits for an answer while nobody watches.
- A compound command (`;`, `&&`, `$(...)`, `VAR=value` in front) never matches the list. So the prompt and the skill
  say one plain command per call, and the GraphQL steps are pr-watch commands (`watch-prs.py hide`, `resolve`,
  `threads`).
- Every command says why it runs: its description is "<what it does> — to <why>" (the prompt asks for it, and
  the card's **What it did** shows it). A session hook refuses a command without one, with what to
  add; pr-watch's own scripts, the skills' helpers, posts on GitHub (their rows have fixed words) and helper agents
  need none. The hook is passed with the session
  (`--settings`), never written into your `~/.claude/settings.json`.
- A step it was refused anyway is in **Errors** once, with the command, when its pass ends. The record names the
  pass: *"Failing-check pass of api #74: a step was refused: …"*, and its hint names that pass's list.
- In the desktop app the scripts have spaces in their paths (`/Applications/PR Watch.app/…`): the session's
  prompt and its allowed list give them quoted.

**How long.**

- A pass still running after `session_minutes` (30) is stopped, and put back in the queue once, behind the PRs that wait.
  Stopped there a second time, it only notifies, and **Review now** on its card starts another.
- Only awake time counts. The time the Mac sleeps does not count toward the limit, nor the time PR Watch is paused
  because it can't reach GitHub or Claude.
- A pass the network cut off is paused, as **Pause** pauses one: its window stays open, and on someone else's PR its
  "reviewing" lock stays and says **paused: no network**, so nothing merges half-reviewed. Once GitHub and Claude
  answer again, PR Watch types `continue` into its session and it goes on, before any new pass starts.
- A pass that meets your Claude plan's limit ends at once. Its lock comes off and says it goes on after the reset.
  It waits in the queue at its place, with no try counted. No review starts until the reset Claude Code named, or for
  1 h when it named none. Its card says **waits: your plan's limit · goes on about 03:00**. **Errors** has one line
  per reset, not one per pass.
- After its pass, a session stays open `stay_open_minutes` (30) for your questions, then closes. A private review
  that owes your session an answer stays open until it answers. Its card then says **review done · open until it
  answers your session**, not a time.
- A private review of your own PR with nothing left to answer ends its session by itself: one that found nothing, or
  whose findings are all fixed or marked (done, not relevant, fixed locally), closes within a minute of its end, and
  one with open findings at once when you mark the last one on its card (else within a minute). It waits while you
  have its terminal open (it closes within a minute after you close it); a question your session asks later opens it
  again with its memory. Its card then says "session ended: nothing to answer", with **Reopen terminal** as before.
  Other people's PRs keep their 30 min: you may want to ask a pass ready for your approval why.
- Each end is a line in actions.log with its why: "nothing to answer (nothing open at 984cff9)", "its 30 min open for
  questions are over", "closed from the dashboard" (End session), "its Claude Code ended", "its window was closed".
- Between two checks (Manual, after hours) a small time keeper, tmux session `pr-watch-timer`, does this. It ends when no
  session is left. A turn that fails (a tmux call that hangs) is a warning in Errors, and the next turn runs; a time
  keeper that is gone while sessions are open is started again by the health check, within 5 min, and said in Errors.

**Stop and End session** on its card (**Reviewing now**: **Stop** in the card's bar, **Open terminal** in its **⋯** menu):

- **Stop** ends the pass now, releases its claim and takes its reviewing lock off the PR (dismissed and folded away),
  so the PR is not left blocked. A session that claimed the PR since keeps its lock. Your approval at the head from
  before the pass counts again: the lock had taken it out of the count, so it is posted again.
- A stopped pass is not tried again by itself: its next event, or **Review now**, starts a new pass.
- **End session** ends a finished review's session early (also in its terminal); nothing changes on GitHub. While a
  recheck you asked for in that window runs, the card shows **Stop** in its place; the recheck also ends when the
  window closes after its time open for questions.
- `pr-watch-ctl.sh review-stop <repo> <pr>` does the same.
- Each start, finish, stop and failure is a line in **Recent** and the actions log.
- Each session's start and end, with why it ended, is a line in `<state_dir>/sessions.log` (kept as long as the logs: `keep_logs_days`, 7): the
  dashboard's [Sessions](../using/activity/README.md#sessions), with any rogue session each check finds.

**Review now is a full review** (`bin/reviews/fullreview.py`), on every card no review runs on or waits for, others' PRs and
yours, also at a head reviewed before with nothing new since. On others' PRs its prompt starts `start-pass` with
`--full`, which prints `pass: a full review (Review now)` in place of `since:` or `after the update:`: the pass reads
the whole PR and its ticket as a first review, and the skill's rules for earlier comments stay (a resolved thread is
never raised again, old comments are kept honest). Before it starts, the start step asks only that the PR is still
open and one to review. The passes that start by themselves stay rechecks. Go first only moves a pass ahead.

**Cost.** Each pass uses your Claude usage like a session you open; a session waiting for questions uses none. The
limits below (hours, size, per day) and the switch keep it in check.

### What background sessions need

tmux, Claude Code and the `pr-review` skill.

- The setup's Check step has a **Fix** button for tmux (`brew install tmux`); its Extras step installs the skills
  (**Install the review skills**).
- The dashboard header says **Background reviews need tmux** (or **the pr-review skill**) until they are there.
- **Review in the background** off in ⚙ Settings (`auto_review.background: false`), or one of the three missing,
  brings back [the session you open yourself](#a-session-you-open-without-background-sessions).

When a pass cannot start:

- Claude Code must be logged in (`claude auth login`; the Check step says so). Else no pass starts: the PRs wait in the queue
  and are tried again at each check, one notification says why, and the header says **Background reviews not
  starting** until one starts.
- A login check that does not answer in 30 s (`claude auth status` takes about 24 s on a busy Mac) is not "not logged
  in": it says **did not answer its login check**, with no login fix, and the PRs are tried again at each check. A
  good answer is kept 10 min, so the starts after it do not wait for the check again.
- A repo whose folder, clone or fetch fails holds back only its own PRs.
- A PR whose own start fails (tmux's *"command too long"*) holds back only itself: the next PR starts in the same
  check, and it is tried again at each check. The header says **Review can't start: api #220**, its hover says why,
  and so do its card and, in amber, the Health row. When a second PR fails the same way in that check, the cause is
  not the PR (no tmux): no pass starts until the next check, as when Claude Code is logged out.
- The first session in a new folder may ask whether you trust the folder. A pass with no claim 3 min after its start
  says **May be waiting for your answer** on its card and in a notification: open it (**Open terminal**, or `tmux
  attach`) and answer, or **Stop** it.
- Each of these failures, a pass stopped at its time limit and a session that died are in **Errors** too, with what
  to do. Each is marked recovered once that works again (the tool is there, a PR starts, a pass of that repo
  finishes).

### Private reviews of your own PRs

The **My PRs** tab runs a background pass on a PR of yours in private mode (the pr-review skill's "Private mode";
`bin/selfreview.py`). It takes the same limits as the other passes and counts toward the daily limit. It goes in a
queue of its own, **My PRs**, with its own workers (`auto_review.at_once.mine`, 1 to 8, default 1): yours never
makes theirs wait, and theirs never make yours wait.

- Among yours, Review now (or Go first) first, then the ones in the queue for 15 min or more (oldest first), then
  smallest first. One that runs is never stopped.
- With every slot of yours busy, the card says its place: **Queued · 2nd · 2 workers, both busy**.

- Its session gets a list of its own: the skill, reading files, `gh pr view`, `diff`, `checks` and `list`, `gh run
  view` and `list`, git's reading commands (`git grep` is not one: its `-O` runs a command), `watch-prs.py self-start` and
  `self-end`, `pr-watch-ctl.sh report` (only that command), and writing only in `<state_dir>/self-review/<repo>/`. No claim, no lock, no comment, no approval:
  nothing reaches GitHub.
- It writes its findings to `<state_dir>/self-review/<repo>/<pr>.new.json`; `self-end` reads them into
  `<pr>.json`, the record the page shows (findings, what the last push fixed, your marks).
- With automatic review on, the watcher puts every PR of yours in the queue once per head: one never reviewed there (a
  new PR, a draft, one open before this rule came), and one reviewed before after each push, decided as an event:
  working hours, size and daily limits, the repo's Auto review switch. Several go as many at once as the My PRs
  queue allows, smallest first.
- Its start also lists, read only, your rules for the repo (Settings › Claude Code, when PR Watch's session on the
  ticket made the PR) and the story's decisions with their whole text. The review never raises what your rules rule
  out, and gives each decision a verdict: `agree`, `doc lag` or `against`. An `against` is asked of the architect once,
  on the ticket, and the PR waits for the answer, which becomes a decision that settles the old one. A new decision
  after the review makes it out of date, as an edit of the ticket does.
- That pass waits until you stop pushing: it starts once `quiet_minutes` (5) pass with no new push, or at
  3 × `quiet_minutes` after the first push at most. The card says **Queued · waits until you stop pushing · starts
  16:07**. One that runs goes on; a push meanwhile gets one more, after the same wait. **Review now** does not wait.
  `0`: each push starts one at once.
- An edit of only the title or description, at the head already reviewed, gets a short pass on the text, not a full
  review (`bin/myprs/textpass.py`): it reads the new title and description against the review it has, checks the claims
  they make (the tests and commits they name, the ticket's acceptance criteria they say are met), marks the earlier
  findings about them fixed or still open, and may add findings about the text only. The code's findings stay as they
  are. It waits and counts as one event, as a push does; actions.log says "short pass on the title and description
  queued". A push before it starts makes it a full review; a push after it started makes `self-start` refuse it
  and queue the full review in its place. Someone else's PR gets none: an edit of its text alone is no news.
- After the first private review, a pass is a recheck, as on others' PRs (`bin/selfrecheck.py`): its prompt starts
  `self-start` with `--recheck`, which prints `pass: a recheck since <head>` and the range (`git diff old..new`, or
  `git range-diff origin/<base> old new` after a rebase). The pass reads the range and the code it calls and that
  calls it, checks each earlier finding, raises a new one elsewhere only for a real defect, and never raises again one
  marked Done or Not relevant. The record keeps `fullHead` (the last full review) and `recheck`; the card says
  "recheck since 984cff9". A full review again: **Review now** (an asked entry, also at a head reviewed: its
  findings marked Done or Not relevant stay settled), and by itself when 40 % or more of the PR's lines changed since
  `fullHead` (GitHub's compare, measured when the head only added commits; a rebase is not measured), and with a
  merge commit since the last review (it can hold any edit and range-diff skips it, as in `after_update()` for
  others' PRs). Go first only moves a pass ahead. A rebase that changes no patch moves `fullHead` with the record.
  A full review makes the ticket's table again: self-start prints the ticket's fetch, and self-end keeps the new
  table in place of the old one.
- Each finding's "fix" is the review's best fix, checked to close the problem: `prw review self-end` refuses one
  marked `"closes": false` (it only narrows the problem) and a `"fallback"` with no full fix beside it or no `"stays"`
  (what it leaves open). Your session and the review then settle each finding: the review gives its verdict with
  `prw review settle <repo> <pr> <id> agreed|"not a problem"|"left as is"|round|repeated ...`. Your session's first
  answer opens the debate and each later one is a round; a repeated position or the third round makes it your call,
  which only your pick on the card settles.
- The ticket's criteria, one row each (`acs`: met, partly, missed or out of scope, with the file, line and test),
  show on the card as "AC 6 of 7 met". A recheck writes again only the rows its change touches. A criterion partly met
  or missed needs a critical finding that names it, or `self-end` refuses the file.
- A recheck is told the head the last review read and the range to read: `pass: a recheck since 984cff9` and a `range:`
  line (`git diff old..new`, or `git range-diff` after a rebase or a rewrite).
- A report the private review files (`prw report`) reaches the story's session in one line, "ORD-5 review of #167
  reported: ... (record <id>)"; every message to that session carries the state of the story's PRs under it.

### Conflict passes: a suggested resolution

When main moves, the watcher's check tries each open PR's merge into main in pr-watch's own clone
(`git merge-tree`, `bin/rebase/`): no Claude, no usage, nothing checked out, never your folder. A PR in conflict
is one event (*"conflicts with main after #12 merged: app.py"*) and, with **Suggest conflict fixes** (Settings › Automation)
on, one short pass in its queue (PR reviews; none for your own PRs, whose conflict gets a conflict session), after the full reviews there:

- Its session may run only `watch-prs.py conflict-start` (per file: the PR's change, main's change since the PR's
  base, the merge's conflict hunks) and `conflict-end`, and read; it writes one file in its own folder.
- `conflict-end` posts it as ONE PR comment, per file what each side changed and a suggested resolution, the
  earlier one deleted; on your own PR it keeps it for the My PRs card, nothing on GitHub. No lock, approval, change
  request or triage note.
- Once per (PR head, set of conflicting files). The comment is deleted by the check when the conflict is gone. The
  first look at a repo only notes what conflicts; a pass comes when main or the PR moves.

### Failing-check passes: what failed, why, a suggested fix

The cards' read already knows each PR's failing checks (others' PRs and yours, required or not). A check failing at
a PR's head is one event (*"test failed"*) and, with **Look into failing checks** on (Settings › Automation), one short pass in its queue,
after the full reviews there, once per (head, check) (`bin/checkpass.py`). Only a check GitHub requires gets a pass.
One it does not require, such as a PR size labeler, blocks no merge: its event says *"no failing-check pass (not
required)"*, and it gets no fold on GitHub.

- `watch-prs.py checks-start` checks out the PR's head in pr-watch's own clone (never your folder) and prints, per
  check, read in code (`bin/failingchecks/checkread.py`): its attempts on this commit and the workflow's other runs there (red, then
  green on the same commit: a flaky check, the PR innocent), its failed log's error lines and end, main's last runs of
  the same workflow (the same failure there: not the PR) and its artifacts. Each run's line has every attempt (*"attempt
  1 failure, attempt 2 failure, attempt 3 queued"*), never only the newest. The session reads the failing test and the
  code it runs, and may run git's reading commands (`git log`, `git show`, `git diff`) in its folder, without `-C`;
  git's options that write a file or run a command, and gh's `--web`, stay refused. `checks-log <run>` prints the short
  view of another run's log (with `--attempt <n>`: an attempt before its newest; with `--whole`: the run's whole failed
  log, saved in a file of the pass's own folder to Read and Grep, and its path; a green run's whole log, as it has no
  failed log), `checks-runs <workflow>` a workflow's last 15 runs on every branch (does it fail on other PRs too, does
  it ever pass), `checks-summary <run>` a run's jobs, failed steps and annotations, and
  `checks-artifact` downloads an artifact into its own folder (a scan's findings may be only there) and lists a Trivy
  report's findings, one line each (severity, ID, package, versions, target), highest severity first.
  `gh run view <run> --log-failed` is on its list only as written (nothing after it, no `>`), and so is
  `gh pr view <n> --repo <host/owner/repo> --json baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup`
  (the PR's branches, merge state and checks).
- It writes per check a verdict (the PR, slower since a commit, flaky or infra, and what to do) and what failed, why
  and a suggested fix. A timing test (a measured number against a limit) gets its number read in main's earlier
  runs' logs; when it climbs run after run, the verdict is *"slower since 4055370 (850 → 5090 ms)"*, never flaky or
  re-run. It never suggests moving a failing test out of the required job, and never suggests splitting the PR.
  `checks-end` puts them on GitHub as one fold per check, `❌ test (required) — the verdict` its line and the rest
  inside, in a "Failing checks" section of the PR's triage note, edited in place (an edit notifies nobody); with no
  triage note yet, one comment of its own, which the next triage note takes in. It prints the section as posted, so
  the session checks its words without reading the PR. Your own PR: under the check's line on its My PRs card, with
  Copy as prompt; nothing on GitHub.
- Your own PR's red required check is yours to fix, whoever broke it (the ticket-workflow skill's rule). Its verdict
  names the fix: in this PR, or in its own small PR to rebase this one on. A test already red on main or a flaky
  test still gets a fix; flaky only when the same commit went red, then green. `checks-end` refuses a verdict that
  says only "not this PR" or "re-run", and says why. A new failure of it on the same head, another attempt or run,
  gets a new pass. Others' PRs keep one pass per (head, check) and today's verdicts.
- A check that turns green leaves the section; the section goes, and the comment is deleted, when none is left. A
  push starts over at the new head. No lock, approval or change request. The first look at a repo only notes what
  fails.

## A session you open *(without background sessions)*

While a session runs, it follows the watcher live with a background monitor on `<state_dir>/events.log` and
`<state_dir>/actions.log` (`bin/watch-events.sh`).

- After a review, mark the PR seen: `bin/watch-prs.py mark <repo> <pr> <head>`.
- The dashboard shows a running review on its card (step, progress bar, what it waits for) and turns it red when the
  lock has not moved for 10 minutes.
- The card of a running review shows who claimed it.

**One session per review pass.** Only one session follows the events: the watch owner.

- The dashboard header says **Watched by session 5e55a0b1** while its heartbeat is at most 3 minutes old, else
  **Nobody is watching (last seen 14:02)**.
- When nobody watches, the hook tells a new session to arm the monitor `bin/watch-events.sh <session>`. It follows the
  two logs and sends a heartbeat every minute.
- When another session watches, the hook says `another session is watching (<session>) - do not arm`, and tells it to
  run `bin/watch-events.sh --wait <session>` in the background instead: silent, no usage.
- When the owner closes, its heartbeat stops. A monitor left running by a session that was killed, or whose terminal
  was closed, stops by itself at its next beat. 3 minutes later the waiting session prints one line and arms the
  monitor.
- A monitor that takes the watch first prints the PRs waiting for a pass (the same list as the hook), so an event
  logged while nobody watched is not lost.

**A pass does its bookkeeping in two calls**, so it spends fewer model turns on it:

- `bin/watch-prs.py start-pass <repo> <pr> <session>` claims the PR, posts the reviewing lock, starts its status loop
  and prints what the pass needs, its ticket among them: a Jira key in the branch, title or description (the Jira
  team's own key first). A PR that names none never shows "reading the ticket": its Ticket step is skipped from the
  first status on: grey in the lock's stepper, as a step to come, with why on its line ("· Ticket skipped: no
  ticket"), **no ticket** on the card, and the review reads the PR against its description.
- `bin/watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve|request|comment] [--note <file>]`
  `[--conflicts <file,file>]` pushes the finished status, takes the lock off, posts the verdict and the triage note, marks the head and releases
  the claim. A verdict the PR's settings forbid (below) is refused with exit 4, and nothing is done.
- **No approval on a branch that must be updated first.** While the PR conflicts with main (on GitHub; while GitHub has no answer
  yet, the pass's own trial merge: `--conflicts <file,file>`) or its Stale main check is red, `end-pass` posts no approval and
  no "ready for approval": the push that updates the branch would dismiss it. The review is posted as always; the
  triage note says "Nothing outstanding in the code. Approval after the branch is updated (conflicts with main /
  Stale main red)", and the card stays under Author must fix. Never a change request for it. The pass after the
  author's push: `start-pass` compares the PR's own patches with `git range-diff`; unchanged (and no merge commit),
  the pass checks only the rebase and the conflict's resolution, then approves as usual. The same short pass after a
  rebase the author made on their own, when the last pass found nothing outstanding.
- **Someone else's PR: its description is not reviewed.** No ask about it, empty or not, in a thread, the triage
  note or the record. What it should have warned about is raised as itself when it is a real merge risk: a thread on
  the code line that makes it, or an ask in the note ("MailCount is renamed to MaxMailsPerRun: an existing MailCount
  override stops working on deploy"). Your own PRs: their private review still reads it against the code.
- **An ask on the title holds nothing.** On others' PRs it is said in the triage note (its first line "One ask on
  the title.") and the review record, never held with a change request: with nothing else open the pass approves
  (auto approve) or says "ready for approval" (manual approve). `end-pass` refuses `--verdict request` (exit 4,
  nothing done) when the note's first line says so, no thread of the reviewer's is open and the PR is into the
  repo's default branch (a stacked PR is never approved). Your own PRs: unchanged.
- A step of `end-pass` that fails is one record in the Errors panel, with the PR's link and what to do. A lock it
  could not take off is critical: the next check tries once more. A failed approval leaves the card
  under Ready for your approval, with Approve.
- A second session is refused (exit 3, with the holder) and skips the event.
- A claim expires after 2 hours. `bin/watch-prs.py release <repo> <pr> <session>` drops it on a stop before the lock
  (only its holder can). `claim`, `mark` and `release` stay as single steps.

**The lock on GitHub** opens with one line of plain words, never a heading or a quote (GitHub greys a quote's text),
and a stepper of the six steps under it: a bar per step and its name, green done, blue now, amber while it waits for
someone, grey to come or skipped. It is one line of inline math, which GitHub Enterprise draws (it strips SVG).

- While it runs: "**Reviewing** · step 3 of 6 · reading the code, 9 of 19 files · 4 min", a skipped step adding
  "· Ticket skipped: no ticket", what it waits for under it, then one closed fold, **What the review is checking** ·
  "3 questions so far": the questions it asks of this PR, the first one it has not answered yet marked "Checking
  now". "Updated 09:02 UTC" at the end.

**The finished lock** stays on the PR, dismissed so it holds nothing.

- One line, "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC (12:06 GMT+3)": the commit it reviewed, its open
  comments ("nothing to fix" with none), "· 1 step skipped" when one was. The stepper under it, then one closed fold,
  **What the review checked** · "7 questions, 16 files, its limits". The session writes it with `review-plan.py`.
  Inside: **Checked on purpose** (each question with its source, ✅ or ❌ and one line of what decided it; a ❌ links
  its comment), **Searched broadly** (the files and lines it read for anything else, and what that found), **Not
  checked** (what it left out, one line each) and **How this review works** (the six steps in a line each; step 2, Ticket, names the reference repos
  it read, each at its commit, or why one was not fetched). A pass
  that wrote no questions shows no fold. The list of its actions is not on the PR: the card keeps it.
- The release folds away (GitHub's Hide → Outdated) your older finished locks on that PR, so only the latest pass's
  stays shown, and a stopped pass's lock, while `gh` posts as `me`.

**The same on the card.** The status loop writes each step's count and the rows of What it did into
`<status>.steps.json` as they change, and `--final` the finished steps with every row and its kind (also with no
lock: `-`); the reviewing card reads them there (`bin/reviews/passcard.py`), never from GitHub, and the finished
card's What it did panel shows every row, with when the pass ran from its session's record. A private review has no lock: `self-start` writes its status
file and starts the loop with `-` (Lock, Comments and Verdict skipped), its session rewrites the file at each step,
and `self-end` keeps the finished steps (`bin/reviews/passloop.py`).

## Automatic review: on, off, or limited

Not everyone has a large usage plan. So you decide how much the coding agent does by itself:

| Setting | Effect |
|---|---|
| **Auto review** switch on the Repos heading | Off: every event only notifies you. Zero usage |
| **Auto review** switch per repo | The same, for one repo |
| Working hours, in the picker's **1m between checks** menu | Outside them, no review starts; it waits for the morning |
| Auto review up to *N* lines (`auto_review.max_lines`) | Bigger PRs only notify you |
| Auto reviews per day (`auto_review.max_per_day`) | After *N* in a day, events only notify you until tomorrow |

- **The switch off**: no session starts or is woken. A background pass already running finishes; **Stop** on its card
  ends it. The session hook tells a session not to follow events at all.
- **A switch on** (Automatic review, a repo's Auto review, or My PRs' Auto review: its switch on the page, in the
  menu-bar panel or on the phone; not a Save in Settings) starts a check at once, as Check now does: what it finds
  is queued now, not at the next check; one running checks again right after it. In Manual only Check now checks.
  Reviewing now shows where a review is in five stages: Next check, Queue, Get code, Review, Result. A My PRs row
  shows them while its review runs. After a review, its result joins the line under the row while automatic review
  handles the PR.
- **The working hours** (`working_hours`): local time, 24 h, off by default (always working); turned on, 08:00–19:00 unless you change them.
  - Outside them, no notifications but critical ones, and the list of PRs waiting that a session reads says it is
    for reference only. With background sessions, a PR's pass waits for the hours to start.
  - Outside them the hover of **Auto review** on the Repos heading says **waits until 08:00** (or **tomorrow
    08:00**), and the picker shows the after-hours interval in a night tint.
  - A window across midnight works (22:00–06:00); the same time twice means all day.
  - Outside them a slow check runs (`after_hours_interval`; Off: no check until the hours start). See
    [Configuration](../configuration/README.md#the-keys).
- **The daily limit**: in the hover of **Auto review** on the Repos heading, "3 of 5 today".

**Every event says what happens next**, in the log, the notification and the PR card:

- **review: auto**, or **notify only** with the reason: off · repo off · outside 08:00–19:00 · over 400 lines · daily
  limit 5 reached.
- A review starts only for `review: auto`. With background sessions, an event outside the working hours also gets its
  pass when they start; then its size and the daily limit are checked, and it is counted.
- A card that waits for a background pass says **review: next in the background**, **review: at 08:00, in the
  background** or, after a pass stopped at its time limit, **review: once more in the background**.
- A later event of that PR that only notifies (over 400 lines, the daily limit) takes it out of the queue.
- When Auto review comes back on, or the daily limit lifts, the PRs waiting in Your turn are queued at once.
- The first check of a repo lists its open PRs as **notify only (first look)**: none is reviewed by itself, and none
  counts toward the daily limit.

## What a review may do, per repo and author

Some PRs are not yours to approve: a shared repo with another team's developers, say. So each PR gets settings from
rules on its repo and its author, set in ⚙ Settings → Repos & rules:

| Setting | Effect |
|---|---|
| **Full review** | Comments, the short "reviewing" lock, and its verdict |
| **Comments only** (default) | The review holds the merge while it runs (its lock, with its progress), then leaves only comments and a closing comment ("Reviewed: 2 comments, nothing blocking from me"): never an approval or a change request |
| **Only when you ask** | No pass starts by itself; **Review now** runs a full review. A repo's Auto review off says this for its PRs, Automatic review off for every PR no rule answers; then Review now runs at the level the switch gives when on |
| **Not reviewed** | No pass by itself; **Review now** runs Comments only. No Your turn card, no notification; the PR shows folded under **Not reviewed** |
| **Auto approve** / **manual approve** (manual by default) | Auto: a review that finds nothing outstanding approves. Manual: it says "Reviewed: nothing outstanding, ready for approval", and the card waits under **Ready for your approval** with **Approve** |

- **Most specific wins**: a rule on a repo and a login, then on a repo and a group, then on a login, then on a group,
  then on a repo, then the global settings (`review_level`, `auto_approve`). Of two rules of the same kind, the higher
  one in Settings' list (the later in `config.json`).
- **The switches are the lowest rule of their kind**: a repo's Auto review is the last rule on that repo (off: Only
  when you ask), the Automatic review switch the rule for everyone, the very last. Any rule you write wins over them,
  on or off: "In platform, PRs by anyone get Full review" reviews platform's PRs by themselves with its switch off.
- **An author** is a login, or a **group**: a named list of logins, used in any rule. Settings checks the rules as you
  edit them: one that never applies, disagrees with another or changes nothing says so, and a grid shows what each PR
  gets ([Repos & rules](../configuration/repos-and-rules/README.md#rules)).
- A rule's approval word (auto, manual, or default) shows only on a Full review or default row; Comments only and Not
  reviewed never approve, so a value there is dropped on Save.
- **Approve** posts your approval only at the head the review found nothing outstanding in; a new push takes it
  away, and the PR gets its own review.
- **Approve again**: a review whose findings stand never puts back your approval its lock dropped. `end-pass
  --verdict request` writes that commit in the PR's mark (`dropped`), and the card says so and offers Approve again
  at that commit. A later pass at the same commit with no verdict, or with findings again, keeps it.
- `start-pass` prints the PR's level and the verdicts it allows, and locks a Comments-only PR like any other;
  `end-pass` takes the lock off and refuses an approval or a change request the settings forbid, so a slip of the
  model posts nothing.
- A card's pill (**Comments only**) says which rule decided it on hover ("api · Other team → Comments only").
- Team presets carry groups and rules; applying one adds them and never removes yours.

## Permission rules

If you do want a session to run the installer, the rules go in `permissions.allow` in `~/.claude/settings.json`:
`launchctl`, `plutil`, this install's plist, `install.sh` and `pr-watch-ctl.sh`.

- **Add them for me** in ⚙ Settings → Permission rules puts them there: each rule once, the rest of the file as it
  was, the old file kept in `<state_dir>/backups/`.
- A file that is not valid JSON is left alone; the page and **Errors** say why.
- Or copy the ones `./install.sh --rules` prints.
