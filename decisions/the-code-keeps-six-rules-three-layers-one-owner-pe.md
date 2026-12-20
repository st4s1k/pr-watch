---
name: the-code-keeps-six-rules-three-layers-one-owner-pe
date: 2026-11-17
section: how-we-build
state: in force
---

# The code keeps six rules: three layers, one owner per fact, state machines as tables, outside writes through an adapter, one way to the app's own code through Prw, no shipped script (2026-11-17).

The rules ARCHITECTURE.md listed under "Rules the code follows". They are choices, so they live here; the map and the
owners table describe today's code and are in `docs/development/architecture.md`.

1. Three layers. `core` touches the outside world; a feature crate reaches it only through core; `prw` only wires. The
   crate graph is 7 deep, held by `code.rs` block `owners`, and it never grows. See "PR Watch has a plugin
   architecture" (the first form of the layers) and "The code is one tree of types under `App`; each job has one owner" (rule 5).
2. One owner per fact. State lives in `pr-watch.db`, written in one transaction each. A worker or a page never keeps its
   own copy. See "The code is one tree of types under `App`; each job has one owner".
3. State machines are tables. A new state is a row, and an enum case makes the compiler show every `match` that must
   handle it. See "The state machines get typed edges first, then a PR type and a ticket type" and "prw's tables are
   enums with rows as data".
4. Every outside write goes through an adapter's write side: a GitHub write, a git push, a Jira write, a notification.
   Each has its own test: `prw` run as a program with the fakes, which log what they were asked to do. See "The code is
   one tree of types under `App`" (only PR Watch writes on GitHub).
5. The page's one way to the server is `dashboard/ui/api.js`; each component reads one slice of `store.js`. See "The
   dashboard is built from components".
6. No script ships. What a script did is a `prw` command, and a skill that called a script calls the command. See "Every
   script that ships with the app becomes a `prw` command".

The five rules of the type tree (one root type `App`; each part owns its parts; each type has its own verbs; tell, don't
ask; the outside world at the leaves in `core`) are in "The code is one tree of types under `App`; each job has one owner".
Two tests hold the counts and only let them fall: `code.rs` block `code_shape` and block `owners`.

Why: the rules stood in ARCHITECTURE.md beside the map, and a rule that changes with the code's shape was kept with the
shape. The dev chat moved them here on 2026-11-17, so one place holds what we decided and another holds what the code is
today. No rule changed.

Then (2026-11-20), rule 3: every PR state answers every GitHub fact in one `match` with no `_` arm (`Fact` and
`Pr::answer` in `crates/features/pr`). "Ignore, the session owns it" counts as an answer, so a running step is still never
interrupted. A new state or a new fact does not compile until every pair is answered. Why: the rows were added one by
one, and a missing row was found by a stuck card, not a test. Merge refused had no row for behind main until 2026-11-19,
and four cards lost about 28 hours. On 2026-11-20, the maintainer approved the picture, noted it felt like patching a sinking ship, and approved the picks for `[state-fragile-7]` (topic state-fragile).

Then (2026-11-22, topic test-isolation), rule 4. An adapter's own test may call the adapter in `core` against the
fakes, with no `prw` process. The fake still logs what it was asked to do. The types above the adapter are tested alone
with the adapter mocked. Was: "Each has its own test: `prw` run as a program with the fakes". Why: every behaviour test
was an outside test, since a type's only seam was the program's edge. See "Each type is tested alone: its parts come in
through traits, and its test mocks them".
Then (2026-12-06). Outside systems sit behind interfaces shaped by PR Watch's needs, and ids that cross them are newtypes. The first three refactor items are queued (topic provider-ports). A rule that needs the time takes it as an argument. The other clock reads stay.

Then (2026-12-06, topic provider-ports-shape), rules 1 and 3. The concrete outside code moves out of `core` into one leaf
crate, `prw-adapters`, which only `prw` uses. A feature crate reaches the outside world through a port in `core`. The
`owners` block in `code.rs` takes the new crates. A flow's rule returns a `Decision` of table changes and outside
actions. See "PR Watch moves to a pure core one flow at a time, the ticket flow first, behind three ports shaped by its
needs".

Then (2026-12-20), rule 5: the window calls the app's own code through typed methods on `Prw` and reads typed `Slices`
over `prw-answers`, with no string routes or double JSON encoding. `prw read` keeps one 48-address GET table in
`ReadPath`. Was: "The page's one way to the server is `dashboard/ui/api.js`; each component reads one slice of
`store.js`." Why: the old web API file and local HTTP server are gone, and string routes hid version, model, and
update-status mismatches that typed Rust calls catch at compile time.
