// The cargo check before a push, after the parse check (syntax.ts): a commit that changed a file under crates/ (or rust/, before the rename), the root Cargo.toml or Cargo.lock ships only
// when cargo fmt, clippy, nextest and the doctests pass on it, in the fix folder (the maintainer, 2026-10-29: "yes to all four": the
// Rust lane ships only what cargo accepts). A commit that changes nothing there runs nothing. Pure: the runner's world
// comes in as a CargoWorld, the real one in shipworld.mjs.
import { short } from './names.ts'

export const CARGO_MISSING = 'cargo missing'      // the step cargo.cargo names when the program is not there
export const RUST = /^(rust\/|crates\/|Cargo\.(toml|lock)$)/   // the files that start it: under crates/ (rust/ until the rename), the root Cargo.toml and Cargo.lock

// What a build prompt says about cargo, for every lane that builds Rust (buildloop.ts: the feature, bug and Refactor runners)
export const CARGO_NOTE = ' Use cargo by its path, `$HOME/.cargo/bin/cargo`, never through PATH. Before READY, at the build folder ' +
  'root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo nextest run <each test you wrote, by ' +
  'name>` must pass, never the whole suite (the runner\'s check runs it, one at a time on this Mac); the runner checks the ' +
  "same before it ships. Windows and Linux run once a day on main's head (runner/ts/systemsday.ts), never before a ship; " +
  'if you must test on Linux, only through `run-queue.sh linux-test <your build folder>` (one named container, always ' +
  'removed), never your own `docker run`. Your push is released at once (the maintainer, 2026-11-06): when it changes ' +
  'what the app ships, put its lines under `## Unreleased` in CHANGELOG.md; no version bump of your own.'

// The Refactor runner's note, added to its build prompt (buildloop.ts): an item that makes the code better and keeps what
// the app does (DECISIONS "The Refactor lane makes the code better and changes no behaviour", 2026-11-08)
export const REFACTOR_NOTE = ' You are the REFACTOR runner: your build folder is ../pr-watch-work/refactor wherever the steps say ' +
  'dev/ or ../pr-watch-work/dev, and your fix folder is ../pr-watch-work/refactor-fix. Your item makes the code faster, ' +
  'simpler or closer to Rust\'s own idiom and changes no behaviour: its tests pass unchanged, and you change no test to make ' +
  'it so (add one only where the item asks). It names its gain as a number (ms saved, lines deleted, lints cleared): say ' +
  'the number in the commit. If the work needs a behaviour change, or the item has no number, end with FAILED and say so.' +
  ' If the item asks for a crate cycle, build nothing and end with FAILED <title> · crate cycle <a> -> <b>.' +
  ' Your review asks: does the type live in the crate that owns the job; does the diff add a crate edge; does it add text ' +
  'for a closed set; does it use its siblings\' name and shape; does it read top-down.' +
  CARGO_NOTE

// The tests nextest names as failed, timed out or leaky in its output, each once ("FAIL [ 0.9s] ( 3/9) crate test_name")
export function failedTests(log: string): string[] {
  const found = new Set<string>()
  for (const line of log.split('\n')) {
    const m = /^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL) +\[[^\]]*\] +(?:\( *\d+\/\d+\) +)?(\S+ \S+)/.exec(line)
    if (m) found.add(m[1]!)
  }
  return [...found]
}

export type CargoWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fixTree(sha: string): boolean                     // the fix folder, clean, at <sha>; false: it could not
  cargo(sha: string, log: string, locked: (held: boolean) => void): string[]   // fmt, clippy, test in the fix folder's Rust workspace, into <log>; the failing steps; locked(false) before it waits for the cargo lock, locked(true) once it holds it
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
  const s = short(sha)
  const bad = w.cargo(sha, log, (held) => w.say(held ? `  ${s} runs cargo tests` : `  ${s} waits for the cargo lock`))   // fmt and clippy run before the lock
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

// A Rust test's name is nextest's pair joined, "<binary id>::<test>" ("prw::testsuite::status_sessions::the_x")
const FAIL_HEAD = /^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL) +\[/

// The nextest filter that picks <name>: its crate, and the test as a lib test, or without its first part when that is an
// integration binary ("prw::testsuite"). No binary_id: nextest rejects the whole filter when none has that id
export function nextestFilter(name: string): string {
  const [crate, ...rest] = name.split('::')
  const bin = rest.length > 1 ? ` | test(=${rest.slice(1).join('::')})` : ''
  return `package(=${crate}) & (test(=${rest.join('::')})${bin})`
}

// The command that runs <name> alone
export const aloneOf = (name: string) => `cargo nextest run -E '${nextestFilter(name)}'`

// The names in a text's nextest filters (aloneOf, the inverse of nextestFilter), each once, in order
export const namesOf = (text: string): string[] =>
  [...new Set([...text.matchAll(/package\(=([^)\s]+)\) & \(test\(=([^)\s]+)\)/g)].map((m) => `${m[1]}::${m[2]}`))]

// One line per failed test, "FAIL <name>: <error>": the error is the first line after the next "panicked at" before the
// next FAIL line; "(no error line)" when there is none
export function nextestFailures(log: string): string[] {
  const lines = log.split('\n')
  const errors = new Map<string, string>()
  lines.forEach((line, n) => {
    if (!FAIL_HEAD.test(line)) return
    const name = failedTests(line)[0]?.replace(' ', '::')
    if (!name) return
    let end = lines.findIndex((l, i) => i > n && FAIL_HEAD.test(l))
    if (end < 0) end = lines.length
    const at = lines.findIndex((l, i) => i > n && i < end && l.includes('panicked at '))
    const error = at < 0 ? '' : (lines.slice(at + 1, end).find((l) => l.trim()) ?? '').trim()
    if (error || !errors.has(name)) errors.set(name, error)
  })
  return [...errors].map(([name, error]) => `FAIL ${name}: ${error || '(no error line)'}`)
}

// The count in nextest's Summary line ("925 tests run: 925 passed"), or null
export const ranOf = (log: string): number | null => {
  const m = /(\d{1,9}) tests? run:/.exec(log)
  return m ? Number(m[1]) : null
}
