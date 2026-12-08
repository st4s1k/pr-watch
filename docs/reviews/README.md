# Reviews with Claude Code or Antigravity

Automatic reviews (optional): the skills, background sessions, a session you open, the limits and the permission rules.
Pick Claude Code or Antigravity in **Settings → AI provider** (`Sessions run on`). Back to the [README](../../README.md).

**Run `prw install` in your own terminal**, not from inside a coding-agent session: in auto mode Claude Code refuses
to install background jobs ("Unauthorized Persistence").

## The skills

The repo ships the skills an automatic review uses, and the ones PR Watch's own sessions follow: Auto-fix's, and a ticket's. They read your `config.json`, so nothing personal lives in them. Each installs as `prw-<name>`. The plain name is your own small skill, written once when you have none: it loads the `prw-` one and holds your team's rules. PR Watch never reads, replaces or removes it.

| Skill | What it does |
|---|---|
| `prw-pr-review` | Reviews one PR end to end: locks it, reads the ticket and the code, comments each problem with a fix, gives the verdict |
| `prw-jira-ticket` | Downloads a ticket and its parent into `tickets_dir`, and keeps a `WORK.md` per ticket |
| `prw-tests` | The general rules for a test: red first and for the right reason, the smallest change, the two-edit test, expected values from the requirement, each type tested alone with its parts mocked. The session skills point at it instead of repeating them |
| `prw-diagnose` | How to find a cause: a command that fails on the bug first, ranked hypotheses, one change at a time, one tag for debug lines, a regression test at the end. prw-pr-check, prw-pr-fix and prw-pr-implement point at it |
| `prw-writing-std` | The writing rules for every text people read: messages, PR and Jira comments, PR descriptions, tickets, docs. `prw writing check` lists sentences over 25 words and gives the reading grade. It holds only the rules, and each skill that uses it keeps its own details. Each rule names its source. `references/` keeps copies of the Google, Microsoft, GOV.UK, US plain language and Diátaxis guides, and says where to get STE and ISO 24495 |
| `prw-write-ticket` | Writes a Jira ticket in one plain layout from what you give it, and creates or edits it through `jira-ticket` on your word |
| `prw-check-reference` | Answers from the reference repos at their latest main, with links at the commit read |
| `prw-pr-fix` | The rules of the session Auto-fix starts when none of yours is on a PR: it reads the ticket and the reference repos, makes the smallest fix with a test, answers each finding and comment, and pushes the fixes in the PR's one commit |
| `prw-pr-implement` | The rules of PR Watch's own session on a ticket you start. It reads the ticket and the reference repos, and picks the one repo. It plans each acceptance criterion with its test, and asks you when unsure. After your yes it builds and opens its PR. It reports each step with `prw step`, and asks with `ask` |

`prw-check-reference` reads decision records, service docs, event schemas and API contracts; `prw-pr-review` reads them the
same way.

A guard hook holds PR Watch's own sessions (prw-pr-fix's and prw-pr-implement's) to their limits,
whatever a ticket or a comment says. It refuses a merge and every `git push`; PR Watch pushes. It refuses a write outside the
session's own folders and the temp folder, and any write to Jira. prw-pr-fix's session runs `prw` only with
the words prw-pr-fix answers with: a comment cannot talk it into `auto-merge-on`. The session reads why and goes on. The
code: `crates/features/guard/`.

