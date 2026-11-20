---
name: hooks-only-stop-damage-style-rules-are-no-hook
date: 2026-11-19
section: how-we-build
state: in force
---

# Hooks only stop damage; style rules are no hook.

A hook refuses a call or sends a reply back only when the call can lose work or hurt the machine: a git stash shared by
every session, a pkill that ends other sessions, an rm with a glob, a script waiting on stdin, an edit to a queue file,
a commit with personal strings. A rule about how the dev chat talks or writes (a quiz's words, a picture opened first,
a relative link, an open choice in prose, a topic settled in time, a topic check on each message) is no hook. It sits in
a memory note, where the chat keeps it or does not. A note's time may run 5 minutes ahead of the clock.

Why: the dev workflow topic counted 249 sent-back calls in a week. Hooks stopped 38 % of the quizzes and made the chat
spend a reply on each one. The bottleneck is judgement, not throughput, and a style hold costs a reply and a repeat of
the same call; it never saved work.

Then (2026-11-19 01:09, dev-workflow): step 2 of the rollout. The dev chat added this line. It reverses "mechanical rules become checks" of 2026-11-02 for style rules; a rule that stops damage stays a check. Gone:
the topic check line, the quiz holds (decisions, words, picture, picture open, absolute path, picture read), the quiz
refusal in away mode, the open-question and settle-due Stop hooks and the relative-link check.

Then (2026-11-19, settle-auto): a settled topic still gets no hook. The settle mod runs /settle for it, with no refusal and no reply sent back (the
maintainer, 2026-11-19, "yes queue the mod change").
