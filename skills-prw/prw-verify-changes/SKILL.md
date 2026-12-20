---
name: prw-verify-changes
description: 'How to check a change builds and its tests pass, and read the result right: the smallest sufficient check, run once, read the log not the exit code (Maven, surefire, cargo nextest). Loaded by your own verify-changes, or by PR Watch''s sessions directly.'
metadata:
  skill-docs-version: "10"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. Your team's and your repos' details live in your own verify-changes skill, which
     loads this one first and wins where they differ. For everyone: change this skill in the pr-watch repository. -->

# Verifying a change

The general rules for a build or a test run. A repo's own commands and traps stay in its docs and in your own
`verify-changes` skill, and win.

## 1. Pick the smallest sufficient check

Ask what can actually break. Do not run the full suite by reflex. It is the slowest check, and the most likely to fail
for a reason that is not yours.

| Change | Run |
|---|---|
| A comment, a doc line, a log message | Nothing: it cannot break. |
| Logic inside one unit | That unit's tests, then its module's. |
| A signature or type change across layers | A compile of everything with tests, then the affected modules. |
| Persistence, messaging, wiring, config, yaml | The full build. Only the wide tests exercise those. |
| Deleting a class or a method | A compile of everything with tests. The risk is an orphaned caller, not behaviour. |

A behaviour change also needs a test that is not vacuous. The `tests` skill (`../prw-tests/SKILL.md`) says how to prove it.

## 2. Run it once

Keep the whole output of the run and read it from there. Do not run the same code state again to see more.

```bash
./mvnw test [-Dtest=<Class>] -Dsurefire.failIfNoSpecifiedTests=false
```

Run the command alone, in the background when it is long. Its task keeps the output in a file. That file is `<log>`
in every grep below: write its real path there.

```bash
# With a shell of your own: keep the output in a log file, and that file is <log>
LOG=${CLAUDE_JOB_DIR:-/tmp}/tmp/build-$(date +%H%M%S).log; mkdir -p "$(dirname "$LOG")"
./mvnw test [-Dtest=<Class>] -Dsurefire.failIfNoSpecifiedTests=false > "$LOG" 2>&1
```

- **Write literal values in each command.** Background sessions allow pipes, lists, and redirects in own folders, while refusing `$(...)` and `$VAR`.
  Write each command cleanly with its pattern in single quotes. Only a block marked "With a shell of your own" needs more.
- **A log file with a name of its own.** A fixed name such as `/tmp/build.log` is clobbered by a parallel session.
  Delete your old logs when you are done. They grow to megabytes.
- **A repo with no wrapper** (`./mvnw` missing) is run with plain `mvn`. An absent wrapper may write an empty log and
  exit 0, which reads as a pass. An empty log is no result.
- **Never two test runs at once** on one machine. Test containers, ports and databases are shared, and the second run
  fails for the first one's sake. Before a container test run, run `ticket-workflow wait-build` in the background
  (run_in_background), then go on when it ends. It ends at once when no other session's build runs. After 30 minutes,
  it ends and names the run it still sees. Never write a `while pgrep` loop or a background `sleep`.
- **Run `clean` after a branch switch or a migration rename.** Old compiled classes give failures that are not real.

## 3. Read the result right

**Read the log, not the exit code.** A wrapper, a pipe or a following `echo` reports the last command, not the build.
Confirm in the log:

```bash
grep -E 'BUILD SUCCESS|BUILD FAILURE' <log>
grep -A 14 'Reactor Summary' <log>
```

The last line of the first grep is the build's verdict. In the second, read each module's `SUCCESS` or
`FAILURE` line.

When a build fails after every test passed, read the `[ERROR] Failed to execute goal ...` line before you name the
cause. Style checks and image builds run after the tests and fail the build alone.

**"Could not find a valid Docker environment" is the machine, not a test.** Testcontainers prints it once per test
class. Read the cause lines above the first one, then run `docker info` and read what it prints. Docker Desktop paused
by hand, stopped or still starting are the usual causes. Do not blame a sandbox or a setting before you have the cause.
Name it under `Tests not run here:`, ask the maintainer with `ticket-workflow ask`, and rerun when told. Report no block.

