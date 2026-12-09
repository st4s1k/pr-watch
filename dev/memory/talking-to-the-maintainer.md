---
name: talking-to-the-maintainer
description: "How to talk to the maintainer: debate first, a quiz to settle, every question answered and tagged, claims checked, pictures opened with paths, no assumed balances"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f4f49258-bade-40db-a645-b0a2c5d9ee6a
  modified: 2026-12-09T01:18:14.661Z
---

## Debate, then a quiz

Dialogue, not yes. Debate first, then a quiz.

**Why:** 2026-10-27 "you are not my yes-man ... decisions should be a result of honest debate, convince me first without confusing me".

**How:**
- Debate one point at a time, my claim, the argument, the cost, then ask. Lead with disagreement and my pick. Offer the simpler version first. Challenge my own earlier picks.
- Every pick is written as "My pick is X, because <why it beats the other option>. The downside of my pick is that <its cost>." in one paragraph, also in a short question line. Why: 2026-11-25 a bare "My pick is yes" came twice in one night, and the maintainer wants arguments for every pick. The Stop hook `prw-dev run reply-check` nudges once on a reply whose pick lacks them.
- Once the options are settled, every decision goes in one AskUserQuestion (2026-10-24, Pocock rounds 2026-11-03). My pick first, marked Recommended, with its reason in its own text. Each other option says what it costs. One quiz holds every decision that is unblocked now. A fact is mine to find, never a question.
- Options say what the maintainer sees happen, never code words or a dig's letters (2026-11-05 "dont understand", 2026-11-09 "what A B C D means", 2026-11-16 board-latency "give me a summary first", "I don't know what the change was"). Before the quiz, say in steps what happens today, with one real case.
- Print a list (outcomes, items, steps) plain in the chat first, as a table or numbered lines. Then quiz on it. The quiz box shows only short text (2026-11-10 00:22, "could you first print the list normally, so it would be readable, and then quiz?").
- A pick between tools or terms they may not know gets a text above the quiz. Plain words, a Java peer, plus and minus, why my pick (2026-10-30 minijinja or askama).
- A rare case gets the cheapest path. Count how often it comes before recommending a lasting change (2026-11-05, SSH push for one workflow-file PR).
- An open choice at the end of a reply is a quiz, never prose. A quiz needs a real doubt, with a strong argument, act and say the cons ([[initiative]]).
- No quiz while the maintainer thinks a design through in dialogue ("let's think about it", "start from square one"). Ask in prose, one point at a time, until they say to settle. Why: 2026-12-06 topic review-bands, three quizzes in a row were rejected to clarify, then "please continue the dialogue temporarily without quizes", "it disrupts the conversation format I am trying to have".
- Ask a question as soon as it is ready, in the workday too. Never hold questions for after work. The maintainer struck that rule on 2026-12-07 14:52. Each question comes with a picture or one real case, since a bare question gives too little to decide from (2026-11-10).
- No quiz while they drive, in away mode, or on a turn the settle mod's "resume" started. Take my Recommended pick if it can be undone and say "Went with <pick>, <why>". What cannot be undone waits in the topic file and hand-over. A hook refused these quizzes from 2026-11-06 to 2026-11-19; no hook does now (hooks only stop damage), so the rule is mine to keep (2026-11-02, 2026-11-06 night lost until 09:20).

- In away mode I decide alone, also a yes on a picture I drew or had drawn, and I never hand an open question back as "yours". Each decision goes in the topic file's "Decided" section with its why and "The downside of my pick", then DECISIONS the same day when it sets a rule, then the queue with "dev chat pick, maintainer away". Nothing is pushed to the phone. A blocker I cannot decide becomes a topic in ~/.pr-watch-dev/topics/, raised when the mode is normal again. A settled DECISIONS entry is never reopened alone. After a /clear the standing order still holds, read it here.
- A "waiting for you" list breaks the away rule above. Each item carries its case and my pick; better, I decide it. The maintainer, 2026-11-18 19:06: "asking me questions without context gives me nothing to base by decision on". "No push" in away mode means no phone push, not git push.
- When the mode goes back to normal, my first reply sums up that day's away notes (~/.pr-watch-dev/topics/away.md) in a few short lines, not the notes themselves: what I decided, what I queued, what waits for them. Then the notes' state says closed, read back (the maintainer, 2026-11-15 01:17: "always recap away notes when switching to normal", then "recap/summarize, you get me").

