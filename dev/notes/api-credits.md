# Max plan API credits for the runners (research, 2026-10-21)

Short answer: the credits can pay for `claude -p` runs, but $200 is only about 2 days of the runners' work a month.
Good as a cushion, not a way to never stop.

## 1. What the credits are

- A balance in a Claude Console (API) organisation, linked to the Max plan. $200 a month on Max 20x.
  Source: platform.claude.com/docs/en/about-claude/api-credits-for-subscribers
- They expire at the end of each billing cycle. No roll-over. Same source.
- They pay for: Claude API, Managed Agents, Agent SDK, playground.
- They do not pay for: Claude Code, extra usage in the Claude apps. Same source, "At a glance" table.
- Conflict, not settled: the Help Center FAQ (support.claude.com/en/articles/17154008) says "API credits cover
  `claude -p` and the Claude Agent SDK when you run them yourself with an API key". It says runs from the GitHub
  Action, an IDE extension or the desktop app do not count, even with `-p`. Interactive Claude Code is out.
  The docs page also shows "Credit balance too low" for "a Claude Code session" on an org holding only these credits.
  I could not confirm which wins. One test settles it: run one small `claude -p` with a key from the linked org and
  look at the Console Cost page.
- Every key in the linked org draws from the same balance. A workspace spend limit caps one project.
- When it runs out, requests fail until the next grant. Never billed to the plan. Same source.
- Credits do not change the plan's usage limits.

## 2. How a session would use them

- `ANTHROPIC_API_KEY` in the session's environment. In `-p` mode "the key is always used when present".
  Source: code.claude.com/docs/en/authentication (precedence list: key beats the subscription login).
- So per session: set the variable for sessions that should use the key, leave it out for the rest. A subscription
  session and a key session can run on one Mac at the same time. Nothing in the docs forbids it.
- A separate `CLAUDE_CONFIG_DIR` is not needed for this. `apiKeyHelper` is for rotating keys, not needed.
- Do not put the key in settings.json that the maintainer's own sessions also read: it would move them too
  (interactive mode asks once, `-p` does not ask).
- Rule check: the only rule found is that third parties may not offer claude.ai login to their own users. Your own
  use of your own key is the normal case. Nothing against mixing.
- Also: the key must be from the linked org, or the credits are not touched.

## 3. Cost (measured)

What a unit is (dev/usage/usage.py): tokens weighed by list price, Opus = 1: output 5, input 1, cache write 1.25
(5 min) or 2 (1 h), cache read 0.1; Sonnet x0.6, Haiku x0.2.

Do not use queue.log's "M units since" for one session: it counts every session on the Mac at once (about 4 times too
high). I used the transcripts of the runners' own sessions, 2026-10-18 to 2026-10-21 01:30, at today's prices
(Opus 5.5 $4 in / $5 / $8 write / $0.20 read / $20 out; Sonnet 5.5 $2 / $2.50 / $4 / $0.10 / $10; source pricing page).

| | Sonnet | Opus | together |
|---|---|---|---|
| cache read tokens | 545 M | 216 M | 761 M |
| cache write tokens | 12 M | 10 M | 22 M |
| output tokens | 2.8 M | 1.2 M | 4 M |
| API $ | about 132 | about 137 | about 269 |

- About 3 days of the runners: about $269, so about $87 a day, about $2,600 a month at list price.
- Where the dollars go: cache reads 36 %, cache writes 45 %, output 19 %. Cache reads are 96 % of the tokens but
  only a third of the money. Caching must stay on; without it the bill would be several times higher.
- About 101 M units for $269: about $2.5 per M units (Sonnet 2.4, Opus 3.0).
- Per build (last 60 builds, buildcost.py, own transcripts plus subagents): mean 0.70 M units, median 0.19 M.
  So a mean build is about $1.75, a median build about $0.50, a big one (8 M units) about $20.
- $200 buys about 115 mean builds, or about 400 small ones. A month of the runners is about 400 builds plus plan,
  groom, fix and rebase sessions. So $200 covers about 7 % of it: about 2 days.
- Haiku would be cheaper but the tree allows it only for the trial.

## 4. Plan in plain words

1. One test first (see section 1): a small `-p` run on the key, check the Console Cost page shows it.
   If the credits are refused, stop here: the answer is no.
2. Make a Console workspace "pr-watch-runners" with a spend limit of $200 (a hard cap on top of the balance).
   Keep the key in a file only the runner reads, not in settings.
3. New switch on the dev board: "Use API credits when the gate pauses". Off by default.
4. When the gate would pause builds and the switch is on and the Console balance is above a floor ($20): start
   the next sessions with `ANTHROPIC_API_KEY` set. Cheapest first: S bug builds on Sonnet medium, not plan sessions on
   Opus and not L builds. Sessions already running stay as they are.
5. Stop on the key when: the balance is at the floor, the billing cycle ends, or the gate opens again. Then back to
   the subscription, or paused as now.
6. Board shows: one line "API credits: $X left, $Y spent today, N builds on the key", a mark on the keyed sessions,
   and a count in the gate line ("paused, key is on").
7. The usage meter (usage.py) must not count keyed sessions against the week: their transcripts look the same.
   Mark them (a `.key` file beside the `.sid`) so builds.py can skip them.

Risks:
- A runaway session (a loop, a huge build) can eat much: a big build is $20, a stuck one more. Cap each keyed session
  (`--max-budget-usd`, check it exists in `claude --help`) at about $5, and keep the workspace cap.
- The balance is only readable in the Console; the Admin API may give cost, not verified. Without a reading, count our
  own spend from transcripts (the numbers above) and treat it as an estimate.
- The credit is not rolled over: spend by the end of the cycle or lose it. Cycle date: next credit 2026-10-23.
- The usage gate and keyed sessions together can make the queue run when the maintainer expects it paused; the board
  line above must say so.
- Terms: review the Supplemental Credit Terms (anthropic.com/legal/credit-terms) before relying on it.

## What the maintainer must decide

1. Yes or no to the test run (costs under $1).
2. Whether $200 for about 2 days of extra running is worth the switch and the board work. My view: yes as a small
   cushion for the last days of a week, no as the answer to the weekly limit.
3. The floor and the per-session cap.
