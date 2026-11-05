// part-built: a fold's build says it finished part N, one queue.log line in the lane's style. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/partbuilt.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { partBuilt } from '../partbuilt.ts'

const world = (lines, parts) => {
  const w = { said: [], lines: () => lines, parts: () => parts, say: (l) => w.said.push(l), warn: () => {} }
  return w
}
const START = ['2026-11-05 10:00 start: Push words (while the item before is tested)']

test("a fold's part built is one line in the lane's style; no fold or a wrong N writes nothing", () => {
  const w = world(START, 3)
  assert.equal(partBuilt(w, '2', 'the notes'), 0)
  assert.deepEqual(w.said, ['  part 2 of 3 built: the notes'])
  for (const [n, words, parts, lines] of [['4', 'x', 3, START], ['x', 'x', 3, START], ['1', '', 3, START], ['1', 'x', 1, START],
    ['1', 'x', 3, []]]) {
    const v = world(lines, parts)
    assert.equal(partBuilt(v, n, words), 1)
    assert.deepEqual(v.said, [])
  }
})
