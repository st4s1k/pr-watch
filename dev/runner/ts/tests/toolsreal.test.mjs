// The tools runner run for real (runner/tools-runner.sh loop, by node: toolsloop.ts and toolsland.ts, the real world in
// toolsworld.mjs) in a temp HOME (homekit.mjs): the tools are a pr-watch clone's dev/; the first item of the queue
// folder built by one session in a fresh worktree of the clone (../pr-watch-work/tools, the session in its dev/), the
// runner's own check, one fix session, the item pushed to main (no work.md line), its file moved to done/tools/, the
// clone taking main (or waiting, its own edits in the way, named); a park in parked/tools/ with its branch kept; a
// rebase on a main that moved; the restart after runner files. Each test runs the loop for one item:
// the fake claude presses STOP-tools as it runs. The tools' check.sh a fake that fails while a file BROKEN is there.
// The parts on made-up worlds: toolsloop.test.mjs and toolsland.test.mjs. It was devboard/tests/test_toolsrunner.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { describe, test } from 'node:test'
import { writePair } from '../item.mjs'
import { afterCharter, clone, home, read, task, write } from './homekit.mjs'

const ITEMS = [                                      // the queue folder's pairs: the id, the title, the size, the words
  ['first-item', 'First item.', 'S', 'Build the first thing.\nMore words.\n'],
  ['second-item', 'Second item.', 'M', 'Text.\n'],
]

const CHECK = `#!/bin/bash
# the runner runs it twice: all but the window, then the window (which passes here)
cd "$(dirname "$0")/.."
echo checked >> "$HOME/checks"
[ -f BROKEN ] && [ "$2" != window ] && { echo "FAIL  tests"; echo "FAILED: tests"; exit 1; }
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
  write(join(h.t, 'devboard', 'check.sh'), CHECK, 0o755)
  clone(h, { 'WORK.md': '# pr-watch\n' })
  h.claude(CLAUDE)
  h.wt = join(h.work, 'tools')                       // the tools runner's work folder
  write(h.state('.groom-tools.lock'), String(process.pid))   // a groom lock held: no groom session
  h.env.STOP_FILE = h.state('STOP-tools')
  h.loop = async (env = {}) => {                     // one pass: the fake claude presses STOP-tools
    Object.assign(h.env, env)
    if (!existsSync(join(h.t, 'queue', 'tools'))) {   // the first pass: the queue folder made, its files put in
      await h.runQueue(['queuedir', 'ensure'])
      for (const [id, title, size, md] of ITEMS) {
        writePair(join(h.t, 'queue'), 'queued', { id, title, size, kind: 'feature', lane: 'tools', content: [`items/${id}.md`], confirmed: [],
          waits: [], needs: [], steps: [] }, md)
      }
    }
    const r = await h.run('/bin/bash', ['runner/tools-runner.sh', 'loop'])
    assert.equal(r.code, 0, r.out + r.err + h.log() + h.errs())
    assert.ok(h.log().endsWith('[tools] stopped (STOP-tools file)\n'), h.log())
    assert.ok(!existsSync(h.env.STOP_FILE))
  }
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
    const built = h.short('main')
    assert.equal(h.mainLog(1)[0], 'The item')          // no work.md line, no Queue commit
    assert.equal(h.git(h.repo, 'rev-parse', 'main'), h.git(h.origin, 'rev-parse', 'main'))   // the clone took it
    assert.deepEqual(h.queued(), ['second-item.json'])   // the built one moved to done/
    const doneAt = h.git(h.origin, 'log', '-1', '--format=%H', '--grep=^done: ', 'queue')   // its done file is in its done commit: the next commit took it off the disk
    assert.equal(JSON.parse(h.git(h.origin, 'show', `${doneAt}:done/tools/first-item.json`)).done.sha, built)
    assert.deepEqual(h.git(h.origin, 'log', '-2', '--format=%s', 'queue').split('\n'), ['shipped: First item.', `done: First item. (${built})`])
    assert.ok(!existsSync(h.wt))                       // the worktree and branch gone
    assert.equal(h.git(h.repo, 'branch', '--list', 'tools/*'), '')
    const [call] = h.calls()
    assert.equal(call.cwd, join(h.wt, 'dev'))          // in its worktree's tools
    const prompt = afterCharter(call.argv[1])
    assert.ok(prompt.startsWith("You are the tools runner's build session"), prompt.slice(0, 80))
    assert.ok(prompt.includes('on branch tools/first-item'))
    assert.ok(task(prompt).includes(`Your item: First item. Your item's text: ${h.t}/queue/tools/first-item.json (read only; a pair`))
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
    const { stopped } = JSON.parse(read(h.state('holds.json')))
    assert.equal(stopped.app.why, 'a restart on new code')   // stopped by a rule
    assert.ok(h.there('.restart-pr-watch-queue'))
    assert.ok(!('bugs' in stopped) && !h.there('.restart-pr-watch-tools-runner'))   // not running, or stopped: left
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
    assert.deepEqual(h.mainLog(2), ['Fix the check', 'The item'])
  })

  test('still failing after its fix session: parked in the queue folder with its why, its branch kept; main not moved', async (it) => {
    const h = toolsHome(it)
    h.plan('broken devboard/y.ts', 'noop')
    await h.loop()
    assert.deepEqual(h.queued(), ['second-item.json'])   // its file left the queue folder
    assert.equal(h.git(h.origin, 'log', '-1', '--format=%s', 'queue'), 'parked: First item.')
    const parked = JSON.parse(h.git(h.origin, 'show', 'queue:parked/tools/first-item.json')).parked
    assert.match(parked.why, /^devboard\/check\.sh failed \(tests\) after a fix session .*; its branch: tools\/first-item$/)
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
    assert.deepEqual(h.mainLog(2), ['The item', 'Main moved'])
  })

  test('the clone takes main later while its own edits are in the way, and names them', async (it) => {
    const h = toolsHome(it)
    h.plan('build devboard/x.ts')
    write(join(h.t, 'devboard', 'x.ts'), 'mine, not committed\n')
    await h.loop()
    const waits = 'your edits to dev/devboard/x.ts in the clone'
    assert.deepEqual([h.flight().stage, h.flight().note], ['live', 'waits: ' + waits])
    assert.ok(h.log().includes(`[tools]   the clone takes it later: ${waits}\n`), h.log())
    assert.equal(h.mainLog(1)[0], 'The item')          // on main all the same
    assert.equal(h.git(h.repo, 'log', '--format=%s', '-1', 'main'), 'start')   // the clone left as it is
    rmSync(join(h.t, 'devboard', 'x.ts'))
    await h.loop({ GATE_RC: '1', GATE_STOP: h.env.STOP_FILE })   // the next pass: taken
    assert.equal(h.git(h.repo, 'rev-parse', 'main'), h.git(h.origin, 'rev-parse', 'main'))
    assert.equal(h.flight().stage, 'done')
  })
})
