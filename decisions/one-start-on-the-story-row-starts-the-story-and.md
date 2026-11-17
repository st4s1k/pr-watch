---
name: one-start-on-the-story-row-starts-the-story-and
date: 2026-11-10
section: how-we-build
state: in force
---

# One Start on the story row starts the story and its subtasks, and leaves the sprint as it is (2026-11-10).

Start sits on the story row only. Subtask rows lose it and show their place in the order ("1st", "2nd", "next"), then
their session words once running. The press moves the story to In Progress. Its subtasks then start one at a time as
"Start on a ticket" says. Blockers go first, then rank, and the next starts when the previous PR opens. The sprint is
never moved. The story card gets Stop, which halts the chain. Why: the maintainer, "I want a story level start, that
moves the ticket in progress and starts implementing subtasks", then "without moving into sprint". API-5082 is in a
future sprint, and its subtask Start did nothing (dev/topics/images/subtask-start-mockup-1.png).
