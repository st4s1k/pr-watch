// The queue a build starts from (runner/ts/inbox.ts) on a made-up world: the inbox applied into the queue folder; an apply
// that failed whole said; what a list's builds are counted by: its text. The bash side: buildreal.test.mjs. Run by
// node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyInbox, stateOf } from '../inbox.ts'

// A made-up queue folder: whether the inbox's apply went well
function inbox({ ok = true } = {}) {
  const w = {
    said: [],
    applyInbox: () => ({ ok, out: '' }),
    say: (line) => w.said.push(line),
  }
  return w
}

test('an apply that failed whole is said; nothing new: no titles', () => {
  const w = inbox({ ok: false })
  assert.deepEqual(applyInbox(w), [])
  assert.deepEqual(w.said, ['  inbox not applied: inbox-take failed (its error above in queue.log)'])
})

test("what an item's builds are counted by: its whole text on one line; a part built changes it; '' when none", () => {
  const item = (part) => ({ title: 'Parts.', text: `**Parts.** *(S · bug)* Five parts.\nPart ${part} built.\n` })
  assert.equal(stateOf(item(1)), '**Parts.** *(S · bug)* Five parts. Part 1 built.')
  assert.notEqual(stateOf(item(1)), stateOf(item(2)))   // a part written
  assert.equal(stateOf(), '')
})
