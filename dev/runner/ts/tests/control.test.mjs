// What node still keeps of the switches (runner/ts/control.ts) on a made-up world: a runner's lane names its Pause, the runners'
// table (six runners, the second Refactor builder keyed by its lane), and a runner started by hand drops its restart mark.
// The rest of the switches, the starts, the restart and a runner's own ask for it run in Rust: board-window/tests/control.rs.
// The bash side: stopreal.test.mjs, and toolsreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { keyOf, RUNNERS, startRunner } from '../control.ts'
import { folders } from '../world.mjs'
import { controlWorld } from './controlkit.mjs'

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
