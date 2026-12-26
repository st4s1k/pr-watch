---
name: talking-to-the-maintainer
description: "How to talk to the maintainer: debate then quiz, picks w/ reason + downside, every question tagged + answered, claims checked, pictures opened, files as links, no assumed balances, away mode decides alone, STE for replies, shorthand for sessions"
metadata:
  node_type: memory
  type: feedback
---

## Debate, then a quiz

Dialogue, not yes. Why: 2026-10-27 a decision = result of an honest debate; convince them first, without confusing; agreeing by reflex helps nobody.
- Debate 1 point at a time: claim, argument, cost, then ask. Lead w/ disagreement + my pick. Simpler version first. Challenge my own earlier picks.
- Every pick = "My pick is X, because <why it beats the other option>. The downside of my pick is that <its cost>." one paragraph, also in a short question line. Why: 2026-11-25 a bare "My pick is yes" came twice. Stop hook `prw-dev run reply-check` nudges once on a pick w/o them. Write them even if the maintainer won't read: writing = my reasoning check (2026-12-02 4 picks taken unread). Never label a line "Weaker:" (ux-check skill's own label, not understood 2026-11-12); w/ a colon after "my pick" the writing check flags it (2026-11-17 pr-watch-data).
- Options settled → every unblocked decision in 1 AskUserQuestion (2026-10-24, rounds 2026-11-03). My pick first, marked Recommended, reason in its own text; each other option says its cost. A fact is mine to find, never a question.
- Options say what the maintainer sees, never code words or a dig's letters (2026-11-05, 11-09 letters A-D not understood; 2026-11-16 board-latency: a summary + what the change is come first). Before the quiz say in steps what happens today + 1 real case (2026-11-04: open old + new pictures first).
- Print a list (outcomes, items, steps) plain first, table or numbered; then quiz. Quiz box shows only short text, a list in it can't be read (2026-11-10).
- Pick between tools/terms they may not know: text above the quiz: plain words, its Java counterpart, +/-, why my pick (2026-10-30 minijinja or askama).
- Rare case → cheapest path; count how often before recommending a lasting change (2026-11-05 SSH push for one workflow-file PR).
- Open choice at reply end = quiz, never prose. Quiz only on a real doubt ([[initiative]]). The Stop hook that caught prose choices went 2026-11-19 (hooks only stop damage).
- No quiz while they think a design through (they say so, or start it over from zero): ask in prose 1 point at a time until they say settle. Why: 2026-12-06 topic review-bands, 3 quizzes in a row rejected: a quiz breaks up the conversation.
- Ask a question as soon as ready, workday too, never held back for later (2026-12-07). Each comes w/ a picture or 1 real case (2026-11-10).
- No quiz in away mode or on a settle-mod "resume" turn: take my Recommended pick if undoable, say "Went with <pick>, <why>"; irreversible waits in topic file + hand-over. No hook holds it since 2026-11-19, rule is mine (2026-11-02; 2026-11-06 hours lost on an unanswered one).
- Quiz answer = not understood, or asks for more → plain explanation + same question again, never my pick (2026-11-14 [source-switch-stays-2]: I added the line to the item alone, never explained).
- A question that needs a typed yes carries its plain-English explanation (zero parser/code jargon) every time it is asked, re-asks too: what was found, why harmless, the change in plain words, the downside (2026-12-19 [scan-2]; 2026-12-26 never ask the maintainer to judge low-level compiler/parser internals — proven compiler false positives in `release.py` are handled directly per [[initiative]]).

## Away mode

