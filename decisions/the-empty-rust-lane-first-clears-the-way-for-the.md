---
name: the-empty-rust-lane-first-clears-the-way-for-the
date: 2026-11-06
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The empty Rust lane first clears the way for the Python's end (2026-11-06).

The maintainer said yes to five picks on
2026-11-06, four at 12:55 and the fifth at 12:59. They come from the dig in `dev/topics/queue-empty-next.md`.
(1) Start now. Four tools items go first. The Rust 2 note names its own folders. A parked item leaves no base for the
next one. A run of `tests/run.sh` with no such file passes with no test. The cargo check finds the workspace at the
root or in `rust/`. Then "Parity check, once" part 3 is unparked, with these as its needs. It runs the old app, and the
Python's end deletes that app. Then python-goes runs. Commit 21af1de is its part 1 and is replayed, not built again.
Its part 2 renames `rust/` to the usual layout, with Cargo.toml and Cargo.lock at the root and the parts under
`crates/`. It touches `dev/` for the paths. It needs the parity run and the three runner fixes. Every fold and cut the
dig listed for Later is done with it.
(2) "Jira time and assign" is queued right after the parity run. Its hold behind the port (2026-11-04) ends.
(3) After python-goes, the tests job and the tests runner run `cargo nextest`, not Python (item
tests-job-runs-nextest). They stay paused until the maintainer resumes them.
(4) The ticket board plugin moves its logic to `prw` commands. That is reading Jira, syncing and sorting. The pane and
the hooks that Claude Code must load as JavaScript stay. The item waits in Later beside the dev tools move
(ticketboard-logic-to-prw). It adds a case to the one TypeScript exception in "Rust for everything but UI".
(5) Every Settings page gets a thorough ux-check, as a polish item in the Improve lane. It waits until the Rust lane
is renamed and works (settings-pages-ux-check, in Later, with a need on python-goes).
Why: the port is nearly done, and the Python can go only after the parity run. The runner fixes block both, so they go
first. The maintainer asked to start right away.
Then (2026-11-08): (5) is moved to the app lane, see "The Refactor lane makes the code better and changes no behaviour".
Then (2026-11-22): its item (4) is dropped. The parked item ticketboard-logic-to-prw is removed, and the `prw ticketboard`
words and the crate go with the ticket board's move to its own tool ("The dev tools are part of the repo, as `dev/`, with
every commit kept."). Why: on 2026-11-22, the maintainer asked to keep this tool separate and independent.

Retired (2026-12-22): its five picks are done, moved or dropped. Two rules came out of them: "Rust tests run under nextest everywhere" and "PR Watch logs the time worked on each subtask in Jira by itself".
