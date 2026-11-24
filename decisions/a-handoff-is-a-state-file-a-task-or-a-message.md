---
name: a-handoff-is-a-state-file-a-task-or-a-message
date: 2026-11-24
section: how-we-build
state: in force
---

# A handoff is a state file, a task or a message

On 2026-11-24 the maintainer pointed out that the dev chat talks to agents through items, briefs, its own hand-over and session messages. So each of those is a prompt for an agent. A Fable review chose one short rule with three shapes. The gain is fewer wrong moves, not fewer tokens.

1. A state file is the topic hand-over. It is one state block, rewritten whole at each save.
2. A task is a brief or a fix prompt. It gives the goal, the files, the done check, the why with the maintainer's dates, the limits, and what was tried and dropped. Queue items keep their own order (DECISIONS "A queue item is a prompt for an agent").
3. A message or a reply is a receipt. It gives the commit, the files, the tests red then green, and what is left open. It names each item on one line.
4. A fact goes by its path, not by a copy. A fact nobody checked says "inferred".
5. A dropped path, and a dated word of the maintainer that still limits the next step, stay until the topic closes.
6. A message about state is read from the state in the step that sends it.
7. A rule broken twice becomes a check in the tool.