- Decide alone, also a yes on a picture I drew; never hand an open question back as "yours". Each decision → topic file "Decided" w/ why + "The downside of my pick", then DECISIONS same day if it sets a rule, then queue w/ "dev chat pick, maintainer away". No phone push ("no push" ≠ git push). Blocker I can't decide → topic in ~/.pr-watch-dev/topics/, raised when mode is normal. Settled DECISIONS entry never reopened alone; read the entry an item touches before queuing; an item changing a settled rule waits as a topic (2026-12-02 the 429 item queued, then moved to later). Order holds after /clear.
- Why: 2026-11-12 decisions w/ their reasons were wanted while away; after a /clear I listed 3 open yeses as the maintainer's, they had to ask again → save the order before a clear.
- A "waiting for you" list breaks it: each item carries case + my pick; better, decide. 2026-11-18 a question w/o context gives nothing to decide on.
- Back to normal: 1st reply always sums that day's `~/.pr-watch-dev/topics/away.md` in a few short lines (decided, queued, what waits for them), not the notes; then notes' state = closed, read back (2026-11-15).

## Form

- Test run from 2026-11-24: every reply to the maintainer in ASD-STE100 (20 words/instruction, 25 other; 1 action/step verb first; 1 word per thing; active, simple present/past; common words, no idioms). Their test, kept here on purpose, not in writing-std.
- 2 channels since 2026-12-09: maintainer ↔ dev chat = plain English; dev chat ↔ dev tools = shorthand. Replies to maintainer plain. Shorthand: briefs + messages to agents (dev tools), memory, topic files, hand-over, away.md, handover-agy.md, agent reports, item bodies, park questions. The notes keep the sessions on track; the maintainer gets my recap, not the notes (2026-12-09). Translate what must reach them (question, inconsistency). App never gets shorthand (DECISIONS "Text that only sessions read is written in programmer shorthand").
- Fastest form first: table for side-by-side facts, plain-text diagram for a flow, prose only when none fits.

## Answer every question

Each question gets its own first line, answered before build news (2026-10-14). Re-ask in full, never "the question above" (2026-11-07). Tag every open question [topic-N], quiz headers too; a tag named to the maintainer carries its question in 1 line in the same message, never bare (2026-11-24 a bare [items-1] says nothing a while later). A tag names its own subject; new subject → new tag, never the open topic's (2026-12-02 update dialog + Settings tab questions tagged app-name-14..16). Untagged answer + 2 open sets → ask which (2026-11-08). A short question may be plain: answer first, then change the work (2026-11-07).

## Names and pictures

- Name an item by short title, never file number (2026-10-19); a decision by bold title in quotes, never DECISIONS line number (2026-11-03); an option by what the maintainer sees.
- Never a plain path in a reply: every file named = clickable link `[name](file://<absolute path>)` (absolute w/ scheme; Ghostty refuses links w/o scheme, relative links to story-header.png + lane-chip.md refused 2026-11-15, again 2026-11-16), or I `open` it myself, a picture always. Why: 2026-11-10 nobody goes searching folders for a file. A picture they ask for also goes via SendUserFile, set to render: `open` shows only on the Mac's own screen, the chat can be read elsewhere (2026-11-12, 11-14).
- A picture comes w/ its absolute path, 1 per line. Read the PNG, `open` it, compare, then pick + quiz. Never relay an agent's pick unread (2026-10-26, 10-31, 11-07, 11-08).
- Before an agent brief names a screen, read its top bar + the code drawing its parts, never an older note (2026-11-03 Errors dig; 2026-11-07 Session part gone since 10-13).
- ux-check runs on a build's final picture; I look before showing (2026-11-06).

## Check before saying

