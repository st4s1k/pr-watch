---
name: talking-to-the-maintainer
description: "How to talk to the maintainer: debate then quiz, picks w/ reason + downside, every question tagged + answered, claims checked, pictures opened, files as links, no assumed balances, away mode decides alone, STE for replies, shorthand for sessions"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f4f49258-bade-40db-a645-b0a2c5d9ee6a
  modified: 2026-12-09T01:18:14.661Z
---

## Debate, then a quiz

Dialogue, not yes. Why: 2026-10-27 "you are not my yes-man ... decisions should be a result of honest debate, convince me first without confusing me".
- Debate 1 point at a time: claim, argument, cost, then ask. Lead w/ disagreement + my pick. Simpler version first. Challenge my own earlier picks.
- Every pick = "My pick is X, because <why it beats the other option>. The downside of my pick is that <its cost>." one paragraph, also in a short question line. Why: 2026-11-25 bare "My pick is yes" came twice in a night. Stop hook `prw-dev run reply-check` nudges once on a pick w/o them. Write them even if the maintainer won't read: writing = my reasoning check (2026-12-02, busy, took 4 picks unread). Never label a line "Weaker:" (ux-check skill's own label; 2026-11-12 12:40 "I don't understand Weaker"); w/ a colon after "my pick" the writing check flags it (2026-11-17 pr-watch-data).
- Options settled → every unblocked decision in 1 AskUserQuestion (2026-10-24, Pocock rounds 2026-11-03). My pick first, marked Recommended, reason in its own text; each other option says its cost. A fact is mine to find, never a question.
- Options say what the maintainer sees, never code words or a dig's letters (2026-11-05 "dont understand", 2026-11-09 "what A B C D means", 2026-11-16 board-latency "give me a summary first", "I don't know what the change was"). Before the quiz say in steps what happens today + 1 real case (2026-11-04: open old + new pictures first).
- Print a list (outcomes, items, steps) plain first, table or numbered; then quiz. Quiz box shows only short text (2026-11-10 00:22 "could you first print the list normally, so it would be readable, and then quiz?").
- Pick between tools/terms they may not know: text above the quiz: plain words, Java peer, +/-, why my pick (2026-10-30 minijinja or askama).
- Rare case → cheapest path; count how often before recommending a lasting change (2026-11-05 SSH push for one workflow-file PR).
- Open choice at reply end = quiz, never prose. Quiz only on a real doubt ([[initiative]]). The Stop hook that caught prose choices went 2026-11-19 (hooks only stop damage).
- No quiz while they think a design through ("let's think about it", "start from square one"): ask in prose 1 point at a time until they say settle. Why: 2026-12-06 topic review-bands, 3 quizzes in a row rejected "to clarify", then "please continue the dialogue temporarily without quizes", "it disrupts the conversation format I am trying to have".
- Ask a question as soon as ready, workday too; the maintainer struck "hold questions for after work" 2026-12-07 14:52. Each comes w/ a picture or 1 real case (2026-11-10).
- No quiz while they drive, in away mode, or on a settle-mod "resume" turn: take my Recommended pick if undoable, say "Went with <pick>, <why>"; irreversible waits in topic file + hand-over. A hook refused these quizzes 2026-11-06..11-19; now none, rule is mine (2026-11-02; 2026-11-06 night lost until 09:20).
- Quiz answer "I don't understand"/"elaborate" → plain explanation + same question again, never my pick (2026-11-14 02:05 [source-switch-stays-2] got "i dont understand"; I added the line to the item alone, never explained).

## Away mode

