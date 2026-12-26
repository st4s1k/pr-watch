# PR Watch dev tools

Every command and what it does: `prw-dev run help` (one command alone: `prw-dev run <name> --help`). This page keeps
the why; the how is in the code and in `specs/`. Paths on this page are inside the repo's `dev/` folder unless they start with another top folder (`docs/`, `crates/`).

![PR Watch Developer edition in Spring Night showing runner lanes, violet dev rails, and usage pace charts](devboard.png)

Tools for building pr-watch live in `dev/`. You run them from a Claude Code or Antigravity session in the pr-watch clone. Not
part of the product: the app never ships them. On 2026-10-13, the maintainer moved pr-watch-tools into the repo so work can resume from any host or machine. Every folder they use comes from where the clone is (`work_of` in `board-window/src/reader/sessions.rs`): the tools root is the clone's `dev/`, and each work folder is `work(<name>)`, grouped together in `../pr-watch-work/` beside the clone (chosen on 2026-10-13), unless `PR_WATCH_WORK` names another place. `prw-dev run setup` keeps them really in `pr-watch-work.noindex` on the builds volume `/Volumes/prw-work` (Spotlight skips that name, approved on 2026-10-19) with `pr-watch-work` a link to it; both paths
name the same folders. While the volume is not mounted they stay in the folder beside the clone.
A build in progress lives in the worktree `../pr-watch-work/dev` on a branch named after its item; `../pr-watch-work/test` is only for test runs.

## Continue on another Mac

1. `git clone <origin> pr-watch && cd pr-watch`
2. PR Watch itself: the DMG of the latest release (its **Update** keeps it current).
3. On a Mac with no Rust, rustup first: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path`.
   Then `~/.cargo/bin/cargo run --release --manifest-path dev/board-window/Cargo.toml --bin prw-dev -- run setup`
   (the first build takes a few minutes; later it is `prw-dev run setup`): the work folders, the runner's state from `dev/defaults/`, its LaunchAgent, the dev board, the dev
   session's hooks, memory notes (`dev/memory/`), and global user rules (`user-rules`), then GitHub, Claude Code and Antigravity logins; setup passes when one installed CLI is logged in. It names the one
   command for each thing still missing. Run it again at any time: it changes only what is missing. If it says macOS
   checks each new program, add your terminal under System Settings › Privacy & Security › Developer Tools.
   You set the privacy switches in `~/.pr-watch-dev/queue/user-claude.md` on the first Mac, so set them by hand on a new Mac.
   Setup also links each file of `dev/agents/` into `.claude/agents/` and writes `.agents/agents/` with agy frontmatter, so the dev chat has its build, dig, item, mockup and work agents on both CLIs. Both folders go into `.git/info/exclude`, as the skills' does, so they never show as untracked.
4. Optional: type `/devboard`, or run `prw-dev run dev-edition --open`. It downloads the newest release's dev DMG, checks its SHA-256, and installs `/Applications/PR Watch (Dev).app` with the dev panes and dev chat inside PR Watch. After that, the developer edition updates itself from each new release's dev zip.
   `prw-dev run setup` never does this. A new Mac's runner waits, stopped, until you press Start on the dev panes (`prw-dev run start`).

Two Macs that both run the runners take the origin lock (settled on 2026-10-13) so only one builds at a time. Before each build, a runner takes `refs/runner/lock` on the private queue git remote when configured, or `origin` otherwise. It pushes a commit with a lease on the value it read, so only one runner wins (`board-window/src/control/originlock.rs`, which writes `state/origin-lock.json`). The health loop renews it while a runner runs; a lock not renewed for
30 min is free. Held by another Mac: no build starts, and the devboard's Status popup says which Mac holds it (its Builds row).

SonarQube, once per Mac (`prw-dev run setup sonar` does the link and prints what is left by hand; it runs no sudo and no
login):
- The server: SonarQube Community in Docker, http://localhost:9000, project `pr-watch` (`sonar-project.properties`):
  `docker run -d --name sonarqube -p 127.0.0.1:9000:9000 sonarqube:community`.
- The sonar CLI: `~/.local/share/sonarqube-cli/bin/sonar`, linked as `~/.local/bin/sonar`. Claude Code reads no
  .zshrc, so without the link the MCP server and the secrets hooks find no sonar (2026-10-24).
- Its login is under http://host.docker.internal:9000, never localhost: the MCP server runs in Docker, where localhost
  is its own container. That name needs `127.0.0.1 host.docker.internal` in /etc/hosts (a sudo step you run), then
  `sonar auth login --server http://host.docker.internal:9000` and `sonar integrate claude --non-interactive`.
- `prw-dev run sonar-up` runs first in every scan and starts a stopped container; `prw-dev run sonar-rescan` scans
  origin/main (both are `board-window/src/cmds/sonar.rs` and `sonarscan.rs`) with the scanner on the Mac (`@sonar/scan` through npx): the Docker image is amd64 only and its emulated Node died in the
  JavaScript/TypeScript part. Exit 3 means Docker or the server is down.
- The watchdog stops the container when prw-dev has not used it for 60 min, no scan runs, and every lane waits or has no work (`watchdog/sonarnet.rs`). `sonar-up` starts it again. The stamp is `state/sonar-used.at`.
- A build runs no Sonar check (the maintainer, 2026-12-17). The tests job scans origin/main after each release
  (`board-window/src/testsjob/sonarlook.rs`, reading issues through `board-window/src/cmds/sonarissues.rs`). The first scan sets the baseline (`state/sonar-seen.json`);
  later, new reliability or security issues become one S · bug item per lane. Docker down is "skipped", never a failure.
- The watchdog polls `st4s1k/pr-watch` once an hour for open code scanning, Dependabot, and secret scanning alerts (`board-window/src/watchdog/alerts.rs`). Code scanning alerts group by rule ID and top-level path into one `S · bug` item. Workflow and `dev/` alerts go to `tools`, while app and `Cargo.lock` alerts at moderate or higher severity go to `bugs`. State in `state/github-alerts.json` and open, parked, and done queue items stop duplicates. Secret scanning alerts never queue a fix; each records one devboard notification with its alert number and URL. On HTTP 403 or 404, the endpoint logs and notifies once and backs off for 24 hours.

- Linux and Windows tests (`board-window/src/cmds/systemtest/`): `prw-dev run linux-test <folder> ['<nextest filter>']` and
  `prw-dev run windows-test <folder> '<nextest filter>'` test the folder's HEAD on GitHub and use no memory or disk of this Mac.
  Uncommitted changes are not tested, and the run says so. `linux-test` is the one way a session tests on Linux: the screen guard
  refuses a session's own `docker run`.
  - `linux-test` without a filter runs the landing check's steps. It pushes HEAD to `ci/check/linux-test-<lane>-<folder>-<hash>`,
    which starts `linux-check.yml`. The files changed against `origin/main` choose its jobs. The merge train and the ships read
    runs by their own branch, so they never take this one.
  - With a filter, HEAD goes to `linux-test/<lane>-<folder>-<hash>` or `windows-test/<lane>-<folder>-<hash>`. `rust.yml` is
    dispatched with the inputs `system` and `tests` and runs only those tests of the app's workspace. The release suite
    leaves runs of these branches out. GitHub refuses the dispatch while the folder's `rust.yml` has no inputs
    (HTTP 422): rebase onto main first.
  - The repo is public, so every push goes through the pre-push strings check.
  - The branch is always removed; when GitHub refuses that, a line names the branch that stays. A stop or the 60 minute limit also cancels the run. A branch a dead process left goes at the
    next call of the same kind.
  - Each lane and worktree gets its own `pr-watch-session` (`prw-linux-test-<lane>-<folder>-<hash>`) and its own
    `state/prw-linux-test-<lane>-<folder>-<hash>.log`, so two workers on one lane never share a session or log.
    `windows-test` has the same with `prw-windows-test-`. The `.out` file beside the log holds the whole output of the last run.
  - A call waits up to 8 minutes. Exit 3 means the run still goes on, so call again. The call that finds the run ended prints
    its log once: `Linux: green` exits 0, `Linux: fails` exits 1.
  - A red run names each failed test in a `Linux red:` line and each hung one in a `Linux hung:` line, with its message. A test
    that needs a GPU or real macOS state is marked ignored off macOS, with its reason.
  - A Mac that ran `linux-test` in Docker before 2026-12-22 still has its two volumes: `docker volume rm prw-linux-target prw-linux-registry` removes them.

- Release files from GitHub: `prw-dev run release-build <version> --out <folder> [--trial]`, run in the release's checkout
  (`board-window/src/cmds/releasebuild.rs`). `bin/release.sh` calls it before it builds. It works only while the repo variable
  `RELEASE_BUILDS` is `on`; else it sends nothing and ends with 3. It pushes HEAD to the branch `release-build/cut` through the pre-push
  strings check and dispatches `release-build.yml` there with the version. It waits up to 90 minutes, then fetches the artifact
  `release-files` into the folder and checks each file against its `.sha256`. Exit 0: the files are there. Exit 1: GitHub did not build
  them, the last line says why, and the folder holds none of them. A stop or the limit cancels the run, and the branch always goes.
  With the files comes the artifact `app-symbols`, the window app's symbol table. It takes the place of the one a build on this Mac
  leaves in the checkout's `target/` (`ship/symbols.rs`), as a link, because cargo stops at a real folder there. The older table goes
  first, so without the artifact the release goes on and its table is "not kept".
  `--trial` needs no switch and uses the branch `release-build/trial`; it publishes nothing. It shares the push, the dispatch and the
  wait with `linux-test` and `windows-test` (`board-window/src/cmds/branchrun.rs`).

- Off-Mac Linux CI checks (`board-window/src/ship/cicheck.rs`, `.github/workflows/linux-check.yml`). `Cargo::RUST_VERSION`
  pins `1.99.1` for every check on GitHub (`.github/actions/kept-build`). Before running cargo on this Mac, the merge train
  and `Shipping` push ready commits to `ci/check/train`. While another ship leads a merge train, a check
  pushes to `ci/check/ship` instead. Ships that wait for the train are checked alone on `ci/check/own-1` and
  `ci/check/own-2`, and a check nobody needs any more is cancelled. `linux-check.yml` runs the steps of `Cargo::cloud_steps` in parallel jobs.
  `lint` runs the app's fmt and clippy for shipped code, all targets, and the dev build on a change of the app. A change of the board alone also compiles the app's window with it there. `guard`
  runs the `codeguard` code rules for every change and reads the `lint` kept build. `dev` runs the board's fmt and
  clippy, the dev tests, and fmt, clippy and tests of the two small crates (`dev/cargo-slot` and the ticket board's
  reader). `windows-lint` runs the app's clippy for the target `x86_64-pc-windows-msvc` (shipped code, then every target; nothing is linked) for a change of the app, so a Windows-only error stops a ship. The cloud covers every change, and the merge train runs local fmt, clippy, codeguard, and touched-crate tests on this Mac before Linux CI. `linux process` builds and runs `ticket-workflow`, `pr-watch`, and `prw-host`, while `linux rest` runs every other app crate except `codeguard`. `board 1` and `board 2` each run one slice of the board tests (`cargo nextest run --partition`). Files changed against `origin/main` decide whether the app's or the board's jobs run.
  A change of only the small crates starts neither.

  Every check on GitHub starts from a kept build of the dependencies. Its kinds are `lint`, `windows-lint`, `dev`,
  `linux`, `board`, `windows` and `macos`. `rust.yml` reads `windows` and `macos`, and its Linux job reads `linux`. The action
  `.github/actions/kept-build` owns the toolchain, the compiler's settings, and the name and folders of the kept builds.
  A name comes from the kind, the toolchain, and the text of the action itself. It also includes the third-party lines
  of `Cargo.lock` and the dependency, feature, profile, and patch lines of every `Cargo.toml`. A package version stays
  out, so a release keeps the name. Only `dev` and `board` read the board's manifest. A check takes the exact name, or
  else the newest older one of its kind.

  On Linux the action installs the system packages while Rust and nextest download, and a failed install fails the step.
  `NEEDRESTART_SUSPEND` turns off Ubuntu's look for services to restart: the machine lives for minutes. A job that only
  lints for another `target` gets no packages.

  GitHub shows a kept build only to the branch that saved it, and those of `main` to all. So only
  `.github/workflows/kept-builds.yml` saves, and only on `main`. It runs when `Cargo.lock`, a `Cargo.toml` or
  the action changes, each night at 04:30 UTC, and by hand. A name that is there ends its job in seconds. A missing one
  is built with the flags of the jobs that read it, without the app's own crates and without a test. `linux`, `windows`
  and `macos` also run the builds of the tests' set-up scripts (`.config/nextest.toml`). These pick fewer packages than
  the tests, so cargo compiles some outside crates again with fewer features. The app's own crates are still built a
  second time in each check, so the tests start the programs as they ship, without test features. The set-up of `lint`,
  `dev` and `board` builds only the small test programs, a matter of seconds, so none of the app's programs is built for
  them. At most 3 of its jobs run at once, because the merge train comes first. The repo may keep 10 GB in all.

  `Cargo.toml` and `dev/board-window/Cargo.toml` build third-party dependencies at `opt-level = 1` and hot rendering and
  parsing crates at `opt-level = 2`. Local Mac and CI runs share these manifest settings while workspace crates stay at
  `opt-level = 0`. The board's build counts the app's crates as dependencies. The check takes 9 jobs at once, and GitHub
  runs 20 for the whole account. CodeQL scans one commit of `main` at a time, and only the newest one waits.

  The tests keep their temp files in memory there (`TMPDIR: /dev/shm`). On 2026-12-17 the app tests ran past the job's
  35 minutes on 4 of GitHub's machines. Only tests that start many `prw` words were slow, 4 to 22 times, so the likely
  cause is a slow disk. On a normal machine memory takes 18 % off the time of those tests.

  Every cloud `cargo nextest run` in `rust.yml` and `linux-check.yml` uses `--profile ci` with a 30-second grace period.
  On Linux and macOS, `crates/testprograms/src/bin/stack-on-term.rs` wraps each test process in its own process group. When
  nextest sends `SIGTERM` at a test's time limit, the wrapper writes all thread stacks to stderr before ending the test
  process. It uses `gdb` with an `eu-stack` fallback on Linux and `sample` on macOS. Local runs stay on the default
  profile with no wrapper.

  `RealCi` waits until every job has ended. A red answer names the failed tests of all failed jobs, and their logs are
  joined in `sessions/ci-<sha7>.log`. `prw-dev run artifact <run-id> <name> <folder>` fetches one result file set of a
  GitHub Actions run into that folder, for a person or a session that reads the files of one run. The token goes to GitHub
  only, never to the download host (`board-window/src/cmds/artifact.rs`).

  Only a tree whose full check is green lands (2026-12-18, the bors rule: test the exact commit, then land that commit).
  A commit replayed over a moved main, in a ship, the merge train, the doctor's push or `hand-push`, gets the full check
  again when the move touched code (`ship/push.rs`, `ship/trainworld.rs`), under the landing lock. A move of the CI
  set-up counts as code: `linux-check.yml` and `.github/actions/`, where the compiler is pinned. So does any file of a
  crate the dev board builds with, a font or a fixture too, as CI's own filter counts them. A move of docs only
  carries the earlier green over. Measured on GitHub runs of 2026-12-17: the short check took 5.7 minutes in the middle,
  the full check of one change 8.0, so a landing whose main moved by code waits about 2 minutes more. When the cloud is
  not reachable this Mac runs the full cargo steps (fmt, clippy, guard tests, tests) of the change's crates, once.
  When all required jobs of a full check pass, git records `refs/ci-checked/<sha7>` with `CHECKED <tree>` and `READY`. Pushes then skip Mac cargo slots. When GitHub
  or Actions is unavailable, checks fall back to this Mac, and the Errors card shows a "Linux CI unavailable" row.
  Two ships that push at the same moment can refuse each other, so a push is tried 3 times, 5 seconds apart. After the
  third refusal the line in the log says what git said.
  A merge train does not run that fallback itself. It frees the train, and each of its commits ships on its own.
  After the cloud's check, the train, a ship and `hand-push` (which runs them first) search every commit for private words, and
  run the settle mod's three parts and the Python part when its files ask for them, and the type check
  also for a file of the ticket board's mod (`ship/devchecks.rs`).

  On this Mac, the app tests run only for the crates a change touches and the crates that use them. A change outside
  `crates/` folders, such as `Cargo.lock` or `.config/nextest.toml`, runs them all. The dev board tests run for the crates the dev board depends
  on. A test fails when that list in `ship/cargo.rs` differs from what cargo reports.

  Time paused for red health, or for a push that GitHub refused, is logged as its own `wait:paused` step. The daily
  Optimizer job does not count it as slow work.