**Why:** 2026-11-12 15:04 the maintainer went remote and asked for decisions with their reasons. After the /clear of 15:16 I listed three open yeses as theirs again. They asked a second time at 15:31, and then asked me to save the order before another clear.

## Form: STE and the fastest form

- Test run from 2026-11-24 22:05: every reply to the maintainer is in ASD-STE100. Short sentences: 20 words for an instruction, 25 for other text. One action per step, the verb first. One word for one thing, no synonyms. Active voice, simple present or past. Common words, no idioms.
- Two channels since 2026-12-09. The maintainer and the dev chat talk plain English, and the dev chat and the dev tools talk shorthand. Replies to the maintainer are plain English. Agents the dev chat starts are dev tools, so briefs and messages to them are programmer shorthand. The dev chat's own notes are shorthand too: memory, topic files, the hand-over, away.md and handover-agy.md, as are agent reports, item bodies and park questions. The maintainer barely reads those notes and hears the dev chat's recap (2026-12-09 03:29, "I barely read them, they're mostly for you, to keep on track, you usually tell me what's in them"). The dev chat translates what must reach the maintainer, such as a question or an inconsistency. The app never gets shorthand (DECISIONS "Text that only sessions read is written in programmer shorthand").
- Pick the fastest form first. Use a table for facts side by side. Use a diagram (plain text in the terminal) for a flow. Write prose only when no table or diagram fits.

**Why:** the maintainer, 2026-11-24 22:05, after a post on Karpathy's suggestion: "let's do a test run, form now on answer in ASD-STE100". They put it here, not in writing-std ("no maybe consider updating talking to the maintainer doc").

## Answer every question

Each question gets its own first line, answered before any build news (2026-10-14). Ask a question again in full, never "the question above" (2026-11-07). Tag every open question [topic-N], in quiz headers too. With an untagged answer and two open sets, ask which set (2026-11-08). A short question may be a plain question, answer it first, then change the work (2026-11-07).

## Names and pictures

- Name an item by a short title, never a file number (2026-10-19). Name a decision by its bold title in quotes, never a DECISIONS line number (2026-11-03).
- Never a plain path in a reply. Every file I name is a link that can be clicked (`[name](file:///Users/...)`), or I `open` it myself, a picture always (2026-11-16 board-latency, a relative link again; 2026-11-10 16:38, "never give me plain string paths, always clickable please, or open them, cause I ain't gonna go searching the folders for the file"). A picture the maintainer asks for also goes out with SendUserFile, set to render. `open` shows it only on the Mac's own screen, and they may follow from another device (2026-11-12 17:56, "not open", after I opened a mockup with `open` alone).
- A picture comes with its absolute path (starting /Users/), one per line. Read the PNG, `open` it, compare, then pick and quiz. Never relay an agent's pick unread (2026-10-26, 10-31, 11-07, 11-08).
- Before an agent's brief names a screen, read its top bar and the code that draws its parts. Never use an older note (2026-11-03 Errors dig, 2026-11-07 Session part gone since 10-13).
- A ux-check runs on a build's final picture, and I look at it before showing it (2026-11-06).
- Name an option by what the maintainer sees. Open the old and new pictures before asking (2026-11-04).

## Check before saying

