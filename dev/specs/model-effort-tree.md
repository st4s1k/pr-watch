# Choosing a model and an effort

From the three articles the maintainer sent on 2026-10-15 (Haiku 5.5; Haiku 5.5 against Sonnet 5.5; Opus 5.5),
then Anthropic's own pages they sent the same day: prompting Haiku 5.5, Sonnet 5.5 and Opus 5.5, prompting best
practices, reducing hallucinations, consistent output. Prices, default efforts and how thinking carries between
models are checked against Anthropic's docs. The benchmarks and the community tests are the articles' own and
unchecked.

## The tree

Ask in order. The first yes decides.

1. **Only finding or reading files, no judgment?**
   Haiku, low. Nothing else goes on Haiku: it skips rules in long prompts and calls correct things bugs.
2. **Judging work, or a wrong answer costs a lot?** A review, an audit, a plan, an unclear ticket, why something
   fails, a design.
   Opus, high. Medium when the task is small and its files are named. No xhigh: Anthropic keeps it for work where a
   test showed it helps.
3. **Is there a written plan?** The files, the change in each, the tests.
   Sonnet, high. Medium for a small item, scaffolding, or a fix whose cause is known. Anthropic starts a clear coding
   task at medium, but at medium a long task stops to ask more often. A runner's build is long and nobody answers.
4. **Clear and small, but no plan?** A bug with its stack trace, a plain change.
   Sonnet, high.
5. **Anything else:** Opus, high, to write the plan. Then step 3.

## When it goes wrong

- Sonnet at high fails twice on the same thing: go to Opus at high, not Sonnet at max.
- No max by default. It costs several times high for little more. A dev runner runs on the model and effort shown in devboard Settings. No hidden switching occurs (2026-11-26, keeping model picks in the UI). On Fable's limit it stops and waits for the reset. A dig never runs on Fable (2026-11-16). A dig that would need max runs on Opus at xhigh. A review has its own row (below).
- No Opus at low. Sonnet at medium is faster, cheaper and better.
- Moving a session from Opus to Sonnet drops Opus's hidden thinking. Write the plan down first, in a file or in the
  conversation. PR Watch's restart at Build it keeps the conversation, so the plan stays.
- To make a session think less, lower its effort. A line in its prompt asking it to think less does not work
  reliably.
- `opusplan` runs Opus only in plan mode. A runner's session never enters plan mode, so there it is only Sonnet
  (tested 2026-10-15).

## Each effort