The Refactor finder runs once a day as `prw-dev run refactor-find` in session `pr-watch-finder` (`board-window/src/cmds/refactorfind.rs`). With under 3 Refactor items queued, it fills the lane to 3 from six code-health measures. Those measures are long functions, complex functions, recently repaired files, unused dependencies, clippy pedantic lints, and biggest files across `crates/` and `dev/`. Recently repaired files are the files with the most bug-fix commits in 30 days. Every day, even when the Refactor lane is full, a model session audits `origin/main` commits from the last 24 hours across `crates/` and `dev/` (`state/.finder-diff-read`). Once a week, a model session also reads the three worst app or dev crates (`state/.finder-read`). Both model passes look for copied faulty patterns, workarounds, dropped errors, missing tests, and badly built modules to rewrite. They queue up to 3 concrete findings to `bugs`, `refactor`, or `tools` (`specs/watchdog.md`).

The `Optimizer` job runs once a day after log rotation (`board-window/src/cmds/optimizer/`, session `pr-watch-optimizer`, `prw-dev run optimizer`). The health loop only starts that session and goes on with its checks. The job reads the rotated trace, `ticket-workflow logs spans --json`, and that day's suite or cargo test log. It keeps a 30-day scorecard in `state/perf-scorecard.json` with pushes, step p50 and p95 minutes, build tokens, overhead share, retry rate, lock sums, and each spans day's app hunt numbers (version judged, rest CPU, round CPU, round p50 and p95, share of rounds within 20 s, slow frames, and memory). Lock spans track `wait:cargo-lock`, `wait:ship-lock`, and legacy `wait:lock` apart, while `wait:gate` and `wait:paused` are skipped. `wait:train` checks per-wait p95 against an initial 25-minute limit. App hunt limits (`app:rest-cpu`, `app:round-cpu`, `app:round`, `app:frames`, `app:memory`) judge the newest version with a `check.round` row on each spans day, even on a day with no dev work, and tighten by 20% after 3 days under limit down to their floor. Each dev limit tightens by 20% after 3 active days below limit down to its floor. Only a finished day counts toward a limit, and it counts once. A day that never ran a step does not count for that step. Failing steps and hook refusals queue S bug items in the `tools` lane. For the top bottleneck, an `optimizer` session digs the cause and auto-queues up to 2 high-priority `dev/` fixes a day. Changes to the app, its UI, or `DECISIONS.md` open a waiting topic instead. Once a queued fix ships to `main`, a later finished day checks the before and after numbers. An item still in the queue counts as not shipped, even when an older item of its name did. For an app hunt fix, it waits for a spans day whose judged version holds the fix commit (or a later spans day when the tag is unknown). It waits for a day that measured the number, and reopens the bottleneck if it stays over limit. Tracked fixes are checked across `app`, `refactor`, and `tools`. A fix that leaves the queue unshipped no longer holds its bottleneck back. A paused Optimizer still records the scorecard, but queues and digs nothing.

The Refactor lane's CI, on the private github.com copy (settled on 2026-10-29 with all five picks and the split): a Refactor item ships on this Mac's cargo, never on the other systems. Windows and Linux run
every night, on main's head: `.github/workflows/rust.yml` starts at 03:00 UTC on `main` and runs every test on Windows, Linux and macOS, and the tests job reads the finished run
(`board-window/src/testsjob/actions.rs`, then `systems.rs`), also one GitHub ends as cancelled because one system was cut. A run started by hand on `main` is not read. A night whose list of runs or job log GitHub does not give is not seen: queue.log says why once a day, and the next look reads it again. A night with no finished run by 09:00 UTC is one line in queue.log. The log that items and topics name is the night's own, `sessions/systems-<sha7>-<date>.log`. The workflow also runs every test of the window again with the feature `dev`, and the dev chat's tests, on macOS and Linux. A landing runs only the window tests that exist in the dev build alone (`DEV_FILTER` of `board-window/src/ship/packages.rs`, the same text in linux-check.yml, pinned by a test). Such a test stands in a `#[cfg(feature = "dev")] mod developer` of its file or in a dev-only module (`board-window/tests/devwindow.rs` names one that does not). macOS is two jobs, `macos-1` (fmt, Clippy, doctests, half of the tests, `--partition slice:1/2`) and `macos-2` (the other half and the dev build's tests); a system's answer is its jobs' together, and the log keeps the job names. The systems that fail are one line in queue.log and one notification each on the dev board, once per sha;
A job cut at the 45 minute limit is read like a failed one: when its log holds failed or hung tests, the system counts as failing and one line names the counts (`windows: 149 fail, 26 hang, 882 never ran (cut at 45 min)`, `board-window/src/cmds/brokentests.rs`); one with none is "no answer" and a line. The failed and hung tests of each system are kept in `state/systems-<system>-tests.txt`: 1 to 10 tests new since the run before queue one `bugs` item that names them, more than 10 open the waiting topic `systems-<system>` with that file's path and a dig, none while that topic is open. The file takes the new tests only when the item or the topic was taken, so refused ones are new again the next night. A test that never ran in a cut run stays listed until a log shows it passed. A failure with no failed test in its log (fmt, Clippy, build) queues one `S · bug` item in `bugs` with its error text. No item is queued when an open or parked `bugs` item already covers that system and cause. A macOS failure goes the tests job's own way, one item in `tests`; `systems.rs` takes macOS only when a half was cut, which that way skips. On Windows nextest ends a test after 60 s (`.config/nextest.toml`), so a run with hangs still ends inside the limit.

## Layout

- `board-window/target/release/prw-dev run <words>`: the one CLI program. Every runner session, hook, merge driver, and child process names it.
  The runners, watchdog, jobs, and Linux tests run under `pr-watch-session` (`~/.pr-watch-dev/bin/pr-watch-session`) with sockets under `~/.pr-watch-dev/h/sessions/`.
  Use `prw-dev run attach <name>` to attach a terminal (press Ctrl-] to detach) and `prw-dev run screen <name>` to print the live screen.
  With no `pr-watch-session` there, a command that needs the sessions ends with exit 1 and one line that names it and `prw-dev run setup board`, which installs it.
  The LaunchAgent `local.pr-watch-runner` launches `/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev) --relaunched hidden` at login once installed, with `PRW_DEV_TOOLS` in its environment (keeping `prw-dev tray` until then). It boots the runners as
  `prw-dev run boot` does, shows the menu bar icon (`PRWatchDevStatusItem`), and docks the dev cards as panes of the app.
  Nothing builds the program before a command now. The post-merge hook builds it on a pull.
  After a hand edit it is `cargo build --release --manifest-path dev/board-window/Cargo.toml`.
- `prw-dev run setup` (`board-window/src/cmds/devsetup/`) makes a Mac ready to develop from this clone.
  `defaults/`: the runner's state a new Mac starts from.
- `runner/`: `prompt*.md` (the sessions' prompts) and `charter.md` (who does what; every runner session's prompt opens with it).
  The runner notes, the agent files, the plans and the item bodies are programmer shorthand. Titles, commit messages, docs and the CHANGELOG stay plain. `specs/runner-notes-rules.md` lists each note's rules with their reasons, for later edits.
  The runner's TypeScript is gone since 2026-11-12, and node's tests with it.
  One runner session and the `settings` tool run in Rust (`prw-dev run session`, `prw-dev run settings`, `board-window/src/session/`).
  Every runner's loop runs in Rust, as `prw-dev run loop`, in `board-window/src/loops/` (since 2026-11-12). LANE names the runner.
  The feature, bug, tests and Refactor runners share the build loop (`build.rs`, one pass in `buildrun.rs`, its real world in `buildworld.rs`).
  It builds an item in the lane's build folder and ships it beside the next build (`shipbeside.rs` starts `prw-dev run ship` in a process of its own).
  The tools runner has its own loop (`tools.rs`). It builds each item in a fresh worktree, with its plan and build sessions.
  `plan.rs` is the one place both loops pass through. It runs the plan, the build, and the review (`runner/prompt-review.md`, two rounds at most) for L, XL, and multi-part M items. Single-commit M items skip both plan and review. Before a planned build starts, `pack.rs` slices the plan's `path:start-end` ranges into the build prompt. Each review fix round resumes the build session by its id with only the review note. When no id was kept, it starts a fresh session instead.
  It lands through the same ship (`prw-dev run ship` with `LANE=tools`) as the other lanes, then asks the clone to take main. By hand, `prw-dev run ship` with `LANE=tools` and `prw-dev run park` do the same.
  The clone takes main in one place, `board-window/src/ship/liveclone.rs`. Every lane asks it at the top of each pass, before the usage gate, and the tools runner after a landing too. When main has moved, it first commits the clone's edited memory notes to main, then fast-forwards the clone. One lane does it at a time (`state/.clone.lock`); another that comes meanwhile goes on with its pass. When the clone cannot take main, the lane says why once in `queue.log`, and again only when the reason changes.
  Each loop asks the usage gate in its own process (`prw-dev run gate-ask` asks it by hand).
  A session with a READY, FAILED, WAITING or PARKED line is never read as cut off, whatever its words say. A plan that was cut off gives the loop no result.
  A READY word that is not a commit is not shipped. The item is built again, and queue.log says so. `prw-dev run ship` with such a word takes no lock and drops its shipping record.
  Every runner names itself in `LANE` when it starts a ship, the feature runner too. A ship without it is by hand (2026-12-17).
  A ship by hand works in its own folder, `hand-<commit>-<process>` in the work folder. It touches no runner's folder, shipping record or mark, and its log lines start with `[hand]`.
  The folder goes at the end with its build files. If the ship was killed, the build folder sweep removes it.
  By hand, a red check or a clash with main starts no session. The ship ends with exit 1 and names the failed tests and their log, or the clashing files. The answer file gets the same line. The builder fixes it in its worktree and ships again.
  Before any cloud check, a ship, train car or `hand-push` refuses a change that puts files back to an older main (`ship/undoes.rs`). A `git revert` commit may still undo its target commit.
  A ship by hand does not wait for queued bugs, sets no release kind and leaves its item queued: `queuedir done` does that part.
- `prw-dev run check` (`board-window/src/cmds/check/`) is the one check. The common ship runs it for the Tools lane through cargo, with no script.
  It has six parts. They are the settle mod's tests, the type check of the settle mod and the ticket board's mod, the plugin check, the Python left, the window's tests and the strings.
  `prw-dev run strings` also scans tracked markdown files outside test folders for quotes of the maintainer. The `tests` and `plugin` parts skip when `claude` is not installed. The window part runs all of its quick steps. These are clippy, doc tests and, on shape change, the code rules (`cargo nextest run -p codeguard`, which builds no crate of the app). It runs window nextest and the ticketboard tests only when those pass, each to the end. It shows the last 25 lines of each failed step. A failed window part is not run again whole. It runs the ticket board's tests (`dev/ticketboard/crates/ticketboard`, out of the workspace, so no other suite runs them) when the commits change `dev/ticketboard/`.
- `board-window/`: the dev board's reader and panel library (`src/panes.rs`, `src/reader/`) plus the `prw-dev` CLI, never shipped. In the developer edition, six violet dev buttons sit below the app buttons on the right stripe. They are **Dev chat**, **Build usage**, **Build activity**, **Build alerts**, **Topics**, and **Build settings**. `Lanes` and `UI kit` sit below the app buttons on the left stripe in a violet zone as full-size main views. Dev tabs show live state counts on their icons from `board-window/src/badges.rs`. The top bar shows **Status** and **Load** in every edition, with **Done** and the **Dev tools** switch added in the developer edition. The Load meter lives in `prw_ui` (`crates/ui/src/loadmeter.rs`), and the devboard calls it from there. Both stripes show labels that collapse with top fold buttons. The developer app icon is `crates/window/assets/icon-dev.svg` built with `ticket-workflow window icon`. `/progress` uses `src/progress/` from the same reader.
- `ticketboard/`: the ticket board, a Claude Code plugin, local and never shipped. Its reader is the Rust crate `ticketboard/crates/ticketboard`, out of the workspace, and its program `ticketboard`, which the plugin's hooks call for every read. `prw-dev run setup ticketboard` builds the program and links it as `~/.local/bin/ticketboard`. It moves PR Watch's `tickets_dir` into the board's own `~/.config/ticketboard/config.json`, once, when the board has none. It also makes the plugin live.
- The runners' switches run in `prw-dev`, in `board-window/src/control/`, as `prw-dev run <name>`. They are `pause`, `resume`, `pause-at`, `status`, `start-<runner>`, `start-tests`, `stop-<runner>`, `stop-tests`, `stop-errors`, `unwatch`, `revive-watchdog`, `start`, `boot`, `restart`, `restart-wait`, `stop`, `stop-all`, `stop-wait` and `health`. If `state/holds.json` cannot be read, the runners and the watchdog wait and say why until you fix or delete it. `prw-dev run say <lane> [--by <name>] "<line>"` logs a step line to `queue.log` and `live.log` when an agent works a lane by hand. `prw-dev run plan <id> <folder>` plans an item built by hand on its lane's plan settings (`loops/handplan.rs`). It holds the item (`state/hand-builds.json`, `loops/handholds.rs`): the runners skip it until `done`, `park`, a failed plan or a removed folder, or after 12 hours. A devboard press runs them in the window's own process. The health loop (`health-loop`, `control/healthloop.rs`) and the lock on origin (`origin-lock take`, `control/originlock.rs`) are Rust's too. The health loop's check is a `prw-dev run health-check` process of its own, which the watchdog finds. The session commands of the runners and the runners' table are Rust's alone (`control/runners.rs`).
- `prw-dev run usage` (the plain run, `--series`, `--figures`, `--gate` with its `--pool`, `--session`, `--since`, `--calibrate`) is Rust's (`board-window/src/cmds/usage/`); its cache is `usage/usage-cache.json` (not in git).
- `state/git-hooks/`: the four git hooks, links to `board-window/target/release/dev-git-hook` (`src/githooks.rs`: commit-msg, pre-commit, pre-push, post-merge); pre-push makes a push to main wait in the ship lock's line, in arrival order, then holds the lock under the `git push` pid until that process ends (the holder's own push and a push to another branch pass at once); a push to main that waited and finds origin's main moved stops with one line naming `prw-dev run hand-push`; pre-commit refuses staged Rust files rustfmt would change, `dev/` included, and also runs `ticket-workflow writing check` on the DECISIONS.md and decisions/ lines a commit adds (`src/decisionswriting.rs`; old lines and index lines never block), made by `prw-dev run setup githooks` (`prw-dev run git-hooks`), which sets core.hooksPath there for every worktree.
  Commit-msg refuses a quote of the maintainer in the commit message on any branch except `queue`.
  Pre-commit strips `originSessionId:` and `modified:` lines from staged `dev/memory/*.md` frontmatter.
  Pre-commit also refuses staged markdown lines that add a quote of the maintainer (`src/quotes.rs`).
  Notes landing strips those same two frontmatter lines from `dev/memory/*.md` before committing (`src/ship/notes.rs`).
- `ticket-workflow writing check <file>` (and `pr-watch writing check` in review sessions): for a `SKILL.md` it also checks the size (500 lines, 24 KB) and the frontmatter keys (`name`, `description`, `metadata`, `allowed-tools`), so a skill reads the same on Claude Code and Antigravity (`crates/features/writing/src/skill.rs`).
  After a pull in the main checkout, post-merge starts `prw-dev run live-after <sha> <parts>`. The parts come from the "Live after prw-dev run setup <parts>" lines and from any safe setup part whose file changed (`builds`, `agent`, `board`, `hooks`, `ticketboard`, `githooks`). Unsafe parts such as `state` still need a "Live after" line. When `prw-dev run setup agent` finds a loaded LaunchAgent on a different program, it stops the old job. It skips `bootstrap` if the wanted program already runs.
  That command builds `prw-dev` from main under a cargo slot, skips a `HEAD` it already built, then runs `prw-dev run setup <parts>`. Around the build it runs `target-sweep stamp` and `used` on the main checkout, so its `dev/board-window/target` keeps only what the last build read; a failure there is said and never fails the build. Its output is in `state/live-after.log`.
  A pull that names no part but changed `dev/board-window` builds the program alone. Lanes other than `tools` restart only when runner, ship, loop, session, control, queue or reader code changed, not on UI or finder commits.
