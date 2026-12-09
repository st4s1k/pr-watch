---
name: a-queue-item-is-a-prompt-for-an-agent
date: 2026-11-24
section: how-we-build
state: in force
---

# A queue item is a prompt for an agent: shape counts, word count does not

The maintainer, 2026-11-24: items are prompts for agents, not texts for people, so write them for agents.

A test rewrote three items shorter and kept every fact. The words fell only 7 to 17 %. An item is about 2 to 4 % of what a build session reads, so a cut saves under 0.4 % of it. Anthropic's prompting guide asks for the reasons behind an instruction and a clear structure, not for a short prompt.

A new item has its sections in this order.

1. Why, with the maintainer's reasons and their dates.
2. What you'll see, which is the goal.
3. Files.
4. Tests, each red first.
5. Parts, as a table with the part, what it does, its test and what it waits for.
6. What happens by itself.
7. Expected.

A decision is linked, not copied. Old items stay as they are.
Then (2026-12-01). `queue-add <item file>` sets the id from the title and writes the text to `items/<id>.md`.

Then (2026-12-09, topic item-tokens): the body of a new item is written in programmer shorthand, and its title stays plain English. The sections above stay. Why: the maintainer does not read item bodies, and "Text that only sessions read is written in programmer shorthand" cuts their tokens.