- Decide alone, also a yes on a picture I drew; never hand an open question back as "yours". Each decision → topic file "Decided" w/ why + "The downside of my pick", then DECISIONS same day if it sets a rule, then queue w/ "dev chat pick, maintainer away". No phone push ("no push" ≠ git push). Blocker I can't decide → topic in ~/.pr-watch-dev/topics/, raised when mode is normal. Settled DECISIONS entry never reopened alone; read the entry an item touches before queuing; an item changing a settled rule waits as a topic (2026-12-02 the 429 item queued, then moved to later). Order holds after /clear.
- Why: 2026-11-12 15:04 maintainer went remote, asked decisions w/ reasons; after the 15:16 /clear I listed 3 open yeses as theirs; asked again 15:31, then to save the order before another clear.
- A "waiting for you" list breaks it: each item carries case + my pick; better, decide. 2026-11-18 19:06 "asking me questions without context gives me nothing to base by decision on".
- Back to normal: 1st reply sums that day's `~/.pr-watch-dev/topics/away.md` in a few short lines (decided, queued, what waits for them), not the notes; then notes' state = closed, read back (2026-11-15 01:17 "always recap away notes when switching to normal", "recap/summarize, you get me").

## Form

- Test run from 2026-11-24 22:05: every reply to the maintainer in ASD-STE100 (20 words/instruction, 25 other; 1 action/step verb first; 1 word per thing; active, simple present/past; common words, no idioms). Why: after a Karpathy-suggestion post "let's do a test run, form now on answer in ASD-STE100"; put here not in writing-std ("no maybe consider updating talking to the maintainer doc").
- 2 channels since 2026-12-09: maintainer ↔ dev chat = plain English; dev chat ↔ dev tools = shorthand. Replies to maintainer plain. Shorthand: briefs + messages to agents (dev tools), memory, topic files, hand-over, away.md, handover-agy.md, agent reports, item bodies, park questions. Maintainer barely reads notes, hears my recap (2026-12-09 03:29 "I barely read them, they're mostly for you, to keep on track, you usually tell me what's in them"). Translate what must reach them (question, inconsistency). App never gets shorthand (DECISIONS "Text that only sessions read is written in programmer shorthand").
- Fastest form first: table for side-by-side facts, plain-text diagram for a flow, prose only when none fits.

## Answer every question

Each question gets its own first line, answered before build news (2026-10-14). Re-ask in full, never "the question above" (2026-11-07). Tag every open question [topic-N], quiz headers too; a tag named to the maintainer carries its question in 1 line in the same message, never bare (2026-11-24 22:13 "[items-1] still waits for your yes", they forgot what it asked). A tag names its own subject; new subject → new tag, never the open topic's (2026-12-02 update dialog + Settings tab questions tagged app-name-14..16). Untagged answer + 2 open sets → ask which (2026-11-08). A short question may be plain: answer first, then change the work (2026-11-07).

## Names and pictures

- Name an item by short title, never file number (2026-10-19); a decision by bold title in quotes, never DECISIONS line number (2026-11-03); an option by what the maintainer sees.
- Never a plain path in a reply: every file named = clickable link `[name](file:///Users/...)` (absolute w/ scheme; Ghostty refuses links w/o scheme, relative links to story-header.png + lane-chip.md refused 2026-11-15 12:22), or I `open` it myself, a picture always (2026-11-16 board-latency relative link again; 2026-11-10 16:38 "never give me plain string paths, always clickable please, or open them, cause I ain't gonna go searching the folders for the file"). A picture they ask for also goes via SendUserFile, set to render: `open` shows only on the Mac's own screen, they may follow from another device (2026-11-12 17:56 "not open"; 2026-11-14 10:28 answered a quiz "no picture opened").
- A picture comes w/ its absolute path (/Users/...), 1 per line. Read the PNG, `open` it, compare, then pick + quiz. Never relay an agent's pick unread (2026-10-26, 10-31, 11-07, 11-08).
- Before an agent brief names a screen, read its top bar + the code drawing its parts, never an older note (2026-11-03 Errors dig; 2026-11-07 Session part gone since 10-13).
- ux-check runs on a build's final picture; I look before showing (2026-11-06).

## Check before saying

