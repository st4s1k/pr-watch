---
name: the-refactor-lane-makes-the-code-better-and
date: 2026-11-08
section: how-we-build
state: in force
---

# The Refactor lane makes the code better and changes no behaviour (2026-11-08).

The Rust lane is the Refactor lane
(tools item rust-lane-becomes-improve-lane). Its queue is `dev/queue/refactor/`, its runner `pr-watch-refactor` (builder 2
`pr-watch-refactor-2`), its folders `refactor` and `refactor-fix`, its queue.log tag `[refactor] `. Its items make the Rust
code faster, simpler or closer to Rust's own idiom. Each names its gain as a number (ms saved, lines deleted, lints
cleared). An item changes no behaviour, so its tests pass unchanged. No number, no item. That keeps the lane from
rewriting working code without end. Its push is released at once, like the app's and the bugs' (2026-11-06). Then: see
"Shipping never waits for the full suite". The port's items left the lane. A bug goes to the bugs lane; a behaviour,
feature, parity or polish item goes to the app lane. Both lanes build Rust and ship it as the Refactor lane does. That
is the cargo check (fmt, clippy, nextest, doctests), the rebase with a short session on a clash, and the release.
Their build prompts carry the cargo words too (`runner/ts/cargo.ts`, CARGO_NOTE). On 2026-11-08 twelve items moved
with their queued time and needs. To app went backups-kept-7-days, pr-review-two-checks, prw-skill-rename,
rust-fixed-words-pass-writing-check, rust-session-screen, rust-start-pass-prints-mergeable-state,
session-names-widest-scope-first, subtask-run-dot, and from later settings-pages-ux-check. To bugs went
fixing-no-session, rust-usage-follows-plan, and from parked linux-test-command. Five stayed: row-sender-test,
typed-pr-step-events, one-private-door-per-machine, job-trait, pr-ticket-types. A fix item the daily systems run and
the errors loop queue now goes to the bugs lane. Older lines here that say the Rust lane mean this lane before the
rename. The lane's finder pass (new items from clippy's pedantic lints, the slowest checks and requests, the biggest
files and functions) is not built yet.
Then (2026-11-10, the dev chat): the finder pass shipped on 2026-11-08 (9ce3608ef, `dev/runner/ts/finder.ts`). It
runs only on an empty lane and reads the lints and file sizes, with no model.
Why: the maintainer, 2026-11-08 00:32: "move rust items to the other queues, including parked and later, and rename the
rust queue to Improvements how we planned, cause we got rid of python already". The item first picked the name Improve.
Then (2026-11-08 00:53): the name is Refactor, key `refactor`. The maintainer's "ok" to the pick "Refactor: the standard
term for same behaviour, better code".
Then (2026-11-08, the dev chat added it). settings-pages-ux-check went to the app lane by that rule. It is polish and
changes what people see. Its 2026-11-06 12:59 yes asked for the Improve (now Refactor) lane, so the maintainer may send
it back.
Then (2026-11-08 03:54). The Refactor lane has one builder. The maintainer said "don't need this anymore" about the empty
"In flight, builder 2" card. The switch is `"refactor": {"builders": 1}` in `dev/state/sessions.json`, and
`pr-watch-refactor-2` is stopped. Set it to 2 to bring builder 2 back.
Then (2026-11-09 13:20) a refactor item may change a test's call line when a function becomes a method. The
inputs and the expected values stay the same, and nothing else in a test changes. See "The code is types with methods".
Then (2026-11-10 02:25). The Refactor lane plans its M and L items, as the other lanes do. Its L plans run on Fable
5.2 at high. Was: no plan at any size, a leftover of the Rust move (`noPlan` in buildloop.ts). Why: a refactor's
tests pass by rule, so a wrong shape fails no test and shows nowhere. The plan is the one place to catch it. The
maintainer said yes at 02:24.
Then (2026-11-12, the dev chat, the maintainer remote): the finder pass is the lane's scheduled code scan, and no
second job reads the queue. It runs when the lane holds under 3 items. It reads more measures: long functions, slow
tests, the shape guard's counts and unused dependencies. At most once a week a Fable 5.2 session at high reads the
three worst crates and writes at most three items. A read of all the code stays a dig by hand. Was: only on an empty
lane, lints and file sizes, no model. Why: the groom already owns the queue, so a new job would be a second writer of
the same items. Counts cannot see a wrong owner or bug-prone code, so a model reads the short list. The lane is one
chain of 13 items today, so the pass does not run and costs nothing. Not taken: `cargo-llvm-cov`, `cargo-mutants`,
`cargo-udeps` and criterion, since each needs a full or repeated build on this Mac. Tools item finder-grows. The
maintainer may undo it with a word.
Then (2026-11-22, topic test-isolation, the dev chat from the maintainer's words): a moved test is allowed. The Refactor
item "Each type is tested alone" moves an outside test to the type's own unit test, so its tests do not pass unchanged.
The behaviour stays: a moved test keeps its behaviour name, and the part lists old test name to new test name. The gain
is minutes and flaky tests, counted in the part's last line. Was: an item changes no behaviour, so its tests pass
unchanged. See "Each type is tested alone: its parts come in through traits, and its test mocks them".
Then (2026-12-17, topic what-keeps-bad-code-out): the finder also counts bug fixes per shipped file in the last 30 days.
This extends the 2026-11-12 rule. It only picks and orders the weekly read's crates and files. It never makes an item.
Why: on 2026-12-17, the 100 most fixed files held 14 % of lines and got 30 % of later fixes. The 100 biggest files held
22 % of lines and got 23 %.
