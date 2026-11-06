// The cargo check before a push, after the parse check (syntax.ts): a commit that changed a file under crates/ (or rust/, before the rename), the root Cargo.toml or Cargo.lock ships only
// when cargo fmt, clippy, nextest and the doctests pass on it, in the fix folder (the maintainer, 2026-10-29: "yes to all four": the
// Rust lane ships only what cargo accepts). A commit that changes nothing there runs nothing. Pure: the runner's world
// comes in as a CargoWorld, the real one in shipworld.mjs.
import { short } from './names.ts'

export const CARGO_MISSING = 'cargo missing'      // the step cargo.cargo names when the program is not there
export const RUST = /^(rust\/|crates\/|Cargo\.(toml|lock)$)/   // the files that start it: under crates/ (rust/ until the rename), the root Cargo.toml and Cargo.lock

// The Rust runner's note, added to its build prompt (buildloop.ts's LANE_NOTE)
export const RUST_NOTE = ' You are the RUST runner: your build folder is ../pr-watch-work/rust wherever the steps say ' +
  'dev/ or ../pr-watch-work/dev, and your fix folder is ../pr-watch-work/rust-fix. Your item moves one piece of PR Watch ' +
  "into `prw` (crates/) by the rules of dev/specs/rust-migration.md. Use cargo by its path, `$HOME/.cargo/bin/cargo`, never " +
  'through PATH. Before READY, at the build folder root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo ' +
  'test <each test you wrote, by name>` must pass, never the whole suite (the runner\'s check runs it, one at a time on this Mac); the runner checks the same before it ships. Windows and Linux run ' +
  "once a day on main's head (runner/ts/systemsday.ts), never before a ship; if you must test on Linux, only through " +
  "`run-queue.sh linux-test <your build folder>` (one named container, always removed), never your own `docker run`. " +
  'Build straight from the part of the spec your item names (the maintainer, 2026-10-30: "No plan or review sessions", "One end-to-end test each"): step 4, the review, is ' +
  'skipped whatever the size. Tests: one end-to-end test that runs `prw` as a program with the fake gh. Also one test of ' +
  "its own for each irreversible act your item names (a git push with a lease, a rebase's force push, a merge, a GitHub " +
  "comment or review post, a Jira write), each written first and seen failing, as the item's Act tests list them. Write " +
  'unit tests only for the state machine and time math. Your push is released at once, like an app push (the maintainer, 2026-11-06): when it changes ' +
  'what the app ships, put its lines under `## Unreleased` in CHANGELOG.md; no version bump of your own.'

// The tests nextest names as failed, timed out or leaky in its output, each once ("FAIL [ 0.9s] ( 3/9) crate test_name")
export function failedTests(log: string): string[] {
  const found = new Set<string>()
  for (const line of log.split('\n')) {
    const m = /^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|ABORT|EXEC-FAIL) +\[[^\]]*\] +(?:\( *\d+\/\d+\) +)?(\S+ \S+)/.exec(line)
    if (m) found.add(m[1]!)
  }
  return [...found]
}

export type CargoWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fixTree(sha: string): boolean                     // the fix folder, clean, at <sha>; false: it could not
  cargo(sha: string, log: string): string[]         // fmt, clippy, test in the fix folder's Rust workspace, into <log>; the failing steps
  cargoLog(sha: string): string                     // sessions/cargo-<sha>.log
  say(line: string): void                           // a queue.log line
}

// The steps of cargo that fail on <sha> and their log; none when they pass or no Rust file changed; null when the fix
// folder could not be put at <sha> (no step ran: the ship stops, the watchdog's doctor looks)
export function cargoCheck(w: CargoWorld, sha: string): { bad: string[]; log: string } | null {
  if (!w.changed(sha).some((path) => RUST.test(path))) return { bad: [], log: '' }
  if (!w.fixTree(sha)) {
    w.say(`  the fix folder could not be put at ${short(sha)} for cargo: stopping`)
    return null
  }
  const log = w.cargoLog(sha)
  w.say(`  ${short(sha)} runs cargo`)                      // the board names the step Check is on
  const bad = w.cargo(sha, log)
  if (bad[0] === CARGO_MISSING) {                   // no fix session can mend that: the ship stops, the watchdog's doctor looks
    w.say(`  cargo is not installed for ${short(sha)}: stopping`)
    return null
  }
  if (!bad.length) {
    w.say(`  ${short(sha)} passes cargo`)
    return { bad: [], log: '' }
  }
  w.say(`  ${short(sha)} fails cargo: ${bad.join(' ')}`)
  return { bad, log }
}
