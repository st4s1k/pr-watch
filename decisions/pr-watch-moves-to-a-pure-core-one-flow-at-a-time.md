---
name: pr-watch-moves-to-a-pure-core-one-flow-at-a-time
date: 2026-12-06
section: how-we-build
state: in force
---

# PR Watch moves to a pure core one flow at a time, the ticket flow first, behind three ports shaped by its needs (2026-12-06).

A flow decides in a pure function. The function takes a plain snapshot and returns a `Decision`, which holds the
database changes and the outside actions. The changes commit in one short transaction, with the state's version pinned.
The actions run after the commit, outside the transaction.

- The ticket flow moves first. Another flow follows only when the ticket flow shows that its tests got simpler. Then the
  flows move one at a time.
- `prw-core` splits by how often its parts change. `prw-types` holds the ids and plain values. `prw-store` holds the
  database. `prw-action` holds the command words and the wire. One leaf crate, `prw-adapters`, holds the GitHub, git,
  Jira, Claude, agy and host code. Build times are measured before and after the split.
- Three ports sit in the shell. They are the model provider, the ticket board and the git host. Each port has the
  methods PR Watch needs. A read of many keys runs 4 at once, and an adapter that can batch does it in one call.
- The git host port names no host. Only the GitHub adapter is built.
- Skills and prompts read GitHub through `prw` commands, never through `gh`.
- There is no outbox, no shared lock manager, no workflow engine and no shared runner of actions. File locks, the
  `prw host` sockets, the reply machine and the pinned version cover each race that the dig found.

Why (2026-12-06, topics provider-ports and provider-ports-shape). The maintainer asked for a core that knows only itself
and holds the ports. One edit to `github.rs` in `prw-core` rebuilt 30 crates, and that file changed 19 times since
2026-11-22. The ticket tests built 8 kinds of mocks. A pure decision is tested with plain values. The flows already keep
their state machines as tables, so the step is small. The dev chat picked later for the skills, because no second git
host is planned. The maintainer picked now, so the port rule holds in the skills and prompts too. "No outbox: the door is
the outbox, and a write that waits is a state of its owner's machine" stays in force.

The downside is that two styles live side by side while the flows move. The ticket flow is pure, and the fix flow still
mocks its parts. The skills, the prompts and the guard change 24 files now, for a host that is not planned.

