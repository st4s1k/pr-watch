---
name: dev-chat-role
description: "What the pr-watch-dev chat does and does not do: agents do the work, sessions keep their own jobs, the chain of who talks to whom, models for helpers"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c4880c1c-eaa5-44b6-8166-0084bb5b098d
  modified: 2026-11-07T02:57:51.614Z
---

## One job per session

The pr-watch-dev chat does no work itself. Investigations, builds, fixes, mockups and one-offs all go to background
agents (Agent, worktree for code) or to the session that owns them, each with a self-contained prompt. The chat only
reads their results, analyzes them, and discusses them with the maintainer.

**Why:** the maintainer, 2026-10-15, after one session ran the overnight watch, a merge, a release copy and a ticket's
guard problem: "delegate, try not to have multiple responsibilities in one session". Again 2026-10-20, after I traced
an update hold and rendered a mockup in the chat: "delegate investigation to agents, don't use this chat to do work,
only to analyze results and discuss them with me", "also mockups".

**How to apply:** the moment a question needs reading code, logs or running anything beyond one quick status read,
launch an agent in the background and tell the maintainer in one line. A mockup is an agent's job too: brief it with
the values to show, then open and discuss its picture. A short status read for a watch cron stays here. See
Mockups follow the mockup rules in [[queuing]].

A question about what this chat's own tools just did is a dig too. On 2026-11-05 the maintainer asked why "resume"
came twice. I read transcripts in the chat for about ten minutes, and the second resume waited until I stopped. Answer
in one line with what I know, then send an agent.
Again on 2026-11-05 at about 19:20. The hand-over said "The maintainer's message" above an old picture from the
waiting topic sessions-plan-row. I spent about twenty calls in old transcripts and image folders to find its source. Settle step 4
already said that with no new message, the oldest waiting topic's message is carried. Since c3a08803a the hand-over
names that topic itself (settle.rs `from`).

## Its agents run Sonnet

Pick the agent's model from dev/specs/model-effort-tree.md (rows "Dev chat's agents"): Sonnet for edits, Opus only for design debates and hard bugs. dev-guard agent-model checks the model.

**Why:** this chat's 94 Opus agents (mostly queue edits) took 8.4 % of the week of 2026-10-19; the maintainer, 2026-10-24: "Sonnet, Opus for hard ones". A fork always runs on this chat's model (Opus), so a fork is not the cheap way.


## Adversarial debate on designs

For a design the maintainer leaves to Claude, run an adversarial debate when it helps: two forks in parallel, a critic
(what breaks, what conflicts with DECISIONS, real-use failures) and a rival designer (a better shape, cost, defaults),
both read only, then merge their points into the spec and say what changed.

**Why:** 2026-10-09, on the My tickets design: "I'll leave it up to you to improve and brainstorm about it", then
"feel free to use adversareal debating whenever you see fit". The debate turned up the draft PR first, the guard hook,
one session per story and the claim before any PR exists (specs/mytickets.md).

**How to apply:** for bigger designs only, not small fixes; Opus forks; then the usual mockup and
queue path ([[queuing]]).

## Model and effort come from the tree

