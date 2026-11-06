// The ticket sessions' wait for the Mac in the real world (runner/ts/macworld.mjs) on a temp folder: a made-up
// prw (a list, usage text, nothing there), and a made-up tests/run.sh that ends by itself or runs on until a
// wait stops it. Never the app, never the live test folder. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/macworld.test.mjs
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { macWaits, runYielding } from '../macworld.mjs'
import { WAITS } from './mackit.mjs'
import { tempDir } from './tempdir.mjs'

const script = (path, body) => {
  mkdirSync(join(path, '..'), { recursive: true })
  writeFileSync(path, `#!/bin/bash\n${body}\n`)
  chmodSync(path, 0o755)
}

test('the prw word: a list, an empty list; each failure has its reason', (it) => {
  const dir = tempDir(it, 'macworld')
  script(join(dir, 'list'), `echo '${JSON.stringify({ version: 1, waits: [WAITS] })}'`)
  script(join(dir, 'empty'), 'echo \'{"version":1,"waits":[]}\'')
  script(join(dir, 'usage'), 'echo "usage: prw <command>"')
  script(join(dir, 'fails'), 'echo "bad word" >&2; exit 2')
  script(join(dir, 'newer'), 'echo \'{"version":2,"waits":[]}\'')
  assert.deepEqual(macWaits(join(dir, 'list')), [WAITS])
  assert.deepEqual(macWaits(join(dir, 'empty')), [])
  assert.deepEqual(macWaits(join(dir, 'usage')), { failed: 'prw mac-waits --json printed no JSON' })
  assert.deepEqual(macWaits(join(dir, 'fails')), { failed: 'prw mac-waits --json failed (exit 2): bad word' })
  assert.deepEqual(macWaits(join(dir, 'newer')), { failed: 'prw mac-waits --json is version 2, the dev tools read 1' })
  assert.deepEqual(macWaits(join(dir, 'missing')), { failed: 'prw is not found' })
})

test('a run nobody waits for ends by itself: its lines, TEST_JOBS in its environment', async (it) => {
  const dir = tempDir(it, 'macworld')
  script(join(dir, 'tests', 'run.sh'), 'echo "jobs $TEST_JOBS: $*"\necho "ALL CHECKS PASSED (Ran 1 test)"')
  const log = join(dir, 'sessions', 'suite.log')
  const lines = await runYielding(log, dir, ['test_a'], { TEST_JOBS: '4' }, () => [], 0.05)
  assert.deepEqual(lines.filter(Boolean), ['jobs 4: test_a', 'ALL CHECKS PASSED (Ran 1 test)'])
})

test('a wait stops the run: its group gets TERM, the sessions that waited are the answer', async (it) => {
  const dir = tempDir(it, 'macworld')
  script(join(dir, 'tests', 'run.sh'), `echo started\nsleep 60 &\nwait`)
  const log = join(dir, 'sessions', 'suite.log')
  const started = () => readFileSync(log, 'utf8').includes('started')   // a wait comes once the run is under way
  const ended = await runYielding(log, dir, [], {}, () => (started() ? [WAITS] : []), 0.05)
  assert.deepEqual(ended, { yielded: [WAITS] })
  assert.equal(readFileSync(log, 'utf8').trim(), 'started')
})

test('a run with no tests/run.sh passes with no test, saying why in its log: the Python tests are gone', async (it) => {
  const dir = tempDir(it, 'macworld')
  mkdirSync(dir, { recursive: true })
  const log = join(dir, 'sessions', 'suite.log')
  const lines = await runYielding(log, dir, [], {}, () => [], 0.05)
  assert.match(lines[0], /^tests\/run\.sh is gone with the old Python app/)
  assert.ok(lines.some((l) => l.startsWith('ALL CHECKS PASSED')))
})

const alive = (pid) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

test('the job ends (its tmux session killed): the run, in its own group, ends with it', async (it) => {
  const dir = tempDir(it, 'macworld')
  script(join(dir, 'tests', 'run.sh'), `echo $$ > "${dir}/run.pid"\nsleep 60 &\nwait`)
  const mod = fileURLToPath(new URL('../macworld.mjs', import.meta.url))
  const job = join(dir, 'job.mjs')                  // a made-up tests job: one run, nobody waits
  writeFileSync(job, `import { runYielding } from '${mod}'\nawait runYielding('${dir}/s.log', '${dir}', [], {}, () => [])\n`)
  const child = spawn(process.execPath, ['--no-warnings', job], { stdio: 'ignore' })
  const ended = new Promise((done) => child.once('close', done))
  const until = Date.now() + 10000
  while (!existsSync(join(dir, 'run.pid')) && Date.now() < until) await new Promise((r) => setTimeout(r, 50))
  const run = Number(readFileSync(join(dir, 'run.pid'), 'utf8'))
  assert.ok(alive(run))
  child.kill('SIGHUP')
  await ended
  const gone = Date.now() + 20000                   // a loaded Mac is slow to deliver the signal
  while (alive(run) && Date.now() < gone) await new Promise((r) => setTimeout(r, 50))
  assert.equal(alive(run), false)
})