Rule: say only what I read or started this turn. Each line = a past miss.
- Agent's claim about picture/cause/count: open picture, read file/log first (2026-10-23 "A is next to the key"). A dig's time estimate is a count: measure before a pick rests on it (2026-12-08 check-gap: pick rested on dig's 70 s check; afternoon checks ≈ 75 s).
- Place in a queue: only once queued, from `~/.pr-watch-dev/state/vip-<lane>.json` or board, never item text (2026-10-27, 11-05).
- Count of a store: the way its own code links files; folded item lists parts in `content` (2026-11-07, 71 "orphans"). Count from a log: use the line written when the event ends, e.g. `pushed <sha> to main` (2026-12-08 said 27 pushes from `now pushes` lines; log had 40).
- Reason naming a part of the app: grep DECISIONS (2026-10-30 Tailscale). Quiz option on how the app acts: check DECISIONS + `dev/specs/ticket-states.md`, `state-machine.md` (2026-11-03 draft PR, 11-05 PR step); a better idea changes the spec first.
- Rust bug: say what the old app did (Python twin in git history) before the quiz; build the fix the old way (2026-11-03).
- What builds: lane's last `[<lane>] start:` line in `~/.pr-watch-dev/state/queue.log` + whole Running now block (2026-11-03).
- Usage gate holds a build?: `prw-dev run usage --gate`, exit 0 = no wait, never gate.json points (2026-11-07). Why a release waits: release code + cut lines in queue.log (2026-11-06). Why a review waits: `~/.pr-watch/logs/actions.log`, not dev runners' queue.log (2026-11-05).
- App version: Info.plist + `ps` at brief time (2026-11-03). Topic's place: count older waiting topics first (2026-11-03). Ticket kind: from its export, not folder (2026-11-03). Review "running": session state + last report, not pass row (2026-11-03).
- "Harmless leftover": list every job running there (rebase, review, fix, check) (2026-11-05 orders#180). "No test covers it": read whole test-name list (2026-11-05 grid hover). "A fix ends the alert": list every way into that state (2026-11-05 v1.298.0). "What a press does": read it before calling it their only step (2026-11-06 Throw away). Shared cause of several parks: check each park in log (2026-11-04).
- Button I ask them to press: read PR's row in `~/.pr-watch/pr-watch.db` + code drawing it on that row (2026-11-02 auth #279, 11-05 no Stop drawn). What a screen does: from the code that draws it (2026-11-08 VIP unpause).
- Who in the app may do what: grep DECISIONS + code, never a skill listing's one line (2026-11-17 said most chats can draft a ticket; only New ticket + Ticket chats can).
- Before recommending a shape, check in code what each option gives (2026-11-07 runner Start).
- "Nothing needs you": read each topic's open questions. Name a job running only after I started it (2026-11-08).
- Before asking at all: what the thing is, who made it, who uses it, dry-run (2026-11-02 inbox draft).
- Never "probably": check the fact, then yes/no w/ the fact behind it (2026-11-17 22:23 "probably? I don't like probably", after "Probably yes" to "can we move all the development to the personal github account?").
- Examples use placeholder keys unless live state is read: gave real ticket keys w/ made-up details (live-state Stop hook enforces).
- Naming another tool as design example: check how it really works (2026-12-01 split-three-clis: said Docker Desktop = 1 process, no server; it has a daemon, window + CLI are clients; corrected only when asked). Offering a product/command name: web search tools already using it, fetch <name>.com too (my search is US-only, weak). 2026-12-01 offered Galley, Kiln, Loom, Mint, Ticket Flow w/o search; plagiarism check: Galley + Gaffer near copies of PR Watch. 2026-12-02 called Philergos free; philergos.com sells AI colleagues, found by maintainer on Google.

## Never assume a balance

A credit total/balance not read from its source this turn = unknown. Point to the page (Console Billing, claude.ai settings). Never write an assumed figure into items, rows, charts. Spend since a purchase ≠ balance. Spend numbers only from this Mac's count (`total_cost_usd`) or a page/screenshot the maintainer gives, w/ its time. Why: 2026-10-25 "$196.60 left of $200", Console said $132.51. 2026-11-08 "Your $20 is used up" w/ $11.16 left. Also: said Saturday builds ran on the $20; credits page showed $0 spent.

## Look complaints

A look complaint names 1 spot, not every case: before cutting a line/part ask which state the picture shows (open/shut, 1 row/all). Why: 2026-11-10 "don't show separating horizontal lines below the expanded spoiler" meant only the T under an open group; dig + I offered to cut every line.
