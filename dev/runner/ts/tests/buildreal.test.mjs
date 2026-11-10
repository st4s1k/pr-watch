// The feature and bug runners' loop, run for real: run-queue.sh loop by node (runner/ts/buildloop.ts and inbox.ts, the
// real world in buildworld.mjs) in a temp HOME (shiphome.mjs): the item read from the queue folder (dev/queue/app/),
// built on main, shipped beside the next pass and moved to dev/queue/done/app/, no commit made for the queue, STOP
// ending the loop once the ship ended; what ../pr-watch-work/dev has uncommitted kept on a branch stopped/dev-<time>
// before the build, said; a build that did not finish leaving its item queued; the bug runner waiting for a bug. Each test runs the loop for one item: the fake claude presses STOP as it runs. The
// parts on made-up worlds: buildloop.test.mjs and inbox.test.mjs. It was devboard/tests/test_buildloop.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { read, SAID, task, write } from './homekit.mjs'
import { shipHome } from './shiphome.mjs'

// The fake claude: its call with main's sha, $INBOX's files and what ../pr-watch-work/dev had uncommitted then;
// "build <file>": that file committed in ../pr-watch-work/dev on the prompt's base, READY; "nothing": no result line
const CLAUDE = `
const dev = join(env.HOME, 'Workspace', 'pr-watch-work', 'dev')
function extra() {                                   // called before the line above ran: its own dev
  const dev = join(env.HOME, 'Workspace', 'pr-watch-work', 'dev')
  return { main: git(dev, 'ls-remote', 'origin', 'main').split(/\\s/)[0], inbox: readdirSync(env.INBOX).sort(),
    dirty: git(dev, 'status', '--porcelain') }
}
if (step.startsWith('build ')) {
  git(dev, 'checkout', '-q', '--detach', /build on commit (\\w+)/.exec(argv[1])[1])
  result = 'READY ' + commit(dev, { [step.slice(6)]: 'x = 1\\n' }, 'First item. Built.', '') + ' First item.'
}
`

async function loopHome(it) {
  const h = shipHome(it)
  await h.queueItems('First item.', 'Second item.')
  h.claude(CLAUDE)
  write(h.state('.groom.lock'), String(process.pid))   // a groom lock held: no groom session
  write(h.state('.docswept'), '')                     // swept today: no docs sweep
  h.inbox = join(h.t, 'inbox')
  mkdirSync(h.inbox, { recursive: true })
  Object.assign(h.env, { STOP_FILE: h.state('STOP'), INBOX: h.inbox })
  h.loop = async (code = 0, env = {}) => {
    Object.assign(h.env, env)
    const r = await h.runQueue(['loop'])
    assert.equal(r.code, code, r.out + r.err + h.log() + h.errs())
    return h.log()
  }
  return h
}

test('an item built from the queue folder on main, shipped beside; STOP ends the loop once the ship ended', async (it) => {
  const h = await loopHome(it)
  h.plan('build docs/tool.txt')
  const log = await h.loop()
  const [call] = h.calls()
  assert.ok(call.argv[1].includes(`build on commit ${h.base}, not origin/main`))
  assert.match(task(call.argv[1]), /Your item: First item\./)
  const built = h.shipped()
  assert.equal(h.git(h.repo, 'rev-parse', `${built}^`), h.base)   // the item on main as it was: no queue commit
  assert.equal(h.main(), built)
  assert.equal(h.git(h.repo, 'diff', '--name-only', h.base, built), 'docs/tool.txt')   // WORK.md, tests-work.md: untouched
  assert.deepEqual(h.released(), ['v1.3.0'])
  assert.match(log, new RegExp(SAID + `  pushed ${built.slice(0, 7)} to main\n`))
  assert.ok(log.endsWith('stopped (STOP file)\n'), log)   // after the ship's lines
  assert.ok(!existsSync(h.state('.queue-base')))     // Stop's save of a base is gone
  assert.ok(!existsSync(h.env.STOP_FILE))
  const q = join(h.t, 'queue')                      // its done file is in its done commit: the ship's next commit took it off the disk
  const done = h.git(q, 'show', `${h.git(q, 'log', '-1', '--format=%H', '--grep=^done: First item')}:done/app/first-item.json`)
  assert.equal(JSON.parse(done).done.sha, built.slice(0, 7), done)
  assert.ok(!existsSync(join(q, 'done', 'app', 'first-item.json')))
  assert.ok(!existsSync(join(h.t, 'queue', 'app', 'first-item.json')))
  assert.ok(existsSync(join(h.t, 'queue', 'app', 'second-item.json')))
})

test('what the build folder has uncommitted goes on a branch before the build, said', async (it) => {
  const h = await loopHome(it)
  write(join(h.dev, 'part5.py'), 'left = 1\n')     // an earlier build's leftovers
  write(join(h.dev, 'README.md'), 'changed\n')
  h.plan('build docs/tool.txt')
  const log = await h.loop()
  assert.equal(h.calls()[0].dirty, '')             // the build met a clean folder
  const branch = h.git(h.dev, 'branch', '--list', 'stopped/*', '--format=%(refname:short)')
  assert.match(branch, /^stopped\/dev-\d{8}-\d{6}$/)
  const kept = `kept what dev had uncommitted: branch ${branch}\n`
  assert.ok(log.includes(kept) && log.indexOf(kept) < log.indexOf('start: First item.\n'), log)   // said before the build
  assert.equal(h.git(h.dev, 'show', `${branch}:part5.py`), 'left = 1')
  assert.equal(h.git(h.dev, 'rev-parse', `${branch}^`), h.base)   // made at its HEAD
})

test('a build that did not finish: stopping, its item still queued, nothing new on main', async (it) => {
  const h = await loopHome(it)
  write(join(h.inbox, '01-new.item'), '**A new polish.** *(S · polish)* Text.\n')   // a hand-dropped item
  h.plan('nothing')
  const log = await h.loop(1)
  assert.equal(h.main(), h.base)                  // the queue is a folder: nothing was pushed for it
  assert.ok(log.endsWith('stopping: the build session did not finish\n'), log)
  assert.ok(existsSync(join(h.t, 'queue', 'app', 'first-item.json')))
  assert.ok(existsSync(join(h.t, 'queue', 'app', 'a-new-polish.json')))   // the inbox's item went into the folder
})

test('the bug runner waits for a bug, said once', async (it) => {
  const h = await loopHome(it)
  const log = await h.loop(0, { LANE: 'bugs', GATE_STOP: h.state('STOP-bugs') })
  assert.match(log, new RegExp(SAID + '\\[bugs\\] no bugs queued: waiting for one\n'))
  assert.ok(log.endsWith('[bugs] stopped (STOP file)\n'), log)
  assert.ok(h.there('.bugs-idle'))
  assert.deepEqual(h.calls(), [])
})
