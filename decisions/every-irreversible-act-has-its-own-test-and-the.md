---
name: every-irreversible-act-has-its-own-test-and-the
date: 2026-10-30
section: how-we-build
state: in force
---

# Every irreversible act has its own test, and the page's controls are listed before the switch (2026-10-30).

Two
cheap safety nets for the Rust move. (1) Every irreversible act prw does gets its own outside test, on top of the
one end-to-end test per item. The acts, one by one. A git push with a lease (it refuses when a teammate's commit is on
the branch). A rebase's force push. A merge (refused while a required check is red or a review asks for changes). A
GitHub comment or review post (never an approval where the rules say comments only). A Jira write (a comment, a
move). Each test sits in the item that does the act (rust-pr-actions, rust-reviews, rust-tickets, and rust-chat for
the New ticket chat's Create). It runs `prw` as a program, with real git on temp bare remotes and the fake gh and fake
Jira. See dev/specs/rust-migration.md, rule 4 and "Tests". (2) Before the switch, one agent pass lists every control
of today's page, card by card. These are buttons, switches, inputs, menus and links, from dashboard/ and its routes.
It checks each one in prw. A control prw lacks becomes a line in rust-switch's checklist and is built before the
switch. It is a list read against the code, not a run beside the old app (rust-switch; the spec's "The switch").
Why: the maintainer, 2026-10-30, after asking for "good and questionable decisions", answered a quiz, "Which cheap
safety nets go into the Rust plan?", with "Test each irreversible act (Recommended)" and "Controls list before switch
(Recommended)". The list answers a loss found by chance that day. The board's move to the egui window (25eb5cbb0)
silently lost the usage number boxes.
Skipped: a third proposal, "switch with the writes off, one turned on per day" (Auto-push, Auto-merge and automatic
reviews off at the switch), got "Skip it". So did a smaller version, three switches off for one day. Why: "the one
switch per day on is going to impact my work, if the auto-review is off or something, do I have to do it manually? how
many switches and how many days?" The rule stays "The Rust move is ripped off like a bandaid": cheap, fast, fixed
forward.

Then (2026-11-22, topic test-isolation): the act list stays, and each act's test calls the adapter in `core` against
the fakes, with no `prw` process. Was: each test runs `prw` as a program. One start-to-end test per feature stays as a
wiring test. See "The code keeps six rules", rule 4, and "Each type is tested alone: its parts come in through traits,
and its test mocks them".
