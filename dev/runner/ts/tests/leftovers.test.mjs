// The processes a session leaves behind (runner/ts/leftovers.ts, leftoversworld.mjs): a real orphan in a temp folder is
// ended and said once; a process in another folder is left. Run by node's test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { endedLine, leftover } from '../leftovers.ts'
import { endLeftovers } from '../leftoversworld.mjs'
import { tempDir } from './tempdir.mjs'

test('leftover picks only parentless processes under the folder', () => {
  const procs = [
    { pid: 5, ppid: 1, command: 'cargo test', cwd: '/w/rust/rust' },
    { pid: 6, ppid: 1, command: '/w/rust/target/debug/x', cwd: '/' },
    { pid: 7, ppid: 99, command: 'cargo test', cwd: '/w/rust' },
    { pid: 8, ppid: 1, command: 'prw', cwd: '/w/rust-other' },
    { pid: 9, ppid: 1, command: 'x', cwd: '/w/rust' },
  ]
  assert.deepEqual(leftover(procs, '/w/rust', 9), [5, 6])
  assert.equal(endedLine(3, 'rust build session'), '  ended 3 leftover processes of the rust build session')
  assert.equal(endedLine(0, 'x'), '')
})

test('endLeftovers ends an orphan in the folder and says it once', async (it) => {
  const dir = tempDir(it, 'leftovers')
  const other = tempDir(it, 'leftovers-other')
  // a child that leaves its own child behind, then exits: the grandchild has no parent
  const script = `require('child_process').spawn('sleep',['60'],{detached:true,stdio:'ignore'}).unref();console.log('ok')`
  const kid = spawnSync(process.execPath, ['-e', script], { cwd: dir, encoding: 'utf8' })
  assert.match(kid.stdout, /ok/)
  const stay = spawn('sleep', ['60'], { cwd: other, stdio: 'ignore', detached: true })
  stay.unref()
  it.after(() => stay.kill('SIGKILL'))
  await new Promise((r) => setTimeout(r, 300))
  const said = []
  endLeftovers(dir, 'rust build session', (l) => said.push(l))
  assert.deepEqual(said, ['  ended 1 leftover process of the rust build session'])
  assert.equal(stay.exitCode === null && stay.signalCode === null, true)
  endLeftovers(dir, 'rust build session', (l) => said.push(l))
  assert.equal(said.length, 1)
})
