// The dev logs' daily step (runner/ts/logrotate.ts, logrotateworld.mjs) in a made-up tools root: yesterday's log moves to
// state/archive/, is compressed a day later, archives past the keep days go, sessions' old files and the mockups' Chrome
// profiles go, and pastLines reads the kept days. Nothing live. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/logrotate.test.mjs
import assert from 'node:assert/strict'
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { gunzipSync, gzipSync } from 'node:zlib'
import { rotate } from '../logrotate.ts'
import { logRotateWorld, pastLines } from '../logrotateworld.mjs'
import { setKeepDays, setSetting } from '../settingwrite.mjs'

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
  return { dir, f, world: (now = NOON) => logRotateWorld(f, () => now) }
}
const written = (path, text, when) => {
  mkdirSync(join(path, '..'), { recursive: true })
  writeFileSync(path, text)
  utimesSync(path, when, when)
}
const archived = (f) => (existsSync(join(f.s, 'archive')) ? readdirSync(join(f.s, 'archive')).sort() : [])
const zipped = (f, name) => gunzipSync(readFileSync(join(f.s, 'archive', name))).toString('utf8')

test("moves yesterday's log; an append after makes a new queue.log", (t) => {
  const k = root(t)
  written(k.f.log, '2026-10-28 23:59 old line\n', daysAgo(1))
  rotate(k.world())
  assert.ok(archived(k.f).includes(`queue-${day(1)}.log`))
  assert.equal(readFileSync(join(k.f.s, 'archive', `queue-${day(1)}.log`), 'utf8'), '2026-10-28 23:59 old line\n')
  assert.ok(readFileSync(k.f.log, 'utf8').includes('logs: moved 1 to archive'))   // the step's own line starts today's file
  assert.equal(readFileSync(join(k.f.s, '.logs-day'), 'utf8').trim(), day(0))
})

test('a line written during the move is kept once; the plain file is gone the day after', (t) => {
  const k = root(t)
  written(k.f.log, 'first\n', daysAgo(1))
  rotate(k.world())
  appendFileSync(join(k.f.s, 'archive', `queue-${day(1)}.log`), 'late\n')        // a writer that still had the file open
  rotate(k.world(new Date(2026, 9, 30, 12, 0)))
  assert.deepEqual(archived(k.f).filter((n) => n.startsWith('queue-' + day(1))), [`queue-${day(1)}.log.gz`])
  assert.equal(zipped(k.f, `queue-${day(1)}.log.gz`), 'first\nlate\n')
})

test('a day that has a .gz already gets a second member, both read', (t) => {
  const k = root(t)
  mkdirSync(join(k.f.s, 'archive'))
  writeFileSync(join(k.f.s, 'archive', `queue-${day(2)}.log.gz`), gzipSync('one\n'))
  writeFileSync(join(k.f.s, 'archive', `queue-${day(2)}.log`), 'two\n')
  rotate(k.world())
  assert.equal(zipped(k.f, `queue-${day(2)}.log.gz`), 'one\ntwo\n')
})

test('old archive goes: 8 days with keep 7, not 7; keepLogsDays 10 keeps it', (t) => {
  const k = root(t)
  mkdirSync(join(k.f.s, 'archive'))
  for (const n of [7, 8]) writeFileSync(join(k.f.s, 'archive', `queue-${day(n)}.log.gz`), gzipSync('x\n'))
  rotate(k.world())
  assert.deepEqual(archived(k.f), [`queue-${day(7)}.log.gz`])
  const ten = root(t)
  setKeepDays(ten.dir, 10)
  mkdirSync(join(ten.f.s, 'archive'))
  writeFileSync(join(ten.f.s, 'archive', `queue-${day(8)}.log.gz`), gzipSync('x\n'))
  rotate(ten.world())
  assert.deepEqual(archived(ten.f), [`queue-${day(8)}.log.gz`])
})

test('once a day: a second call the same day changes nothing', (t) => {
  const k = root(t)
  written(k.f.log, 'a\n', daysAgo(1))
  rotate(k.world())
  const before = [archived(k.f), readFileSync(k.f.log, 'utf8')]
  appendFileSync(k.f.log, 'b\n')
  const after = readFileSync(k.f.log, 'utf8')
  rotate(k.world())
  assert.deepEqual([archived(k.f), readFileSync(k.f.log, 'utf8')], [before[0], after])
})

test('a 10-day .txt.sid stays (the work day reads 28 days), a 10-day .log goes, a 30-day .txt.sid goes', (t) => {
  const k = root(t)
  written(join(k.dir, 'sessions', 'a.txt.sid'), 'x', daysAgo(10))
  written(join(k.dir, 'sessions', 'b.log'), 'x', daysAgo(10))
  written(join(k.dir, 'sessions', 'c.txt.sid'), 'x', daysAgo(30))
  rotate(k.world())
  assert.deepEqual(readdirSync(join(k.dir, 'sessions')), ['a.txt.sid'])
})

test('ended sessions go: last written 8 days ago goes, 6 days ago stays; empty folders go', (t) => {
  const k = root(t)
  written(join(k.dir, 'sessions', 'old', 'suite-1.log'), 'x', daysAgo(8))
  written(join(k.dir, 'sessions', 'recent.log'), 'x', daysAgo(6))
  rotate(k.world())
  assert.deepEqual(readdirSync(join(k.dir, 'sessions')), ['recent.log'])
})

test('no chrome profile: mockups/x/.chrome is removed, the mockup stays', (t) => {
  const k = root(t)
  written(join(k.dir, 'mockups', 'x', '.chrome', 'Default', 'Cookies'), 'x', NOON)
  written(join(k.dir, 'mockups', 'x', 'index.html'), '<p>', NOON)
  rotate(k.world())
  assert.deepEqual(readdirSync(join(k.dir, 'mockups', 'x')), ['index.html'])
})

test('a clean-up that fails does not move the logs again: the day is marked, the others still run', (t) => {
  const k = root(t)
  written(k.f.log, 'a\n', daysAgo(1))
  written(join(k.dir, 'sessions', 'old.log'), 'x', daysAgo(8))
  const world = { ...k.world(), chromes: () => { throw new Error('ENOTEMPTY') } }
  rotate(world)
  assert.equal(readFileSync(join(k.f.s, '.logs-day'), 'utf8').trim(), day(0))
  assert.deepEqual(readdirSync(join(k.dir, 'sessions')), [])
  assert.ok(readFileSync(k.f.log, 'utf8').includes('a clean-up failed: ENOTEMPTY'))
  rotate(world)                                      // 30 s later: nothing moves again
  assert.deepEqual(archived(k.f), [`queue-${day(1)}.log`])
})

test('the moved log is there again at once, empty', (t) => {
  const k = root(t)
  written(join(k.f.s, 'live.log'), 'step\n', daysAgo(1))
  rotate(k.world())
  assert.equal(readFileSync(join(k.f.s, 'live.log'), 'utf8'), '')
})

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

test('setKeepDays writes keepLogsDays, and a lane\'s setSetting keeps it', (t) => {
  const k = root(t)
  setKeepDays(k.dir, 14)
  setSetting(k.dir, 'tools', 'workflows', 'true')
  const json = JSON.parse(readFileSync(join(k.f.s, 'sessions.json'), 'utf8'))
  assert.equal(json.keepLogsDays, 14)
  assert.equal(json.tools.workflows, true)
})
