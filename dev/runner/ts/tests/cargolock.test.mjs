// The cargo lock (cargoworld.mjs's takeCargoLock): one full cargo test run at a time on this Mac. A lock left by a dead
// process is freed at once; a second check waits for the first and says who holds it and since when (queue.log and the
// check's log); the lock is freed when the run throws. Temp folders only, never ~/.cargo.
//   node --no-warnings --test runner/ts/tests/cargolock.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { takeCargoLock } from '../cargoworld.mjs'
import { folders } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

function setup(t) {
  const dir = tempDir(t, 'cargolock')
  const f = folders({ PR_WATCH_TOOLS: dir, LANE: 'refactor', HOME: dir })
  mkdirSync(f.s, { recursive: true })
  return { f, lock: join(dir, 'prw-test.lock'), log: join(dir, 'check.log') }
}

const held = (lock, pid, note) => {
  mkdirSync(lock)
  writeFileSync(join(lock, 'for'), note + '\n')
  writeFileSync(join(lock, 'pid'), pid + '\n')
}

test('a lock left by a dead process is freed at once', (t) => {
  const k = setup(t)
  held(k.lock, String(spawnSync('true').pid), 'the tools runner: devboard window tests')
  const free = takeCargoLock(k.f, 'cargo tests of abc1234', k.log, k.lock)
  assert.equal(readFileSync(join(k.lock, 'pid'), 'utf8').trim(), String(process.pid))
  assert.equal(existsSync(k.log), false)
  free()
  assert.equal(existsSync(k.lock), false)
})

test('a second check waits for the first, then runs; the wait is said in queue.log and the log', (t) => {
  const k = setup(t)
  // a holder that is not our child (a child that ended stays a zombie, alive to kill 0, while node's loop is blocked)
  const other = spawnSync('sh', ['-c', 'sleep 2 >/dev/null 2>&1 & echo $!'], { encoding: 'utf8' }).stdout.trim()
  held(k.lock, other, 'the tools runner: devboard window tests')
  const free = takeCargoLock(k.f, 'cargo tests of abc1234', k.log, k.lock)
  free()
  const line = /waits for the tools runner's devboard window tests \(since \d\d:\d\d\), then runs cargo tests of abc1234/
  assert.equal(readFileSync(k.log, 'utf8').split('\n').filter((l) => line.test(l)).length, 1)
  assert.equal(readFileSync(k.f.log, 'utf8').split('\n').filter((l) => line.test(l)).length, 1)
})

test('the lock is freed when the run throws', (t) => {
  const k = setup(t)
  assert.throws(() => {
    const free = takeCargoLock(k.f, 'cargo tests of abc1234', k.log, k.lock)
    try {
      throw new Error('boom')
    } finally {
      free()
    }
  }, /boom/)
  assert.equal(existsSync(k.lock), false)
})
