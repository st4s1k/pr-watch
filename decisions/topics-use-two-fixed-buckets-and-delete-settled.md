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

Then (2026-12-24): every `State: open` topic must have an owner moving it.
A topic stays `State: open` only while a dig is queued or running, or while an item on its `Tracks` line is active.
When a dig writes `## Dig`, the dig runner flips `State: open` to `State: asking`, keeping any priority or note.
Release scan stops open directly as `State: asking, high`.
When the last tracked item finishes in `queuedir done`, `queuedir done` flips that topic from `State: open` to `State: asking`.
`topics::invalid_states` reports any `State: open` topic that has no active dig and no active tracked item in `Build errors`.
Dead `settled` and `closed` state branches are removed.
Why: finished digs, release stops, and shipped topics stayed hidden in folded `Open` with no badge. On 2026-12-24, the maintainer chose enforcing owner-driven transitions and flagging ownerless `Open` topics in `Build errors` over a partial patch.