**Surefire reports are stale.** `target/surefire-reports/*.txt` survives from earlier runs, other branches included.
Trust the current log, or `clean` first.

**You may be on the wrong branch.** A rebase or checkout can leave you on another branch or mid-rebase. Before you
build, confirm:

```bash
git rev-parse --abbrev-ref HEAD
git status --porcelain
```

A build on a conflicted or mid-rebase tree measures nothing.

**The local branch may be behind the PR.** Before you change code for a PR comment, `git fetch` and compare
`git rev-parse HEAD` with the PR's head (`ticket-workflow read pr <repo> <n>`). Otherwise the fix is tested on an old
commit.

**`-rf` (resume) and `-pl` without `-am` run against stale jars.** They take the modules before the named one from the
SNAPSHOT jars in `~/.m2`, which `verify` never refreshes. A resumed run then fails on a method the branch just
added. Use `-pl <module> -am`, or rerun the whole reactor.

## 4. Don't edit the tree while a build runs

The build reads files as it goes. An edit mid-run gives a result for a tree that never existed. Wait, or stop the
build first.

## 5. Useful greps

Maven and surefire:

```bash
grep -E '^\[(INFO|ERROR)\] Tests run:.*Skipped:' <log>              # totals: read the last three lines
grep -m 10 -E '\.java:\[' <log>                                     # compile errors, the first ten
grep -E 'Tests run:.*(Failures: [1-9]|Errors: [1-9])' <log>         # real failures
```

Per-module totals:

```bash
grep -hoE 'Tests run: [0-9]+, Failures: [0-9]+, Errors: [0-9]+, Skipped: [0-9]+' <module>/target/surefire-reports/*.txt
```

Each line is one test class. Read the lines and add them up yourself.

Filter the noise. JVM and Unsafe deprecation, Mockito self-attach, native library and SSH warnings are not failures.

## 6. Long builds

Run a long build in the background and poll its log, rather than block. A run far past its usual time is stuck (often
a test container or an embedded broker that never shut down). Kill it. Its result is worthless.

## 7. Rust: cargo nextest

Run `cargo nextest run`, and `cargo test --doc` for doctests, which nextest does not run. Run the changed package,
then a name filter, never the whole workspace by reflex.

```bash
cargo nextest run -p <crate> [-E 'test(<name part>)'] --no-fail-fast
cargo test --doc -p <crate>
```

Each is one command, run alone, in the background when it is long. Its task's output file is `<log>` below.

```bash
# With a shell of your own: both runs into one log file, and that file is <log>
LOG=${CLAUDE_JOB_DIR:-/tmp}/tmp/nextest-$(date +%H%M%S).log; mkdir -p "$(dirname "$LOG")"
cargo nextest run -p <crate> [-E 'test(<name part>)'] --no-fail-fast > "$LOG" 2>&1
cargo test --doc -p <crate> >> "$LOG" 2>&1
```

Use `--no-fail-fast`. Without it nextest stops at the first failure and says nothing about the rest.

```bash
grep -E '^ +Summary ' <log>                      # "N tests run: N passed, M failed, K skipped"
grep -E '^ +(FAIL|TIMEOUT|LEAK) ' <log>          # each failed, stopped or leaky test: nextest names it twice
grep -m 10 -E '^error(\[E[0-9]+\])?:' <log>      # compile errors, the first ten
grep -E '^test result: ' <log>                   # the doctest totals
```

- **A timeout under load is not yet a failure.** A slow test is stopped at its limit when the machine is busy. Run
  that one test alone before you call it broken.
- **The first run is slow.** Setup scripts and builds come before any test. That time is not a test's.
- **No retries.** A flaky test fails as before. A rerun that passes means flaky, not fixed. Name it.
- **Never two full runs at once.** A second run doubles the load and the timeouts.