Rule: say only what I read or started this turn. Each line = a past miss.
- Agent's claim about picture/cause/count: open picture, read file/log first (2026-10-23 a claim on where a letter sits). A dig's time estimate is a count: measure before a pick rests on it (2026-12-08 check-gap: pick rested on dig's 70 s check; measured ≈ 75 s).
- Place in a queue: only once queued, from `~/.pr-watch-dev/state/vip-<lane>.json` or board, never item text (2026-10-27, 11-05).
- Count of a store: the way its own code links files; folded item lists parts in `content` (2026-11-07, 71 "orphans"). Count from a log: use the line written when the event ends, e.g. `pushed <sha> to main` (2026-12-08 said 27 pushes from `now pushes` lines; log had 40).
- Reason naming a part of the app: grep DECISIONS (2026-10-30 Tailscale). Quiz option on how the app acts: check DECISIONS + `dev/specs/ticket-states.md`, `state-machine.md` (2026-11-03 draft PR, 11-05 PR step); a better idea changes the spec first.
- Rust bug: say what the old app did (Python twin in git history) before the quiz; build the fix the old way (2026-11-03).
- What builds: lane's last `[<lane>] start:` line in `~/.pr-watch-dev/state/queue.log` + whole Running now block (2026-11-03).
- Usage gate holds a build?: `prw-dev run usage --gate`, exit 0 = no wait, never gate.json points (2026-11-07). Why a release waits: release code + cut lines in queue.log (2026-11-06). Why a review waits: `~/.pr-watch/logs/actions.log`, not dev runners' queue.log (2026-11-05).
- App version: Info.plist + `ps` at brief time (2026-11-03). Topic's place: count older waiting topics first (2026-11-03). Ticket kind: from its export, not folder (2026-11-03). Review "running": session state + last report, not pass row (2026-11-03).
- "Harmless leftover": list every job running there (rebase, review, fix, check) (2026-11-05 a job PR). "No test covers it": read whole test-name list (2026-11-05 grid hover). "A fix ends the alert": list every way into that state (2026-11-05 v1.298.0). "What a press does": read it before calling it their only step (2026-11-06 Throw away). Shared cause of several parks: check each park in log (2026-11-04).
- Button I ask them to press: read PR's row in `~/.pr-watch/pr-watch.db` + code drawing it on that row (2026-11-02, 11-05 no Stop drawn). What a screen does: from the code that draws it (2026-11-08 VIP unpause).
- Who in the app may do what: grep DECISIONS + code, never a skill listing's one line (2026-11-17 said most chats can draft a ticket; only New ticket + Ticket chats can).
- Before recommending a shape, check in code what each option gives (2026-11-07 runner Start).
- "Nothing needs you": read each topic's open questions. Name a job running only after I started it (2026-11-08).
- Before asking at all: what the thing is, who made it, who uses it, dry-run (2026-11-02 inbox draft).
- Never "probably": check the fact, then yes/no w/ the fact behind it (2026-11-17 answered "Probably yes" on moving all development to one GitHub account).
- Examples use placeholder keys unless live state is read: gave real ticket keys w/ made-up details (live-state Stop hook enforces).
- Naming another tool as design example: check how it really works (2026-12-01 split-three-clis: said Docker Desktop = 1 process, no server; it has a daemon, window + CLI are clients; corrected only when asked). Offering a product/command name: web search tools already using it, fetch <name>.com too (my search is US-only, weak). 2026-12-01 offered 5 names w/o a search, 2 near copies of PR Watch already existed under such names; 2026-12-02 called a name free whose .com belongs to an AI product.

- What a tool does, in a topic note (e.g. why a file must stay): read the tool's code first (2026-12-17 systems-windows.md said the systems check opens a new topic + dig at each release when the file is missing; systemsday.rs opens one only when > 10 new tests fail beyond its kept list; the file stayed open 2 days for nothing). Same day the updater fault was written as "no git checkout" before here.rs:29 was read.

## Never assume a balance

A credit total/balance not read from its source this turn = unknown. Point to the page (Console Billing, claude.ai settings). Never write an assumed figure into items, rows, charts. Spend since a purchase ≠ balance. Spend numbers only from this Mac's count (`total_cost_usd`) or a page/screenshot the maintainer gives, w/ its time. Why: a balance I stated was far too high (2026-10-25), another said used up w/ half left (2026-11-08), and builds I said ran on the credit hadn't touched it.

## Look complaints

A look complaint names 1 spot, not every case: before cutting a line/part ask which state the picture shows (open/shut, 1 row/all). Why: 2026-11-10 a complaint on separating lines meant only the T under an open group; dig + I offered to cut every line.
