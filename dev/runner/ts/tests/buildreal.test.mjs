// The feature and bug runners' loop, run for real: run-queue.sh loop by node (runner/ts/buildloop.ts and inbox.ts, the
// real world in buildworld.mjs) in a temp HOME (shiphome.mjs): the inbox applied and the list sorted in one commit the
// item builds on, pushed to main alone before the build, its inbox files moved to done only then; the item shipped
// beside the next pass and STOP ending the loop once the ship ended; what ../pr-watch-work/dev has uncommitted kept on
// a branch stopped/dev-<time> before the build, said; a build that did not finish leaving the queue change on main;
// the bug runner waiting for a bug. Each test runs the loop for one item: the fake claude presses STOP as it runs. The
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

function loopHome(it) {
  const h = shipHome(it)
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

test('an item built on the inbox\'s queue change, pushed alone before; shipped beside; STOP ends the loop once the ship ended',
  async (it) => {
    const h = loopHome(it)
    write(join(h.inbox, '01-new.item'), '**A new polish.** *(S · polish)* Text.\n')
    h.plan('build tool.py')
    const log = await h.loop()
    const queued = h.git(join(h.work, 'queue'), 'rev-parse', 'HEAD')
    const subject = 'WORK.md: queued A new polish.; groomed: 1 moved by the queue rule'
    assert.equal(h.git(h.repo, 'log', '-1', '--format=%s', queued), subject)
    assert.match(log, new RegExp(SAID + '  groomed: 1 → 3 A new polish.\n'))
    const [call] = h.calls()
    assert.ok(call.argv[1].includes(`build on commit ${queued}, not origin/main`))
    assert.match(task(call.argv[1]), /Your item: First item\. Its file in dev\/queue\/<lane>\/ is read only\..*items\/app-first-item\.item;/)
    assert.equal(call.main, queued)                  // on main as the build began
    assert.deepEqual(call.inbox, ['done'])           // its file in done only then
    assert.match(log, new RegExp(SAID + `  pushed the queue change to main: ${queued.slice(0, 7)}\n`))
    const built = h.shipped()
    assert.equal(h.git(h.repo, 'rev-parse', `${built}^`), queued)   // the item on its base
    assert.equal(h.main(), built)
    assert.deepEqual(h.released(), ['v1.3.0'])
    assert.match(log, new RegExp(SAID + `  pushed ${built.slice(0, 7)} to main\n`))
    assert.ok(log.endsWith('stopped (STOP file)\n'), log)   // after the ship's lines
    assert.equal(read(h.state('.queue-base')).trim(), queued)
    assert.ok(!existsSync(h.env.STOP_FILE))
  })

test('what the build folder has uncommitted goes on a branch before the build, said', async (it) => {
  const h = loopHome(it)
  write(join(h.dev, 'part5.py'), 'left = 1\n')     // an earlier build's leftovers
  write(join(h.dev, 'README.md'), 'changed\n')
  h.plan('build tool.py')
  const log = await h.loop()
  assert.equal(h.calls()[0].dirty, '')             // the build met a clean folder
  const branch = h.git(h.dev, 'branch', '--list', 'stopped/*', '--format=%(refname:short)')
  assert.match(branch, /^stopped\/dev-\d{8}-\d{6}$/)
  const kept = `kept what dev had uncommitted: branch ${branch}\n`
  assert.ok(log.includes(kept) && log.indexOf(kept) < log.indexOf('start: First item.\n'), log)   // said before the build
  assert.equal(h.git(h.dev, 'show', `${branch}:part5.py`), 'left = 1')
  assert.equal(h.git(h.dev, 'rev-parse', `${branch}^`), h.base)   // made at its HEAD
})

test('a build that did not finish leaves the queue change on main, then stops', async (it) => {
  const h = loopHome(it)
  write(join(h.inbox, '01-new.item'), '**A new polish.** *(S · polish)* Text.\n')
  h.plan('nothing')
  const log = await h.loop(1)
  assert.ok(h.git(h.repo, 'log', '-1', '--format=%s', h.main()).startsWith('WORK.md: queued A new polish.'))
  assert.equal(h.calls()[0].main, h.main())       // pushed before the build
  assert.ok(log.endsWith('stopping: the build session did not finish\n'), log)
  assert.deepEqual(readdirSync(join(h.inbox, 'done')), ['01-new.item'])
})

test('the bug runner waits for a bug, said once', async (it) => {
  const h = loopHome(it)
  const log = await h.loop(0, { LANE: 'bugs', GATE_STOP: h.state('STOP-bugs') })
  assert.match(log, new RegExp(SAID + '\\[bugs\\] no bugs queued: waiting for one\n'))
  assert.ok(log.endsWith('[bugs] stopped (STOP file)\n'), log)
  assert.ok(h.there('.bugs-idle'))
  assert.deepEqual(h.calls(), [])
})

test('in folder mode (dev/queue/app/), loop builds and ships without WORK.md: queued commit on main, and moves item to dev/queue/done/app/', async (it) => {
  const h = loopHome(it)
  await h.runQueue(['queuedir', 'ensure'])
  write(join(h.t, 'queue', 'migrated-app.txt'), 'migrated\n')
  const itemFile = join(h.t, 'queue', 'app', 'first-item.item')
  write(itemFile, '**First item.** *(S · feature)* Build it.\n')
  h.git(join(h.t, 'queue'), 'add', 'app/first-item.item')
  h.git(join(h.t, 'queue'), 'commit', '-m', 'queue: add first-item')
  h.plan('build tool.py')
  const log = await h.loop()
  const logSubjects = h.git(h.repo, 'log', '--format=%s', `${h.base}..${h.main()}`)
  assert.ok(!logSubjects.includes('WORK.md: queued'))
  const shipped = h.shipped()
  assert.equal(h.main(), shipped)
  const doneFile = join(h.t, 'queue', 'done', 'app', 'first-item.item')
  assert.ok(existsSync(doneFile))
  assert.ok(!existsSync(itemFile))
  assert.ok(read(doneFile).includes(`Shipped: ${shipped.slice(0, 7)}`))
})

