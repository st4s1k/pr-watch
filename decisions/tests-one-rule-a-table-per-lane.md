---
name: tests-one-rule-a-table-per-lane
date: 2026-10-27
section: how-we-build
state: in force
---

# Tests: one rule, a table per lane (2026-10-27).

The builder's copy is BUILDING.md's "Tests" section; the runner pastes
it into the app and bugs build prompts from the base commit (`dev/runner/ts/testrules.ts`). The app and bugs build
prompts hold no other copy.

| Lane | Rule |
| --- | --- |
| app (features) | Fully covered: each behaviour, each "What you'll see" and "Expected" line gets a test, written first and seen failing. A look line gets its component or page test too. |
| bugs and tools | A test that fails without the change, only where a break hurts (pushes, merges, replies, state, a runner, the queue); none for looks. |
| page tests | Parked until maintenance, apart from the feature exception above and the tests queue fixing old ones. |
| tests job | The release runs the full suite on main's head before it tags; a failure goes to the tests queue. The tests job only scans each new release (SonarQube, bundled files). |

Why: the item's own words, the maintainer, 2026-10-27: "no, drop test-later, queue it". The rule sat in eight places, so
the 2026-10-26 "features fully covered" change reached builders by a side note. The `.test-later` switch (builders write
tests and run none) is gone. Builders always run the tests they write.
Then (2026-11-10): no test for words, markup or CSS, and a page test only where a control is pressed. The runner
refuses a browser test in a bug or tools commit. The 35 page tests that press nothing go, with the other dead tests
(a 122 s wait, duplicate parity tests, two timing tests). Why: on 2026-11-09 tests ran 588 of 1,020 minutes from
07:00 to 24:00 and caught 2 real failures in 60 runs. The maintainer picked "No page test" at 00:33 (topic
too-many-tests).
Then (2026-11-19): a test fails only when the behaviour it names breaks, never on an unrelated row, count or value.
A test whose behaviour another test owns is deleted, not fixed. Abstract only repeated setup, the check stays in the
test. A devboard test finds a control by its card and row. An app test builds a session id through `Job::name()`.
The rules sit in the prw-tests skill and BUILDING.md's Tests section. Why: on 2026-11-18 a test of the groom sweep
broke when an unrelated row left the Jobs card (topic overtesting). The topic settled on option B with
these two rules; the dev chat added this line.
Then (2026-11-22, topic test-isolation): the general rule is "Each type is tested alone: its parts come in through
traits, and its test mocks them". It sits in the prw-tests skill and BUILDING.md's Tests section. Only an adapter's own
test uses the fakes.
Then (2026-12-03): the ticket state machine gets a proof set in Rust, in `crates/features/tickets/src/tests/proof.rs`. A
loop checks every step and event pair through `Ticket::advance`. A property test with `proptest` and
`proptest-state-machine` checks random sequences of events and mocked Jira answers against the four rules. Why: two
merged tickets with a `By hand:` part read "Done · nobody", and one missed its left-by-hand note. The maintainer picked
`[state-proof-1]` on 2026-12-03, saying "ok" and "still lean is the hype now, and formal verification seems like the
next step in testing an app is robust". Later, a Lean proof of a small stable core of the machine may follow once the
machine stops changing.