- The dev chat in the Chat pane. There is only one. The violet **Dev chat** button on the right side bar, `View > Dev > Dev chat` and **Dev chat** in the empty Chat pane open `pr-watch-dev`, or bring its tab forward. Clicking **Dev chat** while it is already in front closes the Chat pane. **Discuss** on waiting queue, parked and topic rows opens Dev chat with the item prefilled, and **Open picture** opens its mockup file. `prw-app` routes it in-process in `crates/app/src/devchat.rs` under feature `dev` to `state/devchat/pr-watch.db`. Regular app chats run in-process in `pr-watch-app`. Its provider pick follows the app's `Chat` provider rule and hands over between Claude Code and Antigravity when one runs out of room. /settle clears and restarts the dev chat when `state/.settle-clear` appears after a turn ends.
- The dev session's hooks: `prw-dev run setup hooks` writes `.claude/settings.local.json` for Claude Code and `.agents/hooks.json` for agy. The guard, `board-window/target/release/dev-guard` (`src/guard.rs`, its two note-time rules in `src/notetime.rs`; list its rules with
  `dev-guard --list`; `src/held.rs` holds only a message to a session, for the session guard's refusals). Bash must take the leading time of a new topic line, and its date if it has one, from `date` in the same command. The guard refuses a typed one. An Edit or Write gets no typed-time rule. Under `~/.pr-watch-dev/topics/` the guard refuses one that holds today's date with a time later than the clock, and says to run `date` first. In `dev/topics/` and `dev/memory/` a time may be up to 5 minutes ahead; its hooks (`session-size-reminder`, Rust's `board-window/src/cmds/sizereminder.rs`, on each prompt: it counts the tokens of the newest answer, asks for the hand-over at 250,000 and every 25,000 more, and from 300,000 asks for it in that reply, `compact-hold`, the PreCompact hook in the same file: it stops an automatic compaction of the dev chat under 800,000 tokens, and the next prompt is reminded again, `chat-room` (`board-window/src/cmds/usage/chatroom.rs`, on each prompt: the time now, the week used, its line and the room to the next 07:00), `reply-check` (`board-window/src/cmds/replycheck.rs`, a Stop hook: a "my pick is" in the dev chat's last reply with no "because" and no "downside" in its paragraph or the next is refused once, 2026-11-25, the dev chat added it after the bare pick came twice), `prw-dev topics start` at a new chat and after /clear: the open topics); the settle
  mod (`settle-mod/`) runs `prw-dev settle stop` (`board-window/src/settle.rs`) at each reply's end and /clears when it prints clear; at each start after a clear it sends "resume" when `settle resume` prints it. That is once per clear and only in the session named pr-watch-dev. While a /clear waits (the host may queue it behind a turn that began meanwhile), the mod asks for no second one and `settle stop` asks for no /settle; a clear start cancels the waits from before it and removes the flag, and a chat that got a prompt (typed, an agent's report, a peer's message) or began a turn since its clear gets no "resume". Its start hook (`topics start`) leaves a grant, `state/.settle-grant/<session id>`. `settle resume` waits up to 2 s to take it. Another tab's clear gets no grant and starts empty, with no hand-over. Each grant and each ask is one line in `state/settle-resume.log` (`skills/handover/`, which /settle ends with; the size reminder asks for it from 250,000 tokens of chat). It also runs /settle (as a command, since the host refuses a prompt that starts with /) when `settle stop` prints settle for a settled topic: at each reply end while the topic still says settled, except the end of the turn its own /settle ran, and only in pr-watch-dev. `settle save` refuses a save that would put `memory/checks.md` over 45 KiB (46,080 bytes). It also refuses one while an open topic's State line is over 200 characters, or while the saved topic stays open with a `## State` block over 6,000. The same mod clears a worker tab and sets its effort by message: a message whose first line is `worker: effort=<low|medium|high|xhigh|max>` makes the tab run /clear, then /effort, then take the rest as a fresh chat (`prw-dev worker take|next`, `board-window/src/workertab.rs`); a busy tab does so after its turn, and /effort also saves the level as that model's default for new sessions. These hooks sit in the clone's settings, so they run in every tab opened here: the size reminder, the compaction hold, the chat room, the live-state check and the hand-over ask `board-window/src/devchat.rs` first and act only in the dev chat (`pr-watch-dev` or `pr-watch-dev-handover`). In away mode, when the dev chat's provider reaches its week or 5-hour limit and the other provider has room, the watchdog starts one `pr-watch-dev-handover` session under `pr-watch-session` on the other provider with the prompt from `topics/handover-agy.md` (`watchdog/handover.rs`). Hooks only stop damage (DECISIONS "Hooks only stop damage; style rules are no hook."): no hook checks a quiz's words, a picture, a link, an open choice or a settled topic (the settle mod runs /settle for it, with no refusal), and `dev-guard --list` names what is kept. /settle queues a waiting topic's dig with `prw-dev run dig-add`. The watchdog starts one at a time as the Dig job (session `pr-watch-dig`, `prw-dev run dig`), on its model, effort and source, while the job is not paused and the usage gate has room, open topics first; the Tools lane builds meanwhile. A deleted topic drops its dig, and a finished dig moves an open topic to asking; two runs with no "## Dig" park it. The dev chat waits for a dig's end line in `state/queue.log` with `prw-dev run dig-wait <topic>`.
- `pictures/`: the Swift helpers `blurboxes.swift` and `readwords.swift` and `neutral-words.txt`, for the Rust command `side-by-side`. PR Watch's tracked files
  keep no real names; a picture that shows a real word is refused. Output goes to `shots/` and `mockups/` (not in git).
  The UI kit is built with the `dev` feature of `crates/window` (`crates/ui/src/kit.rs` and `kitparts/`). It opens from the `UI kit` main view on the left stripe or as a separate window from `View › Show UI kit`. It shows every shared part in each state: a control has normal, hover, disabled, busy and error. The web UI kit (`/ui-kit`) went with the page (part 36 of the egui window).
  The style sheets show each component of the window in all 14 themes, one picture per component: `PRW_PICTURES=<folder> cargo nextest run -p prw-window sheets` writes `<id>.png` there. A picture has the 8 dark themes in its first row and the 6 light ones in its second, each cell at real size with every state. A UI kit part is drawn through the kit; a part only a screen draws is cut out of the window drawn over the test worlds. The list of components is the Components section of `specs/design-system.md`, and `crates/window/tests/sheets.rs` fails when one has no sheet. Without `PRW_PICTURES` the test still steps every sheet in every theme. A contrast guard checks every sheet's text at 4.5:1 and controls at 3:1 in every theme.
  Every view of the window is a row in `crates/window/tests/views/`, one file per group; its tests lay each view out at 480, 700, 1100 and 1600 px, full, empty and with very long text, and fail on a text that overlaps or runs out and is no row of the group's `KNOWN`.
  Draw one view, or one group (`PRW_VIEWS=tickets/`), in Spring Night and Spring: `PRW_PICTURES=<folder> PRW_VIEWS=stages-pr cargo nextest run -p prw-window views_pictures` writes `<group>/<view>-<state>-<width>-<theme>.png` for each name that holds `PRW_VIEWS` (add `--features dev` for the `dev` group).
  Draw a view in all 14 themes, full, at 1100 px: `PRW_THEMES=all` beside the same command.
  `docs/screenshots.json` maps every docs picture to its release version, scene (`app`, `dev`, or `hand`), and SHA-256 hash. `prw-dev run docs-pictures` redraws on a full release (`vX.Y.0`), on missing or older entries, or with `--force`. It runs `docs::docs_pictures` and `docs::developer::dev_pictures` (with `--features dev`), stages changed pictures, and updates `docs/screenshots.json`. Patch releases skip redrawing when all scenes are already up to date. When a redraw fails, the release goes on and the dev board shows a Stuck row until a redraw works.
  The devboard has its own parts picture in `board-window/tests/look.rs`. It draws `look-parts*.png`: every shared part in its looks, then each under the pointer. Its rule test is `crates/codeguard/tests/rules.rs`, shared with the toolkit and the new window. No file outside `crates/ui/src/theme.rs` and `tables.rs` may add a raw colour, a raw size or a hand-built table beyond its count in the test's list. The list only shrinks.
- `memory/`: Claude's memory notes for this project; Claude Code's own folder for them is a link here (`prw-dev run setup memory`). `prw-dev run setup user-rules` links `~/.claude/rules` to `~/.pr-watch-dev/queue/user-rules` and `~/.claude/CLAUDE.md` to `~/.pr-watch-dev/queue/user-claude.md`, and flags rule files over 4600 bytes or missing source notes in `dev/memory/`.
- `specs/`: the written-up specs of queued items, deleted when the item ships (`queuedir done` drops the ones no other item and no file names); `specs/design-system.md` is the app's look rules, read before any mockup or build of the page; audits and plans go in `~/.pr-watch-dev/topics/`; `DECISIONS.md` and `BUILDING.md` are at the repo's top.
- Not in git: the local files live in `~/.pr-watch-dev` (the maintainer, 2026-11-17 01:47): `state/` (what the runners write as they run:
  `queue.log` says each step, and `standing-<worker>.json` plus `standing-<worker>-ship.json` hold each runner's current stage, wait reason, and stop reason), `sessions/` (each session's answer and logs), `topics/`, `queue/`, `usage/*.json`, `shots/`, `mockups/` and `neutral-words.local.txt`. Every path of them comes from `DevHome::of(tools)`
  (`board-window/src/cmds/devhome.rs`): in the clone this Mac's folder (`PR_WATCH_DEV_HOME` names another) once its `state/` is there, until then
  the clone's own; in a worktree its own `board-window/target/dev-home`, so a build never writes this Mac's; in a test world with no
  `board-window/Cargo.toml` the tools folder itself. The words files (`strings.txt`, `neutral-words.local.txt`) and a mockup path
  in an item are this Mac's always (`DevHome::mac()`). Each board-window test run gets a fresh temp `HOME` and `PR_WATCH_DEV_HOME`
  from the nextest setup script (`board-window/.config/nextest.toml`). `DevHome` panics when a test resolves this Mac's `~/.pr-watch-dev`.
- The queue is the folder `queue/<lane>/` (items `<id>.json` plus `queue/items/<id>.md`, written only by code:
  `queue-add`, `queuedir`), the worktree of the branch `queue`, ignored by main. `queuedir`, `queue-add` and `unpark` run whole in `prw-dev`
  (`board-window/src/queue/`: `mod.rs` the verbs of `Queue` (a new item and its place, replace, fold, the moves, the sync of files written by hand), `branch.rs` git on the branch,
  `pairs.rs` the item files, `text.rs` the old text of an item, `checks.rs` and `scrub.rs` the checks of its text); the groom's verbs (`board-window/src/cmds/groom.rs`) move items through the same code, under the same lock. Parked, done and later items have
  their own folders there. A parked or later item goes back by itself when its reason is gone.
  A new yes joins its item until it is on main: `queuedir join <lane> <id> <file>` adds the words to the item's text and to
  `state/joined/<title>.md`. The check builds them on the item's branch and checks again; a new build drops the record.
  A `queuedir replace` by hand of a queued item is recorded the same way. The runner's `replace` after a build keeps the
  "New part" lines its new text lacks. While an item goes to main
  (`state/landing/<title>`), both are refused until a few minutes later.
  The groom's tend moves one whose needs are done, and its sweep moves the rest (see "Grooming by itself").
  Every move is one `queue.log` line; a delete names the commit to restore from.

Logs (settled on 2026-10-29 using the same rotation rule as app logs): `state/*.log` hold only today. Once a day the health loop (`board-window/src/control/logs.rs`) moves each log into `state/archive/` and gzips it a day later; archives past the keep days go (7 by default, `prw-dev run set-setting keep-logs-days`). The table of the logs is `STATE_LOGS` in `board-window/src/control/logs.rs`.

The trace (requested on 2026-12-08 for timing and outcome telemetry in dev tools). `state/trace.log` holds one line for each step that ended, a UTC start and one JSON object:
`2026-12-08T19:02:11.042Z {"name":"cargo","ms":2016000,"id":"4242.7","parent":"4242.3","item":"…","lane":"tools"}`.
A step is a `tracing` span of the program, written by `crates/core/src/trace.rs`. `item`, `lane`, `session` and `sid` come
from the nearest parent that has them. It rotates with the other logs.
- `session`: one runner session, with its stage, lane, item, source, asked model, effort, RAM peak and result.
- `stream`: what the model's stream said at its end. It has the real model, turns, tokens and cost.
- `ship`: one commit's checks and push, with how it ended. Since v1.427.0, it also records `ci` and `wait` child spans for `train` and `fix`.
- `cargo`: one cargo check, with its log and how many steps failed.
- `wait`: a wait for a cargo or ship lock, for a source with room, for `train` or `fix`, or at the usage gate. A lock wait is the child of its check.
- `hook`: one verdict of the dev guard, the usage gate hook, the size reminder or the compaction hold, with the rule that refused. It holds no
  command, path or prompt text.
- `reply` and `agent`: one reply or one agent of the dev chat, with turns, tokens, cost and time from its transcript. The
  `agent` span comes from the SubagentStop hook `prw-dev run agent-span`.

`prw-dev run trace` reads it (`--day YYYY-MM-DD` for a kept day):
- `item <title or id>`: one item's spans in start order, with its streams and hooks.
- `session <name or sid>`: one session's spans.
- `sums`: count, minutes and fails by lane and step.
- `slow [n]`: the n longest spans, 10 by default.
- `tokens`: count, tokens and cost by kind.

Automate what repeats (decided on 2026-10-02 so variable repeated steps run as deterministic code rather than AI tokens): a step done by hand twice becomes a script here (or a pr-watch command, when it runs inside a review pass).

The dev side is Rust (DECISIONS "Rust for everything but UI"). A pure function decides given a world, and the
world beside it reads and writes for real. Every command is `prw-dev run <name>` (`board-window/src/cmds/`).
The runner starts no node. There is no Python left in `dev/`; the readers check fails on any `.py` file.

## Usage

Rules: a build starts only when there is room for it under the pace line plus the gate's points; it never waits in the last 12 h before the weekly reset. Settled on 2026-10-07 to pace Claude usage across the week, and expanded on 2026-10-13 to reserve room for builds already running so runners do not all launch together once usage dips to the line. One rule counts what the builds in flight still spend, `running` in `board-window/src/room.rs`. The runners' gate (`board-window/src/loops/gate.rs`)
and the board's Day view both call it on the same read, so the pause line and the runners never differ. Report each
build's cost when it ships; a new Claude session every 2 to 3 queue items (long sessions cost more per reply).

The week past 100 % is extra usage, read from the account with the usage answer and kept in `usage/usage-extra.json`
(`board-window/src/cmds/usage/extra.rs`). The chart's top is then the monthly cap, and the line is violet, "Extra usage".
With extra usage off or no cap, the line is the log's guess, "Past 100 % (estimate)".
The Day view draws the same line over its day, and its axis goes up to that day's highest extra, with no % marks above 100 (that height is extra usage, not week %).
Under the chart, rows show enabled fallback sources. On Claude subscription, extra usage shows this month's spend ("$12.40 of $50 this month · 25 %"). When enabled as a fallback, API credit shows its spend ("$0.30 this week · $137.24 since on", from `state/api-credit.json`). The block shows only when a row has something to say.
The top of Usage follows the source in use. While the runners draw on an Antigravity sign-in pool, the head names that pool, says "in use", and gives the read time. The figures and week chart show that pool's 5-hour and week use, its calendar share, and its run-out time from `state/agy-quota-reads.json`. `PaceView` builds that view from the quota reads and the pool holds in `state/gate-pools.json`. Every source has the same week chart on its own week, with a line above it that names the source and both dates. Before the first read that chart is empty. The Week and Day switcher and Day view work for Antigravity pools too. When the active source reports a 5-hour limit, the switcher shows Week, Day and 5h; sources without one keep Week and Day only and fall back to Week. The 5h view plots 0 to 100 % across the active 5-hour window with its pace line, caller bands, reset time and summary line. The Day view shades the active 5-hour span in violet across the day, clipped when it crosses the day's edge, with a summary line below. Antigravity transcripts split into Builds, PR Watch and Your sessions, cached in `usage/agy-usage-cache.json`. The Claude week moves to a source row, any empty pool row shows when it is back, The pacing controls follow the pool too. The mode picker sits on the chart's legend row, and the chart draws the pool's week line, pauses and spend. A "Waits for room" pill shows on This week while the gate holds the pool. While the Antigravity switch is on and the runners draw on Claude, Usage shows the Antigravity sign-in quota apart from the Claude week. Before the first read it shows "not read yet", and a failed read shows its error in red. After a read it shows each family's 5-hour and week `% left` with the read time from `state/.progress-quota.json`. A runner reads `agy -p "/usage"` before picking a sign-in source and right after a refusal on one. While the board runs with the Antigravity switch on, it also reads again every 3 minutes when the last read is older than that, one read at a time. A failed read on this beat keeps the old read and its time. Nothing reads for API sources. Each successful read also appends to `state/agy-quota-reads.json`. Overlapping sign-in builds split each pool drop by token share to estimate `%` of family quota. Unbracketed builds fall back to saved tokens.

