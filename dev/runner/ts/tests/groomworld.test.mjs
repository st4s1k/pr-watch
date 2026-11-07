// The groom session's real world (runner/ts/groomworld.mjs) on a temp state folder: the wants file added to and taken in
// one step, the lock taken once, let go, a dead holder's taken over, a live holder's, one too old, one with no pid yet.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdtempSync, existsSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { groomWorld } from '../groomworld.mjs'

// A world on a fresh state folder; scope queues unless told. Its folder is gone when the test ends
function made(t, scope = 'queues') {
  const s = mkdtempSync(join(tmpdir(), 'groomworld-'))
  t.after(() => rmSync(s, { recursive: true, force: true }))
  return { s, w: groomWorld({ s, t: '/t', repo: '/r', log: join(s, 'queue.log') }, scope) }
}
const ago = (path, seconds) => utimesSync(path, Date.now() / 1000 - seconds, Date.now() / 1000 - seconds)

test('wants are added to, then all taken in one step; an add after a take starts a new file', (t) => {
  const { s, w } = made(t)
  w.want(['Bugs\tOne.', 'Queue\tTwo.'])
  w.want(['Bugs\tThree.'])
  assert.deepEqual(w.wanted(), ['Bugs\tOne.', 'Queue\tTwo.', 'Bugs\tThree.'])
  assert.deepEqual(w.take(), ['Bugs\tOne.', 'Queue\tTwo.', 'Bugs\tThree.'])
  assert.deepEqual([w.wanted(), w.take()], [[], []])
  w.want(['Bugs\tFour.'])
  assert.deepEqual(w.take(), ['Bugs\tFour.'])
  assert.ok(!existsSync(join(s, `.groom-wanted.${process.pid}`)))
})

test("the tools' scope has its own wants file and lock", (t) => {
  const { s, w } = made(t, 'tools')
  w.want(['tools\tA tool.'])
  assert.ok(existsSync(join(s, '.groom-wanted-tools')))
  assert.ok(w.lock())
  assert.equal(readFileSync(join(s, '.groom-tools.lock'), 'utf8'), String(process.pid))
})

test('the lock: taken once, let go, taken again', (t) => {
  const { s, w } = made(t)
  assert.equal(w.lock(), true)
  assert.equal(w.lock(), false)
  w.unlock()
  assert.ok(!existsSync(join(s, '.groom.lock')))
  assert.equal(w.lock(), true)
})

test("a dead holder's lock is taken over, a live one's is not", (t) => {
  const { s, w } = made(t)
  writeFileSync(join(s, '.groom.lock'), String(process.pid))
  assert.equal(w.lock(), false)
  writeFileSync(join(s, '.groom.lock'), '999999')
  assert.equal(w.lock(), true)
  assert.equal(readFileSync(join(s, '.groom.lock'), 'utf8'), String(process.pid))
  assert.ok(!existsSync(join(s, '.groom.lock.takeover')))
})

test('a lock older than a groom can take, or a pid-less one a moment old or older: stale only when old', (t) => {
  const { s, w } = made(t)
  const lock = join(s, '.groom.lock')
  writeFileSync(lock, String(process.pid))
  ago(lock, 3 * 3600)
  assert.equal(w.lock(), true)                      // a live pid, but too long: a pid a reboot gave away
  w.unlock()
  writeFileSync(lock, '')
  assert.equal(w.lock(), false)                     // no pid yet: its holder is still writing
  ago(lock, 60)
  assert.equal(w.lock(), true)
})

test('a takeover guard another runner holds: no lock taken; one left long ago is cleared', (t) => {
  const { s, w } = made(t)
  writeFileSync(join(s, '.groom.lock'), '999999')
  writeFileSync(join(s, '.groom.lock.takeover'), '1')
  assert.equal(w.lock(), false)
  ago(join(s, '.groom.lock.takeover'), 120)
  assert.equal(w.lock(), true)
})

test('the sweep (scope all) takes both locks, and none when one is held; an add\'s groom cannot run beside it', (t) => {
  const { s, w } = made(t, 'all')
  const tools = groomWorld({ s, t: '/t', repo: '/r', log: join(s, 'queue.log') }, 'tools')
  writeFileSync(join(s, '.groom-tools.lock'), String(process.pid))   // a tools groom holds its lock
  assert.equal(w.lock(), false)
  assert.ok(!existsSync(join(s, '.groom.lock')), 'the first lock is let go when the second is not taken')
  rmSync(join(s, '.groom-tools.lock'))
  assert.ok(w.lock())
  assert.ok(existsSync(join(s, '.groom.lock')) && existsSync(join(s, '.groom-tools.lock')))
  assert.equal(tools.lock(), false)
  w.unlock()
  assert.ok(!existsSync(join(s, '.groom.lock')) && !existsSync(join(s, '.groom-tools.lock')))
})
