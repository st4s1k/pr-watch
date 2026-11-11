// The wait between two tries of a push that failed (runner/ts/push.ts, for the tools runner's landing): 1, 2, 4, 8, then
// every 10 min. The push itself is Rust's (board-window/tests/push.rs). Run by node's own test runner (devboard/check.sh
// runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pushWait } from '../push.ts'

test('a push that fails waits 1, 2, 4, 8, then 10 min each', () => {
  assert.deepEqual([1, 2, 3, 4, 5, 9].map(pushWait), [60, 120, 240, 480, 600, 600])
})
