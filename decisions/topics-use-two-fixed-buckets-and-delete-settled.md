---
name: topics-use-two-fixed-buckets-and-delete-settled
date: 2026-12-12
section: how-we-build
state: in force
---

# Topics use two fixed buckets, `Needs you` and `Open`, and settled topics are deleted once saved (2026-12-12).

The devboard groups topics into two fixed buckets instead of reading arbitrary words after `State:`.
`Needs you` holds `State: asking` topics that wait for the maintainer's pick or answer, such as groom delete proposals and design quizzes.
`Open` holds `State: open` topics for undecided work or ongoing multi-step investigations.
The reader skips non-topic notes `away.md` and `handover-agy.md`.
Any other `.md` file in `~/.pr-watch-dev/topics/` with a missing or unrecognized state appears in `Build errors`.

Before deleting a single-item topic, `/settle` checks that builder facts are in the item, rules in `DECISIONS.md`, and lessons in `dev/memory/`.
`settle save` then deletes the topic file outright instead of moving it to `topics/done/`.
Multi-step topics stay `State: open` until their final item is queued, so benchmark and dig context stays available.

Why: dynamic buckets spawned stray folds like `in`, `done`, and `no state`, and archived topic files piled up after their items shipped.
On 2026-12-12, the maintainer asked for deterministic buckets, deleting topic files once an item is created, and approved this plan with the caveat addressed.

Then (2026-12-22, kept from the rule this one replaced): only `Needs you` starts open, and `Open` starts folded. After that the board keeps your own folding.
