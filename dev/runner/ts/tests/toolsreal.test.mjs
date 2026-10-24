// The tools runner run for real (runner/tools-runner.sh loop, by node: toolsloop.ts and toolsland.ts, the real world in
// toolsworld.mjs) in a temp HOME (homekit.mjs): the tools are a pr-watch clone's dev/; the first item of the queue
// folder built by one session in a fresh worktree of the clone (../pr-watch-work/tools, the session in its dev/), the
// runner's own check, one fix session, the item under Done with its commit, both pushed to main, the clone taking
// main (or waiting, its own edits in the way, named); a park under "Waiting for the maintainer" (pushed) with its
// branch kept; a rebase on a main that moved; the restart after runner files. Each test runs the loop for one item:
// the fake claude presses STOP-tools as it runs. The tools' check.sh a fake that fails while a file BROKEN is there.
// The parts on made-up worlds: toolsloop.test.mjs and toolsland.test.mjs. It was devboard/tests/test_toolsrunner.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { describe, test } from 'node:test'
import { afterCharter, clone, home, read, task, write } from './homekit.mjs'

const WORK = `# Tools queue

Intro.

## Queue (in order)

1. **First item.** *(S · feature)* Build the first thing.
   More words.
2. **Second item.** *(M · feature)* Text.

## Done

- **Old.** *(S · bug)* abc1234: before.
`

const CHECK = `#!/bin/bash
cd "$(dirname "$0")/.."
echo checked >> "$HOME/checks"
[ -f BROKEN ] && { echo "FAIL  tests"; echo "FAILED: tests"; exit 1; }
echo "ALL BOARD CHECKS PASSED (fake)"
`

// The fake claude, in its worktree's tools: "build <file>", "broken <file>" (and BROKEN), "fix" (BROKEN gone), "noop",
// "moves <file> <file on main>" (main gains the second on the origin meanwhile)
const CLAUDE = `
if (step.startsWith('build ')) {
  result = 'READY ' + commit('.', { [step.slice(6)]: 'built\\n' }) + ' The item'
} else if (step.startsWith('broken ')) {
  result = 'READY ' + commit('.', { [step.slice(7)]: 'built\\n', BROKEN: 'x\\n' }) + ' The item'
} else if (step === 'fix') {
  result = 'READY ' + commit('.', { BROKEN: null }, 'Fix the check') + ' fix'
} else if (step === 'noop') {
  result = 'READY ' + git('.', 'rev-parse', 'HEAD') + ' fix'
} else if (step.startsWith('moves ')) {
  const [mine, theirs] = step.slice(6).split(' ')
  const other = join(env.HOME, 'other-' + process.pid)
  spawnSync('git', ['clone', '-q', env.ORIGIN, other])
  commit(join(other, 'dev'), { [theirs]: 'main\\n' }, 'Main moved', '')
  git(other, 'push', '-q', 'origin', 'HEAD:main')
  result = 'READY ' + commit('.', { [mine]: 'built\\n' }) + ' The item'
}
`

function toolsHome(it) {
  const h = home(it)
  write(join(h.t, 'work.md'), WORK)
  write(join(h.t, 'devboard', 'check.sh'), CHECK, 0o755)
  clone(h, { 'WORK.md': '# pr-watch\n' })
  h.claude(CLAUDE)
  h.wt = join(h.work, 'tools')                       // the tools runner's work folder
  write(h.state('.groom-tools.lock'), String(process.pid))   // a groom lock held: no groom session
  h.env.STOP_FILE = h.state('STOP-tools')
  h.loop = async (env = {}) => {                     // one pass: the fake claude presses STOP-tools
    Object.assign(h.env, env)
    const r = await h.run('/bin/bash', ['runner/tools-runner.sh', 'loop'])
    assert.equal(r.code, 0, r.out + r.err + h.log() + h.errs())
    assert.ok(h.log().endsWith('[tools] stopped (STOP-tools file)\n'), h.log())
    assert.ok(!existsSync(h.env.STOP_FILE))
  }
  h.mainWork = () => h.git(h.origin, 'show', 'main:dev/work.md')
  h.mainLog = (n) => h.git(h.origin, 'log', '--format=%s', `-${n}`, 'main').split('\n')
  h.short = (ref) => h.git(h.origin, 'rev-parse', '--short', ref)
  h.flight = () => JSON.parse(read(h.state('tools-flight.json')) || 'null')
  h.queued = () => (existsSync(join(h.t, 'queue', 'tools')) ? readdirSync(join(h.t, 'queue', 'tools')).sort() : [])
  return h
}

