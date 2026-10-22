// The runners' session settings as the settings tool says them (runner/ts/settingsline.ts): the stage and the size
// pick the line, "by size" resolved to medium for an S item and high for a larger one, "default" said only to a caller
// that passes none, a lane from before the split read in the new shape; --cloud and testfix --load alone. The read of
// each part: devboard/tests/reader-settings.test.ts. Made-up file contents only. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { resolved, settingsLine } from '../settingsline.ts'

test('the stage and the size pick the line; "default" effort is said only to a caller that passes none', () => {
  const none = undefined                                            // nothing written: build, size unknown
  assert.equal(settingsLine(['', '--says-default'], none), 'sonnet high off')
  assert.equal(settingsLine(['', '--stage', 'plan'], none), 'opus high off')
  assert.equal(settingsLine(['bugs', '--stage', 'build', '--size', 'S'], none), 'sonnet medium off')
  assert.equal(settingsLine(['bugs', '--stage', 'plan', '--size', 'S'], none), 'opus medium off')
  assert.equal(settingsLine(['', '--stage', 'build', '--size', 'XL'], none), 'sonnet high off')
  const tools = { tools: { plan: { model: 'opus', effort: 'xhigh' }, build: { model: 'default', effort: 'by-size' }, workflows: true } }
  assert.equal(settingsLine(['tools', '--stage', 'plan', '--size', 'S'], tools), 'opus xhigh on')   // a set effort stays
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'M', '--says-default'], tools), 'default high on')
  assert.equal(settingsLine(['', '--stage', 'build'], tools), 'sonnet high off')                   // another lane: its own
  const x = { '': { build: { model: 'x', effort: 'default' } } }
  assert.equal(settingsLine(['', '--says-default'], x), 'x default off')
  assert.equal(settingsLine([''], x), 'x xhigh off')                // a loop from before: claude takes no --effort default
})

test('a lane from before the split: its model for the build, effort by size; "default" there is Sonnet', () => {
  const old = { tools: { model: 'opus', effort: 'low', workflows: true }, bugs: { model: 'default', effort: 'max' } }
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'S'], old), 'opus medium on')
  assert.equal(settingsLine(['tools', '--stage', 'plan'], old), 'opus high on')
  assert.equal(settingsLine(['bugs', '--stage', 'build'], old), 'sonnet high off')
  assert.deepEqual([resolved('by-size', 'S'), resolved('by-size', 'M'), resolved('by-size', ''), resolved('low', 'S')],
    ['medium', 'high', 'high', 'low'])
})

test("the cloud setting is each runner's own and off unless set on", () => {
  assert.equal(settingsLine(['tools', '--cloud'], undefined), 'off')
  const on = { tools: { cloud: true }, bugs: { cloud: 'yes' } }
  assert.deepEqual(['tools', 'bugs', ''].map((lane) => settingsLine([lane, '--cloud'], on)), ['on', 'off', 'off'])
})

test("the tests runner's load limit: 20 by default, the saved number when set, 20 for junk", () => {
  assert.equal(settingsLine(['testfix', '--load'], undefined), '20')
  for (const [saved, shown] of [[31, '31'], [0, '20'], [500, '20'], ['high', '20'], [true, '20'], [200, '200']]) {
    assert.equal(settingsLine(['testfix', '--load'], { testfix: { load: saved } }), shown, String(saved))
  }
  assert.equal(settingsLine(['testfix', '--stage', 'build', '--size', 'S'], { testfix: { load: 31 } }), 'sonnet medium off')
})
