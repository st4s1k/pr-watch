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
after By size was queued, the maintainer still asked "what about the build row numbers?". Ghostty now; T3 Code threads
later, where settling is a new thread. Why: the maintainer, "start any chat from scratch in the pr watch directory and
automatically have all the required context to address one single issue", "a single command that does
handover+clear+resume ... or somehow do it yourself", "notes could be split in separate files by topics/threads, after
they're finished"; quiz "On a new topic", "Ghostty now, T3 later" (tools items topic-files, settle-command).
Then (2026-11-02): /settle shipped first (39915d8). It writes the topic files, moves a finished one to done and saves
the hand-over. The item topic-files keeps only the rest. That is the open topics listed when a chat starts, the chat
named after its topic, resume-here.md gone. The maintainer, quiz: "Cut it to what /settle lacks".
Then (2026-11-03): a waiting topic is dug into at once. While one topic is open, each waiting topic gets a
background agent. It writes the facts, cause, queued items, options, pick and questions into a Dig section of the
topic's own file. The maintainer's questions still come one topic at a time, the urgent first. Only the dev chat
writes DECISIONS.md, memory and the queue. Why: the maintainer, "can agents work on topics in parallel and you just
orchestrate and relay questions?"; quiz "Dig all, answer one by one".
Then (2026-11-03): a big chat hands over without settling. /handover saves the open topic and the hand-over,
clears the chat and goes on with the same topic. /settle checks the decision and the item, then runs /handover.
The size hook asks for /handover from 5 MB, then every 5 MB more. It asks at the first point where the topic
waits only on agents or the maintainer. Why: the maintainer, "don't forget to settle periodically if chat size
grows", then "or make it a separate command / hook, that settle uses, cause settle has a certain responsibility
attached to it" (tools item handover-command).
Then (2026-11-05): the clear and the resume run through a small Claude Code mod, not Ghostty's scripting. At
00:44 the Stop hook typed /clear into a message the maintainer was still writing, and it went out cut at "and I".
Ghostty cannot read its screen, so typed keys cannot wait for an empty box. The mod runs Claude Code's own /clear
and submits "resume", and a probe showed a half typed message stays in the box. Rust still decides when, in
`settle stop`. The mod is the one TypeScript exception in "Rust for everything but UI". Why: the maintainer, "you
wrote clear when I was typing"; quiz "Now, in tools" (tools item settle-clears-by-mod).
Then (2026-11-05): one resume per chat start. `settle resume` takes each session id once, and only the newest
start asks (0c9c6193d). Was: each start after a clear sent one, so two clears 0.5 s apart sent two. Why: the
maintainer saw "resume" twice after one settle.
Then (2026-11-06): no prompt and no topic file renames the dev chat. The UserPromptSubmit hook `topics prompt` is
gone and the open-topics list no longer says the chat takes a topic's name. The notes files of the modes
(dev/topics/away.md, overnight.md) are never listed as topics. Was: typing "away mode" renamed the chat "away".
Why: the maintainer, 11:36: "never rename this session, you're pr-watch-dev".
Then (2026-11-10): "resume" goes only to the dev chat, and by a grant. The rule came at 16:58 (dc26c930c). Only the
session named pr-watch-dev gets a resume after a clear. That fix read the name from the mod's ask, and a mod
loaded before it passed none. At 17:55 /settle cleared the dev chat and no resume came for 74 seconds. Now the
start hook (`topics start`) leaves a grant for the session id after the dev chat's clear. `settle resume` prints
resume only when it takes that grant, and waits up to 2 s for it. The mod passes no name, so a mod of any
age works. Each grant and each ask is one line in dev/state/settle-resume.log. Why: the maintainer, quiz "Yes,
build now", "Yes, wait up to 2 s" (tools item resume-by-grant).
Then (2026-11-17, topic-lane): a waiting topic's dig is queued, not started at once. /settle puts a dig item in
the queue's digs lane. The runner starts it on Sonnet only when the usage gate is open. The topic whose turn comes
goes to the front. A topic settled before its dig ran drops that dig. Why: the maintainer, 2026-11-16 17:01, "by
queueing the topics, to postpone the digs and stuff", with the week 11.9 % ahead of the calendar. Drop on settle:
dev chat pick, maintainer away (tools item dig-lane).
Then (2026-11-19, topics-1): the maintainer renamed the topic states. They are now open, digging, waiting, settled
and closed. Settled is the old "decided". The fix is picked and the item queued or built. Closed is the old
"settled". /settle ran on it. The devboard's Topics card, /topics and the hand-over say Closed. /settle keeps its name.
