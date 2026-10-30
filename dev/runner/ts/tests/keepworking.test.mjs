// The model note (runner/ts/keepworking.ts): Haiku and Sonnet at medium or low get the keep-working and real-check
// paragraphs at the prompt's end, Sonnet at xhigh or max the stop-and-report line, Opus and Sonnet high nothing.
//   node --test runner/ts/tests/keepworking.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { KEEP_WORKING, modelNote, REAL_CHECK, STOP_AND_REPORT } from '../keepworking.ts'
import { RETRY, session, settingsOf } from '../session.ts'

const BOTH = `${KEEP_WORKING}\n\n${REAL_CHECK}`
const note = (said) => modelNote(settingsOf(said))

test('Haiku at any effort and Sonnet at medium or low get both paragraphs', () => {
  for (const said of ['haiku high off', 'haiku medium off', 'haiku low off', 'sonnet medium off', 'sonnet low off'])
    assert.equal(note(said), BOTH, said)
})

test('Sonnet at xhigh or max gets the stop-and-report line only', () => {
  for (const said of ['sonnet xhigh off', 'sonnet max off']) assert.equal(note(said), STOP_AND_REPORT, said)
})

test('Opus, Sonnet at high and a default effort get nothing', () => {
  for (const said of ['opus high off', 'opus max off', 'sonnet high off', 'sonnet default off', 'default default off'])
    assert.equal(note(said), '', said)
  assert.equal(modelNote(RETRY), '')
})

function world(said, claudes) {
  const files = new Map()
  const w = { charter: '', lane: '', pauses: '', held: '', guard: '{}', now: () => new Date(0), source: () => 'subscription',
    settings: () => settingsOf(said), answerFile: (l) => `/t/${l}.txt`, started: () => {},
    write: (p, t) => files.set(p, t), read: (p) => files.get(p) ?? '', commitOf: (s) => s, usage: () => '$0', say: () => {},
    sleep: () => {}, stopped: () => '', paused: () => false, came: () => false, red: () => null, macWaits: () => [],
    claude: async (answer, label, args) => { claudes.push({ label, prompt: args[1] }); files.set(answer, 'READY a b\n') } }
  return w
}

test('a build or fix prompt ends with the note; a plan prompt has none', async () => {
  const calls = []
  await session(world('sonnet medium off', calls), 'Build it.', 'build', { size: 'S' })
  await session(world('sonnet high off', calls), 'Build it.', 'build', { size: 'M' })
  await session(world('haiku high off', calls), 'Fix it.', 'fix')
  await session(world('haiku high off', calls), 'Plan it.', 'plan')
  assert.ok(calls[0].prompt.endsWith(BOTH))
  assert.ok(!calls[1].prompt.includes('Keep working'))
  assert.ok(calls[2].prompt.endsWith(BOTH))
  assert.ok(!calls[3].prompt.includes('Keep working'))
})