// Three at a time: each in a HOME of its own, and each takes about 12 s
describe('the tools runner, for real', { concurrency: 3 }, () => {
  test('an item is built in its worktree, checked, put under Done, pushed and taken by the clone', async (it) => {
    const h = toolsHome(it)
    h.plan('build devboard/x.ts')
    await h.loop()
    const built = h.short('main~1')
    assert.deepEqual(h.mainLog(3), [`work.md: First item. done (${built})`, 'The item',
      'work.md: the Queue moved to dev/queue/tools/'])
    assert.equal(h.git(h.repo, 'rev-parse', 'main'), h.git(h.origin, 'rev-parse', 'main'))   // the clone took it
    const work = h.mainWork()
    assert.ok(!work.includes('Queue (in order)'))     // the queue is the folder now
    assert.ok(work.endsWith(`- **First item.** *(S · feature)* ${built}: What it did, in *plain* words.`), work)   // no trailer
    assert.deepEqual(h.queued(), ['second-item.item'])   // the built one moved to done/
    assert.ok(read(join(h.t, 'queue', 'done', 'tools', 'first-item.item')).endsWith(`Done: ${built}\n`))
    assert.equal(h.git(h.origin, 'log', '-1', '--format=%s', 'queue'), `done: First item. (${built})`)
    assert.ok(!existsSync(h.wt))                       // the worktree and branch gone
    assert.equal(h.git(h.repo, 'branch', '--list', 'tools/*'), '')
    const [call] = h.calls()
    assert.equal(call.cwd, join(h.wt, 'dev'))          // in its worktree's tools
    const prompt = afterCharter(call.argv[1])
    assert.ok(prompt.startsWith("You are the tools runner's build session"), prompt.slice(0, 80))
    assert.ok(prompt.includes('on branch tools/first-item'))
    assert.ok(task(prompt).includes(`Your item: First item. Your item's text: ${h.t}/queue/tools/first-item.item (read only)`))
    const f = h.flight()
    assert.deepEqual([f.stage, f.note, f.item], ['done', 'the board reloads by itself', 'First item.'])
    for (const line of ['[tools] start: First item.', '[tools]   check passed (ALL BOARD CHECKS PASSED (fake))',
      `[tools]   pushed ${built} to main`]) assert.ok(h.log().includes(line), line)
    assert.ok(!h.tmux().includes('pr-watch-restart'))   // board files: no restart
    assert.ok(!h.there('.tools-land.lock') && !h.there('.ship.lock'))   // let go
    assert.equal(h.git(h.origin, 'tag'), '')           // a tools change: no release
  })

  test('runner files restart every runner that runs, after its item; the item is live once they did', async (it) => {
    const h = toolsHome(it)
    // STOP-tools, pressed by the fake claude, is there before the restart: the tools runner stays stopped
    write(h.env.TMUX_ALIVE, 'pr-watch-queue\npr-watch-tools-runner\n')
    h.plan('build runner/new.ts')
    await h.loop()
    assert.ok(h.tmux().includes(`new-session -d -s pr-watch-restart LANE= ${h.t}/run-queue.sh restart-wait`), h.tmux())
    assert.ok(h.there('STOP') && h.there('.restart-pr-watch-queue'))
    assert.ok(!h.there('STOP-bugs') && !h.there('.restart-pr-watch-tools-runner'))   // not running, or stopped: left
    assert.deepEqual([h.flight().stage, h.flight().note], ['live', "waits for the runners' restart, each after its item"])
    rmSync(h.state('.restart-pr-watch-queue'))        // restarted: live at the next pass (its gate closed here)
    await h.loop({ GATE_RC: '1', GATE_STOP: h.env.STOP_FILE })
    assert.equal(h.flight().stage, 'done')
  })

  test('a failed check gets one fix session in the same worktree, then lands', async (it) => {
    const h = toolsHome(it)
    h.plan('broken devboard/y.ts', 'fix')
    await h.loop()
    const calls = h.calls()
    assert.ok(afterCharter(calls[1].argv[1]).startsWith("You are the tools runner's fix session"))
    assert.equal(calls[1].cwd, join(h.wt, 'dev'))
    assert.ok(calls[1].argv[1].includes('devboard/check.sh failed (tests)'))
    assert.ok(h.log().includes('[tools]   check failed: (tests)'), h.log())
    assert.deepEqual(h.mainLog(3).slice(1), ['Fix the check', 'The item'])
  })

  test('still failing after its fix session: parked in the queue folder with its why, its branch kept; main not moved', async (it) => {
    const h = toolsHome(it)
    h.plan('broken devboard/y.ts', 'noop')
    await h.loop()
    assert.deepEqual(h.queued(), ['second-item.item'])   // its file left the queue folder
    assert.equal(h.git(h.origin, 'log', '-1', '--format=%s', 'queue'), 'parked: First item.')
    const parked = h.git(h.origin, 'show', 'queue:parked/tools/first-item.item')
    assert.match(parked, /\nParked: \d{4}-\d\d-\d\d \d\d:\d\d · devboard\/check\.sh failed \(tests\) after a fix session .*; its branch: tools\/first-item$/)
    assert.ok(!h.mainWork().includes('Parked by the tools runner'))   // work.md untouched
    assert.notDeepEqual(h.mainLog(1), ['work.md: parked First item.'])   // no commit on main
    assert.equal(h.git(h.repo, 'log', '--format=%s', '-1', 'tools/first-item'), 'The item')   // kept for a look
    assert.ok(!existsSync(h.wt))
    assert.equal(h.flight(), null)                     // nothing in flight
  })

  test('a main that moved meanwhile is built on by a rebase', async (it) => {
    const h = toolsHome(it)
    h.plan('moves devboard/z.ts notes.md')
    await h.loop()
    assert.ok(h.log().includes('[tools]   rebased on main'), h.log())
    assert.deepEqual(h.mainLog(4), [`work.md: First item. done (${h.short('main~1')})`, 'The item', 'Main moved',
      'work.md: the Queue moved to dev/queue/tools/'])
  })

  test('the clone takes main later while its own edits are in the way, and names them', async (it) => {
    const h = toolsHome(it)
    h.plan('build devboard/x.ts')
    write(join(h.t, 'devboard', 'x.ts'), 'mine, not committed\n')
    await h.loop()
    const waits = 'your edits to dev/devboard/x.ts in the clone'
    assert.deepEqual([h.flight().stage, h.flight().note], ['live', 'waits: ' + waits])
    assert.ok(h.log().includes(`[tools]   the clone takes it later: ${waits}\n`), h.log())
    assert.equal(h.mainLog(2)[1], 'The item')          // on main all the same
    assert.equal(h.git(h.repo, 'log', '--format=%s', '-1', 'main'), 'start')   // the clone left as it is
    rmSync(join(h.t, 'devboard', 'x.ts'))
    await h.loop({ GATE_RC: '1', GATE_STOP: h.env.STOP_FILE })   // the next pass: taken
    assert.equal(h.git(h.repo, 'rev-parse', 'main'), h.git(h.origin, 'rev-parse', 'main'))
    assert.equal(h.flight().stage, 'done')
  })
})