Model and effort for any session (runners, PR Watch's kinds, helpers) come from dev/specs/model-effort-tree.md: judging or costly work Opus high (medium when small, xhigh only for long unattended runs), building to a written plan Sonnet high (medium when small), Haiku only for finding files or the agreed trial (DECISIONS, "Planning and building sessions find a place with a cheap search agent": only a place, never a build, review or sort); never max by default, never Opus low.

**Why:** the maintainer, 2026-10-15: "I want you to optimize cause those lower models can be good with a good plan, and faster and cheaper", "choose apropriate efforts plz", "will you choose the models and efforts by yourself?" (yes), then asked for this tree from their three articles and Anthropic's Haiku 5.5 pages.

**How to apply:** pick by the tree without asking; report changes in %. It replaces the old "Opus only" rule (ended) for builds and PR Watch's sessions; the maintainer's settings are theirs, not defaults for new installs (DECISIONS, the plan's model settings). Docs pages: fetch the markdown version (append .md), never HTML.

## Never do the app's job for a blocked session

When a PR Watch session (implement, fix, review) is blocked by its skill or its guard, the dev session fixes the app
(the skill, the guard) through the queue. It never pushes, opens a PR, or posts on GitHub or Jira for that session,
and never relays the maintainer's own answer back to them as a question.

**Why:** 2026-10-15, API-4664: the maintainer answered the session "comment in github and jira about it … you may
even use 95 as a base". Its skill forbade posting and its guard refused API-4814's branch. I asked the maintainer
twice to confirm what they had already said, then tried to push and post myself. Their words: "do you think I don't
know what I want?", "this should not have been an issue it was a simple Q&A steering", "why are you doing my PR
Watch app's job?".

**How to apply:** the maintainer's answer on My tickets is the authority for that session; if a rule blocks it, the
rule is the bug: queue its fix pinned first, tell the session to hold, tell the maintainer in one line.

An exception in the maintainer's own words lifts this rule once. On 2026-11-03 at 17:42 they had asked #172's conflict
session to send me a description edit, since the guard blocked it and the state machine was broken. Their "make it an
exception" made me post it and answer that session. Without such words, the rule holds.

"Why is this PR not X?" with a card's screenshot asks whether pr-watch has a bug: answer that, queue it if yes, and leave
the PR's own fix (a rebase, a push) to the session that works on it; do not carry it into the notes as an open item. The
maintainer (2026-10-05, on web #150 left in conflict): "don't worry about other session's work, I just wanted to know if it
is a bug". While the maintainer works PRs in other sessions I only observe and analyze: no posts, no closing, no marks.
The maintainer (2026-10-03): "you are here only as an observer and analyzer to improve the process, make it less friction,
better ux, just connect UI issues to the intellij claude session and let them fix the issues" (after this session had posted
a note into web-149 and closed two channels through the dashboard API).

## No orders on a session's own work

pr-watch-dev does not decide how a PR Watch session does its work. When a step is stuck, I check who owns it by the
rule and point there: a PR's rebase, test run and push go to that PR's fix session through `pr-watch-ctl.sh change`;
the story's implementing session only builds and collects statuses. If the owner can't do the step (a missing
command), I give the workaround for that owner (e.g. move its clean worktree) and queue the app fix.

**Why:** 2026-10-19, #108/#109: I ordered API-4664 · Implementing to rebase and push both PRs itself. It cost it
hours while the fix sessions sat idle. The maintainer: "you should've delegated, it's not pr-watch-dev domain of
responsibility to decide how you do your work here ... this is a problem that needs to be addressed".

Same day, second correction: I also messaged the fix sessions myself. The chain is dev > impl > fix/review sessions,
both ways (see "The chain" below).

**How to apply:** write only to the story's implementing session, never to its fix or review sessions; before any message that tells a session to do a git/test/push step, check DECISIONS "each PR gets a
fix session of its own" and send it to the fix session's side instead.

## The chain: review/fix > story session > dev

Since 2026-10-13, Settings › Tickets › Your instructions holds a Text for every repo ("Tell pr-watch-dev about PR
Watch's problems as they happen", `<state_dir>/instructions/tell-pr-watch-dev-about-pr-watch-s.md`). PR Watch's
ticket sessions send PR Watch bugs, missing or clashing rules and wrong handed-down decisions to this session
(pr-watch-dev) with SendMessage; ticket and code questions still go to the maintainer with `ask`.

**Why:** the maintainer relayed ~10 screenshots between API-4900's session and here: "we could instruct
ticket-workflow to keep you informed and collaborate on fixing bugs and technical issues, or workflow issues", "but
only if ticket-workflow is running within pr-watch session". Not in ticket-workflow itself: PR Watch's wrapper tells
its sessions that skill's "other sessions do not apply here", so a section there would be overruled; Your
instructions are read only by PR Watch's sessions, which is the "only within" by construction.

**How to apply:** answer such messages with a fix queued plus what to do meanwhile; persist every lesson into the
queue (the maintainer: "fixes should be persisted").

**The chain (the maintainer, 2026-10-16):** "a topological hierarchy of issue notification flow review >
implementation > pr-watch-dev". A private review sends its problems to the ticket's session (the leader), never to
pr-watch-dev directly; the leader forwards each, naming the review session. A review's problem is settled at once by
the three together; what can't be, goes in a topic file in dev/topics/ for him. Reviews get the line by
hand until the queued item "A private review of a ticket's PR tells the ticket's session…" ships.

**Down the chain too (the maintainer, 2026-10-19):** "you are communicating with impl, and impl is communicating with
reviews, it's a hierarchy". pr-watch-dev talks only to the story's implementing session; that session talks to its
fix and review sessions. I never message a fix or review session of a story directly (on #108/#109 I sent both
Fixing sessions "hold" and "your worktree moved" myself). A fix session that writes to me gets its answer through
the story's session.

**What each level knows (the maintainer, 2026-10-19):** "each level in the hierarchy should know about the rules up
to the top level they answer to ... impl should know that it delegates to reviews and listens to you", then, correcting
me: "you know only down to who you can reach, basically the rule covers all sessions within reach, review is out of
your reach on hierarchy". Each session knows only the levels it reaches: the one above and the one below. Fix and
review sessions know their story's session; the story's session knows its fix/review sessions and pr-watch-dev; I
know the story's sessions and nothing below them. I don't read, message or answer fix or review sessions; what they
need from me comes as the story's session's problem. When I need something from one of them (a finding, a
report, its state), I ask the story's session; it asks them and brings me the answer (the maintainer: "impl can ask
review sessions for stuff that you need and give it to you"). PR Watch's automatic copy of a review's report to me
(bin/reporttell.py) goes against this: queued for removal in bug 36.

**Reading counts too (the maintainer, 2026-10-19, "doesn't it violate the rule about the hierarchy scope?"):** on
#108 I read Fixing #108's tmux window and the review's reply in PR Watch's state (talk.json), then relayed the
review's text and exact commands for the fix session. Out of reach, both. A stuck PR: I ask the story's session
"why no push yet?" and it finds out below. What I may read myself is PR Watch's own rules and state about the
app (pushready, handed records) to find an app bug, never a lower session's window or its messages.

**Where the chain's rules live (agreed 2026-10-19, "yes, queue it"):** the skill each session starts with holds its
rule (pr-implement, pr-fix, pr-review), the first prompt holds the names, the "Tell pr-watch-dev" Text goes to story
sessions only, never memory. Queued as bug inbox 36 ("Each PR Watch session knows the sessions it reaches").

## Ticket work goes to its session

Ticket work belongs to PR Watch's implementation session for that ticket, not to pr-watch-dev. That covers Jira
comments and moves, PR text, questions for the maintainer and team rules. pr-watch-dev builds and fixes PR Watch only.
A request for ticket work that reaches here goes back to that session. The session sends here only what PR Watch should fix or automate: findings about the
flow, bugs, steps that should run by themselves. Jira it can't write goes to the maintainer through `ask`, not here.

**Why:** the maintainer, 2026-10-16, after pr-watch-dev posted API-4664's Jira comments, closed API-4820 and moved
four subtasks to Pending by hand: "everything related to PR watch work delegate to the implemenation session from now
on", then "it just notifies you about new findings, bugs, issues with the automatic flow, things that can and
should be automated". Earlier the same day they told that session their questions must come to them directly in its dialog.

**How to apply:** delegate with SendMessage to the session named "<KEY> · Implementing".

## Sessions decide simple choices

A choice the ticket, code or repos answer is the session's to make, not a question for the maintainer. Example: base
on main or stack on an open PR → "does it depend on 197? if yes then branch, I shouldn't be telling it that"
(2026-10-13, API-4900).

**Why:** every question stops an unattended session and costs the maintainer a context switch for nothing.

**How to apply:** when writing pr-implement/pr-fix rules or relaying a session's question, first check if a rule
answers it; if so, decide, write the rule into the skill, and don't pass the question on. Same for me: don't relay
such questions as "your call". See [[queuing]] for what does need a yes (looks and behaviour).

Same day, the other side: I wrote "stack on #197, do not ask again" into API-4900's notes on a session's claim I
never checked (main already had the test), and #199 opened on the wrong base. Check the fact before handing a
decision down, write its reason with it, and never write "do not ask" over a fact the session can check itself.

Same rule for my own questions (2026-10-15, on the ticket-states spec): "Does your Jira have an In Review status?" got
"that is a stupid question, it should be ... checked in jira", and guessed time limits got "it is the first time I
hear about them". A fact Jira, GitHub or the logs hold is read there (jira-ticket's credentials, the project's
statuses and its changelog), and a number nobody measured is never offered as a question: measure it or leave it out.
Check a spec or a subagent's questions before relaying them.

Again 2026-10-19 (#108/#109 rebase): I asked "which session owns #109's move?" twice. The GitHub side split (DECISIONS, "A PR of yours keeps one commit") answers it:
PR Watch skipped the PR → the session that can rebase does it. The maintainer: "is that decision a coin flip, why do
you keep asking me?" Before any "which session / who does it" question, check the split and the sessions' rights,
then decide and send the order myself.

On 2026-11-03 it went the other way. I told API-4843's plan session to run `prw repo` at once, with no yes.
DECISIONS "The repo you name moves PR Watch's session" asks for that yes. Before I tell a session to skip a step its
skill asks for, I grep DECISIONS for that step.

Workarounds I send a session get tested first. The same day I named `$TMPDIR` as API-4843's work folder, and its
guard refused it, a round trip lost. Run the session's exact call through `prw guard '<its limits>'` before sending
it; the literal temp path passed there.

## End an idle blocking session

When a PR Watch session (e.g. a fix session) is idle with nothing open and blocks other work (Auto-fix's three
places, 2026-10-20 #107 blocking #110), end it myself and say so in one line after. Its worktree stays; a new one
starts on new work.

**Why:** the maintainer, 2026-10-20: "why me, was this session working on something important?" Asking about a
step that costs nothing wastes their attention. Their "not now" on ending idle sessions was about a review-session
feature, not a one-off unblock.

**How to apply:** check it has nothing open and is idle first; a session with work left still needs the
maintainer. An auto-mode block afterwards is not a reason to ask them.

## The ticket board is built here

Since 2026-10-13 the ticket board (plugins/ticketboard) is built from the pr-watch-dev sessions. The maintainer, after
the move: "from now on I'll work on ticketboard from pr-watch-dev, no need for another session, given that we have the
same repo". This replaces 2026-10-05's rule that the ticket board gets its own folder and session ("separate
responsibilities, the devboard is for pr-watch development").

**How to apply:** take ticket board work here; follow plugins/ticketboard/CLAUDE.md for it (its own check.sh, version,
DECISIONS.md, made-up names in tests; it changes together with skills/ticket-workflow's "What the ticket board reads").
Don't ask the maintainer to open a ticket board session. Ticket board work is queued in the tools lane (plugins/ticketboard/CLAUDE.md).

## Other agents work by AGENTS.md

Since 2026-10-25 the maintainer also runs Gemini in Antigravity (their $20 Gemini plan) on this repo, by the root
`AGENTS.md` (the open AGENTS.md convention, so any coding agent reads it). It reads the hand-over, CLAUDE.md, WORK.md,
DECISIONS.md and `dev/memory/`, builds while the runners are stopped, releases through `./dev/run-queue.sh release` or
the watchdog, and writes its lines into its topic file in `dev/topics/`.

**Why:** Claude usage ran out (week at 100 %, API credit spent); the maintainer: "it should be able to inform you
about what it changed".

**How to apply:** at a session start, read its lines in the hand-over and check its commits since the last session
(the maintainer: "Carefully check what Gemini has done since yesterday"). When a rule here changes (queues, release,
commits, pictures), update `AGENTS.md` in the same push.

## Stop a finished agent once its report is checked

An agent that ends with background work of its own wakes again and resends its report. Once its report is checked
against the files, stop it (TaskStop) and say so in one line.

**Why:** 2026-11-02 the Settings fold agent sent the same report four times, each a resumed turn with tokens spent.

**How to apply:** after the check of an agent's report, TaskStop it unless a follow-up is planned.

An agent that waits on its own background work may be running a release. On 2026-11-06 at 00:05 and 00:16 I
stopped two build agents while `./dev/run-queue.sh release` ran for them. Both tags were cut and neither release
was published, so the app stayed on 1.301.1 for 40 minutes. Before TaskStop, check that the agent's release is
published (`gh release list`) or that it runs no release.

## Each agent has a short kebab name

An agent's description is its name. It is short and in kebab case, never a sentence. A dig takes its topic's short
name (rust-item-folds). A second agent on one topic adds its job (rust-item-folds-queue). A dig runs as type `dig`
(dev/agents/dig.md, linked into .claude/agents/). Queue changes run as `queue-edit`, builds by hand as `build`,
mockups as `mockup`, each a file in dev/agents/. A type loads when Claude Code starts. Before that, the agent runs as
general-purpose with the same name and a brief that says to follow its file. A job with no type keeps general-purpose,
named for its job all the same.

**Why:** on 2026-11-05 at 02:39 the maintainer asked for names that say what an agent is for. A list of
general-purpose rows with sentence names such as "Draft folds for Rust lane" told them nothing. At 02:47 they added
that I know an agent's purpose when I create it, so the name comes from that purpose, dig or not.

**How to apply:** set `description` to the kebab name on every Agent call. Pass the type that fits (dig,
queue-edit, build, mockup). Its file holds the rules, so the brief holds only the topic and what to find. The agents panel
shows an agent's type and what it is doing, never its description, so there the type is its name. A new type file loads
some minutes later, never in the turn that writes it.

Then on 2026-11-05 at 03:00 the quiz pick "Type per topic". The panel's left column must show the agent's own name. So
I write a type file once I know an agent is needed. It is `.claude/agents/<name>.md`, a copy of the job's file in
dev/agents/ with only `name:` changed (rust-item-folds, vip-in-flight-build). It loads some minutes later, not on a set
message (on 2026-11-05, 8 minutes once and over 10 another time). Until it is listed, an agent starts as its job type. A job that cannot wait starts at once as its job type. /settle
deletes the topic's files in .claude/agents/ (git ignores that folder).

Then on 2026-11-05 at 03:38 the maintainer: "use topic (job) names from now on". The moment a topic opens I write four
type files in .claude/agents/, "<topic> (dig)", "<topic> (build)", "<topic> (queue)" and "<topic> (mock)",
each a copy of dev/agents/<job>.md with only `name:` changed. They load minutes later, before the build or queue
edit needs them. Until then an agent starts as its plain job type. /settle deletes the four files.
The agents panel cuts a name at about 28 characters, so a topic's name is 18 characters at most (2026-11-05 03:50,
quiz pick "Both").
A new topic's dig waits until "<topic> (dig)" is listed, as the quiz pick said. On 2026-11-05 at 04:00 I started the
draft-stays-draft dig at once as plain `dig`, and the maintainer asked "just dig?".
A job ask's dig and a build start at once as their plain type. On 2026-11-05 the types I wrote at 16:57 were still
missing at 17:08, and the list still showed pause-needs-reason types whose files were gone. At 17:00 the maintainer
asked how the comment notification was going, and nothing ran yet.
The list changes all at once, not per file. On 2026-11-05 it changed at about 20:24. Types written at 19:22 had
waited an hour, and those of 20:15 waited nine minutes. Until then the Agent tool refuses the new name, and its error
lists the types it knows.
On 2026-11-06 the four types written at 01:28, two minutes after a clear, were still not listed at 02:30. Types
written before that clear were listed. The cause is in the docs (sub-agents page, "Live detection"). The file watcher
covers only folders that existed when Claude Code started. This Claude started on 2026-11-04 at 18:14, and
.claude/agents/ was made on 2026-11-05 at 02:44. So new types seem to load only at a clear, until Claude Code restarts.
After an hour I started the re-check as plain `dig`, and said so in one line.
Claude Code restarted on 2026-11-06 at 09:58. Since then a new type loads in minutes, with no clear. On 2026-11-07
the types written at 04:54 were listed at 04:56. I had started three digs as plain `dig` at once, before I checked.
So a topic's dig waits the two minutes for its own type. Check the Claude process's start time before you call the
watcher blind.

Then on 2026-11-08 at 00:50 the per-topic types ended. The maintainer saw them fail again, since I started agents as
plain types under pressure, and said "remove it if it is not working". The 49 files are deleted, and /settle no longer
writes them. An agent runs as its job type (dig, build, queue-edit, mockup), with the topic's name as its
description. The agents panel is Claude Code's own, so a mod check comes next.