Then (2026-12-07, the plan's): `prw-store` sits above `prw-core`, not below it. The door reads `table::Registry`, and the
kept rows name `Kind` and `Settings`, all in the core. So a store edit rebuilds the store and the 24 crates that name it,
and never the window.

Then (2026-12-08, the build's): the adapters crate comes in two parts. The first moves the GitHub, git and Jira adapters.
The second moves the programs, the session host and the notices. Two feature crates build the session host and the
programs themselves, and two send notices directly, so they take ports first.

Then (2026-12-08, the plan's): `prw-host` names `prw-adapters` too, because the session host and its client share one
wire format. A notice of an error goes through the notifier that `prw` sets at start. A feature test sets none, so it
sends nothing.

Then (2026-12-08, the plan's): the model provider port is `Provider`, with the three calls that go out: a message, a
one-shot turn and the plan read. `HostProvider` in `prw-adapters` builds it. `CliProvider` stays in the core, because
the guard, session and settings tests give it real hook payloads and fake programs. Its sign-in check, its usage read
and agy's message delivery still run programs from the core.

Then (2026-12-08, the plan's): an automated move pins the version its machine read. When another writer moved the row
first, the move writes nothing and answers a stale error (exit code 4). Every caller sees it as an error, so no action
runs after it, and the next check decides again. `Ticket` names it `Error::Stale`. A press refuses an old version as before. The feature crates keep their own
connection until the held item `item-two-tools-and-no-server` hides it.

Then (2026-12-08, the build's): a batch read of the ticket board answers one `BatchItem<T>` per key, for tickets and
for comments alike. A key the board does not know (404) is `Ok(None)`. The board's `Batch::run` reads 4 at once.
`RichText` and `TicketFields` wrap the JSON the callers build from `Value`, since three of them edit a document before
they send it.

Then (2026-12-08, the build's): the ticket flow and the new-comment check decide in `rules/` of `prw-tickets`, from
plain values, and return a `Decision`. `Shell::run` commits its changes in one transaction, each move pinned to its
read. It runs the actions after the commit. A stale move rolls them all back and runs no action. A refused move stops
the changes after it, and its refused row commits, as before.

Then (2026-12-08, the build's): Plan by itself, Build by itself, the ended-session check and the Jira moves decide in
`rules/` too. A Jira move's rule asks for each read and for the move itself, one `Need` at a time. So each read runs
only where it ran before. `Settle` turns the answers into the kept flag and the next step. The flag records what Jira
answered, so the moves keep their own order and do not run through `Shell::run`.

Then (2026-12-08, the plan's): the git host port `GitHost` keeps today's calls under today's names, and ends near 73
methods, not 25. A fold of the PR state into the batch read would load 100 threads to read one word, and a fold of the
four comment calls would change what the mock lines assert; the Refactor lane allows neither. A call that answers JSON
joins the port typed when its callers move. The release reads are a port of their own, `ReleaseFeed`. The error is
`HostError`, and the port's files name no host.

Then (2026-12-09, the plan's): the PR value `RemotePr` keeps its JSON read in the core, beside the port. Four test files
of `prw-pr` build their pictures from JSON through it, and the cut checks of `Whole::broken` need its page checks. Only
the batch's envelope and the query text sit in the adapter. The check reads the tips of all its bases in one call.

Then (2026-12-09, the build's): the git host's batch reads take no `Batch::run`. One call reads 10 PRs, or the tips of
all branches. The check reads the chunks one after the other, so nothing waits to run 4 at once. Each key answers a
`Keyed<K, T>`, not a `BatchItem<T>`. Its key is a PR number or a branch name, not a `TicketKey`, and its error is
`HostError`, not the board's `Fail`. One shared type would make one port name the other's key and error.

Then (2026-12-09, the plan's): the 8 reads that answered JSON or text answer typed values of the port. `view` is two
reads, `summary` and `detail`, since a brief answer in the full type would hold empty lists that mean "not asked". A
review or a comment with no numeric id is an error; any other missing field is its default, as before.

Then (2026-12-09, the build's): `PrReads` is gone, and every read of a PR goes through `GitHost`. The wiring's
`reads()` and `reads_or()` are `host()` and `host_or()`, in `Adapters` and in `ServeParts` alike. A type with a `reads`
field and a `writes` field keeps both until the write ports go.

Then (2026-12-09, the plan's): the last 3 reads that answered JSON or text answer typed values of `GitHost`:
`open_prs`, `visible` and `my_ended`. The search of the repos you worked in went with its one caller, which nothing
called but its own test. The adapter writes the search of your ended PRs, and the caller passes only the time it
starts from. The updates read `ReleaseFeed`, not the branch port.

Then (2026-12-09, the build's): `PrWrites`, `Branches` and `Account` are gone, and every write, branch read and sign-in
check goes through `GitHost`. The wiring hands out only `host()`, `host_or()` and `feed()`, and the loop's lookup is
`watcher_host`. A type that held two or three of the old ports keeps its fields, each a `GitHost`, until they fold.

Then (2026-12-17, topic is-the-architecture-right): the PR flow moves next, although the ticket flow's gate is half met.
Its new rule tests are simple (39 tests, no mocks), but the old mock tests stayed beside them (455 mocks on 2026-12-05,
568 now). So each part deletes the mock tests it replaces, and what is left of the ticket flow goes first. Each state
that is not final names who moves it next: a session, the check, a timer with its limit, or the user. Four more steps
finish today's structure. The window draws a ready snapshot and reads nothing itself. The database writer takes plain
data, never a closure that calls out. Typed calls replace the string routes the old server left. Small bans end waits
without a limit and dropped results of state writes. Why: a sort of 381 fixes from 2026-11-17 to 2026-12-16 found these
causes behind the bugs that came back. The logs of 2026-12-09 to 2026-12-17 show no crash of the window, so the loops
stay in the one process. The maintainer said "ok" to it on 2026-12-17 ([arch-1]). The downside: two styles live side by
side while it moves.
