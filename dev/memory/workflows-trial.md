---
name: workflows-trial
description: "Workflows trial on the main runner (2026-10-07 01:46-12:05) ended: off by the maintainer's ok; about twice the cost, not faster"
metadata:
  node_type: memory
  type: project
  originSessionId: aa07f777-c4a4-4e90-b325-1022678aa8da
  modified: 2026-10-06T22:58:50.959Z
---

Since the 2026-10-07 01:46 restart the main runner's build sessions run with workflows on (the review step as one
workflow: 3-4 reviewers then one verifier); the bug runner stays off. The maintainer, 2026-10-07: "keep an eye on
those workflows, tell me how they perform". First trial build: "Auto-fix pushes once everything is settled" (started
01:48).

**Why:** the maintainer turned workflows on to speed builds up; the trial decides whether it stays on.

**How to apply:** run `dev/usage/buildcost.py <stamp>` (each build's own time and cost); never
queue.log's "M units since" (that counts every session on the Mac). It reads the session's transcript `~/.claude/projects/<the clone's path, each / a ->/<sid>.jsonl` (sid in
`sessions/<answer>.sid`) plus `<sid>/**/*.jsonl` (subagents, workflow agents), units by usage/usage.py's `replies()`;
time from first to last reply. Report minutes, units, and whether the review found more (fewer fix rounds, fewer
tests-job bugs from that release). Baselines, workflows off, own cost: Channels retire 80 min 20.4 M; plugin
foundation 46 min 6.7 M; settle findings 45 min 5.8 M; Thread not talk 27 min 4.0 M; git steps refused 38 min 3.6 M;
"Default" names it 21 min 2.4 M; ctl errors 9 min 1.1 M. Related: [[usage-conservative]], [[opus-only]].

Results so far: 1) "Auto-fix pushes once everything is settled" (started 01:48, workflows on): 67 min, 11.2 M own
(7.05 main + 4.11 in 6 agent files), about twice the cost of the off-builds of its size, and slower. Not yet checked:
whether its review found more (fewer fix rounds, fewer tests-job bugs on its release). Report each further trial
build the same way; after 3-4, tell the maintainer whether to keep it on.
2) "pr-watch-ctl.sh report" (S feature, 02:56): 20 min, 3.68 M own (1.70 main + 1.98 in 11 agent files); off-builds
of that size: 9-21 min, 1.1-2.4 M. 3) "Plugin architecture, not lego" (docs, 03:26): 10 min, 1.20 M (0.69 + 0.51 in
6 files). So far the agents add about as much again as the main session, and builds are not faster. 4) "Next to Auto-fix, the card says the finding waits" (S polish, 03:37): 15 min, 2.88 M (1.22 + 1.66 in 6 files).
Verdict after 4 (2026-10-07 03:53, told in the morning summary): agents are 44 % of the 19 M; builds about twice the
cost of off-builds of their size, no faster; no sign of better reviews (v1.94.0 still broke a test). Advice: turn
workflows off for the runner. Left on: the maintainer turned it on, the maintainer turns it off.
Ended 2026-10-07 12:05: 15 builds, 109 M (49 M in the agents), M items 52-56 min vs ~45 off; the maintainer "ok" to
turning it off; state/sessions.json workflows false for the runner. Turn on again only if the maintainer asks.

Recorded in DECISIONS.md (2026-10-22).