A reset inside the week is a fall, and the week never starts again. Confirmed on 2026-11-11, this reset only clears Fable's usage with no full reset. The week's % went down by more than a point with the same reset time. The lines fall
straight down there. Calendar, the pill and the calibration still count from the week's start. The falls are kept in
`state/usage-refill.json` (`board-window/src/cmds/usage/falls.rs`):
`{"week_reset": ISO, "falls": [{"at": ISO, "before": 80.0, "after": 32.0, "estimate": true}]}`. `estimate` marks a
level worked out from the logs, and the chart's tip says it with "≈". Antigravity pools read the same drop from
`state/agy-quota-reads.json` and scale each caller band across it. A drop on the same day moves the follow-line anchor
to the post-drop level and clears a pause from before the drop.

Builds may use (settled on 2026-10-15 from the usage-modes mockup): `"mode"` in `state/gate.json`, set on the Usage card. Only builds wait; the maintainer's own sessions and PR Watch's never. There are three choices, one per control
(DECISIONS, 2026-11-30). They are the whole week (`whole`), all but my work days (`workdays`) and up to the calendar
(`calendar`). A file with no `points` reads 0. Each keeps its own numbers, so a switch back finds them. An old
word still reads: `share` as `workdays`; `line`, `budget`, `rate`, `auto` and `auto-daily` as `calendar`. The old
numbers (`keep`, `budget`, `rate` and the rest) are no longer read. `gate-set` leaves them in the file. That does no
harm, because the read takes only the keys it lists.