- **low:** search and short answers. Not on Opus.
- **medium:** Opus's default in the API and Anthropic's start for it (Claude Code here runs Opus at high, the
  maintainer's setting since 2026-10-15; xhigh before). Small builds on Sonnet.
- **high:** Sonnet's default. The default for real work: the model reproduces the bug and tests edge cases first.
- **xhigh:** only where a test showed it helps. Opus 5.5 thinks more per turn there than Opus 5 did; Sonnet starts
  its own review rounds.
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

## Sonnet 5.5 and Opus 5.5, from Anthropic's own pages (checked 2026-10-15)

- **Sonnet:** high is its default. For coding with tools Anthropic starts at medium when the task is clear, high when
  it is harder or longer. The hardest long work belongs on Opus.
- **Sonnet at low or medium** may stop to ask before a long task is done; at low it may call a change done without a
  check. At every effort it adds tests, docs and small files nobody asked for, more at higher effort. A build on
  Sonnet at medium or low gets Haiku's two paragraphs above (Anthropic gives Sonnet the same text).
- **Sonnet at xhigh or max** starts its own rounds of review, with reviewer agents when it can. Anthropic's line "When
  the work the user asked for is done and its checks pass, stop and report. Don't start extra rounds of review or
  hardening on your own, and don't launch reviewer sub-agents unless the user asked for a review." cut the cost by
  about a third at max, with the same quality.
- **Opus:** medium is its default. At medium it matches or beats Opus 5 at high on coding and knowledge work; at low
  it comes close on several coding tests, for much less. At the same effort it thinks more per turn than Opus 5, most
  at xhigh and max.
- **Opus alone on a long task** may end a turn with a report while work is still owed: a summary that names the next
  step but does not take it, an offer to go on, a list of decisions that block nothing. With nobody there, the work
  stops. Anthropic's fix has two parts: a standing paragraph in the prompt from its first message, and the harness
  naming the still-open items and saying go on, at most two or three times. It concerns every Opus session that runs
  alone: PR Watch's reviews, implementing a ticket, and the runners' plans (the plan/build split has shipped, since v1.174.2).
- **Changing the effort partway** through a session throws away the prompt cache for that turn. So does changing
  the model, as PR Watch's restart at Build it does: the first Sonnet reply reads the whole conversation at full
  price once.
- The pages on hallucinations and consistent output change no model or effort. Their main advice for us, check
  each claim against a source and drop it when none holds, pr-review already does: a finding is posted only after a
  pass whose only job is to disprove it.

## In pr-watch

Numbers decide which model a job gets, not distrust. The 2026-09-29 review kept Opus only because small items cost about 0.1 % of a week on Opus. The 2026-10-15 tree moved builds to Sonnet because smaller models perform well with a solid plan. The plan/build split is judged once, by cost in %, time and parks against the week before (no week-long watch: pet project); or not at all.

Each provider has best-fitting defaults per session kind (`ProviderInfo::default_for`, reading each provider's `DEFAULTS` and `fallback_default`), stored under `auto_review.models.<provider>.<kind>`.

| Session | The tree says | Today |
| --- | --- | --- |
| Dev runners: plan | Opus, high (small items medium); searches with Haiku | Where Plan says By size. S Sonnet medium; M Opus medium; L Opus high; XL Fable high. Haiku search since 2026-10-24 |
| Dev runners: build | Sonnet, high (small items medium); searches with Haiku | Where Build says By size. S Sonnet low; M Sonnet medium; L Sonnet high; XL Opus high. Haiku search since 2026-10-24 |
| Dev runners: review of L, XL and multi-part M items | multi-part M, L and XL Opus high | the runner starts the review itself on the Review row of By size (Settings) since v1.417.0; never Sonnet or Haiku |
| Dev runners: a failed build's one retry | Opus, high | removed 2026-11-27 (no model switch under the hood; the maintainer, 2026-11-26) |
| Dev runners: doctor for a stuck runner | Opus, high | its own Jobs row (model, effort, source) since v1.313.2 |
| Full review of others' PRs | Opus, high | as the tree, since 2026-10-15 (Opus, xhigh before) |
| Recheck of others' PRs | Opus, medium | on Claude, falls back to Sonnet, medium (since v1.406.0) |
| Your first private review | Opus, high | as the tree, since 2026-10-15 |
| Your private recheck | Opus, medium | on Claude, falls back to Sonnet, medium (since v1.406.0) |
| Description-only pass | Sonnet, medium | on Claude, defaults to Haiku, low (since v1.406.0) |
| Conflict pass | Sonnet, high | on Claude, falls back to Sonnet, medium (since v1.406.0) |
| Failing-check pass | Sonnet, high | as the tree, since 2026-10-15 |
| Answering your session | Sonnet, medium | as the tree, since 2026-10-15 |
| Planning a ticket | Opus, high | Settings Model per kind, since v1.174.0 (no Haiku search: dropped 2026-10-24, too small a saving) |
| Building a ticket | Sonnet, high | Settings Model per kind, since v1.174.0 |
| Dev chat's agents: queue edits, checks | Sonnet, high (small edits medium) | as the tree, since 2026-10-24 |
| Dev chat's item agent | Opus, high; it starts on the lane's Plan setting | since v1.382.1 |
| Dev chat's build, dig and mockup agents | Sonnet, high | since v1.382.1 |
| Dev chat's agents: design debates, hard bugs | Opus, high | as the tree, since 2026-10-24 |
| Dev chat's agents: work that would run at max | a plan or a decision on Fable at high, research on Opus at xhigh, and Opus at xhigh on Fable's limit | guard agent-max, since 2026-11-10 and 2026-11-16 |

The dev chat's agents ran on Opus by inheritance until 2026-10-24: 94 of them took 8.4 % of a week, mostly queue
edits. A fork always runs on the chat's own model, so work for another model goes to a `work` agent with its model
set (chosen on 2026-10-24: Sonnet for normal tasks, Opus for hard ones). Never a general-purpose agent: it has no
turn limit, and the guard `agent-turns` refuses it (91 refusals on 2026-12-21, while the skill `model-picker` still
named it).

Haiku measured 2026-10-24 on past cases with known answers, one small call each: sorting PR Watch's error records
into bug or noise agreed 68 % (9 of 32 bugs called noise); telling a flaky test from a real failure by its log
agreed 54 %, a coin flip (the rerun decides that, not the log). Neither job goes to Haiku. The Description-only pass (`description`) defaults to Haiku, low on Claude since v1.406.0. Elsewhere, Haiku's place is the search helper of runner plans and runner builds (ticket planning dropped 2026-10-24), and only for finding a place: "where is X" in this repo, answered with file:line (Agent tool, model "haiku", subagent_type Explore; the built-in Explore agent runs on the session's own model, not Haiku). Not for every caller or user of a name (grep or find-usages: Haiku cannot prove it found all), not for how things relate across repos or services (the session does that on its own model). The bug-runner build trial agreed 2026-10-15 was dropped by the maintainer on 2026-10-24 before starting. The numbers: search and reading is 17 % of the runner's cost and 26 % of it led nowhere, so the saving is about 1-3 % of a week; ticket sessions 0.1-0.25 %; reviews 0.2-0.4 %, not done.
