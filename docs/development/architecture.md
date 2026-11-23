# Architecture

How the code is laid out today. The rules it follows are decisions: [The code keeps six rules](../../decisions/the-code-keeps-six-rules-three-layers-one-owner-pe.md)
and [The code is one tree of types under `App`](../../decisions/the-code-is-one-tree-of-types-under-app-each-job.md).
Two tests hold this page's tables (below). Back to [Development](README.md).

PR Watch is a Rust program, `prw`, one session host, the page (`dashboard/`, served by `prw serve`), a small macOS
app shell (`app/`) and the egui window (`prw window`), which takes over the page screen by screen. The old Python app is gone; its rules live in [`DECISIONS.md`](../../DECISIONS.md) and in the tests.

## The map

```
Cargo.toml       the workspace; each crate's version pinned once
crates/
  core/          prw-core: the only crate that touches the outside world (clock, files, git, gh, Claude, Jira,
                 the state folder, pr-watch.db), each with a stand-in for tests
  features/<x>/  one crate per feature, prw-<x>: its tables, words, routes and check steps; it uses only the
                 crates its Cargo.toml names, so a circle does not build
  host/          "PR Watch Session": the session host (a terminal per Claude session), from prw-core's session module
  prw/           the top, a binary only: `App` (src/app.rs) owns the tables and does each word, the check and the
                 server; its tests (tests/testsuite) are one program
  testkit/       the tests' kit: the sandbox and the fakes (gh, claude, tmux, launchctl, Jira); depends on no prw crate
  ui/            prw-ui: the shared egui toolkit (one theme, the dense row, the shared parts, tables, Usage drawing,
                 the UI kit catalog in kit.rs and kitparts/, and the other parts every window draws); it knows
                 nothing of PR Watch's state and depends on egui, egui_extras and egui_plot only
  window/        prw-window: the egui window (`prw window`), on prw-ui; it reads state through
                 `prw serve` (`/api/my-prs` for My PRs), keeps only the layout of its panes, and draws the app icon
                 from assets/icon.svg and assets/icon-template.svg
dashboard/       the page: Preact components in ui/<part>/, tokens, fonts; prw serve serves them as they are
app/             the macOS app shell (Swift): the window and the menu bar; it starts prw
skills-prw/      the skills PR Watch ships, in prw's words
plugins/         a local Claude Code plugin; never shipped
bin/             build-app.sh (the app and its DMG) and release.sh (the release cut)
dev/             the development tools (the queue runner, the devboard, specs); never shipped
```

Owners (strays: places outside the owner that still do the job; each has an `allow` line naming its item):

| Concept | Owner | Crate | Strays today | Removed by |
|---|---|---|---|---|
| GitHub | `Github` | core | none: `Gh::find` has one caller, `Github::find` | done |
| git | `Git` | core | `Command::new` calls, see clippy | none queued |
| Jira | `Jira` | core | none counted | none queued |
| Claude | `Claude` (today in `pages`) | core | not counted | none queued |
| the clock | `Clock` (today `prw_core::clock`) | core | `Instant::now`, `SystemTime::now` calls, see clippy | app-root |
| session kind | `Kind` (today `core::session::frame`) | core | text matches, see `owners.json` | kind-in-core |
| PR key | `PrKey` | core | 6 functions that take `repo, number` as a pair and use only the number with a repo: `Checkouts::clone_fetch_pr`, `reread` (2), `oldguard::tidy`, `ask::request`, `changes::pr` | none queued |
| PR and its state | `PullRequest`, `Pr` (`pr`, `tickets`) | pr | not counted | pull-request-everywhere |
| action | `Action`, with its words in `Word`; the page's `Button`, with its words in `ButtonWord` | core | a finding's mark and the busy question's answer stay text in their `Button` | none queued |
| root | `App` | prw | none: the read of `App::check` is `prw_pr::read` and main's CI is `prw_pr::mainred` | app-root |
| look | `Palette` (`theme.rs`) | ui | 5 raw colours (in `dev/board-window`), 132 raw sizes and 7 hand-built tables stay in the files of `KEPT` in `crates/ui/tests/rules.rs` across `ui`, `window` and `board-window`, and that list only falls | none queued |
| egui window | `Window`, `App` | window | the remaining made-up data (`data.rs`) for panes not yet moved from `prw serve`; My PRs reads `/api/my-prs` | the move's remaining parts |

Two tests hold the counts and only let them fall: `code.rs` block `code_shape` (loose functions, collection aliases, tuple arguments, per
crate) and `code.rs` block `owners` (crate edges and depth, `.as_str()` matches, `_ =>` arms on our own enums). Clippy bans `Gh::find`,
`Command::new` and the clock reads outside `core` (`crates/clippy.toml`).
