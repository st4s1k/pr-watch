// What node still keeps of the switches (runner/ts/control.ts) on a made-up world: a runner's lane names its Pause, the runners'
// table (six runners, the second Refactor builder keyed by its lane), a runner started by hand drops its restart mark, and the
// tools runner's own restart (askRestart: its mark, its stop, the wait that starts it again). The rest of the switches, the
// starts and the restart run in Rust: board-window/tests/control.rs. The bash side: stopreal.test.mjs, and toolsreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { askRestart, keyOf, RESTART_WHY, RUNNERS, startRunner } from '../control.ts'
import { folders } from '../world.mjs'
import { controlWorld, marks } from './controlkit.mjs'
import { tempDir } from './tempdir.mjs'

test("each runner's lane names its Pause", () => {
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((LANE) => folders({ LANE, HOME: '/h' }).pauses), ['queue', 'bugs', 'testfix', 'tools'])
})

test('a runner started by hand drops its restart mark', () => {
  const w = controlWorld({ files: { '.restart-pr-watch-bugs': '' } })
  assert.equal(startRunner(w, 'pr-watch-bugs'), true)
  assert.equal(w.there('.restart-pr-watch-bugs'), false)
  const second = controlWorld({ files: { '.restart-pr-watch-refactor-2': '' } })
  startRunner(second, 'pr-watch-refactor-2', 'abc1234')
  assert.ok(second.started[0].includes('FIRST=abc1234'), second.started[0])
})

test('six runners: the feature, bug, tests, tools and two Refactor runners; the second builder keys the Refactor lane', () => {
  assert.deepEqual(RUNNERS.map((r) => r.name), ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-refactor', 'pr-watch-refactor-2'])
  assert.equal(keyOf('pr-watch-refactor-2'), 'refactor')
})

test('askRestart marks each runner, stops it by a rule, and starts the wait again if one runs', () => {
  const w = controlWorld({ alive: ['pr-watch-restart'] })
  askRestart(w, ['pr-watch-bugs', 'pr-watch-tools-runner'])
  assert.deepEqual(marks(w), ['.restart-pr-watch-bugs', '.restart-pr-watch-tools-runner', '.restarting', 'STOP-bugs', 'STOP-tools'])
  assert.equal(JSON.parse(w.read('holds.json')).stopped.bugs.why, RESTART_WHY)
  assert.deepEqual(w.killed, ['pr-watch-restart'])
  assert.deepEqual(w.started, ['pr-watch-restart LANE= /t/run-queue.sh restart-wait'])
  askRestart(w, [])                                 // none to restart: no mark, no wait
  assert.equal(w.started.length, 1)
})

// The runner loops ask for their own restart through waitsworld.mjs: its imports must be whole (a fake tmux records the calls)
test("a runner's own restart, through the real world, marks its session and starts the wait", (it) => {
  const dir = tempDir(it, 'restartme')
  mkdirSync(join(dir, 'bin'))
  mkdirSync(join(dir, 'state'))
  writeFileSync(join(dir, 'bin', 'tmux'), `#!/bin/sh\necho "$@" >> "${join(dir, 'tmux.log')}"\n[ "$1" = has-session ] && exit 1\nexit 0\n`)
  chmodSync(join(dir, 'bin', 'tmux'), 0o755)
  const here = (name) => JSON.stringify(fileURLToPath(new URL(`../${name}`, import.meta.url)))
  const run = spawnSync(process.execPath, ['--no-warnings', '-e', `Promise.all([import(${here('waitsworld.mjs')}), import(${here('world.mjs')})])
    .then(([m, w]) => m.passWorld(w.folders({ ...process.env, PR_WATCH_TOOLS: ${JSON.stringify(dir)}, LANE: 'bugs' }), '.idle').restartMe())`],
  { encoding: 'utf8', env: { ...process.env, PATH: `${join(dir, 'bin')}:${process.env.PATH}` } })
  assert.equal(run.status, 0, run.stderr)
  assert.match(readFileSync(join(dir, 'tmux.log'), 'utf8'), /new-session -d -s pr-watch-restart LANE= .*run-queue\.sh restart-wait/)
  assert.match(readFileSync(join(dir, 'state', 'holds.json'), 'utf8'), /a restart on new code/)
})
