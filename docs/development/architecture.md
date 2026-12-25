# Architecture

How the code is laid out today. The rules it follows are decisions: [The code keeps six rules](../../decisions/the-code-keeps-six-rules-three-layers-one-owner-pe.md)
and [The code is one tree of types under `App`](../../decisions/the-code-is-one-tree-of-types-under-app-each-job.md).
Two tests hold this page's tables (below). Back to [Development](README.md).

PR Watch runs as one desktop app process (`PR Watch.app`, from `pr-watch-app`) with the egui window on the main thread and check and review loops on worker threads, plus two Rust CLI tools shipped off `PATH`: `pr-watch` (reviews) and `ticket-workflow` (delivery) and one session host. The app adds its `bin/` folder to each session's `PATH`. There is no local HTTP server. The old Python app is gone; its rules live in [`DECISIONS.md`](../../DECISIONS.md) and in the tests.

![PR Watch architecture: one app process holding the check loop, feature crates, store, DbWatch, slices, and egui window, handing work over to PR Watch Session and the CLIs through pr-watch.db](architecture.png)

Standalone light/dark SVG page: [architecture.html](architecture.html).

### A scheduled check

1. The check loop times each round, and its steps run in `prw-backend`.
2. The feature crates read GitHub and Jira, decide, and act there.
3. Every database change goes through `prw-store` into `pr-watch.db`.
4. `DbWatch` notices the change and reads the main pages into memory.
5. The window draws them every frame without waiting on the database.

### A button press

The window sends presses to the routes in `prw-backend`. They use the same feature crates as the check loop, and write through `prw-store`.

### An AI session

1. `prw-sessions` starts and follows the session.
2. PR Watch Session hosts it, one terminal per session.
3. Claude Code or Antigravity runs in that terminal.
4. It calls the `pr-watch` and `ticket-workflow` CLIs, which use GitHub and Jira too and exchange asks and results through `pr-watch.db`.

## The map

```
Cargo.toml       the workspace; each crate's version pinned once
crates/
  action/        prw-action: the words of a command, a button and a wire line (`Action`, `Word`, `Args`, A2UI); it names
                 only prw-types, so a new word rebuilds no core
  adapters/      prw-adapters: the adapters behind the core's ports: GitHub HTTPS, git, Jira REST, the programs, the session
                 host, the notices and the model provider (`GithubApi`, `GitCli`, `RestBoard`, `HostPrograms`,
                 `SessionHost`, `HostNotifier`, and `HostProvider`: one-shot turns, messages, the plan read); only `prw-cli`,
                 `prw-app`, `ticket-workflow` and `prw-host` name it
  answers/       prw-answers: the shared typed answer, request, refusal and slice structs passed between `prw-backend`, `prw-app` and `prw-window`; it names only `prw-types`, keeping the crate graph depth at 7
  app/           prw-app (`pr-watch-app`): the one-process Mac app holding the window (`prw-window`), `AppLock`, tray menu and background runtime (`prw-backend`); its tests (tests/all.rs) check second-start focus, slice updates and 20-process SQLite concurrency
  bundle/        prw-bundle: app build inputs, cargo calls, Info.plist, home-path check and output names; it names only prw-types, and never ships
  cli/           prw-cli: shared CLI plumbing (`Adapters`, `Places`, `guard`, `event`, `libfile`, and shared read/config/writing/jira words)
  core/          prw-core: the ports and the crate that touches the rest of the outside world (files, Claude,
                 Antigravity, the state folder), each with a stand-in for tests; its three ports are `Provider` for
                 the model, `TicketBoard` for the tickets and `GitHost` for the git host, which names no host, with
                 `ReleaseFeed` for the app's releases; `CliProvider` holds each CLI's hooks, logs, commands and folders
  features/<x>/  one crate per feature, prw-<x>: its tables, words, routes and check steps; `tickets` and the six PR flow crates (`pr`, `push`, `merge`, `fix`, `rebase`, `reviews`) decide in pure `rules/` modules behind `Shell`, with head-dependent PR rules taking `ReadAt<T>`; (`prw-backend` holds the typed in-process handlers, `ReadPath`'s 48-address `prw read` table, `AppRuntime`, `DbWriter` and `DbWatch`); it uses only the
                 crates its Cargo.toml names, so a circle does not build
                 `DbWatch` reads the pages after a commit at once; while no window was drawn in the last 2 s it reads once, 30 s after the first change at the latest (a press or a drawn frame reads at once)
  host/          "PR Watch Session": the session host (a terminal per Claude session), from prw-adapters' session module; on macOS the app starts each host as a launchd job of its own (`session/launchd.rs`, the job leaves launchd when its host ends; only a host that launchd started, one that finds its handoff file, leaves a job, so a label inherited from a runner never ends that runner), so a host does not keep the old app's icon in the Dock after an update; Linux and Windows start it as a child; macOS then asks for Documents, Desktop and Downloads in the host's own name
  pr-watch/      the Reviews binary: review passes, review reads and shared review-session words, with zero Delivery crate dependencies; its integration tests (tests/all.rs) check binary word parity
  processes/     prw-processes: the processes of this computer: `Processes` (read from `ps`, on Windows from a snapshot) and `Ancestors`; it names no
                 other crate of this repo, only `libc` and `windows-sys`, so the small test programs share it
  store/         prw-store: pr-watch.db, the door, shared `Decision`, `Change` and `Shell` types, and the rows kept in it; one write path, `Store::write`; it names
                 prw-types and prw-core
  testkit/       the tests' kit: the sandbox, and the GitHub and Jira servers inside a test; it names prw-types and prw-store, to make the sandbox's database
  testprograms/  the small programs around the tests: the fakes (claude, agy, tmux, launchctl, docker...) and the ones a nextest run starts first; of the app's crates it names only prw-processes, so they build in seconds
  ticket-workflow/ the Delivery CLI binary: all Delivery commands, `App` (src/app.rs), and `AppClient` (`status`, `run`, `shutdown`, `quit` through `asks`); its tests (tests/testsuite) are one program
  types/         prw-types: the ids and plain values (`PrKey`, `RepoName`, `StateDir`, `Settings`, the clock, `Failure`); it
                 names no other prw crate and no network crate, so an edit in core rebuilds none of it
  ui/            prw-ui: the shared egui toolkit (one theme, the dense row, the shared parts, tables, Usage drawing,
                 the UI kit catalog in kit.rs and kitparts/, and the other parts every window draws); it knows
                 nothing of PR Watch's state and depends on egui, egui_extras and egui_plot only; its tests (tests/all.rs) are one program
  window/        prw-window: the egui window, on prw-ui; it reads state in-process through
                 typed `Prw` methods (`BackendPrw` in `prw-app` over typed `ArcSwap<Slices>` and `prw-backend`), keeps the layout of its panes and folds, and draws the app icon
                 from assets/icon.svg, assets/icon-plus.svg, assets/icon-dev.svg and assets/icon-template.svg; its tests (tests/all.rs) are one program
skills-prw/      the skills PR Watch ships, in `pr-watch` and `ticket-workflow` words
plugins/         a local Claude Code plugin; never shipped
bin/             release.sh (the release cut; `crates/bundle` builds the app and its DMG)
dev/             the development tools (the queue runner, the devboard, specs); never shipped
```

