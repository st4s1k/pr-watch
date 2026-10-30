// run-queue.sh endsession (runner/ts/endsession.ts, tools/endsession.mjs): End and Clean up on the dev board's Sessions
// card end a pid only while it is still that session (a claude process runs by it, its record names that session id,
// the process started no later than the record). Real `sleep` processes named claude stand in for the sessions; the
// records sit in a temp CLAUDE_CONFIG_DIR. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { seconds } from '../endsession.ts'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

function kit(it) {
  const cfg = tempDir(it, 'endsession')
  mkdirSync(join(cfg, 'sessions'))
  const procs = []
  it.after(() => procs.forEach((p) => p.exitCode === null && p.signalCode === null && p.kill('SIGKILL')))
  const recordOf = (p) => join(cfg, 'sessions', `${p.pid}.json`)
  return {
    recordOf,
    // A running process named <name> with a record naming <sid>, the record started <ago> seconds ago
    session(sid, ago = 0, name = 'claude') {
      const p = spawn('sleep', ['60'], { argv0: name, stdio: 'ignore' })
      p.ended = new Promise((done) => p.once('exit', () => done(true)))
      procs.push(p)
      writeFileSync(recordOf(p), JSON.stringify({ pid: p.pid, sessionId: sid, startedAt: Math.floor((Date.now() - ago * 1000)) }))
      return p
    },
    run: (...args) => spawnSync(process.execPath, ['--no-warnings', CLI, 'endsession', ...args],
      { encoding: 'utf8', env: { ...process.env, CLAUDE_CONFIG_DIR: cfg } }),
  }
}

const ends = (p) => Promise.race([p.ended, new Promise((done) => setTimeout(() => done(false), 5000).unref())])
const runs = (p) => p.exitCode === null && p.signalCode === null

test('a session still its own is ended', async (it) => {
  const k = kit(it)
  const p = k.session('s1')
  const out = k.run(String(p.pid), 's1')
  assert.deepEqual([out.status, out.stdout], [0, `ended ${p.pid}\n`])
  assert.equal(await ends(p), true)
})

test('a record that names another session, or a pid that started after its record, ends nothing', (it) => {
  const k = kit(it)
  const p = k.session('s2')
  assert.deepEqual([k.run(String(p.pid), 's1').status, k.run(String(p.pid), 's1').stdout], [0, `gone ${p.pid}\n`])
  const q = k.session('s1', 600)                     // the record is 10 min older than this process
  assert.equal(k.run(String(q.pid), 's1').stdout, `gone ${q.pid}\n`)
  assert.ok(runs(p) && runs(q))
})

test('a pid with no record, no process, another program, or a record with no start ends nothing', async (it) => {
  const k = kit(it)
  const p = k.session('s1')
  rmSync(k.recordOf(p))
  assert.equal(k.run(String(p.pid), 's1').stdout, `gone ${p.pid}\n`)
  const q = k.session('s3')
  q.kill('SIGKILL')
  await q.ended
  assert.equal(k.run(String(q.pid), 's3').stdout, `gone ${q.pid}\n`)
  const v = k.session('s1', 0, 'vim')
  assert.equal(k.run(String(v.pid), 's1').stdout, `gone ${v.pid}\n`)
  const r = k.session('s2')
  writeFileSync(k.recordOf(r), JSON.stringify({ pid: r.pid, sessionId: 's2' }))
  assert.equal(k.run(String(r.pid), 's2').stdout, `gone ${r.pid}\n`)
  assert.ok(runs(p) && runs(v) && runs(r))
})

test('Clean up ends each pair on its own line; no pair or half a pair says how to call it', async (it) => {
  const k = kit(it)
  const a = k.session('a')
  const b = k.session('b')
  assert.equal(k.run(String(a.pid), 'a', String(b.pid), 'other').stdout, `ended ${a.pid}\ngone ${b.pid}\n`)
  assert.equal(await ends(a), true)
  assert.ok(runs(b))
  assert.equal(k.run().status, 2)
  assert.equal(k.run('1').status, 2)
})

test("ps's elapsed times in seconds", () => {
  assert.deepEqual(['00:05', '01:02:03', '2-00:00:10', 'x', '5'].map(seconds), [5, 3723, 172810, null, null])
})

test('"runner" in place of the session id ends a runner\'s session, which keeps no record, while a claude runs by the pid', async (it) => {
  const k = kit(it)
  const p = k.session('s1')
  rmSync(k.recordOf(p))
  assert.equal(k.run(String(p.pid), 'runner').stdout, `ended ${p.pid}\n`)
  assert.equal(await ends(p), true)
  const v = k.session('s1', 0, 'vim')
  assert.equal(k.run(String(v.pid), 'runner').stdout, `gone ${v.pid}\n`)
  assert.ok(runs(v))
})

test('"runner" ends an Antigravity session (agy -p) the same way', async (it) => {
  const k = kit(it)
  const p = k.session('s1', 0, 'agy')
  assert.equal(k.run(String(p.pid), 'runner').stdout, `ended ${p.pid}\n`)
  assert.equal(await ends(p), true)
})
