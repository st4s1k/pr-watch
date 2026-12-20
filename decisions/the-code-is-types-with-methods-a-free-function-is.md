---
name: the-code-is-types-with-methods-a-free-function-is
date: 2026-11-09
section: how-we-build
state: in force
---

# The code is types with methods; a free function is for a handler, `register`, `main`, word dispatch or a pure helper (2026-11-09).

A function whose first argument is a state folder, a connection, a `Ctx`, a repo or a card is
a method of a type. A list or a map with functions of its own is a newtype, with `Deref` and never `DerefMut` on a
type that keeps a rule. Settings are read once per check, request or command into a typed `Settings`. Traits stay at
the edge, and a closed set of kinds is an enum. One type per file and newtypes apply to new code and to code a build
moves. Old files are reshaped by Refactor items, about 15, in the order of `dev/topics/code-composition.md`. A guard
test comes first. It counts per crate the free functions on a context type, the collection aliases and the tuple
arguments, and its baseline only goes down. Items that touch over 100 files (`Settings`, `StateDir`, the `keep`
tables) build only while the app and bugs queues are empty. Why: the crates hold about 3,400 free functions and
about 440 methods, and 538 functions take `state_dir` first. scenario-rs, the maintainer's own project, keeps these
rules where it was written with care, and lost them where it grew fast with no check. On 2026-11-09 at 12:47, the maintainer wanted more composition across the whole project instead of loose functions. At 13:20, they approved call-line changes, quiet lanes, guard first, and new and moved code (topic code-composition).
Then (2026-11-13 02:56, rust-file-shape): a type's file holds its struct, all its impls and its trait impls. A new
method goes in that file, never in a new one. A folder is a module for one job, and its files are that job's types. A
folder with no job of its own, or with one file, moves up a level. Tests leave the type's file. It keeps
`#[cfg(test)] #[path = "tests/<type>.rs"] mod tests;` and the tests sit in `tests/` beside it. A crate's testsuite is
one file per feature. A file over about 800 lines means the type has too many jobs. The type splits into smaller
types, one job each, each in its own file. The file is never cut by line count (the maintainer, 02:57). The split is
composition. The big type holds the smaller ones as fields and hands calls to them. No `Deref` to fake a parent type.
No big trait whose default methods stand in for a base class (approved at 02:58 for composition over inheritance). This holds in the app and the devboard. Why: the app has 1004 Rust files and the devboard 544, half with no type. `Card` has impls in 9 files and `StateDir` in 18. Refactor items kept methods where the functions sat, so each added a file. Inline tests make every read of a type load its tests. At 02:26, the maintainer asked for fewer, struct-centric files in Rust. Then 02:53 folders stay to group a responsibility and to scan by eye. Then 02:55 tests go in their own folders to save tokens, approved for queuing at 02:56.
Then (2026-11-22, topic test-isolation): "Traits stay at the edge" now means each part a type is composed of. A type that
works gets its parts through its constructor as traits, so its test mocks them. Plain data, pure functions and enums
stay without a trait. Was: a trait only for the outside edge. Why: on 2026-11-22, the maintainer noted composition over inheritance lets tests mock results. See "Each type is tested alone: its parts come in through traits, and its test mocks them".
