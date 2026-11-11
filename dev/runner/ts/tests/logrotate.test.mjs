// What node keeps of the dev logs' step (the step itself is Rust's: board-window/src/control/logs.rs, tested by tests/logsday.rs):
// pastLines reads the kept days of a log (the days kept are written by Rust's set-setting: board-window/src/cmds/setsetting.rs). A made-up tools root. Nothing live. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/logrotate.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { gzipSync } from 'node:zlib'
import { pastLines } from '../logrotateworld.mjs'

const NOON = new Date(2026, 9, 29, 12, 0)             // the world's now
const daysAgo = (n, at = NOON) => new Date(at.getFullYear(), at.getMonth(), at.getDate() - n, 9, 0)
const day = (n) => { const d = daysAgo(n); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}` }

// A tools root with state/ and sessions/, gone at the test's end
function root(t) {
  const dir = mkdtempSync(join(tmpdir(), 'logrotate-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  mkdirSync(join(dir, 'state'))
  mkdirSync(join(dir, 'sessions'))
  const f = { t: dir, s: join(dir, 'state'), log: join(dir, 'state', 'queue.log') }
  return { dir, f }
}

test('pastLines reads the week: a 3-day-old .gz line comes before today\'s lines; an expired one is not read', (t) => {
  const k = root(t)
  mkdirSync(join(k.f.s, 'archive'))
  writeFileSync(join(k.f.s, 'archive', `queue-${day(3)}.log.gz`), gzipSync('2026-10-26 10:00 released v1.2.3\n'))
  writeFileSync(join(k.f.s, 'archive', `queue-${day(1)}.log`), '2026-10-28 10:00 yesterday\n')
  writeFileSync(join(k.f.s, 'archive', `queue-${day(9)}.log.gz`), gzipSync('too old\n'))
  writeFileSync(join(k.f.s, 'archive', `live-${day(2)}.log.gz`), gzipSync('another log\n'))
  writeFileSync(k.f.log, '2026-10-29 08:00 today\n')
  assert.deepEqual(pastLines(k.f.log, NOON), ['2026-10-26 10:00 released v1.2.3', '2026-10-28 10:00 yesterday', '2026-10-29 08:00 today'])
})
