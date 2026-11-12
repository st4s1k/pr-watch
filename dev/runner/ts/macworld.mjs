// The ticket sessions' wait for the Mac (runner/ts/macwait.ts), read for real: PR Watch's own word, `prw mac-waits
// --json` (never its files or code: the board and the runners depend on PR Watch one way). The tests job's run, which
// a wait stops, is Rust's (board-window/src/testsjob/yielding.rs).
import { waitsOf } from './macwait.ts'
import { PRW, prwJson } from './world.mjs'

const ASK_LIMIT = 10                                // seconds the mac-waits command has

// The sessions that wait now, or { failed } when prw does not answer (macwait.ts)
export function macWaits(prw = PRW) {
  const r = prwJson(['mac-waits', '--json'], ASK_LIMIT, prw)
  return 'failed' in r ? r : waitsOf(r.json)
}
