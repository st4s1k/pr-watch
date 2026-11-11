// The part `tell` (runner/ts/parts.mjs), which a Rust session's word to the dev chat goes through
// (board-window/src/session/world.rs's tell_dev): a word not sent prints why and still ends well. In a temp HOME (homekit.mjs).
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { home } from './homekit.mjs'

test('a word for a session that is not there is sent to nobody: the part says why and ends well', async (it) => {
  const h = home(it)
  const r = await h.part(['tell', 'no-session-of-this-name', 'Antigravity refused'])
  assert.deepEqual([r.code, h.calls().length], [0, 0], r.out + r.err)
  assert.equal(r.out.trim(), 'no live session named no-session-of-this-name')
})
