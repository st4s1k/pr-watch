---
name: each-type-is-tested-alone-its-parts-come-in
date: 2026-11-22
section: how-we-build
state: in force
---

# Each type is tested alone: its parts come in through traits, and its test mocks them (2026-11-22).

A type does one job and gets the parts it is composed of through its constructor, as traits. Its test mocks those
parts. It asserts only what leaves the type, which is a call to a part with its words, or a value it returns. It never asserts a
private helper. A store or file type's own test uses the real thing, an in-memory SQLite and a temp folder, because
that is its job. Every other type mocks the store and the disk like any other part. Plain data and pure functions are
not parts and stay real. An adapter's own test calls the adapter in `core` against the fakes, with no `prw` process.
An adapter is a GitHub write, a git push, a Jira write or a notice. This holds in every language and for every session that loads
prw-tests, and the skill says so. The app is the first to carry it out.

How, from the dig in topic test-isolation (option A):
- Role traits in `core` for the outside, owner traits in the lowest feature crate that knows their types. `mockall`
  makes the mocks, behind a `mocks` feature of `prw-core`; a feature crate lists it in `[dev-dependencies]`, so a
  release build never compiles a mock.
- `dyn` injection through each constructor, as the three seams and the devboard's 36 Worlds already do. Not generics,
  since a type parameter would climb the whole tree. Not hand fakes for everything, since they drift; they stay where a
  fake keeps state. Not a part in `Ctx`, a service locator that hides what a type needs.
- A read is a stub, with no count or order. A command the type sends is asserted with its words, once.
- The Refactor item "Each type is tested alone" carries it out in 15 parts, one per session, after the egui window
  ships. The devboard's five fat Worlds split in their own item after it.

Why: the maintainer, 2026-11-22: "do we have separation of concerns? like interfaces (traits), so that we can test
behavior in isolation?", then "in java (broadly speaking, including frameworks and testing libraries) you can put an
interface on every type, and having composition over inheritance allows us to mock results, avoiding testing one thing
multiple times, we test the layer / type in isolation, it's own responsibility", then "if we don't mock, we risk having
giant tests testing everything a method has and uses in that struct". When the dev chat said Java was only the
example, the maintainer: "it's not about java, it's about clean code and clean testing". The dig found why the tests
are giant. A type opens its own GitHub, git or Jira inside a method, so the only seam is the program's edge. That is why
1,739 tests run `prw` as a program. The rule said "mock only at a boundary", and the boundary was the program's edge. The
maintainer said "yes to all your picks" (topic test-isolation, [test-isolation-1] and [-2]), picked the database and
disk answer, and said to wait for egui ("I want only egui to be building", 2026-11-21).

Was: prw-tests said "Mock only at a boundary". That meant what crosses to another service, the clock, the network or the disk.

Then (2026-12-06, topic provider-ports-shape). A pure decision function takes a plain snapshot, so its test passes
plain values and mocks nothing. A shell and the three ports keep their trait mocks. See "PR Watch moves to a pure core
one flow at a time, the ticket flow first, behind three ports shaped by its needs".
