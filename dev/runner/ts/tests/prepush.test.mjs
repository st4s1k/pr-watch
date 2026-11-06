// The pre-push hook (git-hooks/pre-push), run for real with a made-up ship lock: a push to main waits for a live holder
// and says so once; the holder's own push, a push to another branch and a dead holder's lock pass. Run by node's own
// test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { after, test } from 'node:test'
import { fileURLToPath } from 'node:url'

const HOOK = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..', 'git-hooks', 'pre-push')
const home = mkdtempSync(join(tmpdir(), 'prepush.'))
after(() => rmSync(home, { recursive: true, force: true }))

let made = 0
// A lock held by <pid> doing <note>
function lockFor(pid, note) {
  const lock = join(home, `lock-${++made}`)
  mkdirSync(lock)
  writeFileSync(join(lock, 'pid'), String(pid))
  writeFileSync(join(lock, 'for'), note)
  return lock
}
const push = (ref) => `refs/heads/x abc ${ref} def\n`
const run = (lock, ref, opts = {}) => spawnSync('sh', [HOOK], { input: push(ref), encoding: 'utf8', timeout: 1500,
  env: { ...process.env, SHIP_LOCK: lock, SHIP_LOCK_LOOK: '0.2' }, ...opts })

test('a push to main waits for a live holder and says what for once', async () => {
  const other = spawn('sleep', ['30'])
  after(() => other.kill())
  const lock = lockFor(other.pid, 'the second Rust runner: release v1.306.0')
  const r = run(lock, 'refs/heads/main')
  assert.equal(r.error?.code, 'ETIMEDOUT')           // still waiting when the test stopped it
  assert.equal(r.stderr, "Push to main waits for the second Rust runner's release v1.306.0\n")
})

test("the holder's own push passes at once, so does a push to another branch", () => {
  const other = spawn('sleep', ['30'])
  after(() => other.kill())
  assert.equal(run(lockFor(process.pid, 'the runner: release v1'), 'refs/heads/main').status, 0)   // this test is its ancestor
  assert.equal(run(lockFor(other.pid, 'the runner: release v2'), 'refs/heads/queue').status, 0)
  assert.equal(run(lockFor(other.pid, 'the runner: release v3'), 'refs/runner/lock').status, 0)
})

test("a dead holder's lock, and no lock, let a push to main go", () => {
  const gone = spawnSync('true')
  assert.equal(run(lockFor(gone.pid, 'the runner: release v1'), 'refs/heads/main').status, 0)
  assert.equal(run(join(home, 'none'), 'refs/heads/main').status, 0)
})