Owners (strays: places outside the owner that still do the job; each has an `allow` line, and the `Removed by` column names its item):

| Concept | Owner | Crate | Strays today | Removed by |
|---|---|---|---|---|
| GitHub | the ports `GitHost` and `ReleaseFeed`; `GithubApi` in adapters | core | none: only `Adapters` (`crates/cli`) makes a `GithubApi` | done |
| git | `Git` | core | `Command::new` calls, see clippy | none queued |
| Jira | the port `TicketBoard`; `RestBoard` in adapters | core | none counted | none queued |
| AI provider | `Cli` and `Provider` (`cli`) | core | not counted | none queued |
| the clock | `Clock` (`prw_types::clock`) | types | `Instant::now`, `SystemTime::now` calls, see clippy | app-root |
| session kind | `Kind` (`core::session::Kind`; `frame` is in adapters) | core | text matches, see `owners.json` | kind-in-core |
| PR key | `PrKey` (`prw_types::prkey`) | types | 6 functions that take `repo, number` as a pair and use only the number with a repo: `Checkouts::clone_fetch_pr`, `reread` (2), `oldguard::tidy`, `ask::request`, `changes::pr` | none queued |
| PR and its state | `PullRequest`, `Pr` (`pr`, `tickets`); each state names its `Mover` in `crates/core/src/table.rs` (`Session`, `Timer`, `Check`, `You`, `Itself`, `End`), head-pinned `ReadAt` and pure `rules/` across the PR flow | pr | not counted | pull-request-everywhere |
| action | `Action`, with its words in `Word`; the page's `Button`, with its words in `ButtonWord` | action | a finding's mark and the busy question's answer stay text in their `Button` | none queued |
| root | `App` | ticket-workflow | none: the read of `App::check` is `prw_pr::read` and main's CI is `prw_pr::mainred` | app-root |
| look | `Palette` (`theme.rs`) | ui | 0 raw colours, 44 raw sizes and 0 hand-built tables stay in the files of `KEPT` in `crates/codeguard/tests/rules.rs` across `ui`, `window` and `board-window`, and that list only falls | none queued |
| egui window | `Window`, `App` | window | none: every pane reads `prw-backend` in-process through `Prw` (no HTTP server; the sample lines of `data.rs` went with part 34, when Recent moved) | none queued |

Two tests keep the counts from rising: `code.rs` block `code_shape` (loose functions, collection aliases, tuple arguments, per
crate) and `code.rs` block `owners` (`.as_str()` matches and `_ =>` arms on our own enums; crate edges and depth stay in `owners.json`).
No file holds a count. Each test counts the change's files and the files of its base (the merge-base with `origin/main`, read from git;
in the cloud `PRW_SHAPE_BASE` carries it) and fails when a count of any crate rose. A copy without a main says it did not compare;
a base sha that cannot be read fails. A train compares its tip with the base, so one car that shrinks can hide one that grows; the sum still falls.
`code_shape` also counts `long_lines` per crate (lines above 100 in each non-test function, including `board-window` and `ticketboard`).
`code_shape` also counts `near_same_lines` per crate (non-test functions of 40+ word tokens sharing over 1/3 of 6-token runs, excluding `ticketboard`).
`code.rs` block `code_comments` fails on any comment in a Rust file under `crates/` or `dev/`. Clippy bans `Gh::find`,
`Command::new` and the clock reads (`crates/clippy.toml`); `core`, `store`, `types` and `adapters` are exempt.
