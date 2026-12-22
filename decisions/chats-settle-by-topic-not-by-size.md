---
name: chats-settle-by-topic-not-by-size
date: 2026-11-01
section: how-we-build
state: in force
---

# Chats settle by topic, not by size (2026-11-01).

Each topic has its own notes file (dev/topics/), kept in a
done folder when finished. A new chat in the clone starts with only the open topics, one line each, like the skills
list. It reads one topic's file when named. /settle checks the decision is recorded and the item queued, then saves
the topic. It clears the chat and resumes by itself (Ghostty's scripting, as resume does). Claude runs it when the
maintainer's message opens a new topic. The fresh chat answers that message. Not at the queue itself. That night,
after By size was queued, the maintainer still asked about the build row numbers. Ghostty now; T3 Code threads later, where settling is a new thread. Why: the maintainer wanted any fresh chat in the pr-watch folder to start with single-issue context and split finished notes by topic. They asked for one command to handle handover, clear, and resume. They picked On a new topic and Ghostty now, T3 later (tools items topic-files, settle-command).
Then (2026-11-02): /settle shipped first (f6cb39e). It writes the topic files, moves a finished one to done and saves
the hand-over. The item topic-files keeps only the rest. That is the open topics listed when a chat starts, the chat
named after its topic, resume-here.md gone. In a quiz, the maintainer chose cutting it down to what /settle lacks.
Then (2026-11-03): a waiting topic is dug into at once. While one topic is open, each waiting topic gets a
background agent. It writes the facts, cause, queued items, options, pick and questions into a Dig section of the
topic's own file. The maintainer's questions still come one topic at a time, the urgent first. Only the dev chat writes DECISIONS.md, memory and the queue. Why: the maintainer asked for agents to research topics in parallel while dev chat orchestrates and relays questions. They picked Dig all, answer one by one.
Then (2026-11-03): a big chat hands over without settling. /handover saves the open topic and the hand-over,
clears the chat and goes on with the same topic. /settle checks the decision and the item, then runs /handover.
The size hook asks for /handover from 5 MB, then every 5 MB more. It asks at the first point where the topic waits only on agents or the maintainer. Why: the maintainer asked to settle periodically as chat size grows. They split handover into its own command because settle carries extra checks (tools item handover-command).
Then (2026-11-05): the clear and the resume run through a small Claude Code mod, not Ghostty's scripting. At
00:44 the Stop hook typed /clear into a message the maintainer was still writing, and it went out cut at "and I".
Ghostty cannot read its screen, so typed keys cannot wait for an empty box. The mod runs Claude Code's own /clear
and submits "resume", and a probe showed a half typed message stays in the box. Rust still decides when, in `settle stop`. The mod is the one TypeScript exception in "Rust for everything but UI". Why: the maintainer reported /clear firing while they typed, and chose fixing it now in tools (tools item settle-clears-by-mod).
Then (2026-11-05): one resume per chat start. `settle resume` takes each session id once, and only the newest
start asks (fe0154ae5). Was: each start after a clear sent one, so two clears 0.5 s apart sent two. Why: the
maintainer saw "resume" twice after one settle.
Then (2026-11-06): no prompt and no topic file renames the dev chat. The UserPromptSubmit hook `topics prompt` is
gone and the open-topics list no longer says the chat takes a topic's name. The notes files of the modes
(dev/topics/away.md, overnight.md) are never listed as topics. Was: typing "away mode" renamed the chat "away".
Why: at 11:36, the maintainer insisted on keeping this session's name `pr-watch-dev` without renaming it.
Then (2026-11-10): the "resume" message goes only to the dev chat, and by a grant. The rule came at 16:58 (5846c1662). Only the
session named pr-watch-dev gets a resume after a clear. That fix read the name from the mod's ask, and a mod
loaded before it passed none. At 17:55 /settle cleared the dev chat and no resume came for 74 seconds. Now the
start hook (`topics start`) leaves a grant for the session id after the dev chat's clear. `settle resume` prints
resume only when it takes that grant, and waits up to 2 s for it. The mod passes no name, so a mod of any
age works. Each grant and each ask is one line in dev/state/settle-resume.log. Why: in a quiz, the maintainer approved building now and waiting up to 2 s (tools item resume-by-grant).
Then (2026-11-17, topic-lane): a waiting topic's dig is queued, not started at once. /settle puts a dig item in
the queue's digs lane. The runner starts it on Sonnet only when the usage gate is open. The topic whose turn comes
goes to the front. A topic settled before its dig ran drops that dig. Why: on 2026-11-16, with the week 11.9 % ahead of the calendar, the maintainer asked to queue topics so digs wait until usage allows. Drop on settle: dev chat pick, maintainer away (tools item dig-lane).
Then (2026-11-19, topics-1): the maintainer renamed the topic states. They are now open, digging, waiting, settled
and closed. Settled is the old "decided". The fix is picked and the item queued or built. Closed is the old
"settled". /settle ran on it. The devboard's Topics card, /topics and the hand-over say Closed. /settle keeps its name.
Then (2026-12-22): the size is counted in tokens, from 250,000 and every 25,000 more, and an automatic compaction of
the dev chat is held. Was: 5 MB of transcript, which came after the compaction. Why: the maintainer asked that the
chat is never compacted before its hand-over.