prw-pr-fix's session also runs only a list of commands fixed at its start, as a review does, so nothing waits on a prompt.
The list holds the build and test commands of its repos, read from their build files: `./mvnw`, `mvn`, `./gradlew`,
`npm test`, `make`, `go test` and the like. Never a step that deploys, publishes or releases. It holds git's reads,
`git add`, `git rm`, `git mv` and `git update-index --chmod=+x` in its own folder; it stages its fixes with `prw fixes-staged`, and PR Watch pushes. It holds gh's reads of the PR, and its description and push
note from a file. It holds `prw` with prw-pr-fix's words only: `ack`, `settled`, `your-call`, `open`, `reply`,
`claim`, `unclaim`, `post-replies`, `unask`, `report`, `now`, `ticket-needed`, `ticket-needed-done`, `wait`, `waiting`, `unwait`, `question`,
`decided`, `change`, `fixes-staged`, `threads`, `resolve`, `net-failed`, `step`, `config`, `writing check`, the Jira reads and
`read refs`. Only prw-pr-fix, tests, diagnose, check-reference, writing-std, prw-verify-changes, jira-ticket and code-style-rules load as skills (by their `prw-` name or your small skill's plain name), and your own verify-changes when you have one. A command it needs and is refused,
it reports in the Errors panel.

The old message skill moved into `prw-writing-std`, word for word, and its Jira details into `prw-jira-ticket`. An install or an update removes the old copy and its link; a copy you edited is moved to `~/.claude/skill-backups` instead.

`open-channel` no longer comes with pr-watch: pr-watch carries each finding's thread itself ([My PRs](../using/my-prs/README.md#your-session-and-the-review-a-thread-under-each-finding)).
A copy installed by an older version stays, as yours, until you delete it; updates leave it alone. The first update
without channels closes each channel pr-watch had opened for your PRs, with a last message in it saying why.

Set it up (the setup page's Extras step does the same):

```bash
prw install --skills                           # installs the skills for Claude (a copy you may edit)
prw install --session-list                     # new Claude sessions in a clone of a watched repo list the PRs waiting
prw rules                                      # the permission rules, with this install's real paths
```

### Your copy of the skills

`--skills` puts a copy of each skill in `<state_dir>/skills/`, linked from `~/.claude/skills/`.

- A folder of yours at a plain name (`pr-review`, `write-ticket`, `ticket-workflow`) is never touched, not even with `--force`. `--force` moves only a real folder at a `prw-` name to `~/.claude/skill-backups/` first.
- `prw-chat-widgets` (for chat sessions), `prw-local-work`, `prw-pr-check`, `prw-pr-conflict`, `prw-pr-fix`, `prw-pr-implement` and `prw-session-watch` (the look at a stuck session) are linked in `<state>/session-skills/skills/`, for PR Watch's own sessions only. They have no small skill.
- The first update after the rename moves each earlier copy to its `prw-` name with your edits, and writes the small skill at the plain name when nothing is there.
- The skills edit themselves as they learn, and any Claude session may edit them: those edits stay.
- Each update merges them with the new release, file by file (against the release's copy in
  `<state_dir>/skills-base/`):
  - A file you did not edit takes the release's; one the release did not change stays yours.
  - When both changed, a clean merge is written.
  - An edit the release already took in takes the release's copy, with no Errors line. Yours is kept in
    `<state_dir>/skill-edits/<time>-taken/`.
  - When both changed the same lines, yours stays active and the release's goes next to it as `<file>.new`, named once
    in the Errors panel.
  - Such a clash, or an edited script that no longer parses, goes to the Claude session that made the edit. PR Watch writes the question in a file in `<state_dir>/channels/` and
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
  is the PR's ticket's (the first to hear becomes it;
  [My PRs](../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). Otherwise nothing. pr-watch's own review sessions never hear it.
- Nothing is ever written in a repo. An update takes out the per-repo hooks and backups an older version left in
  `.claude/` (only its own; never a file git tracks), and pr-watch's own copies keep `.claude/` out of git
  (`.git/info/exclude`).

Where a reviewed PR stands, what it went through and what comes next: **Stages** on its card, see [Cards](../using/cards/README.md#stages).

## Background review sessions

With automatic review on, PR Watch starts the review itself: one Claude Code session per PR that needs a pass,
in its own host process, so it survives a dashboard restart and you can open it (**Open terminal**, or `prw attach <id>`).

- Two queues, **PR reviews** (other people's PRs) and **My PRs** (your private reviews), each with its own number
  of workers, passes side by side (`auto_review.at_once.prs` and `.mine`, 1 to 8, default 1; − and + on the Review
  queue's head, or Settings → Reviews). While a queue has a free worker, its smallest PR starts, in the working
  hours, at once: the queue takes its turn once at the end of each check and after a button press, never between checks. A raise on the queue's head asks "Add another PR-review worker?" and says how many reviews would run at the same time; a lower one stops nothing that runs.
- A review runs in `jobs/<id>` and reads code with `prw read code`, at origin/main of `checkouts/.repos/<repo>`.
  `prw read code` and `prw read log` start with the repo's full name, as `gh -R` takes it. `prw read code <repo>
  <pattern> <path>` searches under that path only. `prw read job <repo>
  <job-id> <file>` saves a CI job's log into the review's own scratchpad and prints its line count. A repo
  with its own local folder takes one pass at a time there, as it is; its other PRs wait for it, other repos go on.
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

**Model and effort.** ⚙ Settings → Reviews → **Model per kind of session**: a model and an effort per kind of session (full
review, recheck, your first private review, your private recheck, description-only, conflict, failing-check,
answering your session, planning a ticket, building a ticket, local work, chat, fix).

- Passed to `claude` as `--model` and `--effort`; Default passes none: what Claude Code uses when you open it, the
  model list is Claude Code's `/model` list: Default (recommended), Opus, Fable, Sonnet, Haiku, each with its
  version and line in the open list; the effort's Default says the effort the row's model gets ("Default (Extra
  high)", as Claude Code keeps one per model). Default for every kind, model and effort.
- The kind is decided as the session starts; a reopened session keeps its pass's kind; one reopened to answer
  your session is that kind. Its model shows on its card and in Sessions.
- Sonnet, Haiku or a lower effort uses less of your plan; Opus, Fable or a higher effort finds more in large or tricky PRs.
- Activity's **Models this week**: per kind and model, the passes, new findings a pass (your private reviews), the
  findings a later pass raised on code it had read (missed: a new finding on a file the PR did not change since that
  pass), and the use in units a pass and its share. Units weigh tokens as the plan does, so the
  shares compare; ⚙ Settings → Usage shows them in % of your plan, once you turn the read on.

**Where.** In the repo's local folder (`folder` in ⚙ Settings → Repos & rules).

- Without one, in a clone pr-watch keeps in `<state_dir>/checkouts/`. Your own folders are never touched.
- A review reads code at origin/main of `checkouts/.repos/<repo>` with `prw read code`, so it compares with today's main.
  A file the PR adds is read at the head the pass reviews, even after a push, with `prw read pr <repo> <n> file <path>`, a name it adds is searched with
  `prw read pr <repo> <n> grep <pattern>`; a diff longer than 400 lines is
  read page by page with `prw read pr <repo> <n> diff <line>`.
  Your files and branches are never touched.

**What it runs.** `claude "<prompt>"` in its own session host. The prompt: the `prw-pr-review` skill on
that PR, with the claim and release steps and the session's id.

- **Open terminal** on its card shows the session in the window's Sessions pane: `prw serve` attaches to the session host
  and the pane draws the session's screen, view only. Closing the pane detaches. To type in the session, run `prw attach`.
- Only on the Mac itself (never through the phone's address), with PR Watch's token and its own Origin on every
  request.
- Once its window has closed, the same button reads **Reopen terminal**: sessions are rows in `pr-watch.db`; an ended one
  resumes with `claude --resume <id>` (or anew under its id when Claude Code kept no conversation) in a new host, in its own `jobs/<id>` folder, with the same list and hook. It
  closes `stay_open_minutes` after your last input. Nothing is typed into it: the terminal's top line says how far the
  PR moved since.
- A newer review of the PR closes the older idle session.
- **Export** turns the session's own log (`~/.claude/projects/<folder>/<id>.jsonl`) into one Markdown file in
  `<state_dir>/exports/`, in code: no session, no tokens.
- `prw attach <id>` in a terminal opens it too (**Open terminal**'s hover has the command).

**What it may do without asking.** `permissions.allow` in the launch's `--settings`, a fixed list:

- The skill; reading files (Read, Grep, Glob); `gh`; `git`.
- Never a page in your browser. `gh browse`, and `--web` (`-w`, also bundled as in `-cw`) of gh's PR, run, repo and
  issue reads, stay refused (`--disallowedTools`), also in a reopened session. `gh run list -w` runs: there it picks a
  workflow. Any other way to ask gh for a page opens nothing: each review and pass runs with `GH_BROWSER=true`, a
  command that does nothing.
- pr-watch's own words (`prw review` (its steps, the lock's questions included), `prw read refs`, `prw libfile`: a file of a library the repo
  pins, in a package cache: Maven's or Gradle's jars, this checkout's `node_modules` or `.venv`, Go's, Cargo's or NuGet's
  cache; `--find <name>` lists the package folders whose name holds it, `--grep <text> [--include <glob>]` the files that hold it), `prw report` (only that one of its commands: a PR Watch problem the review
  notices) and the skills' words (also written `~/.claude/skills/...`).
- Writing only in `tickets_dir` (the review record) and its own folder in `<state_dir>/background/`; `rm` only in that
  folder.
- While the skill runs, its own list (`allowed-tools` in the `prw-pr-review` skill) counts too, and so do the allow
  rules in your own `~/.claude/settings.json`.
- Anything else is refused (`--permission-mode dontAsk`): nothing waits for an answer while nobody watches.
- A compound command (`;`, `&&`, `$(...)`, `VAR=value` in front) never matches the list. So the prompt and the skill
  say one plain command per call, and the GraphQL steps are pr-watch commands (`prw review hide`, `resolve`,
  `threads`, `edit`).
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
  again with its memory. The card shows no ended text.
  Other people's PRs keep their 30 min: you may want to ask a pass ready for your approval why.
- Each end is a line in actions.log with its why: "closed: nothing to answer", "closed: idle too long",
  "closed from the dashboard" (End session), "its Claude Code ended".

**Stop and End session** on its card (**Reviewing now**: **Stop** in the card's bar, **Open terminal** in its **⋯** menu):

- **Stop** ends the pass now, releases its claim and takes its reviewing lock off the PR (dismissed and folded away),
  so the PR is not left blocked. A session that claimed the PR since keeps its lock. Your approval at the head from
  before the pass counts again: the lock had taken it out of the count, so it is posted again.
- A stopped pass is not tried again by itself: its next event, or **Review now**, starts a new pass.
- **End session** ends a finished review's session early (also in its terminal); nothing changes on GitHub. While a
  recheck you asked for in that window runs, the card shows **Stop** in its place; the recheck also ends when the
  window closes after its time open for questions.
- `prw review-stop <repo> <pr>` does the same.
- Each start, finish, stop and failure is a line in **Recent** and the actions log.
- Each session's start and end, with why it ended, is a row in `pr-watch.db`: the
  dashboard's [Sessions](../using/activity/README.md#sessions), with any rogue session each check finds.

**Review now is a full review** , on every card no review runs on or waits for, others' PRs and
yours, also at a head reviewed before with nothing new since. On others' PRs PR Watch claims the PR and posts the lock
before starting the session (with `--full`, printing `pass: a full review` in the opening prompt) in place of `since:` or `after the update:`: the pass reads
the whole PR and its ticket as a first review, and the skill's rules for earlier comments stay (a resolved thread is
never raised again, old comments are kept honest). Before it starts, the start step asks only that the PR is still
open and one to review. The passes that start by themselves stay rechecks. Go first only moves a pass ahead.

**Cost.** Each pass uses your Claude usage like a session you open; a session waiting for questions uses none. The
limits below (hours, size, per day) and the switch keep it in check.

### What background sessions need

Claude Code and the `prw-pr-review` skill. No tmux: each session runs in its own host.

- The setup's Before you start step has an **Install Claude Code** button when it is missing.
- **Review in the background** off in ⚙ Settings (`auto_review.background: false`), or one of the two missing,
  brings back [the session you open yourself](#a-session-you-open-without-background-sessions).

When a pass cannot start:

- Claude Code must be signed in (press **Sign in** in Settings › AI provider or **Sign in…** in Health, or run `claude auth login`). Else no pass starts: the PRs wait in the queue
  and are tried again at each check, one notification says why, and the header says **Background reviews not
  starting** until one starts.
- A login check that does not answer in 20 s is not "not logged
  in": it says **claude did not answer in time**, with no login fix, and the PRs are tried again at each check. A
  good answer is kept 10 min, so the starts after it do not wait for the check again.
- A repo whose folder, clone or fetch fails holds back only its own PRs.
- A PR whose own start fails holds back only itself: the next PR starts in the same
  check, and it is tried again at each check. After 10 minutes queued it is one record in Errors. When a second PR fails the same way in
  that check, the cause is not the PR: no pass starts until the next check, as when Claude Code is logged out.
- The first session in a new folder may ask whether you trust the folder. A pass with no claim 3 min after its start
  says **May be waiting for your answer** on its card and in a notification: open it (**Open terminal**, or `prw attach <id>`) and answer, or **Stop** it.
- Each of these failures, a pass stopped at its time limit and a session that died are in **Errors** too, with what
  to do. Each is marked recovered once that works again (the tool is there, a PR starts, a pass of that repo
  finishes).

### Private reviews of your own PRs

The **My PRs** tab runs a background pass on a PR of yours in private mode (the prw-pr-review skill's "Private mode";
the review pass). It takes the same limits as the other passes and counts toward the daily limit. It goes in a
queue of its own, **My PRs**, with its own workers (`auto_review.at_once.mine`, 1 to 8, default 1): yours never
makes theirs wait, and theirs never make yours wait.

- Among yours, Review now (or Go first) first, then the ones in the queue for 15 min or more (oldest first), then
  smallest first. One that runs is never stopped.
- With every slot of yours busy, the card says its place: **Queued · 2nd · 2 workers, both busy**.

- Its session gets a list of its own: the skill, reading files, `gh pr view`, `diff`, `checks` and `list`, `gh run
  view` and `list`, git's reading commands (`git grep` is not one: its `-O` runs a command), `prw review self-start` and
  `self-end`, `prw report` (only that command), and writing only in its `jobs/<session>/` folder. No claim, no lock, no comment, no approval:
  nothing reaches GitHub.
- It writes its findings to `jobs/<session>/findings.json`; `self-end` reads them into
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
  review : it reads the new title and description against the review it has, checks the claims
  they make (the tests and commits they name, the ticket's acceptance criteria they say are met), marks the earlier
  findings about them fixed or still open, and may add findings about the text only. The code's findings stay as they
  are. It waits and counts as one event, as a push does; actions.log says "short pass on the title and description
  queued". A push before it starts makes it a full review; a push after it started makes `self-start` refuse it
  and queue the full review in its place. Someone else's PR gets none: an edit of its text alone is no news.
- After the first private review, a pass is a recheck, as on others' PRs : its prompt starts
  `self-start` with `--recheck`, which prints `pass: a recheck since <head>` and the range (`git diff old..new`, or
  `git range-diff origin/<base> old new` after a rebase). The pass reads the range and the code it calls and that
  calls it, checks each earlier finding, raises a new one elsewhere only for a real defect, and never raises again one
  marked Done or Not relevant. `self-start` says
  "recheck since <head>" whenever the head differs from the last one read. A full review again: **Review now** (an
  asked entry, also at a head reviewed: its findings marked Done or Not relevant stay settled).
  When a mark took the reviewed head away (the ticket or a reference repo changed) the PR was reviewed here,
  `self-start` prints `pass: a full review again`, never the first, and lists the earlier findings: the pass checks each one.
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
(`git merge-tree`, `crates/features/rebase/`): no Claude, no usage, nothing checked out, never your folder. A PR in conflict
is one event (*"conflicts with main after #12 merged: app.js"*) and, with **Suggest conflict fixes** (Settings › Automation)
on, one short pass in its queue (PR reviews; none for your own PRs, whose conflict gets a conflict session), after the full reviews there:

- Its session may run only `prw review conflict-start` (per file: the PR's change, main's change since the PR's
  base, the merge's conflict hunks) and `conflict-end`, and read; it writes one file in its own folder.
- `conflict-end` posts it as ONE PR comment, per file what each side changed and a suggested resolution, the
  earlier one deleted; on your own PR it keeps it for the My PRs card, nothing on GitHub. No lock, approval, change
  request or triage note.
- Once per (PR head, set of conflicting files). The comment is deleted by the check when the conflict is gone. The
  first look at a repo only notes what conflicts; a pass comes when main or the PR moves.

### Failing-check passes: what failed, why, a suggested fix

The cards' read already knows each PR's failing required checks. A check failing at
a PR's head is one event (*"test failed"*) and, with **Look into failing checks** on (Settings › Automation), one short pass in its queue,
after the full reviews there, once per (head, check). Only a check GitHub requires gets a pass.
One it does not require, such as a PR size labeler, blocks no merge: its event says *"no failing-check pass (not
required)"*, and it gets no fold on GitHub.

- `prw review checks-start` checks out the PR's head in pr-watch's own clone (never your folder) and prints, per
  check, read in code: its attempts on this commit and the workflow's other runs there, its failed log's error lines
  and end, main's last runs of the same workflow and its artifacts. The session reads the failing test and the code it
  runs, and may run git's reading commands (`git log`, `git show`, `git diff`) in its folder, without `-C`; git's
  options that write a file or run a command, and gh's `--web`, stay refused. These two are its only check words:
  `checks-start` and `checks-end`.
- It writes per check a verdict (the PR, slower since a commit, flaky or infra, and what to do) and what failed, why
  and a suggested fix. It never suggests moving a failing test out of the required job, and never suggests
  splitting the PR. `checks-end` puts them on GitHub as one PR comment, **Failing checks at <sha>**, with a fold per
  check, `❌ test (required) — the verdict` its line and the rest inside. It prints the comment as posted, so the
  session checks its words without reading the PR. No failing-check pass runs on your own PR.
- A check that turns green leaves the comment; the comment is deleted when none is left. A
  push starts over at the new head. No lock, approval or change request. The first look at a repo only notes what
  fails.

## A session you open *(without background sessions)*

A session you open follows no monitor: trouble shows in Errors and Health.

- `prw review end-pass` marks the PR seen at the head it reviewed.
- The dashboard shows a running review on its card (step, progress bar, what it waits for) and turns it red when the
  lock has not moved for 10 minutes.
- The card of a running review shows who claimed it.

**A pass does its bookkeeping in two calls**, so it spends fewer model turns on it:

- On others' PRs, PR Watch runs `start-pass` itself before starting the session: it claims the PR, posts the reviewing
  lock at step 2 (Lock done, Ticket working) and passes `head:`, `base:`, `author:`, `lock:` and the rest in the opening
  prompt. Calling `prw review start-pass <repo> <pr>` again for the same session and head is idempotent. Its ticket comes
  from a Jira key in the branch, title or description (the Jira
  team's own key first). A PR that names none never shows "reading the ticket": its Ticket step is skipped from the
  first status on: grey in the lock's stepper, with why in its item ("Ticket · skipped (no ticket).") and on its line
  ("· Ticket skipped (no ticket)"), **no ticket** on the card, and the review reads the PR against its description.
  A pass for news also prints `since:` (the last pass's head and time) and one `new:` line per new word with its link
  (at most 10, then `and N more`), a thread someone else resolved included, whoever opened it; after a teammate's rebase it prints an `after the rebase:` line from `git range-diff`.
- `prw review end-pass <repo> <pr> --head <sha> --verdict approve|request|comment|none` (or `--no-mark`, with no verdict)
  `[--note <file>] [--conflicts <file,file>]` pushes the finished status, takes the lock off, posts the verdict and the triage note, marks the head and releases
  the claim. A verdict the PR's settings forbid (below) is refused with exit 1, and nothing is done.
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
  (auto approve) or says "ready for approval" (manual approve). `end-pass` refuses `--verdict request` (exit 1,
  nothing done) when the note's first line says so, no thread of the reviewer's is open and the PR is into the
  repo's default branch (a stacked PR is never approved). Your own PRs: unchanged.
- A step of `end-pass` that fails is one record in the Errors panel, with the PR's link and what to do. A lock it
  could not take off is critical: the next check tries once more. A failed approval leaves the card
  under Ready for your approval, with Approve.
- A second session is refused (exit 2, with the holder) and skips the event.
- A claim expires after 3 hours. `prw review release <repo> <pr>` drops it on a stop before the lock
  (only its holder can).

**The lock on GitHub** opens with one line of plain words, never a heading or a quote (GitHub greys a quote's text),
then the stepper across: six bars, one per step, each with its name under it, green when done, blue now, amber while
it waits for someone, grey to come or skipped. It is inline math, which GitHub Enterprise draws (it strips SVG; its
math refuses some macros, such as `\phantom`, so the lock uses none of them). Last, a fold, **How this review
works**, open while the review runs (and when nothing was checked), closed once a checked list is open above it, with the six steps as a numbered list: the step's name and what it does. A skipped step says why. Ticket
adds two lines under its item: what it reads, and the reference repos at their commits (or why one was not fetched). A folder with no git says "docs" and the short hash of its files.

- While it runs: "**Reviewing** · step 3 of 6 · reading the code, 9 of 19 files · 4 min", a skipped step adding
  "· Ticket skipped (no ticket)", what it waits for under it, then one closed fold, **What the review is checking** ·
  "3 questions so far": the questions it asks of this PR, the first one it has not answered yet marked "· checking now". "Updated 09:02 UTC" at the end.

**The finished lock** stays on the PR, dismissed so it holds nothing.

- One line, "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC (12:06 GMT+3)": the commit it reviewed, its open
  comments ("nothing to fix" with none), "· 1 step skipped" when one was. The stepper under it, then one open fold,
  **What the review checked** · "7 questions, 16 files, its limits", then the closed list. The session writes it with `prw review ask`.
  Inside: **Checked on purpose** (each question with its source, ✅ or ❌ and one line of what decided it; a ❌ links
  its comment), **Searched broadly** (the files and lines it read for anything else, and what that found), **Not
  checked** (what it left out, one line each). A pass
  that wrote no questions shows no fold. The list of its actions is not on the PR: the card keeps it.
- The release folds away (GitHub's Hide → Outdated) your older finished locks on that PR, so only the latest pass's
  stays shown, and a stopped pass's lock, while `gh` posts as `me`.

**The same on the card.** The status loop writes each step's count and the rows of What it did into
`<status>.steps.json` as they change, and `--final` the finished steps with every row and its kind (also with no
lock: `-`); the reviewing card reads them there, never from GitHub, and the finished
card's What it did panel shows every row, with when the pass ran from its session's record. A private review has no lock: `self-start` writes its status
file and starts the loop with `-` (Lock, Comments and Verdict skipped), its session rewrites the file at each step,
and `self-end` keeps the finished steps.

## Automatic review: on, off, or limited

Not everyone has a large usage plan. So you decide how much the coding agent does by itself:

| Setting | Effect |
|---|---|
| **Auto review** switch on the Repos heading | Off: every event only notifies you. Zero usage |
| **Auto review** switch per repo | The same, for one repo |
| Working hours, in the picker's **1m between checks** menu | Outside them, no review starts; it waits for the morning |
| Auto review up to *N* lines (`auto_review.max_lines`) | Bigger PRs get no review, and Review now refuses them |
| Auto reviews per day (`auto_review.max_per_day`) | After *N* starts in a day, the rest wait until midnight and Review now is refused |

- **The switch off**: no session starts or is woken. A background pass already running finishes; **Stop** on its card
  ends it. The session hook tells a session not to follow events at all.
- **A switch on** (Automatic review, a repo's Auto review, or My PRs' Auto review: its switch on the page, in the
  menu-bar panel or on the phone; not a Save in Settings) starts a check at once, as Check now does: what it finds
  is queued now, not at the next check; one running checks again right after it. In Manual only Check now checks.
  Reviewing now shows where a review is in four sections: Get ready (Next check, Queue, Get code), Read (Lock, Ticket,
  Code), Find (Find, Comments) and Finish (Verdict, Result). A My PRs row shows them while its review runs. After a review, its result joins the line under the row while automatic review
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
| **Comments only** (default) | The review holds the merge while it runs (its lock, with its progress), then leaves only comments and a closing comment that is its triage (the head, and "Nothing outstanding." when no thread is open and the note lists nothing open): never an approval or a change request. Its lock's "Reviewed" line says "Comments only: no approval" |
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
- **Already there**: a finding whose defect is on main without the PR (`"existing": true`) is tagged so on the card and
  starts its comment with "Already there: ". It holds no approval and no Ready to merge; `end-pass --verdict request` is
  refused when every open finding of yours is one. A defect the PR makes reachable or worse is not one, even on a line
  the PR did not change. A private review ends with "N open, M already there".
- `start-pass` prints the PR's level and the verdicts it allows, and locks a Comments-only PR like any other;
  `end-pass` takes the lock off and refuses an approval or a change request the settings forbid, so a slip of the
  model posts nothing.
- A card's pill (**Comments only**) says which rule decided it on hover ("api · Other team → Comments only").
- Team presets carry groups and rules; applying one adds them and never removes yours.

## Permission rules

If you do want a session to run the installer, the rules go in `permissions.allow` in `~/.claude/settings.json`:
`launchctl`, `plutil`, this install's plist, `prw install` and `prw`.

- **Add them for me** in ⚙ Settings → Permission rules puts them there: each rule once, the rest of the file as it
  was, the old file kept in `<state_dir>/backups/`.
- A file that is not valid JSON is left alone; the page and **Errors** say why.
- Or copy the ones `prw rules` prints.
