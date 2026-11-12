// What node still keeps of the switches' names: a runner's lane names its Pause (runner/ts/world.mjs's folders). The switches,
// the starts, the restart, the runners' table and a runner's start by the watchdog run in Rust: board-window/tests/control.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { folders } from '../world.mjs'

test("each runner's lane names its Pause", () => {
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((LANE) => folders({ LANE, HOME: '/h' }).pauses), ['queue', 'bugs', 'testfix', 'tools'])
})
