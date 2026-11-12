// What node keeps of cargo's words: the files that count as Rust, and nextest's output read (the failed tests, the filter
// that runs one alone). The cargo check before a push is Rust's (board-window/src/ship/cargo.rs, which has a copy of RUST,
// failedTests and nextestFilter: change both or neither); the build prompts' notes on cargo are board-window/src/loops/prompts.rs.
export const RUST = /^(rust\/|crates\/|Cargo\.(toml|lock)$)/   // the files that start it: under crates/ (rust/ until the rename), the root Cargo.toml and Cargo.lock

// The tests nextest names as failed, timed out or leaky in its output, each once ("FAIL [ 0.9s] ( 3/9) crate test_name")
export function failedTests(log: string): string[] {
  const found = new Set<string>()
  for (const line of log.split('\n')) {
    const m = /^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[[^\]]*\] +(?:\( *\d+\/\d+\) +)?(\S+ \S+)/.exec(line)
    if (m) found.add(m[1]!)
  }
  return [...found]
}

// A Rust test's name is nextest's pair joined, "<binary id>::<test>" ("prw::testsuite::status_sessions::the_x")
const FAIL_HEAD = /^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[/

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
