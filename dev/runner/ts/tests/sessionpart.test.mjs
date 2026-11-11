// A session started from node (runner/ts/sessionworld.mjs's runSession, through the part `fix-session`): the session itself
// runs in Rust (prw-dev run session), started with the caller's words as its flags, and its end comes back as JSON. In a temp
// HOME (homekit.mjs) with a fake claude and the real program. The session's own tests: board-window/tests/session.rs and
// sessionreal.rs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { test } from 'node:test'
import { afterCharter, home, read, write } from './homekit.mjs'

test('a fix session by the part: a retry on Opus, high; its end as JSON, its answer file named to its caller', async (it) => {
  const h = home(it)
  h.claude("result = 'READY - fix'")
  const [end, over, answer] = ['end.json', 'over', 'answer'].map((n) => join(h.home, n))
  const r = await h.part(['fix-session', end, 'retry', over, answer, 'Fix it in {TOOLS}.'])
  assert.equal(r.code, 0, r.out + r.err + h.log() + h.errs())
  const ended = JSON.parse(read(end))
  assert.deepEqual([ended.result, ended.model, ended.stopped, ended.limited, ended.limitWait],
    ['READY - fix', 'opus', false, false, { seconds: 1800, again: 'again in 30 min' }])
  assert.match(ended.answer, new RegExp(`^${join(h.t, 'sessions')}/\\d{8}-\\d{6}-fix\\.txt$`))
  assert.equal(read(answer), ended.answer + '\n')                   // the ship beside finds the session by it
  const [call] = h.calls()
  assert.equal(call.cwd, h.repo)
  assert.ok(afterCharter(call.argv[1]).startsWith(`Fix it in ${h.t}.\n\nNothing on the maintainer's screen `))   // its paths this clone's
  assert.deepEqual(['--model', '--effort'].map((flag) => call.argv[call.argv.indexOf(flag) + 1]), ['opus', 'high'])
  assert.equal(read(ended.answer + '.how'), 'retry · opus · high · workflows off\nrunner\nqueue\n')
  assert.match(h.log(), /  fix session: READY - fix · .* · retry · opus · high · workflows off\n/)
})

test('a fix session whose item ended before it starts is not started: said in its end; a wrong call says its usage', async (it) => {
  const h = home(it)
  const [end, over] = ['end.json', 'over'].map((n) => join(h.home, n))
  write(over, '')
  const r = await h.part(['fix-session', end, 'first', over, '-', 'Fix it.'])
  assert.equal(r.code, 0, r.out + r.err + h.log())
  assert.deepEqual([JSON.parse(read(end)).stopped, h.calls().length], [true, 0])
  assert.match(h.log(), /  fix session: not started, its item ended while it waited\n/)
  assert.equal((await h.part(['fix-session', end, 'second', over, '-', 'Fix it.'])).code, 2)
})

test('a word for a session that is not there is sent to nobody: the part ends well', async (it) => {
  const h = home(it)
  const r = await h.part(['tell', 'no-session-of-this-name', 'Antigravity refused'])
  assert.deepEqual([r.code, h.calls().length], [0, 0], r.out + r.err)
})
