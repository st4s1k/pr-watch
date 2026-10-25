// The API credit's count and switch (runner/ts/apicredit.mjs, tools/live.mjs): the board's switch writes the flag and the
// record and off takes the flag away; three keyed sessions of $0.10 add up to $0.30; a session on the subscription
// adds nothing; the fallback writes when it ran out. A temp folder: nothing real is read.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { creditUsedUp } from '../apikey.mjs'
import { readCredit, setSwitch, spend } from '../apicredit.mjs'
import { follow } from '../tools/live.mjs'
import { tempDir } from './tempdir.mjs'

test('on writes the flag and the record, off takes the flag away and keeps the dollars', (it) => {
  const s = tempDir(it, 'credit')
  setSwitch(s, true, new Date('2026-10-24T17:00:00Z'))
  assert.ok(existsSync(join(s, 'api-key.on')))
  assert.deepEqual(readCredit(s), { since: '2026-10-24T17:00:00.000Z', spent: 0, sessions: [] })
  spend(s, 1.5)
  setSwitch(s, false)
  assert.equal(existsSync(join(s, 'api-key.on')), false)
  assert.equal(readCredit(s).spent, 1.5)
})

test('three keyed sessions of $0.10 each: $0.30 spent; nothing counted while the switch is off', (it) => {
  const s = tempDir(it, 'credit')
  spend(s, 0.1)
  assert.equal(existsSync(join(s, 'api-credit.json')), false)
  setSwitch(s, true)
  for (let i = 0; i < 3; i++) spend(s, 0.1)
  assert.equal(readCredit(s).spent, 0.3)
  assert.ok(!('limit' in readCredit(s)) && !('ends' in readCredit(s)))
})

test('the record keeps no limit and no end date', (it) => {
  const s = tempDir(it, 'credit')
  writeFileSync(join(s, 'api-credit.json'), JSON.stringify({ limit: 50, ends: '2026-12-01', spent: 4 }))
  setSwitch(s, true)
  assert.deepEqual([readCredit(s).limit, readCredit(s).ends, readCredit(s).spent], [undefined, undefined, 4])
  setSwitch(s, true)
  spend(s, 0.1)
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(join(s, 'api-credit.json'), 'utf8'))).sort(), ['sessions', 'since', 'spent'])
})

test('the fallback takes the flag off and the record says when', (it) => {
  const s = tempDir(it, 'credit')
  setSwitch(s, true)
  assert.equal(creditUsedUp(s), true)
  assert.equal(existsSync(join(s, 'api-key.on')), false)
  assert.match(readCredit(s).used_up_at, /^\d{4}-\d\d-\d\dT/)
  setSwitch(s, true)
  assert.equal(readCredit(s).used_up_at, undefined)
})

test("live counts a result's cost only for a session on the key", async (it) => {
  const d = tempDir(it, 'credit')
  const init = (src) => JSON.stringify({ type: 'system', subtype: 'init', session_id: 's', apiKeySource: src })
  const result = JSON.stringify({ type: 'result', result: 'x', total_cost_usd: 0.1 })
  const spent = []
  for (const src of ['ANTHROPIC_API_KEY', 'none']) {
    await follow([init(src), result], join(d, src), 'build', { live: join(d, 'live.log'), parent: '/w', print: () => {},
      spend: (usd) => spent.push(usd) })
  }
  assert.deepEqual(spent, [0.1])
})

test("a keyed session's time and cost are kept, older than 8 days dropped", (it) => {
  const s = tempDir(it, 'credit')
  setSwitch(s, true)
  const days9 = new Date('2026-10-15T10:00:00Z')
  const at = [new Date('2026-10-24T10:00:00Z'), new Date('2026-10-24T10:30:00Z'), new Date('2026-10-24T14:00:00Z')]
  spend(s, 0.7, days9)
  for (const [i, usd] of [0.5, 0.3, 1].entries()) spend(s, usd, at[i])
  assert.deepEqual(readCredit(s).sessions, [{ at: at[0].toISOString(), usd: 0.5 }, { at: at[1].toISOString(), usd: 0.3 },
    { at: at[2].toISOString(), usd: 1 }])
  assert.equal(readCredit(s).spent, 2.5)
})
