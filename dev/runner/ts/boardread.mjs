// The dev board's read for the runner: the usage gate's ask before each build (gateask.mjs), the dev health check
// (healthworld.mjs) and the runners' own error watch (tools/errorwatch.mjs) read what the Rust program prints, the last one
// built (board-window/target/release/board-window; /devboard, run-queue.sh progress and the window's Restart to update build
// it): `board-window progress <tools> --json --peek`, --peek so the maintainer's look stays as it was. It says what it has:
// { data } the board's data, or { why } in one line (the program is not built, it failed, it printed no JSON). No node reads the
// board any more; a reader change counts at the next build.
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const READ_MS = 60000                               // the read, at most

// The program the runner reads with, in the tools folder <t>
export const programOf = (t) => join(t, 'board-window', 'target', 'release', 'board-window')

// What the program with the `progress` command has in it (its usage line). An older build takes `progress` for the tools folder
// and opens the window: it is never run for a read
export const PROGRESS_MARK = 'usage: run-queue.sh progress'
export const hasProgress = (program) => {
  try {
    return readFileSync(program).includes(PROGRESS_MARK)
  } catch {
    return false
  }
}
export const OLD = 'the devboard program is older than /progress in Rust: build it (run-queue.sh progress, or /devboard)'

// The board's data for the tools folder <t> (<env>: the environment of the program), else why not
export function boardRead(t, { env = process.env } = {}) {
  const program = programOf(t)
  if (!existsSync(program)) return { why: 'the devboard program is not built' }
  if (!hasProgress(program)) return { why: OLD }
  const ran = spawnSync(program, ['progress', t, '--json', '--peek'],
    { encoding: 'utf8', timeout: READ_MS, maxBuffer: 256 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'], env })
  if (ran.error) return { why: `the devboard program did not run: ${ran.error.message}` }
  if (ran.status !== 0) {
    const said = (ran.stderr ?? '').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('note: run with'))   // a panic's last line is cargo's hint
    const last = said.at(-1)
    return { why: last || `the devboard program ended with ${ran.status ?? ran.signal}` }
  }
  try {
    return { data: JSON.parse(ran.stdout) }
  } catch {
    return { why: 'the devboard program printed no JSON' }
  }
}
