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

Haiku 5.5: $0.10 and $0.50 up to 100K tokens in a prompt, five times that above ($0.50 and $2.50; cache reads $0.05).
Sonnet 5.5: $2 and $10 (cache reads $0.10). Opus 5.5: $4 and $20 (cache reads $0.20). A Claude Code session passes
100K tokens of context soon, so there Haiku costs about a quarter to a half of Sonnet, not a twentieth. All three
count text alike; Haiku 5.5 counts about 30 % more than Haiku 4.5 did.

## Haiku 5.5, from Anthropic's own pages (checked 2026-10-15)

- Made for classification, routing, extraction and subagent tasks. Medium is its default, "including agentic
  coding"; high "suits knowledge work, longer agent tasks, and strict instruction following". Xhigh in long chats
  sometimes puts the whole answer in its thinking and ends with nothing shown.
- In a long coding-agent prompt it can stop early and hand the task back, and at low or medium it can call a change
  done without running a check. Anthropic gives a paragraph for each; a build on Haiku gets both in its prompt:
  "Keep working until everything the user asked for is done, and only stop to ask when you can't go on without the
  user or before a risky step. When the work the user asked for is done and checked, stop and report. Don't add new
  features, docs, or refactors that weren't asked for. If you think one would help, mention it at the end instead of
  doing it." and "When you change code that can be run, built, or type-checked, run a real check that exercises the
  change before reporting it done: the project's tests, type-checker, or build, or the changed command itself. A
  syntax-only check, or a check command that failed to start, does not count. Only if no real check can run here,
  say which one you did not run and why instead of reporting the change as done."
- It does not read Opus 5.5's or Sonnet 5.5's hidden thinking; they read its. So a plan handed to Haiku must be
  written down, as the plan/build split does.
- Its safety checks can refuse a request (cyber, bio and others), with no fallback to another model.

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
