// The SETTINGS card's two master switches (the maintainer, 2026-10-24 and 2026-10-25): "API credit ● on  $3.40 spent ·
// Billing ↗" and "Antigravity ○ off  Usage ↗", no balance, no "of $200", no end date; each switch pressed runs run-queue.sh
// api-credit|antigravity on|off, a read of state/api-credit.json says the dollars, the fallback's "used up" shows the switch off
// with its time, and NOW's title says "on the API credit" only while every running runner is on it.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { readCredit } from '../hooks/reader/apicredit.ts'
import { DEFAULT as DEFAULTS } from '../hooks/settings.ts'
import { RUNNING, SHIPPING } from './fixtures.ts'
import { fakeIo, STATE } from './world.ts'

const CREDIT = { spent: 3.4, used_up: '', sessions: [] }
const bash = (calls: { runs: string[][] }) => calls.runs.filter((argv) => argv[0] === '/bin/bash')

test('the read: the file checked, none when missing; the time the credit ran out as HH:MM', async () => {
  expect(await readCredit(fakeIo(), STATE + '/api-credit.json')).toBeUndefined()
  const file = JSON.stringify({ spent: 0.3, limit: 'x', used_up_at: '2026-10-24T14:02:00' })
  expect(await readCredit(fakeIo({ files: { [STATE + '/api-credit.json']: file } }), STATE + '/api-credit.json'))
    .toEqual({ spent: 0.3, used_up: '14:02', sessions: [] })
})

test("the read keeps each keyed session's time and cost, skipping the bad ones", async () => {
  const file = JSON.stringify({ spent: 1, sessions: [{ at: '2026-10-24T10:00:00', usd: 0.5 }, { at: 'x', usd: 1 }, { at: '2026-10-24T11:00:00', usd: -1 }, 7] })
  const read = await readCredit(fakeIo({ files: { [STATE + '/api-credit.json']: file } }), STATE + '/api-credit.json')
  expect(read?.sessions).toEqual([{ at: new Date(2026, 9, 24, 10).getTime(), usd: 0.5 }])
})
