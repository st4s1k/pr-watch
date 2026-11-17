---
name: a-failing-check-gets-a-short-pass-that
date: 2026-10-08
section: product
state: in force
---

# A failing check gets a short pass that investigates it and suggests a fix; finding it is code.

The cards' read
already has each PR's failing checks (others' PRs and yours, required or not). One GitHub requires failing at a PR's
head queues one short session per (head, check), after the full reviews in its queue. It is decided as an event and
counted toward the daily limit. Code reads what the session needs (`bin/failingchecks/checkread.py`). It is the
job's attempts on the commit, its failed log's error lines and end, main's last runs of the same workflow, the
artifacts. The session reads the failing test and the code it runs. It writes per check a verdict (the PR, flaky or
infra) and what failed, why and a suggested fix. For others' PRs there is one fold per check. Its summary is the
check's line (`&nbsp;❌&nbsp;&nbsp;<b>test</b>
(required) — the verdict`, a `<br>` right after it, none at its end). The folds sit in a "Failing checks" section of
the triage note, edited in place. With no note yet, it is a comment of its own that the next note takes in. A check
that turns green leaves the section, and the section goes with the last one. For your PRs it is under the check's
line on the card, with Copy as prompt. Nothing on GitHub.
Then (2026-10-29), state machine step 5 part 4 is built (bin/checksession/, skill
pr-check). A required check of your PR that fails is run again once per head by PR Watch. It uses `gh run rerun <run>
--failed` (bin/checksession/checktell.py), at the turn, with Check pass (`investigate_checks`) on. Still red after
that, it starts `check-<ticket>-<repo>-<pr>`, with the check as its one job. The session stages its fix and runs
`check-staged` (PR Watch pushes, as for `fixes-staged`) or `check-call` (a call for the maintainer). One session per
PR, once per head and check, never while another job holds the branch. No check is told into a running session any
more. A pass's verdict no longer decides a rerun ("Judged flaky" is gone from the card). Your press on the card
(Re-run, a move to another session) stays.
No lock, approval or change request. `investigate_checks`, on by default, global
and per repo or author; Not reviewed gets nothing. The short passes are kinds in one table (`bin/shortpasses/`). The
card has no Send to channel, because the channels are gone. It starts when the review's pass ends. An idle question
window of its PR is closed for it (item "A failing-check pass starts when the review's pass ends"; the maintainer,
2026-10-21, auth #262: "yes, queue 1"). A likely cause named in the review never skips or shortens it.
Why: the maintainer: "if tests fail, comment with an investigation result and fix suggestion"; "can we include the
failing checks in triage, does it make sense?", then "yes"; "details in a spoiler plz", then "make the title the
spoiler instead of Details and add a space after the red cross"; an example built to it was accepted ("lgtm").
Then (2026-10-08), on #89 whose failing check was judged flaky and nobody re-ran it: "I see yellow and red, and I
don't see anybody fixing it".
**Your PR's red required check is yours to fix, whoever broke it** (the ticket-workflow skill's rule). Its verdict
names the fix, in this PR or in its own small PR to rebase on. It never says "not this PR" or "re-run" alone
(checks-end refuses one). Flaky only when one commit went red, then green, and a flaky test still gets a fix. Each
new failure of it on the same head (another attempt or run) gets a new pass. Others' PRs keep one per (head, check)
and their verdicts. The card drops "the choice is yours". Why: the maintainer (2026-10-08), on #89 red on attempts 1,
2 and 3 while the pass said "Flaky, not this PR: re-run the job": "you say not this PR, check the ticket workflow
about how we treat failing tests that are not ours".
**A timing test that climbs is "slower since <commit>", never flaky; main's runs show every attempt.** A timing
test (a measured number against a limit) gets its number read in main's earlier runs' logs (`checks-log`). A green
run's is its whole log. When it climbs run after run, the verdict is "slower since <commit>" with the numbers
("850 → 5090 ms"), never "flaky, re-run". Flaky only when one commit went red, then green. The pass never suggests
moving a failing test out of the required job. Every run it is shown (main's runs, `checks-runs`, `checks-summary`)
lists every attempt's result ("attempt 1 failure, attempt 2 failure, attempt 3 queued"), never only the newest;
`checks-log <run> --attempt <n>` reads an earlier attempt's log. A verdict that says "never flaky" is not re-run.
Why: on #74 (2026-10-08) a pass called a p99 of 5.09 s against 2 s flaky. It said main's run was "still queued"
after two failed attempts. It suggested taking the timing tests out of the required job, while the number had
climbed since a merged PR. The maintainer said "yes" to "slower since <commit> (850 → 5090 ms)".
**Your session may say its word on a check: it shows under the check and goes to no review.** A message that carries
only failing checks ends with the protocol and the check's own answer, never "Answer each finding". The command
`reply <repo> <pr>
check:<name> "<text>"`, for a check failing now, is kept under it on the card (a finding's thread's look). It waits
for nobody, and the ack and the owner stay. A new failure of the check shows none of the words on the earlier one. A
check not failing is refused, the failing ones listed. The page grows by 1121 bytes for it. tests/architecture.json's
dashboard_bytes raised. Why: on trading #198 (2026-10-12) the session acked the labeler check, found it needed no
change, and could not say so, because reply refused "check:labeler". The card kept it "on it" until the check passed.
**Only a check GitHub requires gets a pass, and no pass ever suggests splitting the PR.** One not required (a PR size
labeler) keeps its event line ("no failing-check pass (not required)") and its amber mark on the card. It gets no
pass and no fold in the Failing checks section; checks-start names only the required ones. Why: on trading #198
(2026-10-12) the pass twice suggested splitting the PR to turn the size labeler green. The maintainer said "yes" to
no pass for a check GitHub does not require, never a split.
