// The API credit's switch (runner/ts/apicredit.mjs): the board's switch writes the flag and the record and off takes the
// flag away; the fallback writes when it ran out. The count of keyed sessions is Rust's (board-window/tests/livestream.rs).
// A temp folder: nothing real is read.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { creditUsedUp } from '../apikey.mjs'
import { readCredit, setSwitch } from '../apicredit.mjs'
import { tempDir } from './tempdir.mjs'

test('on writes the flag and the record, off takes the flag away and keeps the dollars', (it) => {
  const s = tempDir(it, 'credit')
  setSwitch(s, true, new Date('2026-10-24T17:00:00Z'))
  assert.ok(existsSync(join(s, 'api-key.on')))
  assert.deepEqual(readCredit(s), { since: '2026-10-24T17:00:00.000Z', spent: 0, sessions: [] })
  writeFileSync(join(s, 'api-credit.json'), JSON.stringify({ since: '2026-10-24T17:00:00.000Z', spent: 1.5, sessions: [] }))
  setSwitch(s, false)
  assert.equal(existsSync(join(s, 'api-key.on')), false)
  assert.equal(readCredit(s).spent, 1.5)
})

test('the record keeps no limit and no end date', (it) => {
  const s = tempDir(it, 'credit')
  writeFileSync(join(s, 'api-credit.json'), JSON.stringify({ limit: 50, ends: '2026-12-01', spent: 4 }))
  setSwitch(s, true)
  assert.deepEqual([readCredit(s).limit, readCredit(s).ends, readCredit(s).spent], [undefined, undefined, 4])
  setSwitch(s, true)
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