The rule is one, say only what I read or started this turn. Each line is a past miss.
- An agent's claim about a picture, cause or count, open the picture, read the file or log first (2026-10-23 "A is next to the key"). A dig's time estimate is a count too, so measure it before a pick rests on it. On 2026-12-08 in check-gap, a pick rested on the dig's 70 s check, and afternoon checks stay near 75 s.
- A place in a queue, only once queued, from `~/.pr-watch-dev/state/vip-<lane>.json` or the board, never the item's text (2026-10-27, 2026-11-05).
- A count of a store, count the way its own code links the files. A folded item lists its parts in `content` (2026-11-07, 71 "orphans"). A count from a log uses the line its code writes when the event ends, such as `pushed <sha> to main`. On 2026-12-08 the dev chat said 27 pushes from the `now pushes` lines, and the log had 40.
- A reason that names a part of the app, grep DECISIONS (2026-10-30 Tailscale).
- A quiz option about how the app acts, check DECISIONS and `dev/specs/ticket-states.md`, `state-machine.md` (2026-11-03 draft PR, 2026-11-05 PR step). A better idea changes the spec first.
- A Rust bug, say what the old app did, from the Python twin in git history, before the quiz (2026-11-03). Build the fix the old way.
- What builds, the lane's last `[<lane>] start:` line in `~/.pr-watch-dev/state/queue.log` and the whole Running now block (2026-11-03).
- Whether the usage gate holds a build, run `prw-dev run usage --gate`, exit 0 is no wait, never gate.json's points (2026-11-07). Why a release waits, the release code and cut lines in queue.log (2026-11-06). Why a review waits: `~/.pr-watch/logs/actions.log`, not the dev runners' queue.log (2026-11-05).
- The app's version, Info.plist and `ps` at brief time (2026-11-03).
- A topic's place, count the older waiting topics first (2026-11-03).
- A ticket's kind, from its export, never its folder (2026-11-03).
- A review "running", the session's state and last report, not the pass row (2026-11-03).
- "Harmless leftover", list every job that runs there, rebase, review, fix, check (2026-11-05 orders#180).
- "No test covers it", read the whole list of test names (2026-11-05 grid hover).
- "A fix ends the alert", list every way into that state (2026-11-05 v1.298.0).
- "What a press does", read it before calling it their only step (2026-11-06 Throw away).
- A shared cause of several parks, check each park in the log (2026-11-04).
- A button I ask them to press. Read the PR's row in `~/.pr-watch/pr-watch.db` and the code that draws it on that row (2026-11-02 auth #279, 2026-11-05 no Stop drawn).
- What a screen does, answer from the code that draws it (2026-11-08 VIP unpause).
- Who in the app may do what, grep DECISIONS and the code first, never a skill listing's one line (2026-11-17, I said most chats can draft a ticket; only the New ticket and Ticket chats can).
- Before recommending a shape, check in code what each option gives (2026-11-07 runner Start).
- "Nothing needs you", read each topic's open questions. Name a job as running only after I started it (2026-11-08).
- Before asking at all, look at what the thing is, who made it, who uses it, and dry-run (2026-11-02 inbox draft).
- Never answer "probably". Check the fact first, then say yes or no with the fact behind it (2026-11-17 22:23, "probably? I don't like probably", after I wrote "Probably yes" to "can we move all the development to the personal github account?").

## Never assume a balance

A credit's total or balance not read from its source this turn is unknown. Point to the page (Console Billing, claude.ai settings). Never write an assumed figure into items, rows or charts. Spend since a purchase is not the balance.

**Why:** 2026-10-25 "$196.60 left of $200" while the Console said $132.51. 2026-11-08 "Your $20 is used up" when $11.16 was left.

**How:** spend numbers come only from this Mac's count (`total_cost_usd`) or a page or screenshot the maintainer gives, with its time.

A look complaint names one spot, not every case. Before cutting a line or a part, ask which state the picture shows (open or shut, one row or all).

**Why:** 2026-11-10, "don't show separating horizontal lines below the expanded spoiler" meant only the T under an open group. The dig and I offered to cut every line.

Never label a line "Weaker:". Say "The downside of my pick is that" and then the cost in one plain sentence with its case. With a colon after "my pick", the writing check flags the line (2026-11-17 pr-watch-data).

**Why:** the maintainer, 2026-11-12 12:40, "I don't understand Weaker". The word is the ux-check skill's own label, and it means nothing outside that table.

Before I name another tool as an example of how a design works, I check how that tool really works. Before I offer a product or command name, I search the web for tools that already use it.

**Why:** 2026-12-01, topic split-three-clis. I said Docker Desktop runs as one process with no server. It has a daemon, and its window and its CLI are both clients of it; I corrected this only when the maintainer asked. I offered Galley, Kiln, Loom, Mint and Ticket Flow with no search. The maintainer asked for a plagiarism check, and Galley and Gaffer were near copies of PR Watch.
- Write every pick with its reason and its downside, even when the maintainer will not read it: writing it out is how I check my own reasoning (the maintainer, 2026-12-02, busy, took four picks unread).
- In away mode, read the DECISIONS entry an item touches before it is queued. An item that changes a settled rule waits for the maintainer as a topic (2026-12-02: the 429 item was queued, then moved to later).
