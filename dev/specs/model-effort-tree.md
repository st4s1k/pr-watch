# Choosing a model and an effort

From the three articles the maintainer sent on 2026-10-15 (Haiku 5.5; Haiku 5.5 against Sonnet 5.5; Opus 5.5).
Prices, default efforts and how thinking carries between models are checked against Anthropic's docs. The
benchmarks and the community tests are the articles' own and unchecked.

## The tree

Ask in order. The first yes decides.

1. **Only finding or reading files, no judgment?**
   Haiku, low. Nothing else goes on Haiku: it skips rules in long prompts and calls correct things bugs.
2. **Judging work, or a wrong answer costs a lot?** A review, an audit, a plan, an unclear ticket, why something
   fails, a design.
   Opus, high. Medium when the task is small and its files are named. Xhigh only for a run of 30 minutes or more with
   nobody watching.
3. **Is there a written plan?** The files, the change in each, the tests.
   Sonnet, high. Medium for a small item, scaffolding, or a fix whose cause is known.
4. **Clear and small, but no plan?** A bug with its stack trace, a plain change.
   Sonnet, high.
5. **Anything else:** Opus, high, to write the plan. Then step 3.

## When it goes wrong

- Sonnet at high fails twice on the same thing: go to Opus at high, not Sonnet at max.
- No max by default. It costs several times high for little more.
- No Opus at low. Sonnet at medium is faster, cheaper and better.
- Moving a session from Opus to Sonnet drops Opus's hidden thinking. Write the plan down first, in a file or in the
  conversation. PR Watch's restart at Build it keeps the conversation, so the plan stays.
- `opusplan` runs Opus only in plan mode. A runner's session never enters plan mode, so there it is only Sonnet
  (tested 2026-10-15).

## Each effort

- **low:** search and short answers. Not on Opus.
- **medium:** Opus's default in the API (Claude Code here runs Opus at xhigh, the maintainer's setting). Small builds
  on Sonnet.
- **high:** Sonnet's default. The default for real work: the model reproduces the bug and tests edge cases first.
- **xhigh:** long unattended runs on Opus only.
- **max:** the last try on one hard problem.

## Prices, per million tokens, input and output

Haiku 5.5: $0.10 and $0.50 up to 100K tokens in a prompt, five times that above. Sonnet 5.5: $2 and $10. Opus 5.5:
$4 and $20. Haiku 5.5 counts the same text as about 30 % more tokens.

## In pr-watch

The maintainer's own settings, not defaults for every install: a new install runs what that Mac's Claude Code runs.

| Session | The tree says | Today |
| --- | --- | --- |
| Dev runners: plan | Opus, high (small items medium) | queued: the plan/build split |
| Dev runners: build | Sonnet, high (small items medium) | Sonnet, high since 2026-10-15 |
| Dev runners: review of medium and larger items | Opus, high | follows the build's model |
| Dev runners: a failed build's one retry | Opus, high | queued: the plan/build split |
| Dev runners: doctor for a stuck runner | Opus, high | the runner's model |
| Full review of others' PRs | Opus, high | as the tree, since 2026-10-15 (Opus, xhigh before) |
| Recheck of others' PRs | Opus, medium | as the tree, since 2026-10-15 |
| Your first private review | Opus, high | as the tree, since 2026-10-15 |
| Your private recheck | Opus, medium | as the tree, since 2026-10-15 |
| Description-only pass | Sonnet, medium | as the tree, since 2026-10-15 |
| Conflict pass | Sonnet, high | as the tree, since 2026-10-15 |
| Failing-check pass | Sonnet, high | as the tree, since 2026-10-15 |
| Answering your session | Sonnet, medium | as the tree, since 2026-10-15 |
| Implementing a ticket (one row today) | Opus, high | as the tree, since 2026-10-15 |
| Planning a ticket | Opus, high | queued: the two ticket rows |
| Building a ticket | Sonnet, high | queued: the two ticket rows |

Haiku has no session of its own here: no session kind only reads. Its one place is a helper that finds files for
a plan session, at low. A trial, agreed 2026-10-15: once the plan/build split ships, the bug runner builds on
Haiku, high, for one week, its plans on Opus and its checks unchanged; then its parks, test failures and cost per
item are compared with Sonnet's.
