// A session's printed cost (runner/ts/session.ts) is its own: asked of its session ids alone, never by time; a cut
// session that goes on as another counts both ids; none known asks for none.
//   node --test runner/ts/tests/sessioncost.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { session, settingsOf } from '../session.ts'

function world(sidsOf, asked, said) {
  const files = new Map()
  let n = 0
  return { charter: '', lane: '', pauses: '', held: '', guard: '{}', now: () => new Date(0), source: () => 'subscription',
    settings: () => settingsOf('sonnet high off'), answerFile: () => `/t/a${n}.txt`, started: () => {},
    write: (p, t) => files.set(p, t), read: (p) => files.get(p) ?? '', commitOf: (s) => s, usage: (sids) => { asked.push(sids); return 'cost' },
    say: (l) => said.push(l), sleep: () => {}, stopped: () => '', paused: () => false, came: () => false,
    red: () => null, macWaits: () => [],
    claude: async (answer) => { files.set(answer, 'READY a b\n'); if (sidsOf[n]) files.set(answer + '.sid', sidsOf[n] + '\n'); n++ } }
}

test('two sessions at once each ask for their own id', async () => {
  const asked = []
  await Promise.all([session(world(['s1'], asked, []), 'x', 'build'), session(world(['s2'], asked, []), 'x', 'build')])
  assert.deepEqual(asked.sort(), [['s1'], ['s2']])
})

test('a session with no .sid asks for none, so it prints no Mac total', async () => {
  const asked = [], said = []
  await session(world([], asked, said), 'x', 'build')
  assert.deepEqual(asked, [[]])
  assert.ok(said.some((l) => l.includes('cost')))
})