Each mode paces every weekly subscription source by its own week. These are the Claude subscription, the Antigravity
Claude subscription and the Antigravity Gemini subscription. One `state/gate.json` holds the mode and its numbers for all
three. A pool's week is its week limit in `state/.progress-quota.json`, and its history is the reads of
`state/agy-quota-reads.json` that share its reset (kept 8 days). A pool at 0 % rests until its refill, and only its
week paces. `workdays` keeps `keep_day` % for each work day left on a pool. `prw-dev run usage --gate --pool
<word>,..` asks for those sources in order and prints the first with room. With none left it writes the earliest
refill to `gate-held.json` and exits 2. With no `--pool` it answers the Claude week and prints nothing, as before.
`--cost` and `--running` are Claude week % and count for the Claude subscription alone. A runner skips a source over
its line and takes the next in its Order. With none left it waits and takes no paid API step. An urgent item passes
the line. API sources are never paced. Each ask writes the pools it holds to `gate-pools.json`. The devboard reads it,
so every place that names the source in use names the step the walk starts now. While the walk waits, they name the
step it waits on. A held pool counts until its "goes on" time or its week's end, so a long build on another pool does
not bring it back early.
- Work days (begun on 2026-10-15 with a 20 % reserve for own sessions). Replaced on 2026-12-02 by a dynamic reserve measured from PR Watch and own sessions. Own sessions are the dev chat and every session that is not a queue build. Their use is the week's use less the builds' use. Their rate is that use over the days gone this week, at least 1. The gate keeps the rate times the days left to the reset. Builds stop at 100 % less it. Own sessions at 10 % a day with 4.7 days left keep 47 %, so builds stop at 53 %. A quiet day raises the line and a busy day lowers it. The status line and the devboard say it in the same words: "own sessions 10 % a day, 4.7 days left, 47 % kept". With no own use yet this week, the first day keeps the old step, `keep_day` for each work day left. The usual end of day is learned from the last 28 days (dropping at the maintainer's usual end of day, 2026-10-27). `keep_day` is the one number of `workdays`.
- Every mode draws the week's line on the chart, as the dev chat's room line does. A tag says its room until the next day start. The mode pick sits beside the Week and Day pick, in the week and the day view.
- Follow pace to reset (a toggle in `calendar` added on 2026-12-04): `"follow_line"` in `state/gate.json`, a true or false, off by default. A toggle beside the pick, shown only in `calendar`. The dashed "Pace to reset" line starts at the week used now. On, builds stop at the violet Pause line, drawn once a day at the day start from the week used then to 100 % at the reset. `points`, `pause_start` and `corner` are not read, and their rows hide. "Lower to go on" still works. `whole` and `workdays` ignore the key, and the last 12 hours before the reset never wait.
- Spend now lifts the pause line in `calendar` mode while `follow_line` is off (`board-window/src/spend.rs`). Four keys
  in `state/gate.json` hold its state. `spend` is the lift in points from 0 to 50, where 0 is off. `spend_until` is
  `tools`, `app`, `bugs`, `tests`, or `time`. `spend_at` is a timestamp in milliseconds for `time`. `spend_end` is a
  timestamp in milliseconds that the tick writes once the lane empties or `spend_at` passes. After `spend_end`, the lift
  slopes back to 0 in a straight line over 12 hours. Once it reaches 0, the tick clears `spend`, `spend_until`,
  `spend_at`, and `spend_end` and writes one line to `queue.log`. Setting `spend` above 0 for an empty lane fails with
  exit 1 and changes nothing.
- The curve numbers are in `board-window/src/curve.rs`.

## The queue runner

`prw-dev run start` works through `~/.pr-watch-dev/queue/<lane>/` in `pr-watch-session`, one item at a time: the usage gate, then a fresh
headless session builds and commits the first item and ends with `READY <sha>`. What an earlier build left uncommitted
goes on a branch `stopped/dev-<time>` (found 2026-10-09: an earlier build's leftovers stop the next one). The
runner (no tokens) then checks the item and pushes it; each failed check gets one fix session, then the item
parks and the queue goes on. An unparked item (the tools runner too) resumes from `refs/parked/<slug>`, or builds again from its plan if it no longer rebases onto main. A built item whose rebase onto the fixed item before cannot start now (no source has room, a pause, a stop) is not parked: its build is kept there too, for the next pass, with the commit it was built on (`refs/parked-from/<sha>`), so only its own commits are replayed onto main. A release waits for the full suite.
- Cross-lane merge-train (`board-window/src/ship/train.rs`). Ready commits from `app`, `bugs`, `refactor`, `testfix`,
  and `tools` join `state/train/`. One leader waits up to 2 minutes or 6 commits, stacks them in `work/train`, and runs
  one check on the tip. On green, it pushes once to `main` and marks all items done. On red, it bisects the stack to
  isolate the failing commit, sends it to its fix session, and pushes the rest. A ship that waits for the train is
  checked alone meanwhile (`ship/ownchecks.rs`), and the result is in `state/train-own/`. A car the leader takes alone
  has its own check ended at once, because the train checks the same change. One that is red alone leaves
  the line and goes back to its builder. The leader boards the green ones first. When the tip is red, the leader waits
  for the own checks of its batch that still run. Every car that is red alone then leaves at once, and the rest gets one
  new check. A check of two or more cars that is still running is cancelled the moment a car's own check is red: that car
  leaves at once, without waiting for the others, and the rest is checked again (a cancel that fails changes nothing). Before it bisects, the leader checks for a stacked or waiting car whose own check is green on `main`'s tip. If one exists, that car lands first, alone, and the leader restacks the rest on the new `main`. It bisects only when none is red alone and none is green on `main`'s tip. The part before the failing commit, proven green by the bisect,
  lands at once, before the rest is checked. A commit with nothing to check, such as
  a docs edit, pushes at once without the train. When the push of a one-commit train fails, the ship goes on from the
  checked commit, so it does not run all the tests again.
- A picked item with a missing `~/.pr-watch-dev/mockups/...png` path waits in `state/picture-waits.json` while a mockup session draws it again, until Yes (`queuedir picture-yes <lane> <id>`).
- A release is one chain (decided on 2026-11-13). Existing bugs finish, tests run, failed tests fix, and green triggers release. The bugs queued at the last release finish, or that release gets 12 hours old (2026-12-22); refactor items never hold it (2026-11-30). Then the full suite runs on main's head (`ship/suite.rs`, in the test checkout under the cargo lock). Red: its failures are queued in the tests lane and nothing is cut. The next cut waits for them, then runs the suite again. A test parked after two fixes gets a topic in `~/.pr-watch-dev/topics/`, and the maintainer decides. Green: the release goes, and a passed suite is never re-run when main moves during the cut (if only unshipped files moved, the cut moves to the new head; if shipped files moved, the cut tags the passed commit and merges onto main). The files are built on this Mac, or at GitHub from the release commit while the repo variable `RELEASE_BUILDS` is `on`; any other value is the way back, and this Mac also builds when GitHub does not. When the file scan stops a cut, the runner pauses releases and opens a topic in `~/.pr-watch-dev/topics/` for the dev chat. A push keeps its bump until the cut.
  One cut runs at a time (`state/.release.lock`, taken at the top of the cut and freed when it ends; a dead holder's lock is taken over): a second cut says "a release already runs since HH:MM" in queue.log and ends at once. A by-hand `queuedir done` of an app or bugs item only keeps the bump and starts no cut. A hand `done` and a cut's spend of the bump take the ship lock and wait only for a live holder, never for Stop now. A cut clears the bump only if it is still the one the cut read, and a failed cut clears it only when its tag is on GitHub, not when a second cut left a local tag of that name. The cut waits for its cargo slot before it checks out its commit in the `release` folder.
  The cut starts on a feature, or a fix 24 h old, once the newest tag is 1 h old. It starts only when nothing it waits for is left. A bugs push keeps a patch, and a features push keeps a minor (settled on 2026-10-26 via lane rules and cut checks). A feature build must be fully covered by its own tests (2026-10-26).
- The tests job (`prw-dev run tests`, in `board-window/src/testsjob/`; session `pr-watch-tests`) runs no local suite on its own. It started on 2026-10-06 as a parallel job on release tags that queues failures as bugs. On each look it reads the latest completed nightly `.github/workflows/rust.yml` run on `main` and saves its run id in `state/.actions-run` once its items are queued. It logs a pass or queues failing tests as S · bug items. On each new release tag it checks the bundled third-party files for known holes and scans origin/main with SonarQube (`state/.scanned-tag` keeps the last tag; queued on 2026-10-27). The release suite (`ship/suite.rs`, `testsjob/actions.rs`) runs on GitHub Actions first without taking a Mac cargo slot, reusing a completed `rust.yml` run or pushing `ci/release`. Only the two macOS jobs (`macos-1` and `macos-2`, the suite split in two halves by nextest's hash partition) gate the release suite until the Windows work starts: the release passes when both are green, its test count is their sum, an absent or cancelled half is no answer. It falls back to local `cargo nextest run` and `cargo test --doc` only when GitHub Actions is unavailable. Its run shows on the Test runs card, and a real failure becomes an S · bug item.
- The errors loop (session `pr-watch-errors`) handles new errors automatically. Started on 2026-10-06 as an orchestrator job, it gives PR Watch's new error records and runners' red errors a short triage session. That session queues a defect or says why not. An error whose fix shipped already is "back" (avoiding fixing the same regression twice, 2026-10-12). The loop is `prw-dev run errors`, and one call of the error watch is `prw-dev run errorwatch`. Both are
  in `board-window/src/errors/`. The errors loop and the health loop look at their own program file between two looks.
  After a new build, each asks for its restart, the errors loop only after its triage session ends. `prw-dev run errorwatch --check-now` writes `state/errors-check-now` so the loop wakes early and reads without the 10-minute wait, then writes `state/errors-checked.json` with the count before triage starts.
- Session settings (`specs/session-settings.md`). Each session reads its lane's or job's settings (`groom`, `dig`, `docsweep`, `docsfull`, `doctor`, `triage`, `finder`, `optimizer`, `retry`, `queue-add`) from `state/sessions.json` as it starts. Per-source cells use `set-setting <job> <source> <model|effort> <value>`.
  No session may set a wakeup or a timer, because `claude -p` stays up until a wakeup fires.
  A claude runner session of build, review, fix, groom gets `--tools Bash,Read,Edit,Write,Agent,ToolSearch,Monitor,TaskStop`; plan, queue-add, triage, rebase, dig the same without Monitor and TaskStop; docsfull and docsweep only `Bash,Read`; each also `--disable-slash-commands` (`session/texts.rs` `tools_of`). Other labels, agy and cloud start as before. Runner sessions carry `PRW_RUNNER=1`, and `prw-dev topics start` prints nothing for them unless the session is the dev chat.
  A lane's Runs on pick (This machine or Cloud, under Source) is the key `runs_on` in its entry (`set-setting <runner> runs_on mac|cloud`; the stored word stays `mac`, the pick says "This machine" since 2026-12-05): no key reads This machine, `"cloud"` reads Cloud, any other value is a red "is not a place" and the lane runs on this machine. Jobs have no such key (2026-12-01, built by hand alongside `cloud-1`).
  A lane's prompt cache time for its Claude sessions is the key `cache-ttl` in its entry. `set-setting <runner> cache-ttl 5m|1h|default` sets it. `5m` or `1h` gives its next Claude sessions `CLAUDE_CODE_PROMPT_CACHE_TTL`. `default` removes the key, and Claude Code keeps its own time. Antigravity sessions never get it. It began as a one-lane trial (the maintainer, 2026-12-09: yes to the 5-minute cache).
  A Cloud lane runs only its first build session as a Claude Code cloud session (`session/cloud.rs`): `claude --cloud` runs in the main checkout on main, on a terminal made by `script` (the CLI refuses a piped run), so the VM clones origin's main, and its task is `runner/prompt-cloud.md`, the item, the plan and a branch `cloud/<lane>/<item>-<try>`. The session pushes that branch only, then one empty end commit whose last line is `READY`, or `FAILED <why>`. The runner looks every minute with `git ls-remote`; READY gives the commit before the end commit, which it fetches into the build folder, checks and ships on the Mac. A FAILED that names macOS builds on the Mac once; any other FAILED ends as a local one does; no branch by the lane's hung time says "cloud session silent" and builds on the Mac. The plan, review, fixes, check and push stay on the Mac. An App bugs or Refactor cloud build also runs the full check, the cargo steps the ship runs for an app change (2026-12-08, the maintainer). A green one puts `CHECKED <tree>` just before `READY`, and the ship skips its first check for that tree (`ship/cloudcheck.rs`). The Linux check runs no macOS-only test. They are marked ignored off macOS, and the release suite runs them on the Mac. A resumed ship takes no cloud check. The cloud check holds the devboard and the crates it uses. A change to the ticket board is still checked on the Mac. A replay over main gets the full check of the cloud like any landing. Only the subscription step goes to the cloud (the usage gate still decides). A `claude --cloud` that uploads a bundle or gives no link starts nothing and says its own first lines and its exit, or that it timed out after the limit, in queue.log and the flow watch. Only an output that names the GitHub App says "Cloud needs the Claude GitHub App on st4s1k/pr-watch (github.com/apps/claude): the maintainer installs it." and sends the notification. Before it starts, the runner looks at each commit the plan names: one that is only on the Mac gets its local branch pushed to origin (never `main`, never forced); if none can be pushed, the build runs on the Mac and queue.log says so. The runner never deletes a `cloud/` branch on origin. The session's row reads "Cloud · default model" with its link (a `.cloud` file beside the answer holds its start time while it runs); its usage reads "about X M units", the Mac mean for its model and effort.
  Each build session of every lane ends its queue.log line with the Mac's RAM peak in its span ("RAM peak 21.4 GB", sampled each minute, `session/rampeak.rs`; a cloud wait samples the same at each look). After a Cloud lane ships its fifth cloud item, and after each five more, queue.log gets one line, `cloud vs Mac, last 5 each: 18 min vs 31 min an item · usage: Mac 0.6 M units an item, cloud about 0.6 M units an item · Mac RAM peak 14.0 GB vs 22.5 GB` (`reader/cloudcompare.rs`). A cloud session sends no count back, so its usage is the mean of the last 5 Mac sessions with the same model and effort, marked "about" ("no Mac item to compare" with none); the Claude week's change is no longer read; a side with no RAM readings says "no reading".
- Plan and build (settled on 2026-10-15; `specs/plan-build-split.md`). Smaller models build faster and cheaper from a strong plan. L, XL, and multi-part M items get a plan session, then a build session follows test first. This holds in every lane, the Refactor lane too. Single-commit M items skip plan. A failed build or fix runs on its configured settings only, with no automatic Opus high retry. An item built in parts is planned once (2026-11-26). Each later part reuses the plan and the commit kept beside it. It plans again, by editing the same file, when its part's files, the part list or that commit changed. From the built commit until its reviews end, the runner keeps it in `<slug>.kept` beside the plan. After a stopped or cut-off fix, or a runner that died, the next start cherry-picks that commit, fixes the finds left and runs the reviews left. It does not plan or build the part again.
- Ticket work comes first (settled on 2026-10-21 so ticket delivery never waits on the dev pipeline). While a ticket session waits for the Mac, no runner starts an item, a session, a check or a release.
- Nothing on the maintainer's screen: every session's prompt says no window, no app, no `open`, no osascript, never
  /tmp, and `prw-dev run screenguard` (Rust, `board-window/src/cmds/screenguard.rs`) refuses such a command, and the window program itself (`prw-dev` with no no-window word first: the list is
  `board-window/src/nowindow.rs`, also read by main.rs). `prw-dev run <command>` keeps itself out of the Dock.
- Paused (2026-10-06). It assumes paused on disconnect, auto-resumes on a green health check, and lets non-Claude steps finish. No session starts while the health check is red or Pause is on, and `prw-dev run health-check` only checks installed providers; a cut-off session goes on in the same session. Suites, parse checks and git steps go on. Each runner pauses on its own (added on 2026-10-09 to leave selected runners active overnight without stopping them); so does the tests job (added on 2026-10-15 because release suites can load the Mac). A green login is kept 10 minutes (`state/health-logins.json`), so `agy models` does not run every 30 s. A failing login is probed at each check. GitHub and the servers are checked every time.
- Held (2026-10-27). One writer stores hold state and one reader answers who holds a runner and why. A runner is paused (by you, stops now, goes on at Resume) or stopped (by you after its item, or by a restart rule). Or it waits by a rule (usage gate, health check, Bugs first, Mac sleep, login, or an off loop). They live in `state/holds.json`, written under one lock by `Holds::set` in `board-window/src/control/holds.rs`; `held` in the same file answers "held, by whom, why" for the runners, the watchdog and the board; `prw-dev run status` (Rust, `board-window/src/control/status.rs`) prints it per lane. Each `paused` entry holds `{"at", "why"}`. Old bare timestamps still read with no reason. A hand `stopped` entry carries `"by": "you"` beside `at` and `why`. `pause`, `pause-at`, `stop`, `stop-all` and `stop-<runner>` take an optional trailing reason and log it to `queue.log`. "Pause here" is no hold: it is a line in the lane's queue (the lane's own
  mark, `lane-<id>.json`), and the runner that reaches it waits with the reason "reached your Pause here" until the
  line is taken away (the ×) or Resume. "Pause here" in `lane-<id>.json` also stores `{"at", "why"}`, while old bare strings still read. Holds are read from `state/holds.json` only. When `state/holds.json` cannot be read, does not parse, or cannot be written, `Holds::set` leaves it untouched and returns an error. Pause, Resume, and Stop refuse and say why, while Start still starts everything and says the stops were not cleared.
  Each job has a Pause of its own too (2026-11-12): `prw-dev run pause <id>` and `resume <id>` with the nine hold ids `groom`, `dig`, `docsweep`, `docsfull`, `doctor`, `errors` (the errors triage), `finder`, `optimizer` and `release`. A job's Pause ends no session. Its next start waits, and a
  running session finishes. The top Pause holds every job but the release cut: only `pause release` holds that, and queue.log says once since when and why. Under the top Pause, a Resume of one runner or job ends
  the top Pause. Every other runner and job is then paused on its own. The tests job (`suite`) keeps its one Pause and stays out of that rule.
- Login failed (2026-10-22, confirmed after Claude Code access dropped for 26 min while the health check stayed green and runners stopped): a session that ends on the login's words is a wait, never a failure; a probe finds when it works.
  Since 2026-12-22 this holds every session only when the API credit was refused (`state/login-failed`). When the Claude subscription is refused, because the plan ended or the sign-in is gone, that source rests for an hour (`state/subscription-until` and `-why`) and the session goes on at once on its next source. With no other source it waits for the rest's end, then tries Claude again. The files stay after the hour and go when Claude answers. While they are there "Claude has room" is no, so in away mode the hand-over chat starts on Antigravity.
  In away mode, with a Claude dev chat and no hand-over chat, the watchdog asks Claude itself (`watchdog/claudecheck.rs`): one tiny call every 30 minutes, and a second one 5 minutes after a first refusal. Two refusals in a row start the rest. An answer ends it. A server error, no network or a limit changes nothing.
- Pushes wait for GitHub (VPN off, outage) instead of stopping; a release commit on main is replayed over
  (`board-window/src/cmds/mergedrivers.rs`), then held to the full check when code moved (`ship/push.rs`); one that
  fails goes to a fix session. Only a replay that cannot stops the runner.
- One landing at a time goes to main (2026-12-17). It takes the landing lock, `state/.landing.lock`, before it replays and
  lets go after the push. So main does not move while the replayed commit is checked. A ship, the merge train, the doctor's
  push, `hand-push` and a tools change all wait in its line. The lock is free while a rebase session cannot start now
  or a push waits for GitHub, and when its holder is gone. The holder's rebase session never waits for a pause, a red
  health check, a failed login or a busy Mac: it says why and goes on as one that cannot start now. A landing takes the ship lock only to push, so a park or
  a release does not wait for the check. The doctor's push takes it the same way, and checks its commit in full first.
  `hand-push` holds a lock of its own folder from start to end, so a second one in the same folder stops at once with one line.
  It fetches, rebases and starts the cloud's check of its commit. When the commit changes Rust, the quick checks
  (fmt, clippy, guard tests) run on this Mac beside the cloud's: a red one cancels it and ends the push. All of this is
  before it takes the landing lock. It checks again under the lock only when main moved, with no quick checks first,
  then pushes under the ship lock. A replay that needs no check is not one of the three a landing may do.
  A push of `hand-push` that is refused says git's words in queue.log. When main moved it rebases and checks again at
  once. Else it lets its turn go and tries again after 1, 2, 4 and 8 min. It stops at the fifth refusal.
  Its push has the lanes' sign-in and time limit (60 s), and a push stopped at the limit counts as refused. When the
  folder has a new commit by the time main moved, it pushes nothing and says to run it again.
- Settles by itself (2026-10-04, making sure queued work finishes and resolves unattended): shipping never runs the full suite; a failed check part reruns once alone, and a pass is a flake, named in `flaky.log`. A run that cannot start its test binary runs again whole, once, and names no flake. Flaky tests (DECISIONS "A flaky test is a bug") become S · bug items. More than 8 from one run become one item for the run, with each error kind and its count. Each item names the test's first error.
  A session stopped by the account's usage limit is tried again after the limit resets, never parked.
- The watchdog fixes whatever goes wrong, in every lane (2026-10-08, assigning recovery to orchestrators; `specs/watchdog.md`). It runs one doctor session per kind of trouble, at most 3 in 12 h a lane. The flow watch (added on 2026-10-21) catches flow bugs early. It reads PR Watch's moves through `ticket-workflow` and saves each refused one in `state/flow.json`. A step past its limit is a Health row, by the app's rule. The Errors card shows each as a Flow row with State "Watching", and the row goes when the move looks right again. The health look saves each problem of `prw-dev run health` and `ticket-workflow health` that waits for the maintainer or the dev session in `state/healthlook.json`. The Status popup shows them in its Health row, and a row goes when its problem clears. Nothing is sent to a chat.
  The watchdog runs in Rust, as `prw-dev run watch` in `board-window/src/watchdog/` (session `pr-watch-watchdog` runs
  that program itself). It starts again by itself on a new build of `prw-dev`. When it is not running, or made no look in 10 min, the tray (`prw-dev tray`) starts it again within a minute (`prw-dev run revive-watchdog`), never while Stop holds it or it is switched off.
- A built item that comes a third time unchanged stops the runner ("no progress on ... twice"; 2026-10-08: the
  one-look item stopped the runner after two parts, so each part built resets the count).
- An item with parts left keeps its lane until its last part ships. A high item with parts left goes before any item of the same or a lower priority. Parking an item ends its running session without resume or fallback.
- The runner moves a Tools item to Done when its new text names its parts and has every one built. It puts the text in first. A build may find every part already on main. It commits nothing and writes that text alone. The runner then moves the item to Done, with no check and no fix session.
- The next part starts on the part in its checks. A part's build writes the item's new text in its own file, `state/items/<folder>-<slug>.part-<N>.item`, and the next part builds from that text. A part with no such file waits for its push. A fix of the part before it can leave the next part unable to replay. It is then built again, with no park. A park of the part before it drops the next part, and removes the item's part files.

## Adding to the queue (2026-10-01)

`prw-dev run queue-add` puts an item in its queue at the place the queue rule gives it. Found 2026-10-07: an item failed while the removal beside it went
through and the queue lost an item, so a count that differs removes what was written and nothing moves. A new item has
the personal and company strings of the strings check (`prw-dev run strings`; its words are in `~/.pr-watch-dev/strings.txt`, never in the repo, copied by hand to another Mac) put out of it (`board-window/src/queue/scrub.rs`). `--lane refactor` refuses an item with no `Gain:` line holding a number (`--force` passes it). An item that is no bug or refactor needs a line `Follows: DECISIONS <commit or quoted entry title>`: the commit touched `DECISIONS.md`, or a line of it starts with the title in bold. With none, or no match, it refuses: "name the DECISIONS line this item carries out; a new rule gets its DECISIONS line first" (`--force` passes it). It also refuses any bug item that carries a `Follows:` line. An item that names no file tracked in the repo is refused. The refusal gives the full path of each short path that matches (`--force` passes it). `overlap` reads the same file list.
`prw-dev run strings` also checks tracked markdown files outside test folders for quotes of the maintainer.

A need is `Needs: item <id> done`. `Needs: item <id>#<N> done` waits for part N of an item built in parts. `queue-add` refuses a `Needs:` line in any other form, `--force` too.
`queue-add` refuses an N above the item's parts. A need on the whole item beside it wins.

The Features lane shows as App features and the Bugs lane as App bugs; their folders stay `app` and `bugs`. On 2026-11-28, the maintainer routed dev tool bugs into the tools lane. A dev tools bug goes to the tools lane. Its paths under the `Files` line are all in `dev/`, `.claude/` or the runners' code
(`board-window/src/queue/devbug.rs`). `queue-add` with no `--lane` puts it there. `--lane bugs` refuses it, `--force` too.
Errors triage is told the same.

After the add is saved, queue-add asks one short Sonnet session a question. The question runs in Rust, in queue-add's own
process (`prw-dev run queue-propose`, `board-window/src/cmds/queuepropose.rs`), and a Pause is not waited for. Does the new item fold with the queued
items of its lane that name the same files? A building item is left out. It prints "queued alone", or the fold it proposes
and the command for the maintainer's yes. That command is `prw-dev run queuedir fold <lane> <size> "<title>" <id> <id>...`.
It writes one markdown file `items/<id>.md` with the earliest queued time and all parts split by `Part <n>` lines. An item that needs another stands after it, else the order is as asked. It writes "Built in <N> parts: (1) <title>; (2) <title>." first, so the runner builds the fold in parts. The needs on a part move to the
fold. A building part is refused. A Pause skips the question, and a runner's own add and its sessions' (QUEUE_BY, QUEUE_NO_FOLD) ask none. The item stays
queued alone whatever comes back.

When an item ships, `queuedir done` (in `prw-dev`) moves it to `done/<lane>/`. A second commit (`shipped:`) then takes its files off the
disk. Git keeps them in the done commit, where the board's Done reads its size and priority. The same commit frees what waited
for the item: its id leaves the Needs of every queued, later and parked item. A later or parked item left with no need goes
back in the queue.
Then a commit on main deletes the item's spec files in `specs/` that its text names and no other queued, later or parked item and no tracked file names
(the look page always stays). A clone not on main is left alone, said in `queue.log`.

`prw-dev run overlap <item>` lists the queued items that name the same files. The groom session runs it for each new
item and folds by feature, in every lane (2026-11-14, the dev chat added it; DECISIONS, the groom's entry): all the items for one feature, such as the gallery items or the New ticket chat items, become one item shipped in parts, its text saying "Built in <N> parts: 1 ...; 2 ...". Items linked by Needs become its parts in that order. A file both only name (README, DECISIONS, CHANGELOG, a mod.rs, lib.rs or main.rs list) is still no reason. `queue-add` asks for no `Speeds:` line; the comfort check ended on 2026-11-07 (DECISIONS: "the hold has ended, so queue-add asks for no \"Speeds:\" line and comfort no longer goes to `later/` by default").

Grooming by itself. The groom oversees every queue (2026-11-07, organizing all queues like an orchestrator). A code step moves what it can prove. A model session decides the rest. It asks nobody (2026-11-08, barring groom questions): the newer of two decisions wins, a Needs loop is broken by the DECISIONS order, and what no decision settles stays as it is. It runs on an add. Tend runs at every watchdog look, and the code check at most once an hour or when the queue changes.
A model sweep is a refill, a daily or a weekly one. No sweep starts while a Pause or a red health check holds the sessions
(the devboard's Run now press still starts one). The parts, in the order they came (2026-10-07, adding automated grooming): `board-window/src/reader/order.rs` is the
one order of a list (S docs items first, oldest first, then items over 3 days old, then the turns S S S M M L; a higher priority goes over it). Each time a pass adds an item (2026-10-19: "groom the queues every time a new item is added, build and bugs go
together, tools are another thing, groom it only when a tool item is added to the queue") one short groom session
starts. On an add it also drops what it proves shipped or duplicated. It carries out two rules itself (2026-10-20, keeping queue practices inside grooming). Two or more S · docs items fold into one. Small refactor items fold into a wave of at most 6 parts. The Refactor lane is groomed with the app and bugs lanes (2026-11-06). An add whose items the code check finds nothing about (`prw-dev run groom-check add`: no flag, no shared file, no fold rule) starts no session.

The groom's code check (2026-11-06, running an automatic Rust sweep over queues inside devboard). `prw-dev run groom-check` reads every lane, parked and later, with no model. It flags what it finds, as the model sweep's short list (no ask is written anywhere). Checks cover missing or deleted files, missing or done needs, invalid `DECISIONS` quotes, twins by title or files, later items without Valuable lines, blocked chains, and lanes idle for 3 h without holds or builds. The report adds one line, "idle: app 6 h 10 min, bugs 5 min ..." ("unknown" with no done line in `queue.log`). It drops nothing. The watchdog runs `groom-check tick` at
each look (the checks at most hourly and when the queue changed, `Daily::groom_look` in `board-window/src/watchdog/daily.rs`). `groom-check tend` runs first
at every look, and a failed one waits an hour unless the queue changed. It brings back `later` or `parked` items with met needs by the groom while a lane holds under 5 items, bugs first. It also starts a
down runner whose lane holds an item unless you stopped, paused or switched it off. It also sets the head of a stuck lane's chain high in its own lane (`priority`, as `watchdog`, once: not when it is already high or urgent, alone in its lane or building, and never one whose priority the maintainer set), with one `queue.log` line. The tick saves its last move in `state/groom-check.json` (`last`), and the Groom row's Last run shows it. When the tick says a sweep is due, `prw-dev run
groom sweep` starts in a `pr-watch-session` of its own. One groom runs at a time. A due sweep waits for a new-items groom to end. An add made during a sweep waits in the wants file, and the sweep's process grooms it when the sweep ends. A lock holds while its process runs and began before the lock was written. Runners names the sweep's row "Groom sweep". The groom session runs in Rust (`board-window/src/cmds/groomrun.rs`): the sweep,
and the groom after an add, which a runner's loop starts as `groom <queues|tools> <list> <title>...`. Pause on the Groom row stops the code check, the tend and the sweeps; the Run now press still runs one. One session on the Groom row's model (Opus at high till set) reads the list the Rust command built. On Fable's limit it stops and waits for the reset. A short one runs on news, once in 24 h
(DECISIONS gained a title or a flag is new) and every live item once a week, at any hour.
Every sweep carries one line for each later or parked item and a count of queued items per lane. A line gives size, kind, age,
each need and whether it is done, and why the item waits. The session moves items itself with `prw-dev run groom`.
`move <list> "<title start>" <queued|later|parked|done|queue|bugs|refactor|tools> "<why>"` moves an item between states or lanes. To put an item first it runs `priority <lane> "<title start>" high`. It sets priorities by kind (in Tools, speed and cost of the dev process are high and quality of life is low; a bug that breaks a lane is high, other bugs are medium), never urgent, and never over one the maintainer set. Its order moves stay inside one priority.
`words <list> "<title start>" <file>` rewrites an item's text. `drop` takes only replaced or shipped items; a real cut runs `cut <list> "<title start>" <file>`, which parks the item and opens `topics/delete-<id>.md`. In the lane's Parked fold, a waiting cut row shows Delete (asks in the row), Keep and Later buttons that call `groomcut::settle` in process; `settle <id> delete|keep|later ["<why>"]` runs the same pick from the shell.
It merges items that ask the same. It asks nothing: a reason in the maintainer's word or a look change with no mockup stays where it is, and the newer of two decisions wins. The refill is the third sweep. A lane holds under 3 queued items while its later or parked
holds one, and something changed since the last sweep. Then a sweep reads only the later and parked items and fills the lane to 5, bugs first.
It runs at most 2 a day. A session's summary goes to `queue.log`, and the Groom row's Last run shows it. Nothing is sent to a chat.
Jobs is a tab inside Build activity and has ten rows. The eight job rows are Groom, Dig, Docs sweep, release, Docs sweep, full, Doctors, Errors triage, Refactor finder, and Optimizer. The two timer rows are Release cut and Full suite. A row starts with Pause
(Resume while the job is paused), then shows Session, State, Last run, Next run and Run now. A paused job's State reads
"Paused by you · <time>" in amber and its Next run reads "on Resume". A paused job whose session still runs reads "Running · paused by you · <time>". A paused Groom starts no session, an add-time groom too: the add waits in the wants file and one groom runs for all of them after Resume. Run now still starts a paused Groom or Docs sweep by hand. Next run is the job's own rule in words (`reader/jobclock.rs`), no clock time; Refactor finder and Optimizer show a day after their last start, then their rule. Share of use is a percent.
Run now is an icon on every row. Where it cannot act it is greyed and its hover says why. The doctors and the triage start on
their own cause. The release cut starts on its rule, and the full suite runs in the release cut. Their Run now icons are greyed with the reason. Groom, Docs sweep, Refactor finder, Optimizer, and Dig run by hand through Run now and wait while their session runs. Refactor finder's Run now runs `refactor-find start`. The Groom row shows when its last sweep began and when the next is due; the code check and the last weekly sweep are in its hover. Groom's Run now (2026-11-07) runs `groom-check start`, which starts
`prw-dev run groom sweep` with `PRW_GROOM_NOW=1` in `pr-watch-groom-sweep`. While that session lives the icon is greyed
and says "Running", so a second never starts. The job settings are the Jobs tab of Build settings, beside Sources, Runners, and By size. A six-source dropdown sits above a ten-row table. Those rows are Groom, Dig, Docs sweep, release, Docs sweep, full, Doctors, Errors triage, Refactor finder, Optimizer, Retry, and Queue proposal. When is a label for each job. Groom says "on news", Dig says "on a queued dig", and the release Docs sweep says "after each release". The full sweep says "once a day", doctors and triage say "on trouble", and Refactor finder and Optimizer say "once a day". On an Antigravity source, Model lists the models agy offers by agy's names, and Effort lists that model's efforts. A model with no efforts shows "none", greyed. A stored effort the model lacks shows red, as stored. Every dropdown face of a column is one width.

The docs sweeps (2026-10-13, periodic sweeps to keep docs and images current) are two. They share the `pr-watch-session` `pr-watch-docs-sweep` and `state/docsweep.json`, and one runs at a time. The release sweep (`docsweep`) starts after each tag and reads the pages the changes since the last sweep touch.
The full sweep (`docsfull`) reads every page once a day across four page batches (the maintainer, 2026-11-28). The watchdog starts both
(`Daily::docs_due`, `board-window/src/watchdog/daily.rs`). No cut waits for either: a drift in an app page becomes a docs
item for the next release. Each has its own model, effort, source and Pause, and the top Pause holds both. A sweep with
no source that has room is not run. Run now in the Jobs table runs `docsweep start` or `docsweep start --full`. Each
sweep changes nothing itself, and each drift becomes one docs item. A sweep reads words only: the release cut
redraws the pictures. Only four dev pages are swept: this page,
`specs/devboard.md`, `specs/model-effort-tree.md` and `runner/charter.md`. Their item goes to the tools lane. The list is
`DEV_PAGES`, in `board-window/src/cmds/docsweep/item.rs`. The sweep runs in Rust (`docsweep run [--full]`,
`board-window/src/cmds/docsweep/sweep.rs`).

## The API credit (2026-10-21)

Each runner picks its source (2026-10-25, global and granular source control). Choices in Build settings (`prw-dev run source`, Rust) are Auto, Claude subscription, Claude API credit or Antigravity. Auto is the default. It follows the Plan and Build orders of the Sources card. Each of the six sources has its own switch. The maintainer, 2026-12-08, asked for one for each source. Before that, two master switches stood ("Global is a master gate", "Separate switches"). `prw-dev run source-switch <source word> on|off` sets one, in Rust, in `state/sources-on.json`. A switch off means no runner uses that source. Claude subscription starts on and the others off. The first start reads the old `state/api-key.on` and `state/antigravity.on` flags once. Claude API credit takes the first, and three Antigravity sources take the second. The first press removes them. With Claude subscription off, an Order runner with no other source waits and reads the switches at each look. A runner picked on an off source waits too. A row held to a source that is out also waits; only Auto falls back. With every source off, nothing runs, the watchdog's doctors wait, and no cloud build starts.

When the credit runs out (2026-10-22, queuing the fallback), the first refused session says so. It goes on at once on its next step that can run. Nothing is parked or stopped. A session with no step that can run waits while the usage gate has no room. It also waits in a full Claude week, for the reset or another source. The switch stays on. The credit is skipped for an hour, then tried again; a paid session clears the rest. The Sources card holds the switches. The dollars shown are only the sum of what keyed sessions cost since the switch went on. There is no balance and no fixed $50 cap (2026-10-24, because no balance can be read). The real balances are on the pages the links open. The Usage card draws the credit per hour (2026-10-24, charting cloud and API spend as mockup B); % and $ are never on one axis.

## Antigravity (2026-10-30)

A runner can pick Antigravity (2026-10-30, headless without approval prompts and falling back when quota runs out). Its sessions start `agy -p` in the same folder with no approvals or input on the Google AI sign-in. Since 2026-12-04, after Google rewrote Section 6 of the Antigravity terms, a harness may call unmodified `agy` as a tool and run its CLI headless. Antigravity is four sources next to the Claude subscription and the API credit, six in all: Antigravity Claude subscription, Antigravity Gemini subscription, Subscription, API credit, Antigravity Claude API and Antigravity Gemini API. Each Antigravity source is a pool (Claude or Gemini) on a way (the sign-in or a key). The subscription sources need no key. `agy` starts with no key and no `--settings`. The model list is read with no key (`agy::read_live` runs `agy models` using the saved sign-in). Its models are Claude (Sonnet 5.5, Opus 5.5) and Gemini, and the two Orchestrators (Neon and Carbon) on the Gemini subscription only, never GPT-OSS. The Gemini API source runs on a paid Gemini API key. The key is in the keychain as `prw-gemini-api-key`. A session reads it once and gives it to `agy` in that process's environment as `GEMINI_API_KEY`, with `--settings '{"modelProvider":"gemini"}'` in the arguments; `~/.gemini/antigravity-cli/settings.json` is never written. The key is never logged or kept, and a line of agy's stderr that holds it is cut to `***`. The Claude API source has no way to run, since agy takes no Anthropic key (the name `prw-agy-claude-api-key` is kept for the day it does): a chain always drops it. A step with no key is dropped and queue.log says so. A session follows one chain of steps from the Sources card's Plan and Build orders in `state/sources.json`, the row's pick, and the switches (`session/chain.rs` and `session/sourcepick.rs`). Order is the default pick and is stored as no key. The default Plan order and the default Build order are the six sources above. Subscriptions come first and API sources last, since the API balance stays empty (2026-12-04). A resting or used-up step is skipped and never switched off. A switch that is off drops its steps. The order is walked as written, so steps may stand after the subscription. A paced step (the subscription or an Antigravity subscription pool) runs when the usage gate gives room in its own week. With no room on the usage gate, the source waits for room by default. If Fall back on usage gate is on, the session takes the next source that has room. An API credit after the subscription needs a full Claude week. A wait of the usage gate is never a reason. A credit before it runs as the order says. An order with no subscription step still ends on one. Add step puts a new step last. Each Antigravity source has a rest of its own, kept in `state/antigravity-<claude|gemini>-<subscription|api>-until`, so a refusal on one pool leaves the others running. There is no Equal levels table and no excluded-models list in `state/sources.json` or `Chain`. A step runs the model and effort of its own source's By size cell (Build settings, "By size", a Source dropdown above the table, `set-setting by-size <source word> ...`). The Gemini subscription cells start from Neon, with the Orchestrator (Neon) for L builds only. A Gemini base falls back to the stage's own Claude model, never Fable. None of it counts in the Claude week:
the usage gate paces each Antigravity subscription pool by its own week, and it adds nothing to the others' `--running`.

- Six switches (Rust): `prw-dev run source-switch <source word> on|off` (state/sources-on.json). The waits
  stay when one goes on. While all four Antigravity sources are off nothing starts `agy`, so no session or model list does. For Antigravity sign-in pools, `QuotaRead::run_agy` runs `agy -p "/usage"` and writes `state/.progress-quota.json` and `state/agy-quota-reads.json`. `UsageCard` shows the active pool quota and other pools' `% left`. A
  session that already runs goes on to its end. A synced Use picker at the top of Build usage and Sources pins every Auto lane and job to one source. It saves `"pinned"` in `state/sources.json` via `prw-dev run set-order pin <source word|auto>` and keeps the saved Plan and Build lists. While pinned, runners use only that source with no fallback, and Build usage shows an Auto button to return to priority order. The Sources card holds a table of the six switches and editable Plan and Build tables. An off source fades in both tables. A Mirror Plan switch under the Plan table is on by default. While it is on, every Build session walks the Plan order, and `set-order` refuses any other build change. `set-order build mirror on|off` sets it. Off brings back the saved Build list, with no Excluded table and no skip lines. Under Mirror Plan, a Fall back on usage gate switch (off by default, `set-order gate-fallback on|off`) controls whether a source paused by the usage gate moves to the next subscription in order or waits for room; an off, unavailable, or exhausted source still falls back either way. Each step row shows its Source as plain text with Move up, Move down, and Remove step controls and no Model column; Add step under each table lists only the sources not in it, and is not drawn when all six are in. Each step runs the model of its own source's By size cell. Edits run `prw-dev run set-order <plan|build> add|remove|up|down ...`. `prw-dev run source <runner> antigravity` picks it, and `order` follows the table.
- On a key source (the Gemini API), a run on the Google sign-in turns Antigravity off. On the subscription sources that is the expected method, so the
  logs are not read. After each `agy` run on the key the session reads agy's logs in
  `~/.gemini/antigravity-cli/log` (`session/agylog.rs`). It looks for a log that sent a message to its conversation
  (`Print mode: conversation=<id>`) and says `authMethod=consumer`. A log that only mentions the id does not count.
  When it finds one, the switch goes off and the key does not rest. queue.log gets "<source> ran on the
  Google sign-in, so it is off now" with the log's name, and `state/antigravity-off.json` keeps the time. The Sources card shows the reason on the Antigravity Gemini API row until its switch goes on. The session goes on as after any stop partway.
- A refusal is an `AGY_ERROR:` line in stderr with code 401, 402, 403 or 429, or `RESOURCE_EXHAUSTED`, `prepay` or
  `FAILED_PRECONDITION`, or a sign-in line. It rests its own source for every runner until the time it
  names ("Resets in 2h49m28s", "in 2h 30m", "after 3h58m", a clock time), else an hour. queue.log says "Antigravity
  refused: <its words> · back at HH:MM" (back Fri 6 Nov HH:MM on another day). The same task goes on at once on the next step of its chain that can run
  ("A first session stopped partway: look at the folder's state, then go on."): no cut counted. The subscription runs only
  while the Claude week has room. With no room and no other step, the session waits and looks again each minute. Any
  other `AGY_ERROR:` line (404, 500, 503 or no code) counts as one failed session, not a refusal: it tries the same
  step again once at once in a new conversation, and logs `<label> session ended with an error of the server (<code>): it is tried again`. A session that
  ends with no result and no refusal, or that the watchdog finds stuck (it ends the `agy -p` process first), goes on the
  same way; two such ends in a row on a source rest it as a refusal. Pause and a dropped network go on in the same conversation
  (`--conversation`).
- A refusal gives one of two reasons. "billing" is an `error_code` of 402, `prepay` or `FAILED_PRECONDITION`. "rate
  limit" is an `error_code` of 429 or `RESOURCE_EXHAUSTED`. Billing is asked first, since the billing refusal says
  `RESOURCE_EXHAUSTED` too. The reason is kept in `state/antigravity-<pool>-<way>-why`. The Sources card has one row per
  source. Each resting source's row note says "Refused, billing, back 22:45", or "Refused, back 22:45" when no reason is
  known.
- With the switch on and no key in the keychain, that source's row note says "No key in the keychain". The step counts as
  off, for the board and for the usage gate. The usage gate asks the keychain itself, since only an open devboard reads the
  model list.
- A saved order is read whole. A chain skips an Antigravity step the model list does not offer. A step offers the ids
  of its own pool only, and an Orchestrator only on the Gemini subscription. A Build order saved on 2026-11-25 held
  only steps that were not offered, so no step took a session.
- A real refusal on the key (2026-11-26) is billing: "Error 402, Message: Your prepayment credits are depleted", saved
  in board-window/fixtures/agy-refused-billing-stderr.txt. The rate limit's file, agy-refused-rate-stderr.txt, is a
  guess from Google's documented shape, until a real 429 replaces it.
- A real refusal (2026-10-30): "Individual quota reached. Please upgrade your subscription to increase your limits.
  Resets in 2h49m28s." (stderr: `error: ...` and `AGY_ERROR: {"short_error":"RESOURCE_EXHAUSTED (code 429)...`; exit 3;
  the stream's result has status ERROR and an empty response). It was on the Google plan. Saved in
  board-window/fixtures/agy-refused-stderr.txt and agy-refused.jsonl.
- Screen guard: each agy runner stage passes `--add-dir` with `.agents/hooks.json`, which runs `prw-dev run screenguard` and `prw-dev run stage-task`. The stage starts with a neutral opening line and gets its task only when PreInvocation runs. After three starts without hooks, that source rests for 10 min.
- Its steps show in In flight and Watch (board-window/src/cmds/livestream.rs reads agy's `init`, `step_update` and `result` events), the
  session line says "Antigravity 8.6k tokens", the Session window shows those lines (<answer>.live) as its steps, with no whole command or result to open (2026-11-22, the dev chat added this).
- The model and the effort go to agy apart: `--model gemini-3.8-flash --effort low` (2026-11-12; it was one id,
  `gemini-3.8-flash-low`). A model that takes no effort (GPT-OSS 120B) gets no `--effort`. The call passes any effort that `AgyCatalog::efforts_of` lists for the model, such as `xhigh` for `gemini-4-neon`. Unlisted efforts fall back to `low`, `medium`, or `high`, or `high`.
- agy's models are kept in `state/agy-models.json` (`board-window/src/reader/agy.rs`). The
  devboard reads them from `agy models` using the saved sign-in and sends no prompt, so the read costs no quota. It reads only
  while the Antigravity switch is on. A missing sign-in keeps the error in `err`. It reads again
  when the file is a day old, or when a job's Source is set to Antigravity. A read that fails keeps the old list and is
  tried again after 5 min. With no list at all, the pickers show the one list in code, and their hover says it is the
  fallback list. The list is read only while the devboard is open.
- `agy -p "/config"` (2026-10-30): `useG1Credits` false, so a refusal stays a refusal and no Google credit is spent.
  `artifactReviewPolicy` is `asks-for-review`: no run has waited on it, but watch the first real build. Nothing in agy's
  settings was changed.

## The feature runner waits for Bugs (2026-10-26)

On 2026-10-26, the maintainer prioritized bug fixes over new features, holding feature releases and new builds until the bugs queue clears. Before each item, the feature runner counts the bug items on the `queue` branch of the private queue git remote when configured, or `origin` otherwise. If any exist, no item starts and a ship just before its push is held (`BugsLook` in `board-window/src/loops/bugslook.rs`, `bugs_queued` in `board-window/src/ship/world.rs`). The bug, tests and tools runners never look.
A held commit stays in `state/shipping-<folder>.json` and is shipped again once Bugs are empty, after a restart too. It is not built again and not checked again (the push replays it over main and checks that). An item kept on top of it joins the record, replayed onto it when it was built on the commit before a fix; an edit of either item is seen.

It waits only for the bugs queued at the last release (frozen in a list per release on 2026-11-09):
their ids are the `freeze` list in `state/lane-bugs.json` (`ship/freeze.rs`), reset at each release to the bugs queued then.
The Refactor queue keeps no list: a release does not wait for its items (2026-11-30); they ride with the next release.
A cut waits for the same bugs, one `queue.log` line says "release waits for 2 bugs queued at the last release, until 16:30 at the latest". That end is 12 hours after the last release (2026-12-22):
then the release goes out, whatever is left on the list. The Next release strip on the devboard says the same end. A bug held
by a pause you made holds neither the cut nor the feature runner. When the lane is paused (`pause bugs` or `pause`), that is every App bugs item.
Otherwise it is the
bugs from the pause mark (the board's ‖) down when the lane has one (`ship/world.rs`, `held_by_hand`; the usage gate's wait is
no such pause). Two 3-hour
rules let it out sooner (2026-11-09 19:45 and 20:01): the usage gate holds the builds for over 3 hours, or holds them while the last
release is 3 hours old. A doctor's `prw-dev run release again` never waits for them: that version was decided. After the wait the cut runs the full suite (the chain above), and waits again for the items a red suite queued. The Bugs
queue draws a teal tag before the first row not in the next release.

## Priority (2026-12-01)

On 2026-12-01, the maintainer replaced VIP with a priority column across low, medium, high, and urgent levels, ordered within each level by the groom.

Each queue item has one priority: low, medium, high or urgent (`priority` in its JSON, `priority_by` who set it). An item
with none reads as medium. An old `"vip": true` field reads as high, and a move of the file writes it as `priority`.
An old `state/vip-<lane>.json` is read once by `queuedir sync`: its queued items become high, set by the maintainer, and
the file is deleted (`board-window/src/queue/priority.rs`).

A lane builds its highest priority first. Inside one priority the queue order decides (`board-window/src/loops/lanequeue.rs`).
A drag on the devboard moves a row inside its priority, and only there: `prw-dev run priority-move <lane> <id>
before|after <id>` keeps that drop in `state/order-<lane>.json`. A drop holds only the dragged row: it goes ahead of the
rows that were under it, and every other row keeps the queue rule's order, the 72 h jump too. A move across priorities
is refused, and a drop on another level snaps back. A shipped id leaves the file.
A high or urgent item skips the Bugs wait, and its build is never called stuck. Your Pause, Pause here, Stop and a red
health check still hold it. A high item waits for the usage gate like any other (approved on 2026-12-01 for prio-3). An urgent item builds next in its lane and never stops the build in flight. It passes the usage gate and the daily
limits, which are our own limits, and stops at the week's real limit. Its sessions (plan, build, review, the ship's fix)
do not wait for the gate's room either. A high item with parts left keeps its worker: the next part goes before any item of the same or a lower
priority.

A high or urgent item waits for the items it needs. Each item it needs counts at that priority too, all the way down, in
any lane (decided on 2026-11-03 so dependencies inherit their parent item's elevated priority recursively). The queue is read, and the lift is worked out then. It is never written. Lower the top item and its
needs go back to their places (`board-window/src/reader/priorityneeds.rs`). A need may be `<id>#<N>`: it is met once part N
of that item is built, and the lift stops then. The priority goes into the done file with the item.

`prw-dev run priority <lane> "<title start>" <low|medium|high|urgent|groom>` sets one, with one `queue.log` line saying who. Passing `groom` (or `Let groom decide` in a queue row's Priority menu) keeps the level and hands `priority_by` back to the groom. From
a shell the setter is `QUEUE_BY`, else the groom. That arm refuses urgent and any item whose priority the maintainer set;
only the devboard sets urgent (the queue table's Priority column shows it; a right-click, then Priority, sets it). queue-add stamps a new item medium, or the priority of its `Topic:` topic (urgent becomes
high; it says "by topic <name>"). `queuedir retry` sets high, but leaves a priority the maintainer set. A release whose suite is red sets its new tests-lane fixes
high (it says "by the release"). A fold takes the highest priority of its parts. The `vip`, `unvip` and `vip-move`
commands are gone with no alias: their three callers (the groom, the watchdog's tend and `queuedir retry`) changed with
them.

A topic that blocks work carries a priority in its State line, ", high (<the block>)" after the first word, and the topic
lists sort by it. An old ", VIP (" reads as high.

The shipping is in `board-window/src/ship/`: the ship of a built commit with its checks (`ship`), a park and a release
by hand, the doctor's push and the push by hand (`park`, `release`, `push` and `hand-push` in `handpush.rs`). The hand push rebases, then starts the cloud's check of its commit. When the commit changes Rust, `cargo fmt --check` runs lock-free beside it. Clippy and guard tests run in `sessions/quick-<sha7>.log` only when both cargo slots are free with no live waiter. When a slot is busy, they skip and the push waits on the cloud's check. A red quick check cancels the cloud's check and ends the push. When the cloud gives no answer, the remaining cargo steps run in the same folder, or all steps if quick checks skipped. Only with a green full check does it wait for its turn at the landing lock. In its turn it checks again only when main moved, then pushes under the ship lock. A check that fails
starts `prw-dev run session` for the fix session, a process of its own. A replay that clashes with main is settled in `rebase.rs`, with `clash.rs` as its real world.
Docs pictures are settled by rule. Any other clash gets one short session in the fix folder, in the caller's own process.

## The tests runner (2026-10-22)

On 2026-10-21, the maintainer split failing tests from the bug runner queue into a separate parallel Tests lane so they do not pile up. The tests job's failing tests go to `~/.pr-watch-dev/queue/tests/`; the fourth runner (session `pr-watch-testfix`) is the bug runner's loop on that list. Its sessions run the failing test alone by its nextest filter, then its crate, and start each item at once, regardless of the Mac's load (2026-10-22).

Recheck and batch (settled on 2026-10-24 to recheck and group up to five tests per session). Before any session the runner runs the first items' tests on main (`board-window/src/loops/batch.rs`);
those that pass are dropped with no session. Then one session takes the first item and the S items after it, at most 5;
each fix is its own commit, and a commit whose tests still fail goes back to be built alone.

## Stop and Start (2026-10-07)

Requested by the maintainer as a graceful terminal shutdown of all devboard operations and sessions, distinct from pause. The board's Stop (`prw-dev run stop-all now|after`, `board-window/src/control/stop.rs`; `specs/stop-start.md`)
ends every loop and runner session (`prw-dev run stop` is the same Stop, after the current items); Start (`prw-dev run start`) starts everything again, and interrupted items build
again from scratch. Kept: the queues, the logs, the branches. Never touched: your own sessions. Stop now asks first, in a dialog that names the sessions it ends. It ends every worker of every lane too, and keeps their work folders.

## The Refactor runner (was the Rust runner until 2026-11-08)

Settled on 2026-10-29 and renamed from the Rust lane to Refactor on 2026-11-08 (DECISIONS "The Refactor lane makes the code better and changes no behaviour"). The fifth runner (session `pr-watch-refactor`) is the bug runner's loop on
`~/.pr-watch-dev/queue/refactor/`; each item makes the Rust code faster, simpler or closer to Rust's idiom and changes no behaviour, and names its gain as a number. The port's items went to the app and bugs lanes, which build Rust the same way (the cargo check, the rebase, the release). A commit that touches
`crates/` or `.config/nextest.toml` ships only when cargo fmt, clippy and test pass on this Mac (`board-window/src/ship/cargo.rs`); clippy and the tests run twice for the window: plain, then with its `dev` feature (`-p prw-window --features dev`, the steps "dev clippy" and "dev test", also in the tests job and the replay check), so the dev-only code is built and tested too (the dev clippy is `-p prw-app -p prw-window --features dev`); the check reads the guard package (the `GUARD_PACKAGE` constant, `codeguard`) and the dev packages (those whose `dev` feature names `dep:prw-dev`) from `cargo metadata` in the tree it checks (`board-window/src/ship/packages.rs`), so a commit that renames a crate passes, and `Packages::default()` falls back to `prw-app` and `prw-window` when that fails; the three systems run every night on main's head, never before a ship (above). A commit that changes a Rust, Cargo or nextest set-up file of `dev/board-window/` or `dev/ticketboard/crates/ticketboard/` also checks that crate. It runs `cargo fmt --check` and clippy, by `--manifest-path`, before the tests. The check rebases the build onto main first; a rebase that clashes or cannot start now checks the build as it is. `cargo fmt --check` runs before the cargo slot. Clippy and the guard tests all run. The test suites run only when those pass, each to the end. The fix session gets every failing step with its failing tests. A test that fails in the steps "guard test", "test", "dev test" or "devboard test" runs again alone. If it passes, the step passes and `flaky.log` names the test. A command of the check never gets the runner's own `QUEUE_BY` or `LIFTED` (`board-window/src/ship/process.rs`). Clippy runs through the lint gate (`prw-dev run lints <folder>`, `board-window/src/ship/lints.rs`). Every warning fails. Given the repo root `.`, it also runs the dev clippy. Before READY every build session runs `cargo fmt --check`, the lint gate, and the whole `codeguard` crate (`runner/prompt-tools.md`, `board-window/src/loops/prompts.rs`). The ship also runs quick checks before Linux CI. It never counts `unwrap_used` and `expect_used` in a file under a `tests/` folder. The strict lints are the tables in the root `Cargo.toml`, `dev/board-window/Cargo.toml` and `dev/ticketboard/crates/ticketboard/Cargo.toml`. `prw-dev run check` runs the gate for a changed devboard or ticket board. A commit that changes any `.rs` file under `dev/` also runs the baseline and UI rule tests in `ship`. A commit that changes `dev/board-window/` or `crates/host` or one of the 13 `BOARD_CRATES` (`crates/ui`, `core`, `types`, `processes`, `answers`, `action`, `store`, `adapters`, `features/install`, `settings`, `updates`, `errors`, `writing`; `Checks::devboard_uses`) also builds the devboard and runs its tests, whatever the lane (the step "devboard test"; before 2026-12-05 only the tools lane's check did). Its test steps and the devboard's window tests take a cargo slot on this Mac (`~/.cargo/prw-test.lock` or `.2`, DECISIONS "At most two cargo checks at once on this Mac, and builds share one number of compilers (2026-12-17)"): two cargo builds at a time; a wait is said in queue.log and the check's log with who holds it and since when.

Workers (2026-11-04; settled on 2026-11-03 with option A, expanded to arbitrary counts per lane on 2026-11-08, and enabled for Tools on 2026-11-22). The word "builder" became "worker" on 2026-12-02. Every lane (App features, App bugs, Tests, Tools,
Refactor) runs `<lane>.workers` workers, 1 when `state/sessions.json` says nothing (`"bugs": {"workers": 3}`). Worker 1 keeps the
lane's names. Worker n (2 or more) adds n: its session `pr-watch-bugs-3`, its folders `bugs-3` and `bugs-3-fix`, its queue.log
lines `[bugs 3] `, its mark `bugs3`. One rule in `board-window/src/control/worker.rs` names them. `state/workers-<lane>.json` holds the titles each
worker builds or ships; one never takes another's, nor another part of the same item. All obey the lane's Pause and Stop after.
A worker that starts under the hold "a restart on new code" waits and says so once. Restart-wait clears the hold, and the worker goes on. The lane title shows `n of m workers running` when fewer run than the setting says. A lane you stopped or paused shows none. Start and restart run workers 1 to n; your Start takes back your Stop after, also while some workers still run; the watchdog's start or restart of a worker keeps it. A worker whose number is over the count ends after its item. Tests and pushes stay one at a
time. The watchdog and the health check watch workers 1 to n of every lane, Tools too; a worker over the count is not watched. Tools worker n builds in `work/tools-n`. Every worker writes `state/standing-<worker>.json` when its stage or wait changes. A ship beside a build writes `state/standing-<worker>-ship.json`. Those files replace `state/tools-flight*.json`. The devboard shows one In flight card per running worker under its lane, "In flight, worker n". The lane's title groups its waiting items' costs by source in each source's own unit (`LaneHead::source_totals`). Each item has one row in `state/item-costs.json` (`reader/itemcosts.rs`): its estimate when its first session started, its real cost when it shipped (every session of it, once each). A size's estimate is the middle of its last 10 shipped items. Estimates opens with a Source dropdown that filters both the table and the charts to one source in its own unit. The Size, Shipped, Estimate and Real table covers the last 14 days. Under it sit a line chart of the last 30 shipped items' estimate and real, a bar chart of each one's error, and "Error: median +N %, last 10 +N %". A real cost of 0 is "not measured": the row has no real and no error. A ship with no session id leaves no real cost. With no shipped item of the size yet, the estimate falls back to the model and effort that the lane's Settings build it with. The lane's title on the devboard has one stepper, Workers − n + (Tools too). + writes the count one up and starts the new worker when the lane runs; while your Stop after is set it only raises the number. − writes it one down, off at one, and the last worker ends after its item. The Runners header has an **Auto-scale workers** switch (`autoScaleWorkers` in `state/sessions.json`, off by default; `prw-dev run set-setting autoScaleWorkers true|false`). When it is on, the watchdog lends idle lanes' worker slots to running, unpaused lanes with two or more waiting items (`watchdog/autoscale.rs`). It caps active workers at 8 across all lanes. It never scales up while Mac load is at or above 2.5 times core count, or free disk is under 15 GB. It also holds scale-up during a local release build or when the active source is gated or over the calendar line. A cloud release build on GitHub Actions holds `state/.release-cloud` with its PID and does not block scale-up. It scales a lane down by one, down to 1, when its waiting queue drops below its worker count. It also scales down when a higher-priority lane needs a slot under the cap. Sustained Mac load above 3.5 times core count for three ticks scales one worker down too. While Auto-scale workers is on, each lane shows Workers Auto with its + and − buttons; clicking either changes the lane's workers and turns Auto-scale off. The move of the old names (state files, the `rust` key in holds.json, queue-turns.json and sessions.json) is done. `prw-dev run setup state` moves the old `builders` key of sessions.json to `workers`. It renames the `builders-*.json` claim files too, once, after the merge.

A fold keeps all its parts in one `items/<id>.md` file, split by `Part <n>` lines. `queuedir fold` writes "Built in <N> parts" first, so the runner builds it in parts. Its build runs `prw-dev run part-built <N> <words>`
after each part (the build prompt says so); that is one line in queue.log. While it builds, In flight shows the title alone as long as more than one part is
left, then "part 7 of 7: <words>". The fold's `start:` line may be in yesterday's archived log, so `part-built` reads the kept days too. After its check it says "6 of 7 pass · part 4 fails: <test>" (a test no part file names: "fails outside the parts").

## What the In flight card and the lane's title say (2026-12-03)

On 2026-12-03, inspecting a screenshot of In flight, the maintainer required the card and title to match reality directly. The card and the title say what is true.

- The Parts table reads the part commits on the build branch as well as on main (`reader/partsrow.rs`). A part on the branch is built, with its own commit and the time it was written. The part whose commit is in its check says "in its check". A part on main wins. The names come from the item's own list; the plan's Goal line names a part only when the item gives it no name. The total is the item's "Built in N parts" line. One in backticks is an example and counts for nothing.
- A stuck runner shows Stuck on its lane's title with its stage ("Stuck · Push 26 min") and on its In flight step. It reads the same row that Status shows (`reader/stuck.rs`, `of_lane`).
- The watchdog does not call a lane stuck while the network is down (`state/health.json` red and fresh). It saves the last red second in `state/.watchdog-net`, and that counts as a sign of life, so the paused minutes stay out of the stuck time.
- A lane the Mac holds shows "Held · <who> uses the Mac since <time>" and keeps its item in flight, with its Build step held. It shows only when the lane's log has an open `holds:` line and `ticket-workflow mac-waits` names who waits.
- The card keeps the item's priority, size, kind, build time and text (folded shut) from the Queue row (`flightfacts.rs`). After a rebase the check follows the new commit (`<old> rebased onto main: <new>` before the check, `<old> replayed over main: <new>` at the push). A build that ended early says so under the Parts table. It names where it ended, the parts it built and where the next build starts.
- A collapsible Next release strip sits at the top of Lanes above Estimates (`nextrelease.rs`, `reader/releases.rs`). When `CHANGELOG.md` has unreleased titles, it shows the next tag, four step markers (Changes, Bugs, Suite, Publish), and a four-segment step bar. Clicking the strip opens a two-column drawer with unreleased titles on the left and frozen bugs under the latest time the release goes out, red-suite blockers, or cut failure details on the right. With no unreleased changes it collapses to one quiet line.

## The tools runner (2026-10-07)

Automated on 2026-10-07 as a third runner, "tool runner" (session `pr-watch-tools-runner`,
`prw-dev run loop` with LANE `tools`). It builds `~/.pr-watch-dev/queue/tools/` one item at a time, in a fresh worktree
of the repo on a branch `tools/<slug>`, with the dev side's own check (the worktree's `prw-dev run check --no-update`, built by cargo first), and lands the
item on main under the ship lock. The tools are the pr-watch repo's `dev/` (moved into the repo on 2026-10-13 so work resumes from any host). Their queue is a folder (approved on 2026-10-21). Adding an item commits on `queue` only, so main never
moves. A change only under `dev/` makes no release. Then the clone takes main by a fast-forward, never over its own
edits; while it cannot, the item stays Live and the board says why.

The runner is Rust's since 2026-11-11. Its `pr-watch-session` runs `prw-dev run loop` with LANE `tools`, as every runner's does (`board-window/src/loops/`).
The loop takes the next item in the order the devboard shows (`board-window/src/reader/order.rs`).
Between two items it looks at its own program file. When a build changed the file, the loop asks for its restart.

## One compiler count for every build (2026-12-17)

Cargo's `build.rustc-wrapper` in `pr-watch-work.noindex/.cargo/config.toml` (on the builds volume, `prw-dev run setup builds` writes it) names `~/.pr-watch-dev/bin/prw-cargo-slot` (`dev/cargo-slot`: its own crate, no dependency, builds in a second). Each rustc of a real compile waits for one of N lock files in `~/.cargo/prw-rustc-slots/`; N is half the cores in mode normal and all cores in mode away (`~/.pr-watch/dev-mode.json`, read at each start). A call that only asks (`-vV`, `--print`, `- --crate-name ___`) takes no slot. The lock is held by rustc itself (the lock file is its stdin), so a kill -9 frees it. `prw-dev run setup board` builds and installs the program and writes the config; the post-merge release build in the main checkout passes it as `RUSTC_WRAPPER`; `prw-dev run health` names a config whose program is gone. DECISIONS "At most two cargo checks at once on this Mac, and builds share one number of compilers".

## Build files (2026-11-10)

The disk filled twice in three days. About 40 cargo `target/` folders held 190 GB. On 2026-11-10, the maintainer asked to clean expired build artifacts right away. `prw-dev run target-sweep` (`board-window/src/cmds/targetsweep/`) deletes them:
- `stamp` and `used` run around each runner build, each ship check and each whole tests job run. cargo-sweep (`prw-dev run setup
  rust` installs it) deletes the build files that the build did not read, and the incremental files go too. Runner
  builds also set `CARGO_INCREMENTAL=0`, as CI builds do.
- `drop` runs when an agent stops. Its worktree loses its `target/` folders (a SubagentStop hook, `prw-dev run setup
  hooks`). A hand build that keeps its worktree runs it itself. The tools runner removes its worktree whole.
- `net` is the watchdog's, at most once an hour. It deletes each `target/` folder of a work folder or agent worktree that
  nothing changed for 24 hours. Under 30 GB free on the main disk it skips the wait for the targets on the main disk and
  on the builds volume (the volume shares the Mac's free space, so a delete there frees the main disk too); under 10 GB
  free on the builds volume, for the targets on the volume only. It deletes the oldest first, reads the free space again after
  each delete and stops at 40 GB (main disk) or 20 GB (builds volume). The newest full target of each place always stays.
  Each delete is one queue.log line with the GB, capped at how much free space came back.
  It also sweeps the main checkout's `target/`, `dev/ticketboard/crates/ticketboard/target/`,
  `dev/board-window/target/debug`, `dev/board-window/target/tmp`, and any leftover old target folder under the same
  rules. It keeps `dev/board-window/target/release` and skips only a target that a running process works in or names.
  It also prunes clean detached non-runner worktrees under the work folder that are idle for over 24 hours and have no
  active state or process.
  Under 30 GB free on the main disk a folder where only a `prw-dev run ship` of the commit it holds waits, with no unsaved edit (the ship and the shells
  above it are no use of the folder), goes too, hand hold or not, except its `dev/board-window/target/release`, so a red ship
  starts again. A cargo, rustc or test program in the folder keeps it.
A folder that a process works in or names is kept. So is one where the check fails. `net` checks again just before
each delete, so a build that starts while it deletes keeps its folder. A folder outside the work folder
and the agent worktrees is never on the builds volume, so a test never touches it.

The builds volume (2026-11-24, a real volume since 2026-12-18): every cargo write went through fseventsd. At load 140 to
210 it held 9.1 GB and swap was 59 of 60 GB. So every lane and hand build works on `/Volumes/prw-work`, an APFS volume of
its own (quota 150 GB, sharing the free space of the Mac's container), with its fsevents log off (`.fseventsd/no_log`) and
Spotlight off (`.metadata_never_index`). `prw-dev run setup builds` makes the work root `pr-watch-work.noindex` on it, the
lane worktrees, the compiler config and the link, and removes the marks the old image left in `state/` (no sudo). Cargo
builds in the plain `target/` of each work folder, with no `CARGO_TARGET_DIR`. While the volume is not mounted, cargo builds
where it did and `prw-dev run health` says so in one line; it says one more line when the volume has under 10 GB free. The
sweep covers the volume as above. The old image file `~/.pr-watch-dev/prw-builds.sparseimage` is detached for good and its
file stays until it is deleted by hand.

Each work folder builds in its own `target/`, `tools` and `tools-N` too (2026-12-04). Workers on different commits overwrite each other's test binaries in a shared folder, so a check ran another worker's code. A shared `tools-shared` folder (2026-12-03) took 150 s at load 36 with three workers from empty; sccache took 208 s at load 97, so the cache was not kept.

An empty target starts warm as an APFS clone (`cp -c -R -p`) of the newest idle target on the same volume with the same rustc (`board-window/src/warmseed.rs`). A cargo run seeds before it starts (`WarmSeed::seed_cmd`), the sweep's `stamp` seeds before it stamps, and runner agent sessions seed at their start. Hand builds seed in `prw-dev run plan` from another hand worktree or the main checkout. Each clone writes to a temp folder beside the target, removes `sweep.timestamp`, and renames when whole. Each seeded folder logs one `starts warm from` line in `queue.log`.

A full disk (2026-11-26): the linker ran out of room and the runner read it as a failing test. Now a check whose log
holds "No space left on device" or errno=28 is not a failing commit (`board-window/src/diskfull.rs`):
- The ship starts no fix session. It looks every 2 min and checks the commit again when the main
  disk has 20 GB free. The devboard's check stage says "disk full" and the free space.
- The release suite does not count that run; the next cut runs it again.
- `prw-dev run health` warns in one line while the main disk has under 20 GB free.
- A net that fails or panics writes `state/target-net.failed`. The Errors card shows it until a clean net removes it.

Test leftovers: a killed test process leaves its `prw-sandbox-<pid>-<n>` folder in the temp folder, and its sessions.
Each nextest run sweeps them at its start (`.config/nextest.toml`, `sweep-leftovers` of `crates/testprograms`). `prw-dev run
test-sweep <folder>` sweeps when a session, a cargo check or a tests job run ends. A folder goes, after its session hosts
are killed, when the pid in its name is dead. It stays when the check cannot tell.
Test home (dev chat, 2026-12-18): every nextest run gives all its tests a home of their own, `prw-run-home-<pid>` in the target
folder, not the temp folder (the guard rules read it as an own folder) (HOME and USERPROFILE; the setup script `home`, `suite-home` of `crates/testprograms`), so no test writes this Mac's real
`~/.claude.json` or other files under the real home. `CARGO_HOME` and `RUSTUP_HOME` keep the real toolchain, and the home
holds a `.gitconfig` with a test author. The next run sweeps the homes of dead runs. A guard test in each package that starts
sessions (`testkit::RealHome`, the real home read from the passwd entry) fails a run, plain `cargo test` too, whose HOME is the real one.
When a session ends, every process in its folder ends, shell loops too, with a parent or not. The watchdog also ends, each
pass, any process with no parent under the work folders (never tmux or `prw-dev`) and says so in queue.log.

## Profiling the app (2026-11-21)

To profile the installed `pr-watch` or `ticket-workflow`, run `sample <pid> 5 -file <scratch>/s.txt` during a check or between checks.

Release builds keep `strip = true` and add `debug = "line-tables-only"` and `split-debuginfo = "packed"` in `Cargo.toml`. That adds 0.2 MB per universal binary and writes packed `.dSYM` files beside them in `target/`. `prw-bundle` copies only the binaries into `PR Watch.app`, so the `.dSYM`s stay out. It zips one `.dSYM` per CPU into `pr-watch-<version>.dSYM.zip` and `ticket-workflow-<version>.dSYM.zip` beside the DMG. `bin/release.sh` attaches those zips to the release, so the symbols outlive the next build of `target/`. Setting `strip = "debuginfo"` grew the arm64 slice by 3.5 MB, or about 6.9 MB universal, which passed the 3 MB limit. Resolve sampled addresses with `atos -o <tool.dSYM> -l <load-addr> <addr>`.
Each release also keeps the window app's name table in `~/.pr-watch-dev/symbols/<version>/pr-watch-app.dSYM` (newest 2 kept); profiling scripts live in `~/.pr-watch-dev/mockups/hunt-2026-12-17/profile/`.

On 2026-11-21, v1.387.0 used 80 to 82 % CPU during a check and 0.0 % between checks. Checks took 49 to 63 s, with 32.5 s in "Act on each PR" and 22.6 s in "Read Jira". A 5 s `sample` put 98 % of the busy worker in `Ctx::picture`, and 81 % in `Claims::story_of`. Dropping the parsed `serde_json::Value` took 23 % by itself. Each call parsed the whole 1.26 MB `tickets-read` value of 149 rows at 9.4 ms per parse. SQLite picture reads took about 9 %, and nothing else passed 6 %. `Claims::keep_read` now writes a small `tickets-stories` index beside `tickets-read`, in one transaction with it. The index is an array of `[key, story, label]`, and lookups borrow unescaped text without copying it. In a debug build, 21 lookups over 150 rows of 8 KB descriptions took about 210 allocations and 3 ms. Before this fix, each lookup parsed the whole read, taking 3.07 million allocations for those 21 calls on the first test data. The real process's CPU % and check length after the fix come from `check-steps` once the update is installed. This build did not measure them.

## Health, the dev board and the session

- `prw-dev run health` (added on 2026-10-28 so the dev board checks its own numbers): the dev side answers "am
  I healthy?" itself, thirteen rules (`Facts::problems`), each a method of `Facts` and a test. It is Rust's now (`prw-dev run health`, `board-window/src/control/health.rs`; its tests are `board-window/tests/devhealth.rs`). No AI, reads only.
- Two of those rules watch PR Watch itself (`control/serving.rs`), in either edition. "serve: does not answer" shows
  when no PR Watch app process runs or `~/.pr-watch/pr-watch.db` is missing. "app error still failing" shows for an error not
  recovered, seen in the last 30 min and failing for over an hour. Both belong to the dev session, and errors are read
  directly from `~/.pr-watch/pr-watch.db`.
- `queue.log` says who pressed: every Pause, Resume, Start, Stop and setting change (the usage gate too: `setting: usage gate: mode whole → workdays, keep_day 8 → 9, by you, on the board`) ends "by you, on the board" or "by
  Claude, from the command line".
- `prw-dev run ship-docs` takes only `--changelog` (the maintainer, 2026-10-27: the queue is a folder, BUILDING.md keeps
  no items). It refuses release notes with an untagged line or a sentence over 25 words, a build that adds
  `cursor: pointer`, and a picture that shows a real word. It is Rust's now (`prw-dev run ship-docs`, `board-window/src/cmds/shipdocs/`; its tests are `board-window/tests/shipdocs.rs`).
- The dev tools prefer `~/.local/bin/prw` when it is newer than the built `bin/ticket-workflow` of the main checkout. Otherwise they run the built `bin/ticket-workflow`, then the installed app's `bin/ticket-workflow` (`Prw::path` in `board-window/src/ship/prw.rs`).
- `prw-dev run side-by-side` (Rust, `board-window/src/cmds/sidebyside.rs`; adopting the cleaner, modern mockup style from 2026-10-08): the
  built part next to its accepted mockup in one picture. A look build no longer makes one (2026-10-23: the maintainer
  checks the look in the app).

## The board window (2026-10-29)

The dev board is the Rust crate `board-window/` drawn with egui (2026-10-29, replacing the laggy devboard plugin mod). Its dev cards are panes in `PR Watch (Dev).app` (DECISIONS "The developer edition"). Start `PR Watch (Dev).app` via `/devboard` or `prw-dev run dev-edition --open`. The standalone `PR Watch (Devboard)` app and its old launch commands are gone. Its own commands (`gate-set`, `lane-mark`, `endsession`, `set-setting`, `source-switch`, `overlap`, `groom-check`, `usage` with every form, `progress`, `health-check`, `tools-flight`, `live`, and the tools' `source`, `buildcost`, `limit-alert`, `egui-version`, `measure`, `screenguard`, `session-size-reminder`, `compact-hold`, `chat-room`, `changelog-merge`, `side-by-side`, `queuedir` with every verb, and `groom` and `docsweep` including their session verbs) run in Rust, in the window's process and as `prw-dev run <command>` (`board-window/src/cmds/`), and `prw-dev run help` says what each does. The devboard's `git fetch` auto-rebuild loop is gone. `PR Watch (Dev).app` updates itself from each release's dev zip. The app's top bar shows Status, the normal/away mode toggle, Done and the Mac's load, from left to right. The load is "Load 12.0 · 10 cores" and 10 cells that fill up to
the runners' limit of 20. Status shows a green check, or an amber or red mark and a count. It opens a popup. Its Dev tools part has six rows: Stuck, Watchdog, Builds (which Mac builds), Health, Read, and Source (the active source and per-source notes).
Its layout and looks: `~/.pr-watch-dev/mockups/board-window/`. How it reads, acts and is tested: `specs/devboard.md` ("The window").
