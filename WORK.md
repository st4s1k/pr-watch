# Ticket board: work

## Now: read.py in TypeScript

The maintainer, 2026-10-07: "I'm fine with the cost, 1800 lines is worth converting into a filestructure with
typescript". read.py (Python, about 1,800 lines, 71 tests in test_read.py) becomes TypeScript files inside the mod.

**Design**

- The reader runs inside the mod: no Python, no Node to find. Its I/O is one `Facts` interface, as read.py has today:
  git and gh through `$.process.run`, files through `$.fs`, Jira through `$.http.fetch`, the clock, the session files.
- `$` never crosses a file, so a feature file `facts.ts` builds the real Facts from closures over its own `$` (in its
  `session.start`, matched on `isInteractive`) and leaves them in `state.ts`. The reader's files take a Facts and
  never see `$`.
- The pure reading (tickets folder, XML, WORK.md, steps, ACs, stack, Jira card, Slack links, sessions, stories) goes
  into `hooks/reader/`, one file per part, each at most 300 lines.
- gh answers are cached 30 s in the temp folder, shared by every session, as read.py does (written whole, then moved).
- Tests: test_read.py's 71 tests move to TypeScript with a fake Facts made from the fixture (facts.json becomes a .js
  module: a test cannot import .json).
- Proof before read.py goes: a node-only tool (outside `hooks/`, never loaded by the engine) runs the TypeScript reader
  with real git, gh and Jira, and its JSON is compared with read.py's on real stories (API-013, API-018, API-4546,
  API-3654).

**Steps**, each on branch `ts-reader` in a worktree, check.sh passing after each:

1. [ ] `reader/facts.ts` (the interface) and a fake from the fixture; `facts.ts` with the real one
2. [ ] the tickets folder, the XML, WORK.md's parser, channels, Slack links
3. [ ] subtasks, steps, ACs, stack, several repos, the story list, sessions
4. [ ] the Jira card and its events
5. [ ] test_read.py's tests in TypeScript
6. [ ] register.tsx and jira.ts read through the TypeScript reader; real stories compared with read.py
7. [ ] read.py and test_read.py go; check.sh loses its Python line; DECISIONS.md entry; version 0.20.0

## Open

- Next after the reader: a story picked in the Stories view opens slowly with no sign anything happens (the
  maintainer, 2026-10-07, API-018 → API-013: "as if clicking on the story ignored me"; a cold read of API-013 took
  about 37 s, mostly gh). Show the pick at once ("opening API-013…"), draw the local facts first, then GitHub's.
- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- The Channels card, auto-rejoin and join tracking go once the pr-watch session says its channel-free release is out;
  ask it when unsure.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
