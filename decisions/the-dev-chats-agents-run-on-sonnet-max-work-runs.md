---
name: the-dev-chats-agents-run-on-sonnet-max-work-runs
date: 2026-11-10
section: how-we-build
state: in force
---

# The dev chat's agents run on Sonnet; a plan that needs max runs on Fable at high, and research on Opus at xhigh (2026-11-10).

Edits, queue edits, digs,
mockups and hand builds run on Sonnet at high, small edits at medium. A design debate or a hard bug runs on Opus at
high. Work that would run at max runs on Fable at high instead. The dev guard `agent-max` refuses an agent at
max on Sonnet or Opus. While Fable is at its limit, that work runs on Opus at xhigh and does not wait. A hand build
above one file stays on Sonnet. Runner builds stay on Sonnet too.

Why: the maintainer, 2026-11-10 02:34: "I want to use appropriate models, for appropriate usecases, and spend less
tokens, having written bad code and needing to fix it consumes more tokens that it would've used on fable probably".
Since 2026-10-28, fixes and Opus retries cost 6 % of what Sonnet builds cost. Opus on every build would add
about 35 % of a week. The waste was six agent runs at max, about 4 % of one week, and Sonnet does
worse at max than at xhigh. The maintainer said yes to all four picks at 03:09, and then: "don't forget that fable is limited
and the app should allow fallback". Topic: `dev/topics/model-fit.md`. Judge the builds again after the review step
has logged its finds for two weeks. It sits beside "The queue runner builds the queue, one fresh session per item".

Then (2026-11-10 11:32), digs run on Fable at high, not on Sonnet. The maintainer has 3 free Fable resets until
2027-03-08, and a reset gives back only the week's Fable share. So the maintainer picked "Hard work only", with digs
and max work on Fable and the runners as set. A reset is pressed only in a week near 100 % that Fable used a lot of.

Then (2026-11-16), Fable only plans, orchestrates and decides. It never researches or builds. Digs and investigations run on Sonnet or Opus, however hard. The maintainer, 16:14: "fable is supposed to be a planner, an orchestrator, a decision maker, not an implementor or researcher". At 16:13 a Fable dig was stopped for usage.

Then (2026-11-26), a session runs on the model and effort the devboard's Settings show, and nothing switches it under
the hood. The swap of an L or XL plan from Opus to Fable goes. Only
the refactor finder runs on Fable, once a day. The maintainer, 2026-11-26: "only refactor finder runs once a day with
fable", then "I don't want any under the hood model switching, I chose the models in UI". Why: the plans ran on Fable
at max while Settings said Opus 5.5. They took about 65 % of the day's units.

Then (2026-12-05): if the dev chat runs in agy, every agy agent file says `model: inherit`, so each agent runs on the model of its session. An agy agent file cannot name a model and an effort as a Claude Code one does. Why: the maintainer took the plan's pick on 2026-12-05, with its cost of no cheap model for searches (topic agy-compat-questions, [agy-compat-10]).
