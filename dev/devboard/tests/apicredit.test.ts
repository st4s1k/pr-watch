// The SETTINGS card's API credit line (the maintainer, 2026-10-24): "API credit ● on  $3.40 spent of $200 · ends Nov 25 ·
// then the subscription", its switch pressed runs run-queue.sh api-credit on|off, a read of state/api-credit.json says the
// dollars, and the fallback's "used up" shows the switch off with its time.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { creditWords } from '../hooks/apicredit.ts'
import { readCredit } from '../hooks/reader/apicredit.ts'
import { RUNNING } from './fixtures.ts'
import { board, face, fits, has, must, opened, said, stubs, TOOLS } from './kit.tsx'
import { fakeIo, STATE } from './world.ts'

const CREDIT = { spent: 3.4, limit: 200, ends: '2026-11-25', used_up: '' }
const line = (d: object, cols = 140) => said(must(board({ ...RUNNING, ...d }, cols), 'api-credit-line'))

test('on: the dollars spent, the end and what comes after; off: the subscription', () => {
  expect(line({ api_credit: true, credit: CREDIT })).toMatch(/^API credit +● on +\$3\.40 spent of \$200 · ends Nov 25 · then the subscription$/)
  expect(line({ api_credit: false })).toMatch(/^API credit +○ off +on the subscription$/)
  expect(creditWords(true, undefined)).toBe('$0.00 spent of $200 · ends Nov 25 · then the subscription')
})

test('used up: the switch shows off and the line says when', () => {
  expect(line({ api_credit: false, credit: { ...CREDIT, used_up: '14:02' } })).toMatch(/○ off +used up at 14:02: back on the subscription$/)
})

test('the line fits from 60 to 140 columns', () => {
  for (const cols of [60, 80, 100, 140]) fits(board({ ...RUNNING, api_credit: true, credit: CREDIT }, cols), cols)
})

test('the switch pressed runs api-credit on, then off, and shows at once', async ($, on) => {
  const { calls } = stubs(on, [{ ...RUNNING, api_credit: false }])
  const ui = await opened($, 140)
  await ui.press({ key: 'api-credit' })
  await has(ui, '● on')
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'api-credit', 'on']])
  await ui.press({ key: 'api-credit' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash').at(-1)).toEqual(['/bin/bash', TOOLS + '/run-queue.sh', 'api-credit', 'off'])
  expect(face(must(board({ ...RUNNING, api_credit: true }, 140), 'api-credit'))).toBe('● on')
})

test('the read: the file checked, none when missing; the time the credit ran out as HH:MM', async () => {
  expect(await readCredit(fakeIo(), STATE + '/api-credit.json')).toBeUndefined()
  const file = JSON.stringify({ spent: 0.3, limit: 'x', used_up_at: '2026-10-24T14:02:00' })
  expect(await readCredit(fakeIo({ files: { [STATE + '/api-credit.json']: file } }), STATE + '/api-credit.json'))
    .toEqual({ spent: 0.3, limit: 200, ends: '2026-11-25', used_up: '14:02' })
})
